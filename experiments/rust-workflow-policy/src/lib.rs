#[derive(Clone, Copy, Debug, PartialEq, Eq)]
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

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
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
}

/// Pure policy: no session IO, hashing, IDs, feedback storage or agent calls.
/// None means that the existing workflow would reject the transition.
pub fn transition(state: State, event: Event) -> Option<State> {
    use Phase::*;
    use Progress::*;

    match event {
        Event::Approve(revision) if state.phase == AwaitingApproval && revision.matches() => {
            Some(State {
                phase: Approved,
                ..state
            })
        }
        Event::RequestChanges {
            revision,
            has_feedback,
        } if revision.matches()
            && has_feedback
            && (state.phase == AwaitingApproval
                || (state.phase == Approved && state.progress == NotStarted)) =>
        {
            Some(State {
                phase: ChangesRequested,
                ..state
            })
        }
        Event::Revise {
            revision,
            spec_changed,
        } if revision.matches() && spec_changed && state.progress == NotStarted => Some(State {
            phase: AwaitingApproval,
            ..state
        }),
        Event::Progress(progress)
            if (state.phase == Approved || progress == NotStarted)
                && (state.progress == NotStarted || progress != NotStarted) =>
        {
            Some(State { progress, ..state })
        }
        _ => None,
    }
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
            RevisionMatch { hash: false, ..CURRENT },
            RevisionMatch { version: false, ..CURRENT },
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
            transition(started, Event::RequestChanges { revision: CURRENT, has_feedback: true }),
            None
        );
    }

    #[test]
    fn revision_requires_a_changed_spec_and_matching_base() {
        let changes = transition(
            WAITING,
            Event::RequestChanges { revision: CURRENT, has_feedback: true },
        ).unwrap();
        assert_eq!(changes.phase, Phase::ChangesRequested);
        assert_eq!(
            transition(changes, Event::Revise { revision: CURRENT, spec_changed: false }),
            None
        );
        assert_eq!(
            transition(changes, Event::Revise { revision: CURRENT, spec_changed: true }),
            Some(WAITING)
        );
    }
}
