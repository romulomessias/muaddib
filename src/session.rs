use crate::{
    implementation::{self, Implementation},
    spec, storage,
    workflow::{self, Event, Phase, Progress, RevisionMatch, State},
};
use anyhow::{ensure, Context, Result};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::{collections::BTreeSet, fs, path::Path};
use uuid::Uuid;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PreviousVersion {
    pub phase: Phase,
    pub spec: Value,
    pub spec_hash: String,
    pub version_id: String,
    pub feedback: String,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Session {
    pub feature_id: String,
    pub phase: Phase,
    pub implementation_progress: Progress,
    pub spec: Value,
    pub spec_hash: String,
    pub version_id: String,
    pub feedback: String,
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        deserialize_with = "non_null"
    )]
    pub previous_versions: Option<Vec<PreviousVersion>>,
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        deserialize_with = "non_null"
    )]
    pub implementation: Option<Implementation>,
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        deserialize_with = "non_null"
    )]
    pub(crate) managed_execution: Option<implementation::managed::Execution>,
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        deserialize_with = "non_null"
    )]
    pub(crate) restarted_from: Option<implementation::managed::RestartLink>,
}
pub fn non_null<'de, D: serde::Deserializer<'de>, T: Deserialize<'de>>(
    deserializer: D,
) -> std::result::Result<Option<T>, D::Error> {
    T::deserialize(deserializer).map(Some)
}
pub fn check_uuid(value: &str) -> Result<()> {
    ensure!(
        value.len() == 36
            && value.as_bytes().get(8) == Some(&b'-')
            && value.as_bytes().get(13) == Some(&b'-')
            && value.as_bytes().get(18) == Some(&b'-')
            && value.as_bytes().get(23) == Some(&b'-')
            && Uuid::parse_str(value).is_ok()
            && (value.eq_ignore_ascii_case("00000000-0000-0000-0000-000000000000")
                || value.eq_ignore_ascii_case("ffffffff-ffff-ffff-ffff-ffffffffffff")
                || (matches!(value.as_bytes()[14], b'1'..=b'8')
                    && matches!(
                        value.as_bytes()[19],
                        b'8' | b'9' | b'a' | b'A' | b'b' | b'B'
                    ))),
        "Invalid UUID."
    );
    Ok(())
}
pub fn new_uuid() -> String {
    Uuid::new_v4().to_string()
}

impl Session {
    fn previous(&self) -> PreviousVersion {
        PreviousVersion {
            phase: self.phase,
            spec: self.spec.clone(),
            spec_hash: self.spec_hash.clone(),
            version_id: self.version_id.clone(),
            feedback: self.feedback.clone(),
        }
    }
    pub(crate) fn policy(&mut self, event: Event) -> Result<()> {
        let result = workflow::transition(
            State {
                phase: self.phase,
                progress: self.implementation_progress,
            },
            event,
        )
        .ok_or_else(|| anyhow::anyhow!("Invalid workflow transition."))?;
        self.phase = result.phase;
        self.implementation_progress = result.progress;
        Ok(())
    }
    fn matches(&self, hash: &str, version: &str) -> RevisionMatch {
        RevisionMatch {
            hash: self.spec_hash == hash,
            version: self.version_id == version,
        }
    }
    pub fn present(&self, project: &Path) -> Value {
        let (next, specification, approval, active) = match self.phase {
            Phase::AwaitingApproval => (
                "await_user_decision",
                "completed",
                "active",
                Some("approval"),
            ),
            Phase::ChangesRequested => {
                ("delegate_revision_to_architect", "pending", "pending", None)
            }
            Phase::Approved => ("complete", "completed", "completed", None),
        };
        let mut output = serde_json::to_value(self).expect("session serialization");
        output["nextAction"] = json!(next);
        output["presentation"] = json!({"specification": specification, "approval": approval, "activeStage": active, "implementation": self.implementation_progress, "feedback": self.feedback});
        if let Some(implementation) = &self.implementation {
            output["implementationStatus"] = implementation.presentation(project, self);
        } else if self.phase == Phase::Approved
            && self.implementation_progress == Progress::NotStarted
        {
            output["implementationStatus"] = json!({"nextAction": "begin"});
        } else if self.implementation_progress == Progress::Completed {
            output["implementationStatus"] = json!({"completion": "legacy_unverified"});
        }
        if let Some(execution) = &self.managed_execution {
            output["implementationStatus"]["checkpoint"] = json!(execution.checkpoint());
            output["implementationStatus"]["managed"] = execution.presentation(project, self);
            output["implementationStatus"]["nextAction"] =
                output["implementationStatus"]["managed"]["nextAction"].clone();
        }
        output
    }
}
pub fn create(project: &Path, id: &str, spec: Value) -> Result<Session> {
    create_session(project, id, spec, None)
}

pub fn create_successor(
    project: &Path,
    id: &str,
    spec: Value,
    predecessor: &str,
) -> Result<Session> {
    ensure!(id != predecessor, "A successor must have a new feature ID.");
    let path = storage::session_path(project, "sessions", predecessor)?;
    storage::with_lock(&path, || {
        let source = load(project, predecessor)?;
        let link = source
            .managed_execution
            .context("Predecessor has no managed execution.")?
            .restart_link(id)?;
        create_session(project, id, spec, Some(link))
    })
}

fn create_session(
    project: &Path,
    id: &str,
    spec: Value,
    restarted_from: Option<implementation::managed::RestartLink>,
) -> Result<Session> {
    let path = storage::session_path(project, "sessions", id)?;
    let session = Session {
        feature_id: id.to_owned(),
        phase: Phase::AwaitingApproval,
        implementation_progress: Progress::NotStarted,
        spec_hash: spec::fingerprint(&spec),
        spec,
        version_id: new_uuid(),
        feedback: String::new(),
        previous_versions: None,
        implementation: None,
        managed_execution: None,
        restarted_from,
    };
    storage::create(&path, &session)?;
    Ok(session)
}
pub fn load(project: &Path, id: &str) -> Result<Session> {
    let session: Session = storage::read_json(&storage::session_path(project, "sessions", id)?)?;
    storage::feature_id(&session.feature_id)?;
    ensure!(
        session.feature_id == id,
        "Feature ID does not match the session filename."
    );
    check_uuid(&session.version_id)?;
    for previous in session.previous_versions.iter().flatten() {
        check_uuid(&previous.version_id)?;
    }
    ensure!(
        session.spec_hash == spec::fingerprint(&session.spec),
        "The spec changed after the session was saved."
    );
    if let Some(implementation) = &session.implementation {
        implementation.validate_storage()?;
    }
    if let Some(execution) = &session.managed_execution {
        execution.validate_storage()?;
    }
    Ok(session)
}
pub fn resume(project: &Path, id: &str) -> Result<Option<Session>> {
    storage::project_directory(project)?;
    match load(project, id) {
        Ok(session) => Ok(Some(session)),
        Err(error) if storage::not_found(&error) => Ok(None),
        Err(error) => Err(error),
    }
}
pub fn list(project: &Path) -> Result<Vec<Session>> {
    storage::project_directory(project)?;
    let mut ids = BTreeSet::new();
    for directory in storage::state_directories(project)? {
        let entries = match fs::read_dir(directory.join("sessions")) {
            Ok(entries) => entries,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => continue,
            Err(e) => return Err(e.into()),
        };
        for entry in entries {
            let name = entry?.file_name();
            if let Some(id) = name.to_str().and_then(|n| n.strip_suffix(".json")) {
                ids.insert(id.to_owned());
            }
        }
    }
    ids.iter().map(|id| load(project, id)).collect()
}
fn change(
    project: &Path,
    id: &str,
    update: impl FnOnce(Session) -> Result<Session>,
) -> Result<Session> {
    let path = storage::session_path(project, "sessions", id)?;
    storage::update(&path, || update(load(project, id)?))
}
pub fn decide(
    project: &Path,
    id: &str,
    approved: bool,
    feedback: &str,
    hash: &str,
    version: &str,
) -> Result<Session> {
    change(project, id, |mut s| {
        let before = s.previous();
        let revision = s.matches(hash, version);
        let event = if approved {
            Event::Approve(revision)
        } else {
            Event::RequestChanges {
                revision,
                has_feedback: !spec::trim(feedback).is_empty(),
            }
        };
        s.policy(event)?;
        if !approved && before.phase == Phase::Approved {
            s.previous_versions
                .get_or_insert_with(Vec::new)
                .push(before);
        }
        s.feedback = feedback.to_owned();
        Ok(s)
    })
}
pub fn revise(project: &Path, id: &str, spec: Value, hash: &str, version: &str) -> Result<Session> {
    change(project, id, |mut s| {
        let before = s.previous();
        let spec_hash = spec::fingerprint(&spec);
        s.policy(Event::Revise {
            revision: s.matches(hash, version),
            spec_changed: spec_hash != s.spec_hash,
        })?;
        s.previous_versions
            .get_or_insert_with(Vec::new)
            .push(before);
        s.spec = spec;
        s.spec_hash = spec_hash;
        s.version_id = new_uuid();
        s.feedback.clear();
        Ok(s)
    })
}
pub fn progress(project: &Path, id: &str, progress: Progress) -> Result<Session> {
    change(project, id, |mut s| {
        ensure!(
            s.implementation.is_none() && s.managed_execution.is_none(),
            "Use the implementation command for managed progress."
        );
        s.policy(Event::Progress(progress))?;
        Ok(s)
    })
}

pub fn implementation_event(project: &Path, id: &str, event_file: &Path) -> Result<Session> {
    let event = storage::read_json(event_file)?;
    let path = storage::session_path(project, "sessions", id)?;
    let design = storage::session_path(project, "design-sessions", id)?;
    storage::update_with_related(&path, Some(&design), || {
        let mut session = load(project, id)?;
        let changed = implementation::apply(project, &mut session, event)?;
        Ok((session, changed))
    })
}
