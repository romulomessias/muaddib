mod common;
use common::*;
use serde_json::{json, Value};
use std::{
    fs,
    io::{BufRead, BufReader},
    process::{Command, Stdio},
    thread,
    time::Duration,
};

#[test]
fn lists_and_updates_existing_local_features_alongside_new_global_features() {
    let project = Project::new();
    let original = project.create("older", "Existing feature");
    assert!(!project.file(".muaddib").exists());
    let local_file = project.file(".muaddib/sessions/older.json");
    fs::create_dir_all(local_file.parent().unwrap()).unwrap();
    fs::rename(project.state_file("sessions/older.json"), &local_file).unwrap();

    project.create("newer", "New feature");
    assert!(project.state_file("sessions/newer.json").is_file());
    assert!(!project.file(".muaddib/sessions/newer.json").exists());
    let list = project.run("list", &[]).unwrap();
    assert_eq!(list[0]["featureId"], "newer");
    assert_eq!(list[1]["versionId"], original["versionId"]);
    assert_eq!(project.approve("older")["phase"], "approved");
    assert!(!project.state_file("sessions/older.json").exists());

    fs::copy(&local_file, project.state_file("sessions/older.json")).unwrap();
    fails(
        project.run("resume", &["older"]),
        "both global and project-local state",
    );
}

#[test]
fn same_named_projects_keep_separate_features_under_one_state_root() {
    let fixture = Project::new();
    for parent in ["first", "second"] {
        let project = fixture.file(&format!("{parent}/stade"));
        fs::create_dir_all(&project).unwrap();
        let input = fixture.file(&format!("{parent}/spec.json"));
        fs::write(&input, serde_json::to_vec(&spec(parent)).unwrap()).unwrap();
        reply(output(
            Command::new(CLI)
                .env("MUADDIB_STATE_DIR", fixture.state_root.path())
                .arg("record-spec")
                .arg(&project)
                .arg("same-id")
                .arg(input),
        ))
        .unwrap();
        assert!(!project.join(".muaddib").exists());
    }
    for parent in ["first", "second"] {
        let project = fixture.file(&format!("{parent}/stade"));
        let result = reply(output(
            Command::new(CLI)
                .env("MUADDIB_STATE_DIR", fixture.state_root.path())
                .arg("resume")
                .arg(project)
                .arg("same-id"),
        ))
        .unwrap();
        assert_eq!(result["spec"]["summary"], parent);
    }
    assert_eq!(fs::read_dir(fixture.state_root.path()).unwrap().count(), 2);
}

#[test]
fn cli_reports_next_action_across_lifecycle() {
    let p = Project::new();
    let original = p.create("task", "Original");
    assert_eq!(original["nextAction"], "await_user_decision");
    assert_eq!(p.status("task")["nextAction"], "await_user_decision");
    assert_eq!(
        p.run("list", &[]).unwrap()[0]["nextAction"],
        "await_user_decision"
    );
    let requested = p.decide("task", &original, Some("Clarify")).unwrap();
    assert_eq!(requested["nextAction"], "delegate_revision_to_architect");
    assert_eq!(
        p.status("task")["nextAction"],
        "delegate_revision_to_architect"
    );
    let revised = p.revise("task", &spec("Revised"), &requested).unwrap();
    assert_eq!(revised["nextAction"], "await_user_decision");
    assert_eq!(
        p.decide("task", &revised, None).unwrap()["nextAction"],
        "complete"
    );
    assert_eq!(p.status("task")["nextAction"], "complete");
    assert!(p
        .read_state_json("sessions/task.json")
        .get("nextAction")
        .is_none());
}

#[test]
fn records_valid_spec_and_preserves_it_across_commands() {
    let p = Project::new();
    fails(p.record("example", &json!({"summary":"Example"})), "");
    let initial = p.create("example", "Example");
    assert_eq!(initial["phase"], "awaiting_approval");
    fails(p.record("example", &spec("Overwrite")), "EEXIST");
    let approved = p.approve("example");
    assert_eq!(approved["phase"], "approved");
    assert_eq!(p.status("example")["phase"], "approved");
    fails(
        p.revise("example", &json!({"summary":"Invalid revision"}), &approved),
        "",
    );
    assert_eq!(p.status("example")["phase"], "approved");
    let revised = p.revise("example", &spec("Updated"), &approved).unwrap();
    assert_eq!(revised["phase"], "awaiting_approval");
    assert_eq!(revised["previousVersions"][0]["phase"], "approved");
    assert_eq!(p.approve("example")["phase"], "approved");
}

#[test]
fn rejects_decisions_for_old_presented_spec() {
    let p = Project::new();
    let old = p.create("task", "Original");
    let revised = p.revise("task", &spec("Revised"), &old).unwrap();
    for feedback in [None, Some("Clarify")] {
        fails(p.decide("task", &old, feedback), INVALID);
    }
    assert_eq!(p.status("task"), revised);
    assert_eq!(
        p.decide("task", &revised, Some("Clarify")).unwrap()["phase"],
        "changes_requested"
    );
}

#[test]
fn handles_changes_after_approval_and_stale_revisions() {
    let p = Project::new();
    let old = p.create("task", "Original");
    p.approve("task");
    let requested = p.decide("task", &old, Some("Clarify")).unwrap();
    assert_eq!(requested["phase"], "changes_requested");
    assert_eq!(requested["previousVersions"][0]["phase"], "approved");
    let newer = p.revise("task", &spec("Newer"), &old).unwrap();
    let approved = p.decide("task", &newer, None).unwrap();
    fails(p.revise("task", &spec("Stale"), &old), INVALID);
    assert_eq!(p.status("task"), approved);
    p.progress("task", "in_progress").unwrap();
    fails(p.decide("task", &newer, Some("Clarify again")), INVALID);
}

#[test]
fn rejects_old_version_even_when_content_reverts() {
    let p = Project::new();
    let first = p.create("task", "A");
    p.approve("task");
    let second = p.revise("task", &spec("B"), &first).unwrap();
    let reverted = p.revise("task", &spec("A"), &second).unwrap();
    assert_eq!(reverted["specHash"], first["specHash"]);
    assert_ne!(reverted["versionId"], first["versionId"]);
    for feedback in [None, Some("Clarify")] {
        fails(p.decide("task", &first, feedback), INVALID);
    }
    fails(p.revise("task", &spec("Stale"), &first), INVALID);
    assert_eq!(p.status("task"), reverted);
    assert_eq!(p.approve("task")["phase"], "approved");
}

#[test]
fn targeted_resume_distinguishes_absence_invalid_and_presentation() {
    let p = Project::new();
    assert!(p.run("resume", &["task"]).unwrap().is_null());
    fails(p.run("resume", &["../bad"]), "Invalid feature ID");
    fails(
        reply(output(
            Command::new(CLI)
                .arg("resume")
                .arg(p.file("missing"))
                .arg("task"),
        )),
        "Project must be an existing directory",
    );
    let original = p.create("task", "Original");
    assert_eq!(
        original["presentation"],
        json!({"specification":"completed","approval":"active","activeStage":"approval","implementation":"not_started","feedback":""})
    );
    assert_eq!(p.run("resume", &["task"]).unwrap(), original);
    let requested = p.decide("task", &original, Some("Clarify")).unwrap();
    assert_eq!(
        requested["presentation"],
        json!({"specification":"pending","approval":"pending","activeStage":null,"implementation":"not_started","feedback":"Clarify"})
    );
    assert_eq!(p.run("resume", &["task"]).unwrap(), requested);
    fails(p.decide("task", &original, None), INVALID);
    let path = "sessions/task.json";
    let mut saved = p.read_state_json(path);
    assert!(saved.get("presentation").is_none());
    saved["spec"]["summary"] = json!("tampered");
    p.write_state_json(path, &saved);
    fails(p.run("resume", &["task"]), "spec changed");
    p.write_state(path, "{");
    fails(p.run("resume", &["task"]), "");
}

#[test]
fn decisions_survive_reload_and_protect_saved_spec() {
    let p = Project::new();
    let original = p.create("task", "Add a task");
    fails(p.record("task", &spec("Overwrite")), "EEXIST");
    for feedback in ["", "  "] {
        fails(p.decide("task", &original, Some(feedback)), INVALID);
        assert_eq!(p.status("task"), original);
    }
    let approved = p.approve("task");
    assert_eq!(p.status("task")["phase"], "approved");
    fails(p.decide("task", &approved, None), INVALID);
    let path = "sessions/task.json";
    let mut value = p.read_state_json(path);
    value["spec"]["summary"] = json!("Altered");
    p.write_state_json(path, &value);
    fails(p.run("status", &["task"]), "spec changed");
}

#[test]
fn records_valid_change_request() {
    let p = Project::new();
    let value = p.create("task", "Add a task");
    p.decide("task", &value, Some("Clarify the plan")).unwrap();
    let saved = p.status("task");
    assert_eq!(saved["phase"], "changes_requested");
    assert_eq!(saved["feedback"], "Clarify the plan");
}

#[test]
fn independent_features_approvals_and_progress() {
    let p = Project::new();
    let first = p.create("first", "First");
    let second = p.create("second", "Second");
    fails(p.record("../escape", &spec("Escape")), "Invalid feature ID");
    fails(p.progress("first", "in_progress"), INVALID);
    p.decide("first", &first, None).unwrap();
    p.decide("second", &second, Some("Clarify")).unwrap();
    p.progress("first", "in_progress").unwrap();
    let sessions = p.run("list", &[]).unwrap();
    let states: Vec<_> = sessions
        .as_array()
        .unwrap()
        .iter()
        .map(|s| json!([s["featureId"], s["phase"], s["implementationProgress"]]))
        .collect();
    assert_eq!(
        states,
        vec![
            json!(["first", "approved", "in_progress"]),
            json!(["second", "changes_requested", "not_started"])
        ]
    );
}

#[test]
fn revisions_preserve_decisions_and_require_approval() {
    let p = Project::new();
    let initial = p.create("task", "Original");
    let requested = p.decide("task", &initial, Some("Clarify")).unwrap();
    fails(p.revise("task", &spec("Original"), &requested), INVALID);
    let revised = p.revise("task", &spec("Revised"), &requested).unwrap();
    assert_eq!(revised["phase"], "awaiting_approval");
    assert_eq!(revised["feedback"], "");
    assert_eq!(revised["previousVersions"][0]["feedback"], "Clarify");
    assert_eq!(revised["previousVersions"][0]["spec"], spec("Original"));
    fails(p.progress("task", "in_progress"), INVALID);
    let approved = p.approve("task");
    let newer = p.revise("task", &spec("Revised again"), &approved).unwrap();
    assert_eq!(newer["previousVersions"][1]["phase"], "approved");
    assert_eq!(newer["phase"], "awaiting_approval");
    p.approve("task");
    let started = p.progress("task", "in_progress").unwrap();
    fails(p.revise("task", &spec("Too late"), &started), INVALID);
    assert_eq!(p.status("task")["spec"]["summary"], "Revised again");
}

#[test]
fn concurrent_creation_preserves_one_complete_session() {
    let p = Project::new();
    let results = thread::scope(|scope| {
        let first = scope.spawn(|| p.record("task", &spec("First")));
        let second = scope.spawn(|| p.record("task", &spec("Second")));
        [first.join().unwrap(), second.join().unwrap()]
    });
    assert_eq!(results.iter().filter(|r| r.is_ok()).count(), 1);
    assert!(results
        .iter()
        .find_map(|r| r.as_ref().err())
        .unwrap()
        .contains("EEXIST"));
    assert!(["First", "Second"].contains(&string(&p.status("task")["spec"]["summary"])));
    let files: Vec<_> = fs::read_dir(p.state_file("sessions"))
        .unwrap()
        .map(|e| e.unwrap().file_name())
        .collect();
    assert_eq!(files, vec![std::ffi::OsString::from("task.json")]);
}

#[test]
fn legacy_progress_cannot_reset_complete_or_reopen() {
    let p = Project::new();
    p.create("task", "Original");
    p.progress("task", "not_started").unwrap();
    p.approve("task");
    p.progress("task", "in_progress").unwrap();
    p.progress("task", "in_progress").unwrap();
    fails(p.progress("task", "not_started"), INVALID);
    fails(
        p.revise("task", &spec("Changed"), &p.status("task")),
        INVALID,
    );
    fails(p.progress("task", "completed"), INVALID);
    assert_eq!(p.status("task")["implementationProgress"], "in_progress");
    p.create("direct", "Other");
    p.approve("direct");
    fails(p.progress("direct", "completed"), INVALID);
    let mut legacy = p.read_state_json("sessions/direct.json");
    legacy["implementationProgress"] = json!("completed");
    p.write_state_json("sessions/direct.json", &legacy);
    assert_eq!(
        p.status("direct")["implementationStatus"]["completion"],
        "legacy_unverified"
    );
    fails(p.progress("direct", "in_progress"), INVALID);
}

#[test]
#[ignore = "subprocess fixture; launched only by killed_updater_releases_lock"]
fn lock_holder_process() {
    let path = std::env::var_os("MUADDIB_TEST_LOCK").expect("lock fixture path");
    let conn = rusqlite::Connection::open(path).unwrap();
    conn.execute_batch("PRAGMA busy_timeout=0; BEGIN IMMEDIATE")
        .unwrap();
    println!("LOCKED");
    std::io::Write::flush(&mut std::io::stdout()).unwrap();
    loop {
        thread::sleep(Duration::from_secs(1));
    }
}

#[test]
fn killed_updater_releases_lock_preserves_json_and_allows_retry() {
    let p = Project::new();
    let before = p.create("task", "Original");
    let mut holder = Command::new(std::env::current_exe().unwrap())
        .args(["--exact", "lock_holder_process", "--ignored", "--nocapture"])
        .env(
            "MUADDIB_TEST_LOCK",
            p.state_file("sessions/task.json.lock.sqlite"),
        )
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    struct Guard(std::process::Child);
    impl Drop for Guard {
        fn drop(&mut self) {
            let _ = self.0.kill();
            let _ = self.0.wait();
        }
    }
    let stdout = holder.stdout.take().unwrap();
    let mut holder = Guard(holder);
    let (send, recv) = std::sync::mpsc::channel();
    thread::spawn(move || {
        for line in BufReader::new(stdout).lines().map_while(Result::ok) {
            if line.trim() == "LOCKED" || line.trim_end().ends_with("... LOCKED") {
                let _ = send.send(());
                break;
            }
        }
    });
    recv.recv_timeout(Duration::from_secs(10))
        .expect("lock fixture did not acquire lock");
    fails(p.decide("task", &before, None), "Session is being updated");
    assert_eq!(p.run("list", &[]).unwrap(), json!([before]));
    holder.0.kill().unwrap();
    holder.0.wait().unwrap();
    assert_eq!(p.read_state_json("sessions/task.json"), persisted(&before));
    assert_eq!(p.approve("task")["phase"], "approved");
    assert_eq!(p.run("list", &[]).unwrap()[0]["featureId"], "task");
}

#[test]
fn concurrent_updates_fail_without_losing_state() {
    let p = Project::new();
    let base = p.create("task", "Original");
    let results = thread::scope(|scope| {
        let first = scope.spawn(|| p.decide("task", &base, None));
        let second = scope.spawn(|| p.decide("task", &base, None));
        [first.join().unwrap(), second.join().unwrap()]
    });
    assert_eq!(results.iter().filter(|r| r.is_ok()).count(), 1);
    let error = results.iter().find_map(|r| r.as_ref().err()).unwrap();
    assert!(
        error.contains("Session is being updated") || error.contains(INVALID),
        "{error}"
    );
    assert_eq!(p.status("task")["phase"], "approved");
}

#[test]
fn decisions_reject_stale_and_missing_tokens() {
    let p = Project::new();
    let first = p.create("task", "Original");
    let revised = p.revise("task", &spec("Revised"), &first).unwrap();
    for feedback in [None, Some("Clarify")] {
        fails(p.decide("task", &first, feedback), INVALID);
        assert_eq!(p.status("task"), revised);
    }
    fails(p.run("approve", &["task"]), "Usage:");
    assert_eq!(
        p.decide("task", &revised, Some("Clarify")).unwrap()["phase"],
        "changes_requested"
    );
}

#[test]
fn approved_spec_accepts_requests_only_before_implementation() {
    let p = Project::new();
    p.create("task", "Original");
    let approved = p.approve("task");
    let requested = p.decide("task", &approved, Some("Clarify")).unwrap();
    assert_eq!(requested["phase"], "changes_requested");
    assert_eq!(requested["feedback"], "Clarify");
    assert_eq!(requested["previousVersions"][0]["phase"], "approved");
    assert_eq!(
        requested["previousVersions"][0]["specHash"],
        approved["specHash"]
    );
    fails(p.progress("task", "in_progress"), INVALID);
    let revised = p.revise("task", &spec("Revised"), &approved).unwrap();
    assert_eq!(revised["phase"], "awaiting_approval");
    assert_eq!(revised["previousVersions"][0]["phase"], "approved");
    assert_eq!(revised["previousVersions"][1]["phase"], "changes_requested");
    p.approve("task");
    let started = p.progress("task", "in_progress").unwrap();
    fails(p.decide("task", &started, Some("Revise")), INVALID);
    assert_eq!(p.status("task"), started);
}

#[test]
fn stale_architect_revisions_cannot_replace_newer_approved_spec() {
    let p = Project::new();
    let old = p.create("task", "Original");
    p.revise("task", &spec("Newer"), &old).unwrap();
    let approved = p.approve("task");
    fails(p.revise("task", &spec("Stale"), &old), INVALID);
    assert_eq!(p.status("task"), approved);
}

#[test]
fn reverted_content_is_new_version_rejecting_old_decisions_and_revisions() {
    let p = Project::new();
    let first = p.create("task", "A");
    p.approve("task");
    let second = p.revise("task", &spec("B"), &first).unwrap();
    let reverted = p.revise("task", &spec("A"), &second).unwrap();
    assert_eq!(reverted["specHash"], first["specHash"]);
    assert_ne!(reverted["versionId"], first["versionId"]);
    for feedback in [None, Some("Clarify")] {
        fails(p.decide("task", &first, feedback), INVALID);
        assert_eq!(p.status("task"), reverted);
    }
    fails(p.revise("task", &spec("Stale"), &first), INVALID);
    assert_eq!(p.status("task"), reverted);
    assert_eq!(p.approve("task")["phase"], "approved");
}

#[test]
fn missing_version_is_rejected_without_changing_file() {
    let p = Project::new();
    p.create("task", "Existing");
    let path = "sessions/task.json";
    let mut invalid = p.read_state_json(path);
    invalid.as_object_mut().unwrap().remove("versionId");
    let bytes = serde_json::to_vec(&invalid).unwrap();
    p.write_state(path, &bytes);
    fails(p.run("status", &["task"]), "");
    fails(
        p.run(
            "approve",
            &["task", string(&invalid["specHash"]), "missing"],
        ),
        "",
    );
    assert_eq!(fs::read(p.state_file(path)).unwrap(), bytes);
}

#[test]
fn mutation_returns_its_committed_snapshot() {
    let p = Project::new();
    let created = p.create("task", "Original");
    let approved = p.decide("task", &created, None).unwrap();
    let progressed = p.progress("task", "in_progress").unwrap();
    assert_eq!(approved["implementationProgress"], "not_started");
    assert_eq!(progressed["implementationProgress"], "in_progress");
    assert_eq!(p.status("task"), progressed);
}

#[test]
fn resumes_legacy_json_and_approves_without_rewriting_on_read() {
    let p = Project::new();
    let path = ".muaddib/sessions/legacy.json";
    // Frozen previous JavaScript JSON.stringify hashes, not computed by the new implementation.
    let fixture:Value=serde_json::from_str(r#"{"featureId":"legacy","phase":"awaiting_approval","implementationProgress":"not_started","spec":{"summary":"Ação — ✓","details":{"2":1e-7,"10":0,"a":1e+21},"values":[true,null,3.14]},"specHash":"dfcdce95a1c86c46ba9a9ef3e69faebf10a433cd7e09fc0b8034d34b39b43129","versionId":"883ddbef-2c0e-4ce5-8c2a-6fbcba9d7ceb","feedback":"","previousVersions":[{"phase":"changes_requested","spec":{"summary":"Older"},"specHash":"96093ccf692636d8b51e33eea3bd1d22eb124a705b6fd9194eb710017f6cca88","versionId":"04bfaebd-aea6-4fb3-af77-9ea42aa43efa","feedback":"Clarify"}]}"#).unwrap();
    let bytes = serde_json::to_vec_pretty(&fixture).unwrap();
    p.write(path, &bytes);
    let resumed = p.run("resume", &["legacy"]).unwrap();
    assert_eq!(resumed["nextAction"], "await_user_decision");
    assert_eq!(resumed["presentation"]["activeStage"], "approval");
    assert_eq!(persisted(&resumed), fixture);
    assert_eq!(fs::read(p.file(path)).unwrap(), bytes);
    let mut invalid = fixture.clone();
    invalid["versionId"] = json!("883ddbef-2c0e-0ce5-cc2a-6fbcba9d7ceb");
    p.write_json(path, &invalid);
    fails(p.run("resume", &["legacy"]), "Invalid UUID");
    p.write(path, &bytes);
    let approved = p.decide("legacy", &fixture, None).unwrap();
    for field in ["specHash", "versionId", "previousVersions", "spec"] {
        assert_eq!(approved[field], fixture[field]);
    }
    assert_eq!(p.status("legacy")["phase"], "approved");
}

#[test]
fn managed_restart_preserves_predecessor_and_requires_fresh_approval() {
    let p = Project::new();
    let path = "sessions/task.json";
    let git = |args: &[&str]| {
        success(
            Command::new("git")
                .current_dir(p.path())
                .args([
                    "-c",
                    "user.name=Fixture",
                    "-c",
                    "user.email=fixture@example.test",
                    "-c",
                    "commit.gpgSign=false",
                ])
                .args(args),
        )
        .trim()
        .to_owned()
    };
    git(&["init", "-q"]);
    git(&["commit", "--allow-empty", "-qm", "base"]);
    let base = git(&["rev-parse", "HEAD"]);
    p.create("task", "Original");
    let original = p.approve("task");
    let command = |checkpoint: &Value, command: Value| {
        p.input(
            "implementation",
            "task",
            &json!({
                "opId":uuid::Uuid::new_v4().to_string(),"expectedCheckpoint":checkpoint,
                "event":{"type":"managed","command":command}
            }),
            &[],
        )
    };
    let started = command(&Value::Null, json!({
        "type":"begin","baseCommit":base,"worktree":p.path(),"pullRequest":"https://example.test/pull/1",
        "specHash":original["specHash"],"versionId":original["versionId"],
        "designNotApplicable":"CLI only","policy":{"confirmedBy":"owner","checks":{"test":"cargo test"},"evaluations":{}}
    })).unwrap();
    fails(
        p.decide("task", &original, Some("Revise architecture")),
        INVALID,
    );
    let spec_path = p.file("successor.json");
    p.write(
        "successor.json",
        serde_json::to_vec(&spec("Revised architecture")).unwrap(),
    );
    let successor = || {
        p.run(
            "record-spec",
            &["task-v2", spec_path.to_str().unwrap(), "task"],
        )
    };
    fails(successor(), "no restart authorization");

    let previous = fs::read(p.state_file(path)).unwrap();
    let mut drift: Value = serde_json::from_slice(&previous).unwrap();
    drift["versionId"] = json!(uuid::Uuid::new_v4().to_string());
    p.write_state(path, serde_json::to_vec(&drift).unwrap());
    let status = p.status("task");
    assert_eq!(status["implementationStatus"]["nextAction"], "blocked");
    assert_eq!(
        status["implementationStatus"]["managed"]["bindingError"],
        "The approved specification changed."
    );
    p.write_state(path, previous);

    let interrupted = command(&started["implementationStatus"]["checkpoint"], json!({
        "type":"interrupt","dispatchId":started["implementationStatus"]["managed"]["dispatch"]["dispatchId"],
        "reason":"Architecture requires a new specification."
    })).unwrap();
    let authorized = command(&interrupted["implementationStatus"]["checkpoint"], json!({
        "type":"authorize_restart","successor":"task-v2","authorizedBy":"owner","reason":"Revise the approved architecture."
    })).unwrap();
    assert_eq!(
        authorized["implementationStatus"]["nextAction"],
        "restart_authorized"
    );
    let restarted = successor().unwrap();
    assert_eq!(restarted["phase"], "awaiting_approval");
    assert_eq!(restarted["restartedFrom"]["predecessor"], "task");
    assert_eq!(
        restarted["restartedFrom"]["association"]["worktree"],
        json!(p.path())
    );
    assert_eq!(
        restarted["restartedFrom"]["association"]["pullRequest"],
        "https://example.test/pull/1"
    );
    assert_eq!(p.status("task"), authorized);
    fails(p.decide("task-v2", &original, None), INVALID);
    p.decide("task-v2", &restarted, None).unwrap();
    fails(successor(), "EEXIST");
}
