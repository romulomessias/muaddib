#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Phase {
    AwaitingApproval,
    ChangesRequested,
    Approved,
}

impl Phase {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::AwaitingApproval => "awaiting_approval",
            Self::ChangesRequested => "changes_requested",
            Self::Approved => "approved",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Progress {
    NotStarted,
    InProgress,
    Completed,
}

impl Progress {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::NotStarted => "not_started",
            Self::InProgress => "in_progress",
            Self::Completed => "completed",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct State {
    pub phase: Phase,
    pub progress: Progress,
}

#[derive(Clone, Copy, Debug)]
pub struct RevisionMatch {
    pub hash: bool,
    pub version: bool,
}

impl RevisionMatch {
    fn matches(self) -> bool {
        self.hash && self.version
    }
}

#[derive(Clone, Copy, Debug)]
pub enum Event {
    Approve(RevisionMatch),
    RequestChanges {
        revision: RevisionMatch,
        has_feedback: bool,
    },
    Revise {
        revision: RevisionMatch,
        spec_changed: bool,
    },
    Progress(Progress),
    StartImplementation,
    CompleteImplementation,
}

// Statig owns dispatch and phase transitions. The public State and Event are
// the protocol contract; the internal restoration event is never accepted
// from the CLI. No session IO, hashing, IDs, feedback storage or agent calls.
mod policy {
    use super::{Event, Phase, Progress, State as SessionState};
    use statig::prelude::*;

    enum PolicyEvent {
        Restore(Phase),
        Apply(Event),
    }

    struct Policy {
        progress: Progress,
        accepted: bool,
    }

    #[state_machine(initial = "State::restoring()")]
    impl Policy {
        #[state]
        fn restoring(event: &PolicyEvent) -> Outcome<State> {
            match event {
                PolicyEvent::Restore(Phase::AwaitingApproval) => {
                    Transition(State::awaiting_approval())
                }
                PolicyEvent::Restore(Phase::ChangesRequested) => {
                    Transition(State::changes_requested())
                }
                PolicyEvent::Restore(Phase::Approved) => Transition(State::approved()),
                _ => Super,
            }
        }

        #[state(superstate = "active")]
        fn awaiting_approval(&mut self, event: &PolicyEvent) -> Outcome<State> {
            match event {
                PolicyEvent::Apply(Event::Approve(revision)) if revision.matches() => {
                    self.accepted = true;
                    Transition(State::approved())
                }
                PolicyEvent::Apply(Event::RequestChanges {
                    revision,
                    has_feedback,
                }) if revision.matches() && *has_feedback => {
                    self.accepted = true;
                    Transition(State::changes_requested())
                }
                _ => Super,
            }
        }

        #[state(superstate = "active")]
        fn changes_requested(event: &PolicyEvent) -> Outcome<State> {
            let _ = event;
            Super
        }

        #[state(superstate = "active")]
        fn approved(&mut self, event: &PolicyEvent) -> Outcome<State> {
            match event {
                PolicyEvent::Apply(Event::RequestChanges {
                    revision,
                    has_feedback,
                }) if revision.matches()
                    && *has_feedback
                    && self.progress == Progress::NotStarted =>
                {
                    self.accepted = true;
                    Transition(State::changes_requested())
                }
                PolicyEvent::Apply(Event::Progress(Progress::InProgress))
                    if self.progress != Progress::Completed =>
                {
                    self.progress = Progress::InProgress;
                    self.accepted = true;
                    Handled
                }
                PolicyEvent::Apply(Event::StartImplementation) => {
                    self.progress = Progress::InProgress;
                    self.accepted = true;
                    Handled
                }
                PolicyEvent::Apply(Event::CompleteImplementation)
                    if self.progress == Progress::InProgress =>
                {
                    self.progress = Progress::Completed;
                    self.accepted = true;
                    Handled
                }
                _ => Super,
            }
        }

        // Root-level events shared by the three persisted workflow phases.
        #[superstate]
        fn active(&mut self, event: &PolicyEvent) -> Outcome<State> {
            match event {
                PolicyEvent::Apply(Event::Revise {
                    revision,
                    spec_changed,
                }) if revision.matches()
                    && *spec_changed
                    && self.progress == Progress::NotStarted =>
                {
                    self.accepted = true;
                    Transition(State::awaiting_approval())
                }
                PolicyEvent::Apply(Event::Progress(Progress::NotStarted))
                    if self.progress == Progress::NotStarted =>
                {
                    self.accepted = true;
                    Handled
                }
                _ => Super,
            }
        }
    }

    pub(super) fn apply(state: SessionState, event: Event) -> Option<SessionState> {
        let mut machine = Policy {
            progress: state.progress,
            accepted: false,
        }
        .state_machine();

        // Hydrate a fresh state machine from the existing session contract.
        // This avoids unsafe mutation or coupling stored sessions to Statig's format.
        machine.handle(&PolicyEvent::Restore(state.phase));
        machine.handle(&PolicyEvent::Apply(event));
        if !machine.inner().accepted {
            return None;
        }

        let phase = match machine.state() {
            State::AwaitingApproval {} => Phase::AwaitingApproval,
            State::ChangesRequested {} => Phase::ChangesRequested,
            State::Approved {} => Phase::Approved,
            State::Restoring {} => return None,
        };

        Some(SessionState {
            phase,
            progress: machine.inner().progress,
        })
    }
}

/// Evaluate an event using Statig without changing the caller's session.
/// None means that the existing workflow would reject the transition.
pub fn transition(state: State, event: Event) -> Option<State> {
    policy::apply(state, event)
}

#[cfg(test)]
mod tests {
    use super::*;

    const CURRENT: RevisionMatch = RevisionMatch {
        hash: true,
        version: true,
    };

    const WAITING: State = State {
        phase: Phase::AwaitingApproval,
        progress: Progress::NotStarted,
    };

    #[test]
    fn approval_requires_both_revision_identifiers() {
        for revision in [
            RevisionMatch {
                hash: false,
                ..CURRENT
            },
            RevisionMatch {
                version: false,
                ..CURRENT
            },
        ] {
            assert_eq!(transition(WAITING, Event::Approve(revision)), None);
        }
        let approved = transition(WAITING, Event::Approve(CURRENT)).unwrap();
        assert_eq!(approved.phase, Phase::Approved);
        assert_eq!(transition(approved, Event::Approve(CURRENT)), None);
    }

    #[test]
    fn implementation_requires_approval_and_cannot_reset() {
        assert_eq!(
            transition(WAITING, Event::Progress(Progress::InProgress)),
            None
        );
        let approved = transition(WAITING, Event::Approve(CURRENT)).unwrap();
        let started = transition(approved, Event::Progress(Progress::InProgress)).unwrap();
        assert_eq!(
            transition(started, Event::Progress(Progress::NotStarted)),
            None
        );
        assert_eq!(
            transition(
                started,
                Event::RequestChanges {
                    revision: CURRENT,
                    has_feedback: true
                }
            ),
            None
        );
    }

    #[test]
    fn revision_requires_a_changed_spec_and_matching_base() {
        let changes = transition(
            WAITING,
            Event::RequestChanges {
                revision: CURRENT,
                has_feedback: true,
            },
        )
        .unwrap();
        assert_eq!(changes.phase, Phase::ChangesRequested);
        assert_eq!(
            transition(
                changes,
                Event::Revise {
                    revision: CURRENT,
                    spec_changed: false
                }
            ),
            None
        );
        assert_eq!(
            transition(
                changes,
                Event::Revise {
                    revision: CURRENT,
                    spec_changed: true
                }
            ),
            Some(WAITING)
        );
    }
}

#[cfg(test)]
mod parity {
    use super::*;

    #[test]
    fn checks_specification_and_legacy_progress_truth_table() {
        use Phase::*;
        use Progress::*;
        let mut count = 0;
        for phase in [AwaitingApproval, ChangesRequested, Approved] {
            for progress in [NotStarted, InProgress, Completed] {
                for kind in 0..6 {
                    for mask in 0..16 {
                        let flag = |bit| mask & (1 << bit) != 0;
                        let revision = RevisionMatch {
                            hash: flag(0),
                            version: flag(1),
                        };
                        let feedback = flag(2);
                        let changed = flag(3);
                        let valid = revision.hash && revision.version;
                        let event = match kind {
                            0 => Event::Approve(revision),
                            1 => Event::RequestChanges {
                                revision,
                                has_feedback: feedback,
                            },
                            2 => Event::Revise {
                                revision,
                                spec_changed: changed,
                            },
                            3 => Event::Progress(NotStarted),
                            4 => Event::Progress(InProgress),
                            _ => Event::Progress(Completed),
                        };
                        let state = State { phase, progress };
                        // Legacy progress events can start work but cannot complete or reopen it.
                        let result = match kind {
                            0 if valid && phase == AwaitingApproval => Some(State {
                                phase: Approved,
                                ..state
                            }),
                            1 if valid
                                && feedback
                                && (phase == AwaitingApproval
                                    || (phase == Approved && progress == NotStarted)) =>
                            {
                                Some(State {
                                    phase: ChangesRequested,
                                    ..state
                                })
                            }
                            2 if valid && changed && progress == NotStarted => Some(State {
                                phase: AwaitingApproval,
                                ..state
                            }),
                            3 if progress == NotStarted => Some(state),
                            4 if phase == Approved && progress != Completed => Some(State {
                                progress: InProgress,
                                ..state
                            }),
                            _ => None,
                        };
                        assert_eq!(
                            transition(state, event),
                            result,
                            "phase={phase:?} progress={progress:?} kind={kind} mask={mask}"
                        );
                        count += 1;
                    }
                }
            }
        }
        assert_eq!(count, 864);
    }
}
