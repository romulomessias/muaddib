use crate::{
    elyx,
    session::{check_uuid, new_uuid, non_null},
    spec::trim,
    storage,
};
use anyhow::{bail, ensure, Context, Result};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::{collections::HashSet, fs, path::Path};

fn text(value: &mut String) -> Result<()> {
    *value = trim(value).to_owned();
    ensure!(!value.is_empty(), "Expected nonempty design text.");
    Ok(())
}
pub fn project_path(value: &mut String) -> Result<()> {
    text(value)?;
    ensure!(
        !value.contains('\\')
            && !value.contains(':')
            && value
                .split('/')
                .all(|part| !matches!(part, "" | "." | "..")),
        "Use a project-relative path."
    );
    Ok(())
}
pub fn elyx_project_path(value: &mut String) -> Result<()> {
    if value == "." {
        return Ok(());
    }
    project_path(value)
}
pub fn screen_path(value: &mut String) -> Result<()> {
    project_path(value)?;
    ensure!(value.ends_with(".elyx"), "Expected a saved .elyx screen.");
    Ok(())
}
fn pen_path(value: &mut String) -> Result<()> {
    project_path(value)?;
    ensure!(value.ends_with(".pen"), "Expected a saved .pen document.");
    Ok(())
}
fn optional(
    value: &mut Option<String>,
    check: impl FnOnce(&mut String) -> Result<()>,
) -> Result<()> {
    if let Some(value) = value {
        check(value)?;
    }
    Ok(())
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
enum Tool {
    Elyx,
    Pen,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
enum Stage {
    PrepareDirections,
    ChooseDirection,
    PrepareRevision,
    ReviewRevision,
    WriteHandoff,
    Complete,
}
impl Stage {
    fn name(self) -> &'static str {
        match self {
            Self::PrepareDirections => "prepare_directions",
            Self::ChooseDirection => "choose_direction",
            Self::PrepareRevision => "prepare_revision",
            Self::ReviewRevision => "review_revision",
            Self::WriteHandoff => "write_handoff",
            Self::Complete => "complete",
        }
    }
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Page {
    id: String,
    name: String,
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        deserialize_with = "non_null"
    )]
    path: Option<String>,
}
impl Page {
    fn validate(&mut self) -> Result<()> {
        text(&mut self.id)?;
        text(&mut self.name)?;
        optional(&mut self.path, screen_path)
    }
    fn overlaps(&self, other: &Self) -> bool {
        self.id == other.id
            || self.name == other.name
            || (self.path.is_some() && self.path == other.path)
    }
}
fn pages_validate(pages: &mut [Page]) -> Result<()> {
    ensure!(
        (1..=2).contains(&pages.len()),
        "Expected one or two direction pages."
    );
    for page in pages {
        page.validate()?;
    }
    Ok(())
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Review {
    method: String,
    evidence: String,
    findings: String,
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        deserialize_with = "non_null"
    )]
    limitation: Option<String>,
}
impl Review {
    fn validate(&mut self) -> Result<()> {
        ensure!(
            matches!(self.method.as_str(), "impeccable" | "manual")
                && matches!(self.evidence.as_str(), "frames" | "png"),
            "Invalid review method or evidence."
        );
        text(&mut self.findings)?;
        optional(&mut self.limitation, text)?;
        ensure!(
            self.method != "manual" || self.limitation.is_some(),
            "Record why Impeccable was unavailable for a manual review."
        );
        Ok(())
    }
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Candidate {
    page: Page,
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        deserialize_with = "non_null"
    )]
    frame: Option<Page>,
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        deserialize_with = "non_null"
    )]
    revalidates: Option<String>,
    fingerprint: String,
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        deserialize_with = "non_null"
    )]
    preview: Option<String>,
    changes: String,
    review: Review,
    revision: String,
}
impl Candidate {
    fn validate(&mut self) -> Result<()> {
        self.page.validate()?;
        if let Some(frame) = self.frame.as_mut() {
            frame.validate()?;
        }
        if let Some(revalidates) = self.revalidates.as_ref() {
            check_uuid(revalidates)?;
        }
        ensure!(
            self.fingerprint.len() == 64
                && self
                    .fingerprint
                    .bytes()
                    .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b)),
            "Invalid design fingerprint."
        );
        optional(&mut self.preview, project_path)?;
        text(&mut self.changes)?;
        self.review.validate()?;
        check_uuid(&self.revision)
    }
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(
    tag = "selection",
    rename_all = "snake_case",
    rename_all_fields = "camelCase",
    deny_unknown_fields
)]
enum Choice {
    Pick {
        page_ids: [String; 1],
        feedback: String,
    },
    Combine {
        page_ids: [String; 2],
        feedback: String,
    },
    AnotherPass {
        feedback: String,
    },
}
impl Choice {
    fn validate(&mut self) -> Result<()> {
        match self {
            Self::Pick { page_ids, feedback } => {
                text(&mut page_ids[0])?;
                *feedback = trim(feedback).to_owned();
                Ok(())
            }
            Self::Combine { page_ids, feedback } => {
                for id in page_ids {
                    text(id)?;
                }
                text(feedback)
            }
            Self::AnotherPass { feedback } => text(feedback),
        }
    }
    fn ids(&self) -> Option<&[String]> {
        match self {
            Self::Pick { page_ids, .. } => Some(page_ids),
            Self::Combine { page_ids, .. } => Some(page_ids),
            Self::AnotherPass { .. } => None,
        }
    }
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(tag = "decision", rename_all = "snake_case", deny_unknown_fields)]
enum Decision {
    Approve { revision: String },
    RequestChanges { revision: String, feedback: String },
}
impl Decision {
    fn revision(&self) -> &str {
        match self {
            Self::Approve { revision } | Self::RequestChanges { revision, .. } => revision,
        }
    }
    fn validate(&mut self) -> Result<()> {
        check_uuid(self.revision())?;
        if let Self::RequestChanges { feedback, .. } = self {
            text(feedback)?;
        }
        Ok(())
    }
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Session {
    feature_id: String,
    checkpoint: String,
    next_action: Stage,
    brief: String,
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        deserialize_with = "non_null"
    )]
    context: Option<String>,
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        deserialize_with = "non_null"
    )]
    path: Option<String>,
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        deserialize_with = "non_null"
    )]
    tool: Option<Tool>,
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        deserialize_with = "non_null"
    )]
    elyx_project: Option<String>,
    direction_rounds: Vec<Vec<Page>>,
    choices: Vec<Choice>,
    revisions: Vec<Candidate>,
    decisions: Vec<Decision>,
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        deserialize_with = "non_null"
    )]
    handoff: Option<String>,
}
impl Session {
    fn validate(&mut self) -> Result<()> {
        storage::feature_id(&self.feature_id)?;
        check_uuid(&self.checkpoint)?;
        text(&mut self.brief)?;
        optional(&mut self.context, text)?;
        optional(&mut self.path, pen_path)?;
        optional(&mut self.elyx_project, elyx_project_path)?;
        optional(&mut self.handoff, project_path)?;
        for pages in &mut self.direction_rounds {
            pages_validate(pages)?;
        }
        for choice in &mut self.choices {
            choice.validate()?;
        }
        for revision in &mut self.revisions {
            revision.validate()?;
        }
        for decision in &mut self.decisions {
            decision.validate()?;
        }
        Ok(())
    }
    fn tool(&self) -> Tool {
        self.tool.unwrap_or(if self.path.is_some() {
            Tool::Pen
        } else {
            Tool::Elyx
        })
    }
    fn fingerprint(&self, project: &Path, candidate: &Candidate) -> Result<String> {
        if let (Some(root), Some(path)) = (&self.elyx_project, &candidate.page.path) {
            return elyx::fingerprint(
                project,
                root,
                path,
                &candidate.page.id,
                candidate.preview.as_deref(),
            );
        }
        hash_design(
            project,
            self.path
                .as_deref()
                .context("A saved design file is required.")?,
        )
    }
    fn artifact_status(&self, project: &Path) -> Option<&'static str> {
        self.revisions
            .last()
            .map(|current| match self.fingerprint(project, current) {
                Ok(hash) if hash == current.fingerprint => "verified",
                Ok(_) => "changed",
                Err(_) => "unreadable",
            })
    }
    fn present(&self, project: &Path) -> Result<Value> {
        let artifact = self.artifact_status(project);
        let next = if matches!(
            self.next_action,
            Stage::ReviewRevision | Stage::WriteHandoff | Stage::Complete
        ) && artifact != Some("verified")
        {
            "recover_revision"
        } else {
            self.next_action.name()
        };
        let mut value = serde_json::to_value(self)?;
        value["tool"] = json!(self.tool());
        value["nextAction"] = json!(next);
        value["artifactStatus"] = json!(artifact);
        Ok(value)
    }
}
#[derive(Debug, Deserialize)]
#[serde(
    tag = "type",
    rename_all = "snake_case",
    rename_all_fields = "camelCase",
    deny_unknown_fields
)]
enum Event {
    Start {
        brief: String,
        #[serde(default, deserialize_with = "non_null")]
        tool: Option<Tool>,
    },
    SelectTool {
        expected_checkpoint: String,
        tool: Tool,
    },
    Directions {
        expected_checkpoint: String,
        #[serde(default, deserialize_with = "non_null")]
        path: Option<String>,
        #[serde(default, deserialize_with = "non_null")]
        elyx_project: Option<String>,
        pages: Vec<Page>,
        context: String,
    },
    Feedback {
        expected_checkpoint: String,
        choice: Choice,
    },
    Candidate {
        expected_checkpoint: String,
        page: Page,
        #[serde(default, deserialize_with = "non_null")]
        frame: Option<Page>,
        #[serde(default, deserialize_with = "non_null")]
        revalidates: Option<String>,
        fingerprint: String,
        #[serde(default, deserialize_with = "non_null")]
        preview: Option<String>,
        changes: String,
        review: Review,
    },
    Decision {
        expected_checkpoint: String,
        decision: Decision,
    },
    Handoff {
        expected_checkpoint: String,
        path: String,
    },
}
impl Event {
    fn checkpoint(&self) -> Option<&str> {
        match self {
            Self::Start { .. } => None,
            Self::SelectTool {
                expected_checkpoint,
                ..
            }
            | Self::Directions {
                expected_checkpoint,
                ..
            }
            | Self::Feedback {
                expected_checkpoint,
                ..
            }
            | Self::Candidate {
                expected_checkpoint,
                ..
            }
            | Self::Decision {
                expected_checkpoint,
                ..
            }
            | Self::Handoff {
                expected_checkpoint,
                ..
            } => Some(expected_checkpoint),
        }
    }
    fn name(&self) -> &'static str {
        match self {
            Self::Start { .. } => "start",
            Self::SelectTool { .. } => "select_tool",
            Self::Directions { .. } => "directions",
            Self::Feedback { .. } => "feedback",
            Self::Candidate { .. } => "candidate",
            Self::Decision { .. } => "decision",
            Self::Handoff { .. } => "handoff",
        }
    }
}
fn hash_design(project: &Path, path: &str) -> Result<String> {
    Ok(format!(
        "{:x}",
        Sha256::digest(fs::read(project.join(path))?)
    ))
}
fn load(path: &Path, id: &str) -> Result<Session> {
    let mut session: Session = storage::read_json(path)?;
    session.validate()?;
    ensure!(
        session.feature_id == id,
        "Feature ID does not match the design session filename."
    );
    Ok(session)
}
pub fn read(project: &Path, id: &str) -> Result<Option<Value>> {
    let path = storage::session_path(project, "design-sessions", id)?;
    match load(&path, id) {
        Ok(session) => Ok(Some(session.present(project)?)),
        Err(error) if storage::not_found(&error) => Ok(None),
        Err(error) => Err(error),
    }
}
pub fn record(project: &Path, id: &str, input: Value) -> Result<Value> {
    let path = storage::session_path(project, "design-sessions", id)?;
    let event: Event = serde_json::from_value(input)?;
    if let Event::Start { mut brief, tool } = event {
        text(&mut brief)?;
        let session = Session {
            feature_id: id.to_owned(),
            checkpoint: new_uuid(),
            next_action: Stage::PrepareDirections,
            brief,
            context: None,
            path: None,
            tool: Some(tool.unwrap_or(Tool::Elyx)),
            elyx_project: None,
            direction_rounds: vec![],
            choices: vec![],
            revisions: vec![],
            decisions: vec![],
            handoff: None,
        };
        storage::with_lock(&path, || storage::create(&path, &session))?;
        return session.present(project);
    }
    let saved = storage::update(&path, || {
        let mut session = load(&path, id)?;
        let expected = event.checkpoint().context("Missing design checkpoint.")?;
        check_uuid(expected)?;
        ensure!(
            session.checkpoint == expected,
            "The design checkpoint changed. Resume before continuing."
        );
        let stage = session.next_action;
        let name = event.name();
        let native_tool = session.tool();
        let previous_pages: Vec<Page> = session
            .direction_rounds
            .iter()
            .flatten()
            .chain(session.revisions.iter().map(|r| &r.page))
            .cloned()
            .collect();
        let used = |page: &Page| {
            previous_pages
                .iter()
                .any(|previous| previous.overlaps(page))
        };
        let current = session.revisions.last().cloned();
        let invalid = || {
            anyhow::anyhow!(
                "Cannot record {name} while the design is at {}.",
                stage.name()
            )
        };
        match event {
            Event::SelectTool { tool, .. } => {
                if session.path.is_some() || session.elyx_project.is_some() {
                    ensure!(
                        tool == native_tool,
                        "Reopen the saved artifact with its native design tool."
                    );
                    return Ok(session);
                }
                session.tool = Some(tool);
            }
            Event::Directions {
                mut path,
                mut elyx_project,
                mut pages,
                mut context,
                ..
            } => {
                ensure!(stage == Stage::PrepareDirections, invalid());
                optional(&mut path, pen_path)?;
                optional(&mut elyx_project, elyx_project_path)?;
                pages_validate(&mut pages)?;
                text(&mut context)?;
                if native_tool == Tool::Elyx {
                    let root = elyx_project
                        .as_deref()
                        .context("Use the same Elyx project for all directions.")?;
                    ensure!(
                        path.is_none()
                            && session
                                .elyx_project
                                .as_ref()
                                .is_none_or(|saved| saved == root),
                        "Use the same Elyx project for all directions."
                    );
                    for screen in &pages {
                        let file = screen
                            .path
                            .as_deref()
                            .context("Record the saved .elyx file for each screen.")?;
                        elyx::inspect(project, root, file, &screen.id)?;
                    }
                } else {
                    let file = path
                        .as_deref()
                        .context("Record the saved .pen file and its page IDs.")?;
                    ensure!(
                        elyx_project.is_none() && pages.iter().all(|p| p.path.is_none()),
                        "Record the saved .pen file and its page IDs."
                    );
                    hash_design(project, file)?;
                }
                let duplicate = pages.len() == 2 && pages[0].overlaps(&pages[1]);
                let conflict = pages.iter().any(|p| {
                    previous_pages
                        .iter()
                        .any(|prev| prev.overlaps(p) && prev != p)
                });
                ensure!(
                    !(session.path.is_some() && session.path != path
                        || duplicate
                        || pages.iter().all(used)
                        || conflict),
                    "{}",
                    if native_tool == Tool::Elyx {
                        "Use distinct direction screens and files and add at least one new screen."
                    } else {
                        "Use distinct direction pages in the same design file and add at least one new page."
                    }
                );
                session.path = path;
                session.elyx_project = elyx_project;
                session.tool = Some(native_tool);
                session.context = Some(context);
                session.next_action = if pages.len() == 2 {
                    Stage::ChooseDirection
                } else {
                    Stage::PrepareRevision
                };
                session.direction_rounds.push(pages);
            }
            Event::Feedback { mut choice, .. } => {
                choice.validate()?;
                let pages = session.direction_rounds.last().ok_or_else(invalid)?;
                ensure!(
                    matches!(stage, Stage::ChooseDirection | Stage::PrepareRevision)
                        || (stage == Stage::ReviewRevision && choice.ids().is_none()),
                    invalid()
                );
                if let Some(ids) = choice.ids() {
                    ensure!(
                        ids.iter().collect::<HashSet<_>>().len() == ids.len()
                            && ids.iter().all(|id| pages.iter().any(|page| &page.id == id)),
                        "Choose from the presented direction pages."
                    );
                }
                session.next_action = if choice.ids().is_none() {
                    Stage::PrepareDirections
                } else {
                    Stage::PrepareRevision
                };
                session.choices.push(choice);
            }
            Event::Candidate {
                page,
                frame,
                revalidates,
                fingerprint,
                preview,
                changes,
                review,
                ..
            } => {
                let mut candidate = Candidate {
                    page,
                    frame,
                    revalidates,
                    fingerprint,
                    preview,
                    changes,
                    review,
                    revision: new_uuid(),
                };
                candidate.validate()?;
                ensure!(
                    (session.path.is_some() || session.elyx_project.is_some())
                        && !matches!(stage, Stage::ChooseDirection | Stage::PrepareDirections),
                    invalid()
                );
                ensure!(
                    !matches!(stage, Stage::WriteHandoff | Stage::Complete)
                        || session.artifact_status(project) != Some("verified"),
                    invalid()
                );
                let wrong_target = if native_tool == Tool::Elyx {
                    candidate.page.path.is_none()
                        || candidate.frame.is_some()
                        || candidate.revalidates.is_some()
                        || candidate.preview.is_none()
                        || candidate.review.evidence != "png"
                } else {
                    candidate.page.path.is_some()
                        || candidate.frame.as_ref().is_some_and(|f| f.path.is_some())
                };
                ensure!(
                    !wrong_target,
                    "Record the native candidate target and review evidence for the selected tool."
                );
                let pages = session.direction_rounds.last();
                let direction =
                    pages.and_then(|pages| pages.iter().find(|p| **p == candidate.page));
                let single = pages.is_some_and(|p| p.len() == 1);
                if let Some(revalidates) = &candidate.revalidates {
                    let previous = current.as_ref().context(
                        "Revalidate the exact pending target against the changed design file.",
                    )?;
                    ensure!(
                        stage == Stage::ReviewRevision
                            && previous.revision == *revalidates
                            && previous.fingerprint != candidate.fingerprint
                            && previous.page.id == candidate.page.id
                            && previous.page.name == candidate.page.name
                            && previous.frame.as_ref().map(|f| (&f.id, &f.name))
                                == candidate.frame.as_ref().map(|f| (&f.id, &f.name)),
                        "Revalidate the exact pending target against the changed design file."
                    );
                } else if let Some(frame) = &candidate.frame {
                    let selected = session.choices.last().and_then(|c| c.ids());
                    let correct = direction
                        .is_some_and(|d| single || selected.is_some_and(|ids| ids.contains(&d.id)));
                    ensure!(
                        correct
                            && !previous_pages.iter().any(|p| p.id == frame.id)
                            && !session
                                .revisions
                                .iter()
                                .any(|r| r.frame.as_ref().is_some_and(|f| f.id == frame.id)),
                        "Use a new duplicate frame on a selected direction page."
                    );
                } else if used(&candidate.page)
                    && !(single
                        && direction
                            .is_some_and(|d| !session.revisions.iter().any(|r| r.page.id == d.id)))
                {
                    bail!(
                        "{}",
                        if native_tool == Tool::Elyx {
                            "Use a separate file with a new screen reference and name for each revision."
                        } else {
                            "Use a separate page with a new ID and name for each revision."
                        }
                    );
                }
                ensure!(
                    session.fingerprint(project, &candidate)? == candidate.fingerprint,
                    "The saved design differs from the reviewed revision."
                );
                session.handoff = None;
                session.revisions.push(candidate);
                session.next_action = Stage::ReviewRevision;
            }
            Event::Decision { mut decision, .. } => {
                decision.validate()?;
                ensure!(
                    stage == Stage::ReviewRevision && current.is_some(),
                    invalid()
                );
                ensure!(current.as_ref().is_some_and(|r| r.revision == decision.revision()) && session.artifact_status(project) == Some("verified"), "The presented revision is stale or unreadable. Present a verified revision again.");
                session.next_action = if matches!(decision, Decision::Approve { .. }) {
                    Stage::WriteHandoff
                } else {
                    Stage::PrepareRevision
                };
                session.decisions.push(decision);
            }
            Event::Handoff { mut path, .. } => {
                project_path(&mut path)?;
                ensure!(stage == Stage::WriteHandoff, invalid());
                let current = current.as_ref().ok_or_else(invalid)?;
                ensure!(
                    session.artifact_status(project) == Some("verified"),
                    "The approved design is stale or unreadable. Review it again before handoff."
                );
                let handoff = fs::read_to_string(project.join(&path))?;
                let mut required = vec![
                    current.page.name.clone(),
                    current.page.id.clone(),
                    current.revision.clone(),
                    current.fingerprint.clone(),
                ];
                if let Some(root) = &session.elyx_project {
                    required.push(format!("Elyx project: {root}"));
                    required.push(current.page.path.clone().context("Missing Elyx screen.")?);
                } else {
                    required.push(session.path.clone().context("Missing Pen artifact.")?);
                }
                if let Some(preview) = &current.preview {
                    required.push(preview.clone());
                }
                if let Some(frame) = &current.frame {
                    required.extend([frame.id.clone(), frame.name.clone()]);
                }
                ensure!(required.iter().all(|value| handoff.contains(value)), "The handoff must identify the approved artifact, target, revision, fingerprint, recorded preview, and frame when applicable.");
                session.handoff = Some(path);
                session.next_action = Stage::Complete;
            }
            Event::Start { .. } => unreachable!(),
        }
        session.checkpoint = new_uuid();
        session.validate()?;
        Ok(session)
    })?;
    saved.present(project)
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct ApprovedRevision {
    tool: Tool,
    artifact_path: String,
    native_target: String,
    frame: Option<String>,
    pub(crate) revision: String,
    fingerprint: String,
}

pub(crate) fn approved_revision(project: &Path, id: &str) -> Result<Option<ApprovedRevision>> {
    let path = storage::session_path(project, "design-sessions", id)?;
    let session = match load(&path, id) {
        Ok(session) => session,
        Err(error) if storage::not_found(&error) => return Ok(None),
        Err(error) => return Err(error),
    };
    let candidate = session
        .revisions
        .last()
        .context("Applicable design has no approved revision.")?;
    ensure!(
        matches!(session.next_action, Stage::WriteHandoff | Stage::Complete)
            && matches!(session.decisions.last(), Some(Decision::Approve { revision }) if *revision == candidate.revision)
            && session.artifact_status(project) == Some("verified"),
        "Applicable design is pending or its approved artifact is stale or unreadable."
    );
    Ok(Some(ApprovedRevision {
        tool: session.tool(),
        artifact_path: candidate
            .page
            .path
            .as_ref()
            .or(session.path.as_ref())
            .context("Approved design has no artifact path.")?
            .clone(),
        native_target: candidate.page.id.clone(),
        frame: candidate.frame.as_ref().map(|frame| frame.id.clone()),
        revision: candidate.revision.clone(),
        fingerprint: candidate.fingerprint.clone(),
    }))
}

pub(crate) fn approved_handoff(project: &Path, id: &str) -> Result<Vec<u8>> {
    let path = storage::session_path(project, "design-sessions", id)?;
    let session = load(&path, id)?;
    let path = session
        .handoff
        .context("The approved design needs a saved handoff.")?;
    Ok(fs::read(project.join(path))?)
}
