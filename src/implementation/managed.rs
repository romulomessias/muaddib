use super::*;
use crate::session;

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct Execution {
    checkpoint: String,
    input: Input,
    association: Association,
    base_commit: String,
    policy: Policy,
    dispatches: Vec<Dispatch>,
    extensions: Vec<Extension>,
    restart: Option<RestartLink>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    review_interventions: Vec<ReviewIntervention>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    transient_failures: Vec<TransientFailure>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    change_classifications: Vec<ChangeClassification>,
    #[serde(deserialize_with = "unique_map")]
    operations: BTreeMap<String, Value>,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Input {
    feature_id: String,
    spec_hash: String,
    version_id: String,
    design: DesignBinding,
    handoff_digest: Option<String>,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Association {
    worktree: String,
    pull_request: Option<String>,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Dispatch {
    dispatch_id: String,
    kind: Kind,
    input: Input,
    origin: Option<AttemptRef>,
    findings: Vec<FindingSource>,
    budget: Option<Budget>,
    native_id: Option<String>,
    interrupted: Option<String>,
    finished: bool,
    delivered_attempt_id: Option<String>,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct AttemptRef {
    attempt_id: String,
    candidate_commit: String,
    snapshot_id: Option<String>,
    evidence_digest: String,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct ReviewIntervention {
    origin: AttemptRef,
    reviews: BTreeMap<Stage, BTreeSet<RequiredReview>>,
    authorized_by: String,
    evidence: evidence::Artifact,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct TransientFailure {
    origin: AttemptRef,
    authorized_by: String,
    evidence: evidence::Artifact,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct ChangeClassification {
    origin: AttemptRef,
    authorized_by: String,
    scope: ChangeScope,
}

impl AttemptRef {
    fn matches_sealed(&self, attempt: &Attempt) -> bool {
        self.attempt_id == attempt.attempt_id
            && self.candidate_commit == attempt.candidate_commit
            && self.snapshot_id.is_some()
            && self.snapshot_id == attempt.snapshot_id
            && self.snapshot_id.as_deref() == Some(self.evidence_digest.as_str())
    }
}

impl AttemptRef {
    fn freeze(attempt: &Attempt, policy: &Policy) -> Result<Self> {
        Ok(Self {
            attempt_id: attempt.attempt_id.clone(),
            candidate_commit: attempt.candidate_commit.clone(),
            snapshot_id: attempt.snapshot_id.clone(),
            evidence_digest: attempt.fingerprint(policy)?,
        })
    }
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub(super) enum Kind {
    Build,
    Verify,
    Review,
    Correct,
    Retry,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub(super) enum Budget {
    Correction,
    Transient,
}

impl Budget {
    fn initial(self) -> u64 {
        match self {
            Self::Correction => 2,
            Self::Transient => 1,
        }
    }
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(super) struct Extension {
    budget: Budget,
    authorized_by: String,
    reason: String,
    quantity: u32,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct RestartLink {
    predecessor: String,
    successor: String,
    input: Input,
    association: Association,
    origin: Option<AttemptRef>,
    authorized_by: String,
    reason: String,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct FindingSource {
    stage_id: Stage,
    finding_id: String,
    base_commit: String,
    candidate_commit: String,
    attempt_id: String,
    snapshot_id: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Correction {
    source: FindingSource,
    candidate_commit: String,
    attempt_id: String,
    fix: String,
    evidence: Vec<Evidence>,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(
    tag = "type",
    rename_all = "snake_case",
    rename_all_fields = "camelCase",
    deny_unknown_fields
)]
pub(super) enum Command {
    Begin {
        base_commit: String,
        worktree: String,
        pull_request: Option<String>,
        spec_hash: String,
        version_id: String,
        design_not_applicable: Option<String>,
        approved_design_revision: Option<String>,
        handoff_digest: Option<String>,
        policy: Policy,
    },
    Reserve {
        kind: Kind,
        #[serde(default)]
        finding_ids: BTreeSet<String>,
    },
    Observe {
        dispatch_id: String,
        native_id: String,
    },
    Interrupt {
        dispatch_id: String,
        reason: String,
    },
    Extend {
        extension: Extension,
    },
    AssociatePullRequest {
        pull_request: String,
    },
    RefreshDesign {
        approved_design_revision: String,
        handoff_digest: String,
    },
    RecordReviewIntervention {
        attempt_id: String,
        snapshot_id: String,
        reviews: BTreeMap<Stage, BTreeSet<RequiredReview>>,
        authorized_by: String,
        evidence: evidence::Artifact,
    },
    RecordTransientFailure {
        attempt_id: String,
        snapshot_id: String,
        authorized_by: String,
        evidence: evidence::Artifact,
    },
    ClassifyChangeRequest {
        attempt_id: String,
        snapshot_id: String,
        authorized_by: String,
        scope: ChangeScope,
    },
    AuthorizeRestart {
        successor: String,
        authorized_by: String,
        reason: String,
    },
}

impl Input {
    fn validate(&self, project: &Path, session: &Session) -> Result<()> {
        ensure!(
            session.phase == Phase::Approved
                && self.feature_id == session.feature_id
                && self.spec_hash == session.spec_hash
                && self.version_id == session.version_id,
            "The approved specification changed."
        );
        match (
            &self.design,
            design::approved_revision(project, &session.feature_id)?,
        ) {
            (DesignBinding::NotApplicable { .. }, None) => {
                ensure!(
                    self.handoff_digest.is_none(),
                    "Inapplicable design cannot have a handoff."
                );
            }
            (DesignBinding::Approved(expected), Some(actual)) if *expected == actual => {
                let digest =
                    evidence::digest(design::approved_handoff(project, &session.feature_id)?);
                ensure!(
                    self.handoff_digest.as_ref() == Some(&digest),
                    "The approved design handoff changed."
                );
            }
            _ => anyhow::bail!("The approved design changed."),
        }
        Ok(())
    }
}

#[derive(Clone, Copy, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
enum Next {
    DispatchBuild,
    DispatchVerification,
    DispatchReview,
    DispatchCorrection,
    DispatchRetry,
    RecoverDispatch,
    SealAttempt,
    AwaitDecision,
    AwaitReviewIntervention,
    AwaitRetryDisposition,
    ChangesRequested,
    Complete,
    Completed,
    Blocked,
    RestartAuthorized,
}

impl Execution {
    pub(crate) fn checkpoint(&self) -> &str {
        &self.checkpoint
    }

    pub(crate) fn restart_link(&self, successor: &str) -> Result<RestartLink> {
        self.restart
            .as_ref()
            .filter(|link| link.successor == successor)
            .cloned()
            .context("This successor has no restart authorization.")
    }

    pub(crate) fn validate_storage(&self) -> Result<()> {
        check_uuid(&self.checkpoint)?;
        ensure!(
            !self.dispatches.is_empty(),
            "Managed execution has no dispatch."
        );
        let mut ids = BTreeSet::new();
        for (index, dispatch) in self.dispatches.iter().enumerate() {
            check_uuid(&dispatch.dispatch_id)?;
            ensure!(ids.insert(&dispatch.dispatch_id), "Duplicate dispatch ID.");
            ensure!(
                !dispatch.active() || index + 1 == self.dispatches.len(),
                "A superseded dispatch is still active."
            );
        }
        for budget in [Budget::Correction, Budget::Transient] {
            ensure!(
                self.used(budget) <= self.limit(budget),
                "Invalid dispatch budget."
            );
        }
        for intervention in &self.review_interventions {
            intervention.evidence.validate()?;
        }
        for failure in &self.transient_failures {
            text(&failure.authorized_by)?;
            failure.evidence.validate()?;
        }
        for classification in &self.change_classifications {
            text(&classification.authorized_by)?;
        }
        Ok(())
    }

    fn active(&self) -> Option<&Dispatch> {
        self.dispatches.last().filter(|d| d.active())
    }

    fn current_attempt(session: &Session) -> Option<(&Implementation, &Attempt)> {
        let state = session.implementation.as_ref()?;
        Some((state, state.attempts.last().expect("nonempty attempts")))
    }

    fn limit(&self, budget: Budget) -> u64 {
        budget.initial()
            + self
                .extensions
                .iter()
                .filter(|extension| extension.budget == budget)
                .map(|extension| u64::from(extension.quantity))
                .sum::<u64>()
    }

    fn used(&self, budget: Budget) -> u64 {
        self.dispatches
            .iter()
            .filter(|d| d.budget == Some(budget))
            .count() as u64
    }

    fn next(&self, session: &Session) -> Next {
        if self.restart.is_some() {
            return Next::RestartAuthorized;
        }
        if self.active().is_some() {
            return Next::RecoverDispatch;
        }
        self.next_without_dispatch(session)
    }

    fn next_without_dispatch(&self, session: &Session) -> Next {
        let Some((state, attempt)) = Self::current_attempt(session) else {
            return Next::DispatchBuild;
        };
        if attempt.completion.is_some() {
            return Next::Completed;
        }
        let changed_design = self
            .dispatches
            .iter()
            .rev()
            .find(|d| d.delivered_attempt_id.as_deref() == Some(&attempt.attempt_id))
            .is_some_and(|d| d.input != self.input);
        if attempt.snapshot_id.is_none() {
            if changed_design {
                return Next::SealAttempt;
            }
            if !state.verification_filled(attempt) {
                return Next::DispatchVerification;
            }
            if state.verification_passed(attempt) && attempt.stages.is_empty() {
                return Next::DispatchReview;
            }
            return Next::SealAttempt;
        }
        if !changed_design
            && matches!(
                attempt.decision,
                Some(Decision::Approve { .. } | Decision::Exception { .. })
            )
        {
            return Next::Complete;
        }
        if !self.pending_reviews(attempt).is_empty() {
            return Next::AwaitReviewIntervention;
        }
        let scope = self.change_scope(attempt);
        if matches!(
            scope,
            Some(ChangeScope::Architecture | ChangeScope::Specification)
        ) || (scope.is_none()
            && matches!(attempt.decision, Some(Decision::RequestChanges { .. })))
        {
            return Next::ChangesRequested;
        }
        if changed_design {
            return Next::DispatchRetry;
        }
        match scope {
            Some(ChangeScope::Implementation) => return Next::DispatchCorrection,
            Some(_) => return Next::ChangesRequested,
            None => {}
        }
        if state.verification_passed(attempt)
            && state
                .open_findings()
                .into_keys()
                .any(|id| state.finding_source(id).is_ok())
        {
            return Next::DispatchCorrection;
        }
        if !state.verification_passed(attempt)
            || STAGES
                .iter()
                .any(|stage| !attempt.stage_eligible(*stage, &state.policy))
        {
            if self
                .transient_failures
                .iter()
                .any(|record| record.origin.matches_sealed(attempt))
            {
                return Next::DispatchRetry;
            }
            return Next::AwaitRetryDisposition;
        }
        Next::AwaitDecision
    }

    fn change_scope(&self, attempt: &Attempt) -> Option<ChangeScope> {
        let Some(Decision::RequestChanges { scope, .. }) = &attempt.decision else {
            return None;
        };
        scope.or_else(|| {
            self.change_classifications
                .iter()
                .find(|record| record.origin.matches_sealed(attempt))
                .map(|record| record.scope)
        })
    }

    fn pending_reviews(&self, attempt: &Attempt) -> BTreeMap<Stage, BTreeSet<RequiredReview>> {
        if self.review_interventions.iter().any(|record| {
            record.origin.attempt_id == attempt.attempt_id
                && record.origin.snapshot_id.is_some()
                && record.origin.snapshot_id == attempt.snapshot_id
        }) {
            return BTreeMap::new();
        }
        attempt
            .stages
            .iter()
            .filter_map(|(&stage, review)| {
                if review.status != ReviewStatus::Incomplete {
                    return None;
                }
                // Older incomplete results have no structured reason. Require a human
                // to classify the saved evidence before superseding the stage.
                let reviews = review
                    .required_reviews
                    .clone()
                    .unwrap_or_else(|| BTreeSet::from([RequiredReview::Human]));
                (!reviews.is_empty()).then_some((stage, reviews))
            })
            .collect()
    }

    fn charge(&self, kind: Kind, attempt_id: Option<&str>) -> Option<Budget> {
        if kind == Kind::Correct {
            return Some(Budget::Correction);
        }
        if kind == Kind::Retry
            || self.dispatches.iter().rev().any(|dispatch| {
                dispatch.kind == kind
                    && dispatch.interrupted.is_some()
                    && dispatch
                        .origin
                        .as_ref()
                        .map(|origin| origin.attempt_id.as_str())
                        == attempt_id
            })
        {
            return Some(Budget::Transient);
        }
        None
    }

    pub(crate) fn presentation(&self, project: &Path, session: &Session) -> Value {
        let next = self.next(session);
        let attempt = Self::current_attempt(session).map(|(_, attempt)| attempt);
        let input_error = self
            .input
            .validate(project, session)
            .err()
            .map(|e| e.to_string());
        let result_error = Self::current_attempt(session).and_then(|(state, attempt)| {
            let result = attempt.validate_results(project, session).and_then(|()| {
                if let Some(review) = self.active().filter(|d| d.kind == Kind::Review) {
                    ensure!(
                        review.origin.as_ref()
                            == Some(&AttemptRef::freeze(attempt, &state.policy)?),
                        "Frozen review inputs changed."
                    );
                }
                Ok(())
            });
            result.err().map(|e| e.to_string())
        });
        let budget_blocked = next
            .kind()
            .and_then(|kind| self.charge(kind, attempt.map(|a| a.attempt_id.as_str())))
            .filter(|budget| self.used(*budget) >= self.limit(*budget));
        let next_action = if matches!(next, Next::RestartAuthorized) {
            next
        } else if input_error.is_some() || result_error.is_some() || budget_blocked.is_some() {
            Next::Blocked
        } else {
            next
        };
        let pending_reviews = attempt.map(|attempt| self.pending_reviews(attempt));
        let pull_request_status = if self.association.pull_request.is_some() {
            "associated"
        } else if input_error.is_none()
            && result_error.is_none()
            && next_action == Next::AwaitDecision
            && Self::current_attempt(session).is_some_and(|(state, _)| state.blockers().is_empty())
        {
            "ready"
        } else {
            "pending"
        };
        json!({
            "nextAction": next_action, "pendingAction": next,
            "pullRequestStatus": pull_request_status,
            "dispatch": self.active(),
            "pause": self.dispatches.last().and_then(|d| d.interrupted.as_ref()),
            "pendingReviews": pending_reviews,
            "changeScope": attempt.and_then(|attempt| self.change_scope(attempt)),
            "bindingError": input_error, "inputError": result_error, "budgetBlocked": budget_blocked,
            "budgets": {
                "correction": {"used": self.used(Budget::Correction), "limit": self.limit(Budget::Correction)},
                "transient": {"used": self.used(Budget::Transient), "limit": self.limit(Budget::Transient)}
            }
        })
    }

    fn reserve(
        &mut self,
        session: &Session,
        kind: Kind,
        finding_ids: BTreeSet<String>,
    ) -> Result<()> {
        ensure!(
            self.next(session).kind() == Some(kind),
            "This dispatch is not the next action."
        );
        let current = Self::current_attempt(session);
        let origin = current
            .map(|(state, attempt)| AttemptRef::freeze(attempt, &state.policy))
            .transpose()?;
        let budget = self.charge(kind, origin.as_ref().map(|a| a.attempt_id.as_str()));
        if let Some(budget) = budget {
            ensure!(
                self.used(budget) < self.limit(budget),
                "Dispatch budget exhausted."
            );
        }
        let mut findings = Vec::new();
        if kind == Kind::Correct {
            let (state, attempt) = current.context("Missing source attempt.")?;
            ensure!(
                !finding_ids.is_empty()
                    || self.change_scope(attempt) == Some(ChangeScope::Implementation),
                "Select the findings for this correction."
            );
            for finding_id in finding_ids {
                findings.push(state.finding_source(finding_id)?);
            }
        } else {
            ensure!(
                finding_ids.is_empty(),
                "Only a correction may select findings."
            );
            if kind == Kind::Retry {
                if let Some((_, attempt)) = current {
                    findings = self.sources(attempt).to_vec();
                }
            }
        }
        self.dispatches.push(Dispatch {
            dispatch_id: new_uuid(),
            kind,
            input: self.input.clone(),
            origin,
            findings,
            budget,
            native_id: None,
            interrupted: None,
            finished: false,
            delivered_attempt_id: None,
        });
        Ok(())
    }
}

impl Dispatch {
    fn active(&self) -> bool {
        self.interrupted.is_none() && !self.finished
    }
}

impl Next {
    fn kind(self) -> Option<Kind> {
        match self {
            Self::DispatchBuild => Some(Kind::Build),
            Self::DispatchVerification => Some(Kind::Verify),
            Self::DispatchReview => Some(Kind::Review),
            Self::DispatchCorrection => Some(Kind::Correct),
            Self::DispatchRetry => Some(Kind::Retry),
            _ => None,
        }
    }
}

pub(super) fn apply(project: &Path, session: &mut Session, mut mutation: Mutation) -> Result<bool> {
    check_uuid(&mutation.op_id)?;
    let normalized = evidence::canonical(serde_json::to_value(&mutation)?);
    let mut execution = match session.managed_execution.take() {
        Some(execution) => execution,
        None => {
            ensure!(
                mutation.expected_checkpoint.is_none() && mutation.dispatch_id.is_none(),
                "First dispatch requires a null checkpoint."
            );
            let Action::Managed { command } = mutation.event else {
                anyhow::bail!("No managed dispatch exists.");
            };
            let mut execution = begin(project, session, command)?;
            execution.operations.insert(mutation.op_id, normalized);
            session.managed_execution = Some(execution);
            return Ok(true);
        }
    };
    if let Some(previous) = execution.operations.get(&mutation.op_id) {
        ensure!(
            *previous == normalized,
            "Operation ID already used with different content."
        );
        session.managed_execution = Some(execution);
        return Ok(false);
    }
    ensure!(
        mutation.expected_checkpoint.as_deref() == Some(execution.checkpoint()),
        "Implementation checkpoint changed. Resume before continuing."
    );
    ensure!(
        execution.restart.is_none(),
        "This execution has an authorized successor."
    );
    if let Action::Managed { command } = mutation.event {
        ensure!(
            mutation.dispatch_id.is_none(),
            "Supply the dispatch ID in the interrupt command."
        );
        execution.command(project, session, command)?;
    } else {
        execution.deliver(project, session, &mut mutation)?;
        let dispatch_id = mutation.dispatch_id.take();
        mutation.expected_checkpoint = session
            .implementation
            .as_ref()
            .map(|state| state.checkpoint.clone());
        super::apply_attempt(project, session, mutation.clone())?;
        execution.record_delivery(project, session, dispatch_id.as_deref(), &mutation.event)?;
    }
    execution.checkpoint = new_uuid();
    execution.operations.insert(mutation.op_id, normalized);
    session.managed_execution = Some(execution);
    Ok(true)
}

fn begin(project: &Path, session: &mut Session, command: Command) -> Result<Execution> {
    let Command::Begin {
        base_commit,
        worktree,
        pull_request,
        spec_hash,
        version_id,
        design_not_applicable,
        approved_design_revision,
        handoff_digest,
        policy,
    } = command
    else {
        anyhow::bail!("Begin the managed execution before reserving additional dispatches.");
    };
    ensure!(
        session.implementation.is_none()
            && session.implementation_progress == crate::workflow::Progress::NotStarted,
        "Managed execution must begin before implementation."
    );
    ensure!(
        Path::new(&worktree).is_absolute(),
        "Use an absolute worktree path."
    );
    if let Some(pr) = &pull_request {
        text(pr)?;
    }
    let design = DesignBinding::current(
        project,
        session,
        design_not_applicable,
        approved_design_revision,
    )?;
    let input = Input {
        feature_id: session.feature_id.clone(),
        spec_hash,
        version_id,
        design,
        handoff_digest,
    };
    input.validate(project, session)?;
    revision::validate(project, &base_commit, &base_commit)?;
    let policy = policy.confirmed()?;
    for (control, required_scope) in [
        (Control::Read, Restriction::ScopedRead),
        (Control::Delegation, Restriction::Disabled),
        (Control::Worktree, Restriction::Disabled),
    ] {
        ensure!(
            policy
                .review_controls
                .get(&control)
                .is_none_or(|scope| *scope == required_scope),
            "Invalid scope for an optional managed review control."
        );
    }
    let mut execution = Execution {
        checkpoint: new_uuid(),
        input,
        association: Association {
            worktree,
            pull_request,
        },
        base_commit,
        policy,
        dispatches: Vec::new(),
        extensions: Vec::new(),
        restart: None,
        review_interventions: Vec::new(),
        transient_failures: Vec::new(),
        change_classifications: Vec::new(),
        operations: BTreeMap::new(),
    };
    execution.reserve(session, Kind::Build, BTreeSet::new())?;
    session.policy(WorkflowEvent::StartImplementation)?;
    Ok(execution)
}

impl Execution {
    fn command(&mut self, project: &Path, session: &Session, command: Command) -> Result<()> {
        match command {
            Command::Begin { .. } => anyhow::bail!("Managed execution already exists."),
            Command::Observe {
                dispatch_id,
                native_id,
            } => {
                self.input.validate(project, session)?;
                text(&native_id)?;
                let dispatch = self
                    .active()
                    .filter(|d| d.dispatch_id == dispatch_id && d.native_id.is_none())
                    .context("Dispatch is finished, superseded or already has a native ID.")?;
                if dispatch.kind == Kind::Review {
                    ensure!(
                        self.dispatches
                            .iter()
                            .all(|d| d.native_id.as_ref() != Some(&native_id)),
                        "Reviewer native session already appears in dispatch history."
                    );
                }
                self.dispatches
                    .last_mut()
                    .expect("active dispatch exists")
                    .native_id = Some(native_id);
            }
            Command::Interrupt {
                dispatch_id,
                reason,
            } => {
                text(&reason)?;
                let dispatch = self
                    .dispatches
                    .last_mut()
                    .filter(|d| d.active() && d.dispatch_id == dispatch_id)
                    .context("Dispatch is finished or superseded.")?;
                dispatch.interrupted = Some(reason);
            }
            Command::Reserve { kind, finding_ids } => {
                self.input.validate(project, session)?;
                if let Some((_, attempt)) = Self::current_attempt(session) {
                    attempt.validate_results(project, session)?;
                    if !matches!(kind, Kind::Retry) {
                        attempt.validate_binding(project, session)?;
                    }
                    if kind == Kind::Correct {
                        let state = session
                            .implementation
                            .as_ref()
                            .expect("current attempt has a state");
                        for source in &state.attempts {
                            source.validate_results(project, session)?;
                        }
                    }
                }
                self.reserve(session, kind, finding_ids)?;
            }
            Command::Extend { extension } => {
                ensure!(
                    self.active().is_none(),
                    "An active dispatch must settle before extending its budget."
                );
                text(&extension.authorized_by)?;
                text(&extension.reason)?;
                ensure!(extension.quantity > 0, "Budget extension must be positive.");
                self.extensions.push(extension);
            }
            Command::AssociatePullRequest { pull_request } => {
                ensure!(
                    self.active().is_none(),
                    "An active dispatch must settle before changing its association."
                );
                text(&pull_request)?;
                ensure!(
                    self.association.pull_request.is_none(),
                    "A pull request is already recorded."
                );
                self.association.pull_request = Some(pull_request);
            }
            Command::RefreshDesign {
                approved_design_revision,
                handoff_digest,
            } => {
                ensure!(
                    self.active().is_none(),
                    "Interrupt the stale dispatch before refreshing design."
                );
                if let Some((_, attempt)) = Self::current_attempt(session) {
                    ensure!(
                        self.pending_reviews(attempt).is_empty(),
                        "Record the required review intervention before refreshing design."
                    );
                }
                let design =
                    DesignBinding::current(project, session, None, Some(approved_design_revision))?;
                ensure!(
                    design != self.input.design,
                    "Design refresh requires a newly approved revision."
                );
                let input = Input {
                    design,
                    handoff_digest: Some(handoff_digest),
                    ..self.input.clone()
                };
                input.validate(project, session)?;
                self.input = input;
            }
            Command::RecordReviewIntervention {
                attempt_id,
                snapshot_id,
                reviews,
                authorized_by,
                evidence,
            } => {
                ensure!(
                    self.active().is_none(),
                    "An active dispatch must settle before recording review intervention."
                );
                let (state, attempt) = Self::current_attempt(session)
                    .context("Missing attempt for review intervention.")?;
                attempt.match_snapshot(&attempt_id, &snapshot_id)?;
                attempt.validate_results(project, session)?;
                ensure!(
                    attempt.completion.is_none(),
                    "This attempt is already completed."
                );
                text(&authorized_by)?;
                evidence.validate()?;
                ensure!(
                    !reviews.is_empty() && self.pending_reviews(attempt) == reviews,
                    "Intervention must cite exactly the pending review requirements."
                );
                self.review_interventions.push(ReviewIntervention {
                    origin: AttemptRef::freeze(attempt, &state.policy)?,
                    reviews,
                    authorized_by,
                    evidence,
                });
            }
            Command::RecordTransientFailure {
                attempt_id,
                snapshot_id,
                authorized_by,
                evidence,
            } => {
                let (state, attempt) = Self::current_attempt(session)
                    .context("Missing attempt for transient failure disposition.")?;
                attempt.match_snapshot(&attempt_id, &snapshot_id)?;
                attempt.validate_results(project, session)?;
                ensure!(
                    self.next(session) == Next::AwaitRetryDisposition,
                    "This snapshot is not awaiting transient failure disposition."
                );
                text(&authorized_by)?;
                evidence.validate()?;
                self.transient_failures.push(TransientFailure {
                    origin: AttemptRef::freeze(attempt, &state.policy)?,
                    authorized_by,
                    evidence,
                });
            }
            Command::ClassifyChangeRequest {
                attempt_id,
                snapshot_id,
                authorized_by,
                scope,
            } => {
                ensure!(
                    self.active().is_none(),
                    "An active dispatch must settle before classifying a change request."
                );
                let (state, attempt) = Self::current_attempt(session)
                    .context("Missing attempt for change classification.")?;
                attempt.match_snapshot(&attempt_id, &snapshot_id)?;
                attempt.validate_results(project, session)?;
                ensure!(
                    matches!(
                        attempt.decision,
                        Some(Decision::RequestChanges { scope: None, .. })
                    ) && self.change_scope(attempt).is_none(),
                    "This snapshot has no unclassified change request."
                );
                text(&authorized_by)?;
                self.change_classifications.push(ChangeClassification {
                    origin: AttemptRef::freeze(attempt, &state.policy)?,
                    authorized_by,
                    scope,
                });
            }
            Command::AuthorizeRestart {
                successor,
                authorized_by,
                reason,
            } => {
                ensure!(
                    self.active().is_none(),
                    "Interrupt active work before authorizing a successor."
                );
                crate::storage::feature_id(&successor)?;
                ensure!(
                    successor != session.feature_id
                        && session::resume(project, &successor)?.is_none(),
                    "Successor must be a new feature session."
                );
                text(&authorized_by)?;
                text(&reason)?;
                let origin = Self::current_attempt(session)
                    .map(|(state, attempt)| {
                        ensure!(
                            attempt.snapshot_id.is_some(),
                            "Seal the current attempt before restart."
                        );
                        ensure!(
                            attempt.completion.is_none(),
                            "This execution is already completed."
                        );
                        AttemptRef::freeze(attempt, &state.policy)
                    })
                    .transpose()?;
                self.restart = Some(RestartLink {
                    predecessor: session.feature_id.clone(),
                    successor,
                    input: self.input.clone(),
                    association: self.association.clone(),
                    origin,
                    authorized_by,
                    reason,
                });
            }
        }
        Ok(())
    }

    fn deliver(&self, project: &Path, session: &Session, mutation: &mut Mutation) -> Result<()> {
        let active = self.active();
        ensure!(
            active.map(|dispatch| &dispatch.dispatch_id) == mutation.dispatch_id.as_ref(),
            "Dispatch is missing, interrupted or superseded."
        );
        if !matches!(&mutation.event, Action::Seal { .. }) {
            self.input.validate(project, session)?;
        }
        let current = Self::current_attempt(session);
        match (&mut mutation.event, active) {
            (
                Action::Start {
                    base_commit,
                    candidate_commit,
                    spec_hash,
                    version_id,
                    design_not_applicable,
                    approved_design_revision,
                    policy,
                },
                Some(dispatch),
            ) if matches!(dispatch.kind, Kind::Build | Kind::Correct | Kind::Retry) => {
                let design_binding = DesignBinding::current(
                    project,
                    session,
                    design_not_applicable.clone(),
                    approved_design_revision.clone(),
                )?;
                ensure!(
                    *base_commit == self.base_commit
                        && *spec_hash == self.input.spec_hash
                        && *version_id == self.input.version_id
                        && design_binding == self.input.design
                        && policy.is_none(),
                    "Candidate must use the dispatch's fixed inputs and policy."
                );
                if let Some(origin) = &dispatch.origin {
                    let (_, prior) = current.context("Missing source attempt.")?;
                    ensure!(
                        self.pending_reviews(prior).is_empty(),
                        "Required review intervention is pending."
                    );
                    ensure!(
                        self.next_without_dispatch(session).kind() == Some(dispatch.kind),
                        "Interrupt this dispatch and record the disposition for its source snapshot."
                    );
                    if dispatch.kind == Kind::Correct {
                        ensure!(
                            *candidate_commit != origin.candidate_commit
                                && dispatch
                                    .findings
                                    .iter()
                                    .all(|finding| finding.candidate_commit != *candidate_commit),
                            "Correction requires a new candidate commit."
                        );
                    } else {
                        ensure!(
                            *candidate_commit == origin.candidate_commit,
                            "A transient retry uses the same candidate commit."
                        );
                    }
                } else {
                    *policy = Some(self.policy.clone());
                }
            }
            (
                Action::Attach {
                    runs,
                    stages,
                    checks,
                    evaluations,
                    ..
                },
                Some(dispatch),
            ) => {
                let (state, attempt) = current.context("Missing attempt for results.")?;
                match dispatch.kind {
                    Kind::Verify => {
                        ensure!(
                            stages.is_empty()
                                && runs.values().all(|run| run.role != Role::Reviewer),
                            "Verification cannot deliver review results."
                        );
                        ensure!(
                            checks.keys().all(|id| state.policy.checks.contains_key(id))
                                && evaluations
                                    .keys()
                                    .all(|id| state.policy.evaluations.contains_key(id)),
                            "Verification must use the confirmed result slots."
                        );
                    }
                    Kind::Review => {
                        ensure!(
                            checks.is_empty() && evaluations.is_empty(),
                            "A review cannot change its verification inputs."
                        );
                        ensure!(
                            dispatch.origin.as_ref()
                                == Some(&AttemptRef::freeze(attempt, &state.policy)?)
                                && state.verification_passed(attempt),
                            "Review inputs changed or verification did not pass."
                        );
                        attempt.validate_results(project, session)?;
                        self.validate_corrections(project, session, attempt, stages)?;
                        validate_reviewer(dispatch, state, attempt, runs, stages)?;
                    }
                    _ => anyhow::bail!("Dispatch does not accept attached results."),
                }
            }
            (Action::Seal { .. } | Action::Decide { .. } | Action::Complete { .. }, None) => {}
            _ => anyhow::bail!("Event is incompatible with the current dispatch."),
        }
        Ok(())
    }

    fn record_delivery(
        &mut self,
        project: &Path,
        session: &Session,
        dispatch_id: Option<&str>,
        event: &Action,
    ) -> Result<()> {
        let Some(dispatch_id) = dispatch_id else {
            return Ok(());
        };
        let (state, attempt) =
            Self::current_attempt(session).context("Missing delivered attempt.")?;
        let index = self.dispatches.len() - 1;
        let dispatch = &self.dispatches[index];
        ensure!(dispatch.dispatch_id == dispatch_id, "Dispatch changed.");
        let finished = match event {
            Action::Start { .. } => true,
            Action::Attach { .. } if dispatch.kind == Kind::Review => true,
            Action::Attach { .. } if state.verification_passed(attempt) => {
                self.validate_corrections(project, session, attempt, &BTreeMap::new())?;
                true
            }
            Action::Attach { .. } => state.verification_filled(attempt),
            _ => unreachable!(),
        };
        let dispatch = &mut self.dispatches[index];
        dispatch.finished = finished;
        if matches!(event, Action::Start { .. }) {
            dispatch.delivered_attempt_id = Some(attempt.attempt_id.clone());
        }
        Ok(())
    }

    fn sources(&self, attempt: &Attempt) -> &[FindingSource] {
        self.dispatches
            .iter()
            .find(|dispatch| dispatch.delivered_attempt_id.as_ref() == Some(&attempt.attempt_id))
            .map_or(&[], |dispatch| &dispatch.findings)
    }

    fn validate_corrections(
        &self,
        project: &Path,
        session: &Session,
        attempt: &Attempt,
        stages: &BTreeMap<Stage, Review>,
    ) -> Result<()> {
        let context = evidence::Context {
            project,
            session,
            attempt,
        };
        let sources = self.sources(attempt);
        let mut links = BTreeMap::new();
        for source in sources {
            let (id, correction) = attempt
                .artifacts
                .iter()
                .find_map(|(id, artifact)| {
                    let proof = artifact.parse::<Correction>().ok()?;
                    (proof.source == *source
                        && proof.candidate_commit == attempt.candidate_commit
                        && proof.attempt_id == attempt.attempt_id)
                        .then_some((id, proof))
                })
                .context("Missing current verification artifact linking a reserved correction.")?;
            text(&correction.fix)?;
            context.evidence_list(&correction.evidence, true)?;
            ensure!(
                attempt
                    .checks
                    .values()
                    .any(|check| check.evidence.contains(&Evidence::Artifact {
                        artifact_id: id.clone()
                    })),
                "A correction artifact must be cited by a current check."
            );
            links.insert(&source.finding_id, id);
        }
        for resolution in stages.values().flat_map(|stage| &stage.resolutions) {
            let id = links
                .get(&resolution.finding_id)
                .context("Resolution has no reserved correction.")?;
            ensure!(
                resolution.confirms(*id),
                "Resolution must include a fix reference and cite the current correction artifact."
            );
        }
        Ok(())
    }
}

fn validate_reviewer(
    dispatch: &Dispatch,
    state: &Implementation,
    attempt: &Attempt,
    runs: &BTreeMap<String, Run>,
    stages: &BTreeMap<Stage, Review>,
) -> Result<()> {
    ensure!(
        runs.len() == 1 && stages.len() == STAGES.len(),
        "Record all three stages from one independent Reviewer."
    );
    let (id, run) = runs.iter().next().context("Missing reviewer run.")?;
    ensure!(
        run.harness == "codex" && run.eligible_reviewer(&state.policy),
        "Managed review requires proven native Codex controls."
    );
    let native_id = run
        .native_id
        .as_ref()
        .context("Managed review needs a native session ID.")?;
    ensure!(
        state
            .attempts
            .iter()
            .flat_map(|attempt| attempt.runs.values())
            .all(
                |prior| prior.harness != run.harness || prior.native_id.as_ref() != Some(native_id)
            ),
        "Reviewer native session already appears in implementation history."
    );
    ensure!(
        dispatch.native_id.as_ref() == Some(native_id),
        "Review result differs from the observed native session."
    );
    ensure!(
        stages
            .values()
            .all(|stage| stage.run_id == *id
                && stage.check_snapshot_id == attempt.check_snapshot_id()),
        "Review stages must match the dispatched run and check snapshot."
    );
    Ok(())
}

impl Implementation {
    fn verification_filled(&self, attempt: &Attempt) -> bool {
        self.policy
            .checks
            .keys()
            .all(|id| attempt.checks.contains_key(id))
            && self
                .policy
                .evaluations
                .keys()
                .all(|id| attempt.evaluations.contains_key(id))
    }

    fn verification_passed(&self, attempt: &Attempt) -> bool {
        self.verification_filled(attempt)
            && attempt
                .checks
                .values()
                .all(|check| check.status == Outcome::Passed)
            && attempt
                .evaluations
                .values()
                .all(|evaluation| evaluation.status == Outcome::Passed)
    }

    fn finding_source(&self, finding_id: String) -> Result<FindingSource> {
        let stage_id = *self
            .open_findings()
            .get(&finding_id)
            .context("Finding is not open.")?;
        let source = self
            .attempts
            .iter()
            .find(|attempt| {
                attempt.stages.get(&stage_id).is_some_and(|review| {
                    review
                        .findings
                        .iter()
                        .any(|finding| finding.finding_id == finding_id)
                })
            })
            .context("Finding origin is missing.")?;
        ensure!(
            source.stages.get(&stage_id).is_some_and(|review| {
                matches!(
                    review.status,
                    ReviewStatus::Completed | ReviewStatus::Incomplete | ReviewStatus::Failed
                ) && source.review_is_bound(review, &self.policy)
            }),
            "Source finding needs a qualified review."
        );
        Ok(FindingSource {
            stage_id,
            finding_id,
            base_commit: source.base_commit.clone(),
            candidate_commit: source.candidate_commit.clone(),
            attempt_id: source.attempt_id.clone(),
            snapshot_id: source
                .snapshot_id
                .clone()
                .context("Seal the finding source before correction.")?,
        })
    }
}
