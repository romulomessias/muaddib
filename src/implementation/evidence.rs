use super::{
    revision::{self, Attribution, Location, Side},
    text, Attempt, Role, Session,
};
use anyhow::{ensure, Context as _, Result};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::{collections::BTreeMap, path::Path};

pub(super) fn digest(bytes: impl AsRef<[u8]>) -> String {
    format!("{:x}", Sha256::digest(bytes.as_ref()))
}

pub(super) fn is_digest(s: &str) -> bool {
    s.len() == 64
        && s.bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

pub(super) fn canonical(value: Value) -> Value {
    match value {
        Value::Object(map) => Value::Object(
            map.into_iter()
                .map(|(k, v)| (k, canonical(v)))
                .collect::<BTreeMap<_, _>>()
                .into_iter()
                .collect(),
        ),
        Value::Array(values) => Value::Array(values.into_iter().map(canonical).collect()),
        scalar => scalar,
    }
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Artifact {
    content: String,
    digest: String,
}

impl Artifact {
    pub(super) fn parse<T: serde::de::DeserializeOwned>(&self) -> Result<T> {
        self.validate()?;
        Ok(serde_json::from_str(&self.content)?)
    }

    pub fn validate(&self) -> Result<()> {
        text(&self.content)?;
        ensure!(
            digest(&self.content) == self.digest,
            "Artifact digest does not match content."
        );
        Ok(())
    }
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(
    tag = "type",
    rename_all = "snake_case",
    rename_all_fields = "camelCase",
    deny_unknown_fields
)]
pub(super) enum Evidence {
    Code { location: Location },
    Artifact { artifact_id: String },
    Requirement { index: usize },
}

pub(super) struct Context<'a> {
    pub project: &'a Path,
    pub session: &'a Session,
    pub attempt: &'a Attempt,
}

impl Context<'_> {
    pub fn producer(&self, id: &str, reviewer: bool) -> Result<()> {
        let run = self.attempt.runs.get(id).context("Unknown producer run.")?;
        ensure!(
            (run.role == Role::Reviewer) == reviewer,
            "Wrong producer role."
        );
        Ok(())
    }

    pub fn evidence_list(&self, items: &[Evidence], required: bool) -> Result<()> {
        ensure!(!required || !items.is_empty(), "Evidence is required.");
        for item in items {
            self.evidence(item)?;
        }
        Ok(())
    }

    pub fn evidence(&self, item: &Evidence) -> Result<Attribution> {
        match item {
            Evidence::Code { location } => self.locate(location),
            Evidence::Artifact { artifact_id } => {
                self.attempt
                    .artifacts
                    .get(artifact_id)
                    .context("Evidence artifact is missing.")?
                    .validate()?;
                Ok(Attribution::OutsideCode)
            }
            Evidence::Requirement { index } => {
                ensure!(
                    self.session.spec["requirements"]
                        .get(*index)
                        .is_some_and(Value::is_string),
                    "Unknown specification requirement."
                );
                Ok(Attribution::OutsideCode)
            }
        }
    }

    fn locate(&self, location: &Location) -> Result<Attribution> {
        revision::locate(
            self.project,
            &self.attempt.base_commit,
            &self.attempt.candidate_commit,
            location,
        )
    }
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(rename_all = "snake_case")]
pub(super) enum Severity {
    Info,
    Low,
    Medium,
    High,
    Critical,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(super) struct Finding {
    pub finding_id: String,
    category: String,
    pub severity: Severity,
    title: String,
    impact: String,
    location: Option<Location>,
    attribution: Attribution,
    change_rationale: String,
    evidence: Vec<Evidence>,
    suggested_fix: Option<String>,
}

impl Finding {
    pub fn key(&self) -> (String, Option<&Location>, String) {
        (
            normalize(&self.category),
            self.location.as_ref(),
            normalize(&self.title),
        )
    }

    pub fn location_key(&self) -> Option<(&str, Side, usize)> {
        self.location.as_ref().map(|location| {
            (
                location.path.as_str(),
                location.side,
                location.lines.as_ref().map_or(0, |lines| lines.start),
            )
        })
    }

    pub fn validate(&self, context: &Context<'_>) -> Result<()> {
        for field in [
            &self.finding_id,
            &self.category,
            &self.title,
            &self.impact,
            &self.change_rationale,
        ] {
            text(field)?;
        }
        if let Some(fix) = &self.suggested_fix {
            text(fix)?;
        }
        let actual = self
            .location
            .as_ref()
            .map(|loc| context.locate(loc))
            .transpose()?
            .unwrap_or(Attribution::OutsideCode);
        ensure!(
            actual == self.attribution,
            "Finding attribution does not agree with the commit diff."
        );
        context.evidence_list(&self.evidence, true)?;
        ensure!(
            actual != Attribution::OutsideCode
                || self
                    .evidence
                    .iter()
                    .any(|e| !matches!(e, Evidence::Code { .. })),
            "Outside-code finding requires an artifact or requirement reference."
        );
        Ok(())
    }
}

fn normalize(value: &str) -> String {
    value
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .to_lowercase()
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(super) struct Resolution {
    pub finding_id: String,
    rationale: String,
    fix_reference: Option<String>,
    evidence: Vec<Evidence>,
}

impl Resolution {
    pub(super) fn confirms(&self, artifact_id: &str) -> bool {
        self.fix_reference.is_some()
            && self.evidence.contains(&Evidence::Artifact {
                artifact_id: artifact_id.to_owned(),
            })
    }

    pub fn validate(&self, context: &Context<'_>) -> Result<()> {
        text(&self.finding_id)?;
        text(&self.rationale)?;
        if let Some(reference) = &self.fix_reference {
            text(reference)?;
        }
        context.evidence_list(&self.evidence, true)?;
        ensure!(
            self.evidence.iter().any(|item| matches!(
                item,
                Evidence::Artifact { .. }
                    | Evidence::Code {
                        location: Location {
                            side: Side::Candidate,
                            ..
                        }
                    }
            )),
            "Resolution needs candidate code or a current attempt artifact."
        );
        Ok(())
    }
}
