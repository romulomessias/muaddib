use muaddib_workflow_policy::{transition, Event, Phase, Progress, RevisionMatch, State};
use std::io::{self, Read, Write};
use std::process::ExitCode;

fn progress(value: &str) -> Result<Progress, &'static str> {
    match value {
        "not_started" => Ok(Progress::NotStarted),
        "in_progress" => Ok(Progress::InProgress),
        "completed" => Ok(Progress::Completed),
        _ => Err("unknown progress"),
    }
}

fn flag(value: &str) -> Result<bool, &'static str> {
    match value {
        "0" => Ok(false),
        "1" => Ok(true),
        _ => Err("expected flag 0 or 1"),
    }
}

fn evaluate(line: &str) -> Result<String, &'static str> {
    let fields: Vec<_> = line.split_ascii_whitespace().collect();
    let ["v1", phase, current_progress, event, hash, version, feedback, changed] =
        fields.as_slice()
    else {
        return Err("expected v1 plus seven fields");
    };
    let phase = match *phase {
        "awaiting_approval" => Phase::AwaitingApproval,
        "changes_requested" => Phase::ChangesRequested,
        "approved" => Phase::Approved,
        _ => return Err("unknown phase"),
    };
    let state = State {
        phase,
        progress: progress(current_progress)?,
    };
    let revision = RevisionMatch {
        hash: flag(hash)?,
        version: flag(version)?,
    };
    let has_feedback = flag(feedback)?;
    let spec_changed = flag(changed)?;
    let event = match *event {
        "approve" => Event::Approve(revision),
        "request_changes" => Event::RequestChanges {
            revision,
            has_feedback,
        },
        "revise" => Event::Revise {
            revision,
            spec_changed,
        },
        "progress_not_started" => Event::Progress(Progress::NotStarted),
        "progress_in_progress" => Event::Progress(Progress::InProgress),
        "progress_completed" => Event::Progress(Progress::Completed),
        _ => return Err("unknown event"),
    };
    Ok(match transition(state, event) {
        Some(next) => format!("allow {} {}", next.phase.as_str(), next.progress.as_str()),
        None => "deny".to_owned(),
    })
}

fn run() -> Result<(), String> {
    let mut input = String::new();
    io::stdin().read_to_string(&mut input).map_err(|error| error.to_string())?;
    if input.is_empty() {
        return Err("expected at least one request".to_owned());
    }
    // Validate the entire batch before emitting results.
    let results: Result<Vec<_>, _> = input
        .lines()
        .enumerate()
        .map(|(index, line)| evaluate(line).map_err(|e| format!("line {}: {e}", index + 1)))
        .collect();
    let output = results?.join("\n") + "\n";
    io::stdout().write_all(output.as_bytes()).map_err(|error| error.to_string())
}

fn main() -> ExitCode {
    if let Err(error) = run() {
        eprintln!("{error}");
        ExitCode::FAILURE
    } else {
        ExitCode::SUCCESS
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn protocol_distinguishes_invalid_input_from_denied_transition() {
        assert_eq!(
            evaluate("v1 awaiting_approval not_started approve 1 1 0 0").unwrap(),
            "allow approved not_started"
        );
        assert_eq!(
            evaluate("v1 awaiting_approval not_started approve 1 0 0 0").unwrap(),
            "deny"
        );
        assert!(evaluate("v2 awaiting_approval not_started approve 1 1 0 0").is_err());
        assert!(evaluate("v1 awaiting_approval not_started approve 1 2 0 0").is_err());
    }
}
