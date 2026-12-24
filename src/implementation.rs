mod evidence;
pub(crate) mod managed;
mod revision;

use crate::{
    design,
    session::{check_uuid, new_uuid, Session},
    workflow::{Event as WorkflowEvent, Phase},
};
use anyhow::{ensure, Context, Result};
use evidence::{Artifact, Evidence, Finding, Resolution, Severity};
use serde::{de, Deserialize, Deserializer, Serialize};
use serde_json::{json, Value};
use std::{
    collections::{BTreeMap, BTreeSet},
    path::Path,
};

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Implementation {
    schema_version: Version,
    checkpoint: String,
    policy: Policy,
    legacy_progress: crate::workflow::Progress,
    attempts: Vec<Attempt>,
    #[serde(deserialize_with = "unique_map")]
    operations: BTreeMap<String, Value>,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
enum Version {
    V1,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Policy {
    confirmed_by: String,
    #[serde(deserialize_with = "unique_map")]
    checks: BTreeMap<String, String>,
    #[serde(deserialize_with = "unique_map")]
    evaluations: BTreeMap<String, String>,
    #[serde(default, deserialize_with = "unique_map")]
    review_controls: BTreeMap<Control, Restriction>,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(tag = "type", rename_all = "snake_case", deny_unknown_fields)]
enum DesignBinding {
    NotApplicable { reason: String },
    Approved(design::ApprovedRevision),
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Attempt {
    attempt_id: String,
    sequence: usize,
    base_commit: String,
    candidate_commit: String,
    spec_hash: String,
    version_id: String,
    design_binding: DesignBinding,
    #[serde(deserialize_with = "unique_map")]
    runs: BTreeMap<String, Run>,
    #[serde(deserialize_with = "unique_map")]
    artifacts: BTreeMap<String, Artifact>,
    #[serde(deserialize_with = "unique_map")]
    checks: BTreeMap<String, Check>,
    #[serde(deserialize_with = "unique_map")]
    evaluations: BTreeMap<String, Evaluation>,
    #[serde(deserialize_with = "unique_map")]
    stages: BTreeMap<Stage, Review>,
    snapshot_id: Option<String>,
    decision: Option<Decision>,
    completion: Option<Completion>,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
enum Completion {
    Completed,
    CompletedByException,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Run {
    role: Role,
    harness: String,
    harness_version: String,
    adapter_version: String,
    native_id: Option<String>,
    #[serde(deserialize_with = "unique_map")]
    controls: BTreeMap<Control, EffectiveControl>,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
enum Role {
    Builder,
    Verifier,
    Reviewer,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(rename_all = "snake_case")]
enum Control {
    Context,
    Read,
    Delegation,
    Worktree,
    Write,
    Shell,
    Network,
    Connectors,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct EffectiveControl {
    requested: Restriction,
    effective: Enforcement,
    scope: Restriction,
    mechanism: String,
    source: ControlSource,
    evidence: Evidence,
    limitations: Vec<String>,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
enum Restriction {
    Independent,
    ScopedRead,
    ReadOnly,
    Disabled,
    Unrestricted,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
enum Enforcement {
    Enforced,
    Unavailable,
    Unknown,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
enum ControlSource {
    Native,
    Prompt,
    Unverified,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
enum Outcome {
    Passed,
    Failed,
    Incomplete,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Check {
    run_id: String,
    verification: String,
    status: Outcome,
    result: Option<String>,
    evidence: Vec<Evidence>,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Evaluation {
    run_id: String,
    criterion: String,
    status: Outcome,
    rationale: String,
    evidence: Vec<Evidence>,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(rename_all = "snake_case")]
enum Stage {
    General,
    Engineering,
    ProjectSkills,
}

const STAGES: [Stage; 3] = [Stage::General, Stage::Engineering, Stage::ProjectSkills];
const CONTROLS: [(Control, Restriction); 5] = [
    (Control::Context, Restriction::Independent),
    (Control::Write, Restriction::Disabled),
    (Control::Shell, Restriction::ReadOnly),
    (Control::Network, Restriction::Disabled),
    (Control::Connectors, Restriction::Disabled),
];

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Review {
    run_id: String,
    status: ReviewStatus,
    summary: String,
    check_snapshot_id: String,
    evidence: Vec<Evidence>,
    discovery: Option<Discovery>,
    skills: Vec<String>,
    waiver_reason: Option<String>,
    findings: Vec<Finding>,
    resolutions: Vec<Resolution>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    required_reviews: Option<BTreeSet<RequiredReview>>,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(rename_all = "snake_case")]
enum RequiredReview {
    Human,
    Specialist,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
enum ReviewStatus {
    Completed,
    Incomplete,
    Failed,
    Waived,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Discovery {
    status: ReviewStatus,
    sources: Vec<String>,
    applicable: Vec<String>,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(
    tag = "type",
    rename_all = "snake_case",
    rename_all_fields = "camelCase",
    deny_unknown_fields
)]
enum Decision {
    Approve {
        approver: String,
    },
    RequestChanges {
        approver: String,
        feedback: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        scope: Option<ChangeScope>,
    },
    Exception {
        approver: String,
        reason: String,
        kind: ExceptionKind,
        waivers: BTreeSet<Blocker>,
    },
}

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
enum ChangeScope {
    Implementation,
    Architecture,
    Specification,
    Design,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
enum ExceptionKind {
    SmallChange,
    Emergency,
}

#[derive(Clone, Debug, Deserialize, Eq, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(
    tag = "type",
    content = "id",
    rename_all = "snake_case",
    deny_unknown_fields
)]
enum Blocker {
    Check(String),
    Evaluation(String),
    Review(Stage),
    Finding(String),
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct Mutation {
    op_id: String,
    expected_checkpoint: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    dispatch_id: Option<String>,
    event: Action,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(
    tag = "type",
    rename_all = "snake_case",
    rename_all_fields = "camelCase",
    deny_unknown_fields
)]
enum Action {
    Managed {
        command: managed::Command,
    },
    Start {
        base_commit: String,
        candidate_commit: String,
        spec_hash: String,
        version_id: String,
        design_not_applicable: Option<String>,
        approved_design_revision: Option<String>,
        policy: Option<Policy>,
    },
    Attach {
        attempt_id: String,
        #[serde(default, deserialize_with = "unique_map")]
        runs: BTreeMap<String, Run>,
        #[serde(default, deserialize_with = "unique_map")]
        artifacts: BTreeMap<String, Artifact>,
        #[serde(default, deserialize_with = "unique_map")]
        checks: BTreeMap<String, Check>,
        #[serde(default, deserialize_with = "unique_map")]
        evaluations: BTreeMap<String, Evaluation>,
        #[serde(default, deserialize_with = "unique_map")]
        stages: BTreeMap<Stage, Review>,
    },
    Seal {
        attempt_id: String,
    },
    Decide {
        attempt_id: String,
        snapshot_id: String,
        decision: Decision,
    },
    Complete {
        attempt_id: String,
        snapshot_id: String,
    },
}

fn text(value: &str) -> Result<()> {
    ensure!(!value.trim().is_empty(), "Expected nonempty text.");
    Ok(())
}

impl Implementation {
    pub fn presentation(&self, project: &Path, session: &Session) -> Value {
        let attempt = self.attempts.last().expect("implementation has an attempt");
        let binding_error = attempt
            .validate_binding(project, session)
            .err()
            .map(|e| e.to_string());
        let input_error = if binding_error.is_none() {
            attempt
                .validate_results(project, session)
                .err()
                .map(|e| e.to_string())
        } else {
            None
        };
        let completion = attempt.completion.filter(|completion| {
            binding_error.is_none()
                && input_error.is_none()
                && attempt
                    .decision
                    .as_ref()
                    .is_some_and(|decision| self.gate(decision).ok() == Some(*completion))
        });
        let stage = match (completion, &attempt.decision, &attempt.snapshot_id) {
            (Some(Completion::Completed), _, _) => "completed",
            (Some(Completion::CompletedByException), _, _) => "completed_by_exception",
            (_, Some(Decision::RequestChanges { .. }), _) => "changes_requested",
            (_, Some(_), _) if binding_error.is_none() && input_error.is_none() => {
                "decision_recorded"
            }
            (_, _, Some(_)) => "sealed",
            _ => "collecting_results",
        };
        json!({
            "stage": stage, "checkpoint": self.checkpoint, "attemptId": attempt.attempt_id,
            "candidateCommit": attempt.candidate_commit, "snapshotId": attempt.snapshot_id,
            "checkSnapshotId": attempt.check_snapshot_id(), "decision": attempt.decision,
            "completion": completion, "bindingError": binding_error, "inputError": input_error,
            "blockers": self.blockers(), "findings": attempt.findings(),
        })
    }

    pub fn validate_storage(&self) -> Result<()> {
        ensure!(!self.attempts.is_empty(), "Implementation has no attempts.");
        check_uuid(&self.checkpoint)?;
        let mut ids = BTreeSet::new();
        for (index, attempt) in self.attempts.iter().enumerate() {
            check_uuid(&attempt.attempt_id)?;
            ensure!(
                attempt.sequence == index + 1 && ids.insert(&attempt.attempt_id),
                "Invalid implementation attempt history."
            );
            if let Some(snapshot) = &attempt.snapshot_id {
                ensure!(
                    *snapshot == attempt.fingerprint(&self.policy)?,
                    "Sealed implementation evidence changed."
                );
            } else {
                ensure!(
                    attempt.decision.is_none() && attempt.completion.is_none(),
                    "An unsealed attempt cannot have a decision."
                );
            }
            ensure!(
                attempt.completion.is_none()
                    || matches!(
                        attempt.decision,
                        Some(Decision::Approve { .. } | Decision::Exception { .. })
                    ),
                "Completed implementation is missing its decision."
            );
        }
        Ok(())
    }

    fn blockers(&self) -> BTreeSet<Blocker> {
        let attempt = self.attempts.last().expect("implementation has an attempt");
        let mut blockers = BTreeSet::new();
        for (id, expected) in &self.policy.checks {
            if !attempt.checks.get(id).is_some_and(|check| {
                check.verification == *expected && check.status == Outcome::Passed
            }) {
                blockers.insert(Blocker::Check(id.clone()));
            }
        }
        for (id, expected) in &self.policy.evaluations {
            if !attempt.evaluations.get(id).is_some_and(|evaluation| {
                evaluation.criterion == *expected && evaluation.status == Outcome::Passed
            }) {
                blockers.insert(Blocker::Evaluation(id.clone()));
            }
        }
        for stage in STAGES {
            if !attempt.stage_eligible(stage, &self.policy) {
                blockers.insert(Blocker::Review(stage));
            }
        }
        blockers.extend(self.open_findings().into_keys().map(Blocker::Finding));
        blockers
    }

    fn open_findings(&self) -> BTreeMap<String, Stage> {
        let mut open = BTreeMap::new();
        for attempt in &self.attempts {
            for (&stage, review) in &attempt.stages {
                if review.status == ReviewStatus::Completed
                    && attempt.stage_eligible(stage, &self.policy)
                {
                    for resolution in &review.resolutions {
                        if open.get(&resolution.finding_id) == Some(&stage) {
                            open.remove(&resolution.finding_id);
                        }
                    }
                }
                for finding in &review.findings {
                    if finding.severity >= Severity::High {
                        open.insert(finding.finding_id.clone(), stage);
                    }
                }
            }
        }
        open
    }

    fn gate(&self, decision: &Decision) -> Result<Completion> {
        let blockers = self.blockers();
        match decision {
            Decision::Approve { approver } => {
                text(approver)?;
                ensure!(
                    blockers.is_empty(),
                    "Implementation is blocked: {}",
                    serde_json::to_string(&blockers)?
                );
                Ok(Completion::Completed)
            }
            Decision::Exception {
                approver,
                reason,
                kind,
                waivers,
            } => {
                text(approver)?;
                text(reason)?;
                ensure!(
                    !waivers.is_empty() && *waivers == blockers,
                    "Exception must cite exactly the outstanding requirements: {}",
                    serde_json::to_string(&blockers)?
                );
                ensure!(
                    *kind == ExceptionKind::Emergency
                        || !waivers.iter().any(|b| matches!(b, Blocker::Finding(_))),
                    "An open blocking finding can only be waived in an emergency."
                );
                Ok(Completion::CompletedByException)
            }
            Decision::RequestChanges { .. } => {
                anyhow::bail!("Changes were requested for this snapshot.")
            }
        }
    }
}

impl Attempt {
    fn fingerprint(&self, policy: &Policy) -> Result<String> {
        let mut value = serde_json::to_value(self)?;
        let fields = value
            .as_object_mut()
            .context("Expected an implementation attempt object.")?;
        for field in ["snapshotId", "decision", "completion"] {
            fields.remove(field);
        }
        let snapshot = evidence::canonical(json!({ "attempt": value, "policy": policy }));
        Ok(evidence::digest(serde_json::to_vec(&snapshot)?))
    }

    fn check_snapshot_id(&self) -> String {
        evidence::digest(
            serde_json::to_vec(&(&self.attempt_id, &self.checks)).expect("serializable checks"),
        )
    }

    fn validate_binding(&self, project: &Path, session: &Session) -> Result<()> {
        ensure!(
            session.phase == Phase::Approved
                && self.spec_hash == session.spec_hash
                && self.version_id == session.version_id,
            "The approved specification changed."
        );
        revision::validate(project, &self.base_commit, &self.candidate_commit)?;
        let design = design::approved_revision(project, &session.feature_id)?;
        match &self.design_binding {
            DesignBinding::NotApplicable { reason } => {
                text(reason)?;
                ensure!(design.is_none(), "An applicable design exists.");
            }
            DesignBinding::Approved(expected) => {
                ensure!(
                    design.as_ref() == Some(expected),
                    "The approved design changed."
                );
            }
        }
        Ok(())
    }

    fn stage_eligible(&self, stage: Stage, policy: &Policy) -> bool {
        self.stages.get(&stage).is_some_and(|review| {
            matches!(
                review.status,
                ReviewStatus::Completed | ReviewStatus::Waived
            ) && self.review_is_bound(review, policy)
        })
    }

    fn review_is_bound(&self, review: &Review, policy: &Policy) -> bool {
        review.check_snapshot_id == self.check_snapshot_id()
            && self
                .runs
                .get(&review.run_id)
                .is_some_and(|run| run.eligible_reviewer(policy))
    }

    fn validate_results(&self, project: &Path, session: &Session) -> Result<()> {
        let context = evidence::Context {
            project,
            session,
            attempt: self,
        };
        for (id, artifact) in &self.artifacts {
            text(id)?;
            artifact.validate()?;
        }
        for (id, run) in &self.runs {
            text(id)?;
            for s in [&run.harness, &run.harness_version, &run.adapter_version] {
                text(s)?;
            }
            if let Some(id) = &run.native_id {
                text(id)?;
            }
            for control in run.controls.values() {
                text(&control.mechanism)?;
                context.evidence(&control.evidence)?;
                ensure!(
                    control.effective != Enforcement::Enforced
                        || control.source == ControlSource::Native,
                    "Prompt instructions cannot enforce controls."
                );
            }
        }
        for (id, check) in &self.checks {
            text(id)?;
            text(&check.verification)?;
            context.producer(&check.run_id, false)?;
            if check.status != Outcome::Incomplete {
                text(
                    check
                        .result
                        .as_deref()
                        .context("Check needs an observable result.")?,
                )?;
            }
            context.evidence_list(&check.evidence, check.status != Outcome::Incomplete)?;
        }
        for (id, evaluation) in &self.evaluations {
            text(id)?;
            text(&evaluation.criterion)?;
            text(&evaluation.rationale)?;
            context.producer(&evaluation.run_id, false)?;
            context.evidence_list(
                &evaluation.evidence,
                evaluation.status != Outcome::Incomplete,
            )?;
        }
        let mut finding_ids = BTreeSet::new();
        for (&stage, review) in &self.stages {
            review.validate(stage, &context)?;
            let reviewer = &self.runs[&review.run_id];
            if let Some(native_id) = &reviewer.native_id {
                ensure!(
                    !self.runs.values().any(|run| run.role == Role::Builder
                        && run.harness == reviewer.harness
                        && run.native_id.as_ref() == Some(native_id)),
                    "Review run must be independent of the builder."
                );
            }
            for finding in &review.findings {
                ensure!(
                    finding_ids.insert(&finding.finding_id),
                    "Duplicate finding ID."
                );
            }
        }
        Ok(())
    }

    fn findings(&self) -> Vec<Value> {
        let mut groups: BTreeMap<_, Vec<_>> = BTreeMap::new();
        for (&stage, review) in &self.stages {
            for finding in &review.findings {
                groups
                    .entry(finding.key())
                    .or_default()
                    .push((stage, finding));
            }
        }
        let mut groups: Vec<_> = groups.into_values().collect();
        for group in &mut groups {
            group.sort_by_key(|(stage, f)| {
                (
                    std::cmp::Reverse(f.severity),
                    *stage,
                    f.location_key(),
                    &f.finding_id,
                )
            });
        }
        groups.sort_by_key(|group| {
            let (stage, f) = group[0];
            (
                std::cmp::Reverse(f.severity),
                stage,
                f.location_key(),
                &f.finding_id,
            )
        });
        groups.into_iter().map(|group| {
            let (stage, finding) = group[0];
            json!({"stageId": stage, "finding": finding, "origins": group.iter().map(|(stage, f)| json!({"stageId": stage, "findingId": f.finding_id})).collect::<Vec<_>>() })
        }).collect()
    }

    fn match_snapshot(&self, attempt_id: &str, snapshot_id: &str) -> Result<()> {
        ensure!(
            self.attempt_id == attempt_id && self.snapshot_id.as_deref() == Some(snapshot_id),
            "Attempt or sealed snapshot is stale."
        );
        Ok(())
    }
}

impl Run {
    fn eligible_reviewer(&self, policy: &Policy) -> bool {
        self.role == Role::Reviewer
            && policy.review_controls.iter().all(|(&id, &required)| {
                self.controls.get(&id).is_some_and(|control| {
                    control.effective == Enforcement::Enforced
                        && control.source == ControlSource::Native
                        && control.requested == required
                        && satisfies(id, control.scope, required)
                })
            })
    }
}

impl Review {
    fn validate(&self, stage: Stage, context: &evidence::Context<'_>) -> Result<()> {
        context.producer(&self.run_id, true)?;
        text(&self.summary)?;
        ensure!(
            self.required_reviews
                .as_ref()
                .is_none_or(|reviews| reviews.is_empty() || self.status == ReviewStatus::Incomplete),
            "Required human or specialist review must leave the stage incomplete."
        );
        ensure!(
            evidence::is_digest(&self.check_snapshot_id),
            "Invalid check snapshot ID."
        );
        context.evidence_list(
            &self.evidence,
            matches!(self.status, ReviewStatus::Completed | ReviewStatus::Waived),
        )?;
        for skill in &self.skills {
            text(skill)?;
        }
        if let Some(discovery) = &self.discovery {
            ensure!(
                stage == Stage::ProjectSkills && discovery.status != ReviewStatus::Waived,
                "Invalid project skill discovery."
            );
            for source in discovery.sources.iter().chain(&discovery.applicable) {
                text(source)?;
            }
        }
        if self.status == ReviewStatus::Waived {
            ensure!(
                stage == Stage::ProjectSkills
                    && self
                        .discovery
                        .as_ref()
                        .is_some_and(|d| d.status == ReviewStatus::Completed
                            && !d.sources.is_empty()
                            && d.applicable.is_empty()),
                "Waiver needs successful project skill discovery with no applicable skills."
            );
            text(
                self.waiver_reason
                    .as_deref()
                    .context("Waiver reason is required.")?,
            )?;
            ensure!(
                self.skills.is_empty() && self.findings.is_empty() && self.resolutions.is_empty(),
                "A waived stage cannot include review work."
            );
        } else {
            ensure!(self.waiver_reason.is_none(), "Unexpected waiver reason.");
        }
        if stage == Stage::ProjectSkills && self.status == ReviewStatus::Completed {
            ensure!(
                self.discovery
                    .as_ref()
                    .is_some_and(|d| d.status == ReviewStatus::Completed
                        && !d.sources.is_empty()
                        && !d.applicable.is_empty()
                        && d.applicable.iter().all(|skill| self.skills.contains(skill))),
                "A completed project stage must apply the relevant discovered skills."
            );
        }
        if stage == Stage::Engineering && self.status == ReviewStatus::Completed {
            ensure!(
                !self.skills.is_empty(),
                "Record the engineering skills applied."
            );
        }
        let mut keys = BTreeSet::new();
        for finding in &self.findings {
            finding.validate(context)?;
            ensure!(
                keys.insert(finding.key()),
                "Duplicate finding in the same stage."
            );
        }
        let mut resolutions = BTreeSet::new();
        for resolution in &self.resolutions {
            ensure!(
                self.status == ReviewStatus::Completed,
                "Resolution requires a completed reviewer stage."
            );
            ensure!(
                resolutions.insert(&resolution.finding_id),
                "Duplicate finding resolution."
            );
            resolution.validate(context)?;
        }
        Ok(())
    }
}

pub(crate) fn apply(project: &Path, session: &mut Session, mutation: Mutation) -> Result<bool> {
    if session.managed_execution.is_some() || matches!(&mutation.event, Action::Managed { .. }) {
        return managed::apply(project, session, mutation);
    }
    ensure!(
        mutation.dispatch_id.is_none(),
        "No managed dispatch exists."
    );
    apply_attempt(project, session, mutation)
}

fn apply_attempt(project: &Path, session: &mut Session, mutation: Mutation) -> Result<bool> {
    check_uuid(&mutation.op_id)?;
    let normalized = evidence::canonical(serde_json::to_value(&mutation)?);
    if let Some(previous) = session
        .implementation
        .as_ref()
        .and_then(|state| state.operations.get(&mutation.op_id))
    {
        ensure!(
            *previous == normalized,
            "Operation ID already used with different content."
        );
        return Ok(false);
    }
    ensure!(
        mutation.expected_checkpoint.as_deref()
            == session
                .implementation
                .as_ref()
                .map(|state| state.checkpoint.as_str()),
        "Implementation checkpoint changed. Resume before continuing."
    );
    if let Action::Start {
        base_commit,
        candidate_commit,
        spec_hash,
        version_id,
        design_not_applicable,
        approved_design_revision,
        policy,
    } = mutation.event
    {
        let design_binding = DesignBinding::current(
            project,
            session,
            design_not_applicable,
            approved_design_revision,
        )?;
        let attempt = Attempt {
            attempt_id: new_uuid(),
            sequence: session
                .implementation
                .as_ref()
                .map_or(1, |s| s.attempts.len() + 1),
            base_commit,
            candidate_commit,
            spec_hash,
            version_id,
            design_binding,
            runs: BTreeMap::new(),
            artifacts: BTreeMap::new(),
            checks: BTreeMap::new(),
            evaluations: BTreeMap::new(),
            stages: BTreeMap::new(),
            snapshot_id: None,
            decision: None,
            completion: None,
        };
        attempt.validate_binding(project, session)?;
        match &mut session.implementation {
            Some(state) => {
                ensure!(policy.is_none(), "Verification policy is already fixed.");
                let prior = state
                    .attempts
                    .last()
                    .context("Missing effective attempt.")?;
                ensure!(
                    prior.base_commit == attempt.base_commit,
                    "The implementation base is fixed."
                );
                ensure!(
                    prior.snapshot_id.is_some(),
                    "Seal the current attempt before replacing it."
                );
                state.attempts.push(attempt);
            }
            None => {
                let policy = policy
                    .context("Confirm the verification policy on the first attempt.")?
                    .confirmed()?;
                session.implementation = Some(Implementation {
                    schema_version: Version::V1,
                    checkpoint: new_uuid(),
                    policy,
                    legacy_progress: session.implementation_progress,
                    attempts: vec![attempt],
                    operations: BTreeMap::new(),
                });
            }
        }
        session.policy(WorkflowEvent::StartImplementation)?;
    } else {
        let mut state = session
            .implementation
            .take()
            .context("Start an implementation attempt first.")?;
        state.apply(project, session, mutation.event)?;
        session.implementation = Some(state);
    }
    let state = session
        .implementation
        .as_mut()
        .expect("mutation created implementation");
    state.checkpoint = new_uuid();
    state.operations.insert(mutation.op_id, normalized);
    Ok(true)
}

impl Implementation {
    fn apply(&mut self, project: &Path, session: &mut Session, action: Action) -> Result<()> {
        let index = self.attempts.len() - 1;
        if !matches!(action, Action::Seal { .. }) {
            self.attempts[index].validate_binding(project, session)?;
        }
        match action {
            Action::Start { .. } | Action::Managed { .. } => unreachable!(),
            Action::Attach {
                attempt_id,
                runs,
                artifacts,
                checks,
                evaluations,
                stages,
            } => {
                let previous_ids: BTreeSet<_> = self.attempts[..index]
                    .iter()
                    .flat_map(|attempt| attempt.stages.values())
                    .flat_map(|review| {
                        review
                            .findings
                            .iter()
                            .map(|finding| finding.finding_id.clone())
                    })
                    .collect();
                let open = self.open_findings();
                let attempt = &mut self.attempts[index];
                ensure!(
                    attempt.attempt_id == attempt_id && attempt.snapshot_id.is_none(),
                    "Attempt is sealed or superseded."
                );
                for (&stage, review) in &stages {
                    if review.status == ReviewStatus::Waived {
                        ensure!(
                            !open.values().any(|origin| *origin == stage),
                            "Cannot waive a stage with open blocking findings."
                        );
                    }
                    ensure!(
                        review
                            .findings
                            .iter()
                            .all(|finding| !previous_ids.contains(&finding.finding_id)),
                        "Finding ID is already present in history."
                    );
                    ensure!(
                        review
                            .resolutions
                            .iter()
                            .all(|r| open.get(&r.finding_id) == Some(&stage)
                                && previous_ids.contains(&r.finding_id)),
                        "Resolution must reference an earlier open finding from the same stage."
                    );
                }
                insert_new(&mut attempt.runs, runs)?;
                insert_new(&mut attempt.artifacts, artifacts)?;
                insert_new(&mut attempt.checks, checks)?;
                insert_new(&mut attempt.evaluations, evaluations)?;
                insert_new(&mut attempt.stages, stages)?;
                let mut missing_predecessor = false;
                for stage in STAGES {
                    if attempt.stages.contains_key(&stage) {
                        ensure!(!missing_predecessor, "Record review stages in order.");
                    } else {
                        missing_predecessor = true;
                    }
                }
                for (id, expected) in &self.policy.checks {
                    ensure!(
                        attempt
                            .checks
                            .get(id)
                            .is_none_or(|result| result.verification == *expected),
                        "Check {id} differs from the approved verification."
                    );
                }
                for (id, expected) in &self.policy.evaluations {
                    ensure!(
                        attempt
                            .evaluations
                            .get(id)
                            .is_none_or(|result| result.criterion == *expected),
                        "Evaluation {id} differs from the approved criterion."
                    );
                }
                attempt.validate_results(project, session)?;
            }
            Action::Seal { attempt_id } => {
                let attempt = &mut self.attempts[index];
                ensure!(
                    attempt.attempt_id == attempt_id && attempt.snapshot_id.is_none(),
                    "Attempt is sealed or superseded."
                );
                revision::validate(project, &attempt.base_commit, &attempt.candidate_commit)?;
                attempt.validate_results(project, session)?;
                attempt.snapshot_id = Some(attempt.fingerprint(&self.policy)?);
            }
            Action::Decide {
                attempt_id,
                snapshot_id,
                decision,
            } => {
                let attempt = &self.attempts[index];
                attempt.match_snapshot(&attempt_id, &snapshot_id)?;
                attempt.validate_results(project, session)?;
                ensure!(
                    attempt.decision.is_none(),
                    "A decision already exists for this snapshot."
                );
                if let Decision::RequestChanges {
                    approver, feedback, ..
                } = &decision
                {
                    text(approver)?;
                    text(feedback)?;
                } else {
                    self.gate(&decision)?;
                }
                self.attempts[index].decision = Some(decision);
            }
            Action::Complete {
                attempt_id,
                snapshot_id,
            } => {
                let attempt = &self.attempts[index];
                attempt.match_snapshot(&attempt_id, &snapshot_id)?;
                attempt.validate_results(project, session)?;
                ensure!(
                    attempt.completion.is_none(),
                    "This attempt is already completed."
                );
                let completion = self.gate(
                    attempt
                        .decision
                        .as_ref()
                        .context("Implementation approval is required.")?,
                )?;
                session.policy(WorkflowEvent::CompleteImplementation)?;
                self.attempts[index].completion = Some(completion);
            }
        }
        Ok(())
    }
}

fn insert_new<K: Ord, V>(slots: &mut BTreeMap<K, V>, new: BTreeMap<K, V>) -> Result<()> {
    for (id, value) in new {
        ensure!(
            slots.insert(id, value).is_none(),
            "A result slot already exists."
        );
    }
    Ok(())
}

fn unique_map<'de, D, K, V>(deserializer: D) -> Result<BTreeMap<K, V>, D::Error>
where
    D: Deserializer<'de>,
    K: Deserialize<'de> + Ord,
    V: Deserialize<'de>,
{
    struct UniqueMap<K, V>(std::marker::PhantomData<(K, V)>);

    impl<'de, K, V> de::Visitor<'de> for UniqueMap<K, V>
    where
        K: Deserialize<'de> + Ord,
        V: Deserialize<'de>,
    {
        type Value = BTreeMap<K, V>;

        fn expecting(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
            formatter.write_str("an object with unique result IDs")
        }

        fn visit_map<M: de::MapAccess<'de>>(self, mut input: M) -> Result<Self::Value, M::Error> {
            let mut output = BTreeMap::new();
            while let Some((key, value)) = input.next_entry()? {
                if output.insert(key, value).is_some() {
                    return Err(de::Error::custom("Duplicate result ID."));
                }
            }
            Ok(output)
        }
    }

    deserializer.deserialize_map(UniqueMap(std::marker::PhantomData))
}

fn satisfies(control: Control, effective: Restriction, required: Restriction) -> bool {
    effective == required
        || (control == Control::Shell
            && effective == Restriction::Disabled
            && required == Restriction::ReadOnly)
}

impl DesignBinding {
    fn current(
        project: &Path,
        session: &Session,
        design_not_applicable: Option<String>,
        approved_design_revision: Option<String>,
    ) -> Result<Self> {
        let actual_design = design::approved_revision(project, &session.feature_id)?;
        let binding = match (
            actual_design,
            design_not_applicable,
            approved_design_revision,
        ) {
            (None, Some(reason), None) => Self::NotApplicable { reason },
            (Some(approved), None, Some(expected)) if approved.revision == expected => {
                Self::Approved(approved)
            }
            _ => anyhow::bail!(
                "Explicit design applicability or the exact approved revision is required."
            ),
        };

        if let Self::NotApplicable { reason } = &binding {
            text(reason)?;
        }
        Ok(binding)
    }
}

impl Policy {
    fn confirmed(mut self) -> Result<Self> {
        text(&self.confirmed_by)?;
        ensure!(
            !self.checks.is_empty(),
            "At least one project check is required."
        );
        for (id, expected) in self.checks.iter().chain(&self.evaluations) {
            text(id)?;
            text(expected)?;
        }
        for (id, baseline) in CONTROLS {
            let required = *self.review_controls.entry(id).or_insert(baseline);
            ensure!(
                satisfies(id, required, baseline),
                "Review controls cannot relax the required baseline."
            );
        }

        Ok(self)
    }
}
