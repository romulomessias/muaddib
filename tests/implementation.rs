mod common;

use common::{digest, fails, output, reply, string, success, Design, Project, Reply, INVALID};
use serde_json::{json, Value};
use std::{fs, process::Command};
use uuid::Uuid;

const ID: &str = "feature";
const SESSION: &str = ".muaddib/sessions/feature.json";

struct Fixture {
    project: Project,
    spec: Value,
    base: String,
    candidate: String,
}

impl Fixture {
    fn new() -> Self {
        let project = Project::new();
        git(&project, &["init", "-q"]);
        project.write("app.txt", "first\noriginal\nlast\n");
        project.write("support.txt", "unchanged\n");
        project.write("old.txt", "renamed\n");
        project.write("asset.bin", [0, 1]);
        git(&project, &["add", "."]);
        git(&project, &["commit", "-qm", "base"]);
        let base = git(&project, &["rev-parse", "HEAD"]);
        project.write("app.txt", "first\nreplacement\nlast\n");
        project.write("asset.bin", [0, 2]);
        git(&project, &["mv", "old.txt", "new.txt"]);
        git(&project, &["add", "."]);
        git(&project, &["commit", "-qm", "candidate"]);
        let candidate = git(&project, &["rev-parse", "HEAD"]);
        project.create(ID, "Implement the feature");
        let spec = project.approve(ID);
        Self {
            project,
            spec,
            base,
            candidate,
        }
    }

    fn status(&self) -> Value {
        self.project.status(ID)
    }

    fn start(&self) -> Value {
        json!({
            "type":"start", "baseCommit":self.base, "candidateCommit":self.candidate,
            "specHash":self.spec["specHash"], "versionId":self.spec["versionId"],
            "designNotApplicable":"Backend-only feature",
            "policy":{"confirmedBy":"owner","checks":{"tests":"cargo test"},"evaluations":{"acceptance":"Project acceptance"}}
        })
    }

    fn envelope(&self, event: Value) -> Value {
        json!({"opId":Uuid::new_v4().to_string(),"expectedCheckpoint":self.status()["implementationStatus"]["checkpoint"],"event":event})
    }

    fn send(&self, envelope: &Value) -> Reply {
        self.project.input("implementation", ID, envelope, &[])
    }

    fn event(&self, mut event: Value) -> Reply {
        if event["type"] != "start" {
            event["attemptId"] = self.status()["implementationStatus"]["attemptId"].clone();
        }
        self.send(&self.envelope(event))
    }

    fn attempt(&self) -> Value {
        self.status()["implementationStatus"].clone()
    }

    fn verification(&self) -> Value {
        let artifact = json!({"content":"fixture verification output","digest": digest("fixture verification output")});
        let evidence = json!([{"type":"artifact","artifactId":"verifications"}]);
        json!({
            "type":"attach",
            "artifacts":{"verifications":artifact},
            "runs":{"verifier":{"role":"verifier","harness":"codex","harnessVersion":"1","adapterVersion":"1","controls":{}}},
            "checks":{"tests":{"verification":"cargo test","runId":"verifier","status":"passed","result":"exit 0","evidence":evidence}},
            "evaluations":{"acceptance":{"criterion":"Project acceptance","runId":"verifier","status":"passed","rationale":"Matches criteria","evidence":evidence}}
        })
    }

    fn review(&self, findings: Value, resolutions: Value) -> Value {
        let evidence = json!([{"type":"artifact","artifactId":"verifications"}]);
        let mut controls = serde_json::Map::new();
        for (key, scope) in [
            ("context", "independent"),
            ("write", "disabled"),
            ("shell", "read_only"),
            ("network", "disabled"),
            ("connectors", "disabled"),
        ] {
            controls.insert(key.into(), json!({"requested":scope,"effective":"enforced","scope":scope,"mechanism":"fixture runtime","source":"native","evidence":evidence[0],"limitations":[]}));
        }
        let general = json!({
            "runId":"reviewer","status":"completed","summary":"Review completed",
            "checkSnapshotId":self.attempt()["checkSnapshotId"],
            "evidence":evidence,"skills":[],"findings":findings,"resolutions":resolutions
        });
        let mut engineering = general.clone();
        engineering["skills"] = json!(["software-design"]);
        engineering["findings"] = json!([]);
        engineering["resolutions"] = json!([]);
        let mut project = engineering.clone();
        project["status"] = json!("waived");
        project["discovery"] =
            json!({"status":"completed","sources":[".agents/skills"],"applicable":[]});
        project["skills"] = json!([]);
        project["waiverReason"] = json!("No applicable project skills.");
        json!({
            "type":"attach",
            "runs":{"reviewer":{"role":"reviewer","harness":"fixture","harnessVersion":"1","adapterVersion":"1","nativeId":"review","controls":controls}},
            "stages":{"general":general,"engineering":engineering,"project_skills":project}
        })
    }

    fn decide(&self, decision: Value) -> Reply {
        self.event(
            json!({"type":"decide","snapshotId":self.attempt()["snapshotId"],"decision":decision}),
        )
    }

    fn complete(&self) -> Reply {
        self.event(json!({"type":"complete","snapshotId":self.attempt()["snapshotId"]}))
    }

    fn retry(&self) {
        let mut start = self.start();
        start.as_object_mut().unwrap().remove("policy");
        self.event(start).unwrap();
    }
}

fn git(project: &Project, args: &[&str]) -> String {
    let mut command = Command::new("git");
    command
        .current_dir(project.path())
        .args([
            "-c",
            "user.name=Fixture",
            "-c",
            "user.email=fixture@example.test",
            "-c",
            "commit.gpgSign=false",
        ])
        .args(args);
    success(&mut command).trim().to_owned()
}

fn finding(id: &str, severity: &str, location: Value, attribution: &str) -> Value {
    json!({
        "findingId":id,"category":"behavior","severity":severity,"title":id,"impact":"Affects the scenario",
        "location":location,"attribution":attribution,"changeRationale":"Candidate changes the calling behavior.",
        "evidence":[{"type":"artifact","artifactId":"verifications"}]
    })
}

fn location(side: &str, path: &str, line: usize) -> Value {
    json!({"side":side,"path":path,"lines":{"start":line,"end":line}})
}

fn approve() -> Value {
    json!({"type":"approve","approver":"owner"})
}

#[test]
fn normal_completion_and_failed_retry_cannot_reuse_approval() {
    let f = Fixture::new();
    fails(f.project.progress(ID, "completed"), INVALID);
    f.event(f.start()).unwrap();
    f.event(f.verification()).unwrap();
    f.event(f.review(json!([]), json!([]))).unwrap();
    f.event(json!({"type":"seal"})).unwrap();
    fails(f.complete(), "approval is required");
    let before = f.attempt();
    f.decide(approve()).unwrap();
    assert_eq!(
        f.complete().unwrap()["implementationStatus"]["completion"],
        "completed"
    );
    assert_eq!(f.project.run("resume", &[ID]).unwrap(), f.status());
    assert_eq!(f.project.run("list", &[]).unwrap()[0], f.status());
    f.retry();
    let mut check = f.verification();
    check["checks"]["tests"]["status"] = json!("failed");
    f.event(check).unwrap();
    f.event(json!({"type":"seal"})).unwrap();
    fails(
        f.event(json!({"type":"complete","snapshotId":before["snapshotId"]})),
        "stale",
    );
    fails(f.decide(approve()), "Implementation is blocked");
    assert_eq!(
        f.status()["implementation"]["attempts"][0]["completion"],
        "completed"
    );
}

#[test]
fn validates_inputs_and_blocks_review_when_checks_arrive_later() {
    let f = Fixture::new();
    let mut start = f.start();
    start["versionId"] = json!(Uuid::new_v4().to_string());
    fails(f.event(start), "specification changed");
    let mut start = f.start();
    start["baseCommit"] = json!(&f.base[..8]);
    fails(f.event(start), "full lowercase Git commit");
    f.event(f.start()).unwrap();
    let mut wrong = f.verification();
    wrong["checks"]["tests"]["verification"] = json!("true");
    let bytes = fs::read(f.project.file(SESSION)).unwrap();
    fails(f.event(wrong), "approved verification");
    assert_eq!(fs::read(f.project.file(SESSION)).unwrap(), bytes);
    f.event(f.verification()).unwrap();
    let mut wrong = f.review(json!([]), json!([]));
    wrong["stages"]["project_skills"]["discovery"]["status"] = json!("incomplete");
    fails(f.event(wrong), "successful project skill discovery");
    let mut wrong = f.review(json!([]), json!([]));
    wrong["runs"]["reviewer"]["controls"]["shell"]["source"] = json!("prompt");
    fails(f.event(wrong), "Prompt instructions");
    f.event(f.review(json!([]), json!([]))).unwrap();
    f.event(json!({"type":"attach","checks":{"extra":{"verification":"extra","runId":"verifier","status":"incomplete","evidence":[]}}})).unwrap();
    f.event(json!({"type":"seal"})).unwrap();
    fails(f.decide(approve()), "general");
}

#[test]
fn small_change_and_emergency_are_explicit_and_preserve_failures() {
    let f = Fixture::new();
    f.event(f.start()).unwrap();
    let mut results = f.verification();
    results["checks"]["tests"]["status"] = json!("failed");
    f.event(results).unwrap();
    f.event(f.review(json!([]), json!([]))).unwrap();
    f.event(json!({"type":"seal"})).unwrap();
    let decision = json!({"type":"exception","approver":"owner","reason":"One-line fix","kind":"small_change","waivers":[{"type":"check","id":"tests"}]});
    f.decide(decision.clone()).unwrap();
    let completed = f.complete().unwrap();
    assert_eq!(
        completed["implementationStatus"]["completion"],
        "completed_by_exception"
    );
    assert_eq!(
        completed["implementation"]["attempts"][0]["checks"]["tests"]["status"],
        "failed"
    );

    f.retry();
    f.event(f.verification()).unwrap();
    f.event(f.review(
        json!([finding(
            "risk",
            "critical",
            location("candidate", "app.txt", 2),
            "changed"
        )]),
        json!([]),
    ))
    .unwrap();
    f.event(json!({"type":"seal"})).unwrap();
    let mut decision = decision;
    decision["waivers"] = json!([{"type":"finding","id":"risk"}]);
    fails(f.decide(decision.clone()), "only be waived in an emergency");
    decision["kind"] = json!("emergency");
    decision["reason"] = json!("Restore service");
    f.decide(decision).unwrap();
    let completed = f.complete().unwrap();
    assert_eq!(
        completed["implementationStatus"]["completion"],
        "completed_by_exception"
    );
    assert_eq!(
        completed["implementationStatus"]["blockers"],
        json!([{"type":"finding","id":"risk"}])
    );
}

#[test]
fn locates_and_orders_findings_and_requires_explicit_resolution() {
    let f = Fixture::new();
    f.event(f.start()).unwrap();
    f.event(f.verification()).unwrap();
    let mut risk = finding(
        "risk",
        "high",
        location("candidate", "support.txt", 1),
        "unchanged",
    );
    risk["suggestedFix"] = json!("Preserve the caller behavior.");
    let values = json!([
        finding("removed", "low", location("base", "app.txt", 2), "changed"),
        finding(
            "retained",
            "medium",
            location("candidate", "app.txt", 1),
            "context"
        ),
        finding(
            "inserted",
            "low",
            location("candidate", "app.txt", 2),
            "changed"
        ),
        finding(
            "rename",
            "low",
            location("candidate", "new.txt", 1),
            "changed"
        ),
        finding(
            "asset",
            "low",
            json!({"side":"candidate","path":"asset.bin"}),
            "changed"
        ),
        finding("outside", "info", Value::Null, "outside_code"),
        risk
    ]);
    for path in ["../app.txt", "missing.txt", "app.txt"] {
        let invalid = json!([finding(
            "bad",
            "high",
            location("candidate", path, 99),
            "changed"
        )]);
        assert!(f.event(f.review(invalid, json!([]))).is_err());
    }
    let mut review = f.review(values, json!([]));
    let mut duplicate = risk.clone();
    duplicate["findingId"] = json!("risk-engineering");
    review["stages"]["engineering"]["findings"] = json!([duplicate]);
    f.event(review).unwrap();
    assert_eq!(f.attempt()["findings"][0]["finding"]["findingId"], "risk");
    assert_eq!(
        f.attempt()["findings"][0]["origins"]
            .as_array()
            .unwrap()
            .len(),
        2
    );
    f.event(json!({"type":"seal"})).unwrap();
    fails(f.decide(approve()), "risk");

    f.retry();
    f.event(f.verification()).unwrap();
    f.event(f.review(json!([]), json!([]))).unwrap();
    f.event(json!({"type":"seal"})).unwrap();
    fails(f.decide(approve()), "risk");

    f.retry();
    f.event(f.verification()).unwrap();
    let resolution = json!({"findingId":"risk","rationale":"Reproduced and verified the fix","fixReference":"correction","evidence":[{"type":"code","location":location("candidate","app.txt",2)}]});
    let mut review = f.review(json!([]), json!([resolution]));
    let mut other = resolution;
    other["findingId"] = json!("risk-engineering");
    review["stages"]["engineering"]["resolutions"] = json!([other]);
    f.event(review).unwrap();
    f.event(json!({"type":"seal"})).unwrap();
    f.decide(approve()).unwrap();
    f.complete().unwrap();
}

#[test]
fn builder_correction_links_finding_and_verifies_the_exact_candidate() {
    let f = Fixture::new();
    let project = &f.project;
    project.write(
        "AGENTS.md",
        "Use the existing support.txt text for the application message.",
    );
    git(project, &["add", "AGENTS.md"]);
    git(project, &["commit", "-qm", "document the convention"]);

    let mut start = f.start();
    start["candidateCommit"] = json!(git(project, &["rev-parse", "HEAD"]));
    let command = "cmp app.txt support.txt";
    start["policy"]["checks"]["tests"] = json!(command);
    f.event(start.clone()).unwrap();

    let mut verification = f.verification();
    verification["runs"]["verifier"]["role"] = json!("builder");
    verification["runs"]["verifier"]["harness"] = json!("fixture-builder");
    verification["checks"]["tests"]["verification"] = json!(command);
    for status in ["failed", "incomplete"] {
        let mut result = verification.clone();
        result["checks"]["tests"]["status"] = json!(status);
        result["checks"]["tests"]["result"] = if status == "failed" {
            json!("exit 1: app.txt differs from support.txt")
        } else {
            json!("checkout unavailable")
        };
        f.event(result).unwrap();
        f.event(json!({"type":"seal"})).unwrap();
        fails(f.decide(approve()), "Implementation is blocked");
        start.as_object_mut().unwrap().remove("policy");
        f.event(start.clone()).unwrap();
    }

    f.event(verification.clone()).unwrap();
    let risk = finding(
        "reuse",
        "high",
        location("candidate", "app.txt", 2),
        "changed",
    );
    f.event(f.review(json!([risk]), json!([]))).unwrap();
    f.event(json!({"type":"seal"})).unwrap();
    let original = f.attempt();

    project.write("app.txt", fs::read(project.file("support.txt")).unwrap());
    git(project, &["add", "app.txt"]);
    git(project, &["commit", "-qm", "reuse the project message"]);
    let candidate = git(project, &["rev-parse", "HEAD"]);
    let checkout = Project::new();
    git(
        project,
        &[
            "worktree",
            "add",
            "--detach",
            checkout.path().to_str().unwrap(),
            &candidate,
        ],
    );
    project.write("app.txt", "unrelated work in the main checkout");
    success(
        Command::new("cmp")
            .args(["app.txt", "support.txt"])
            .current_dir(checkout.path()),
    );
    git(
        project,
        &["worktree", "remove", checkout.path().to_str().unwrap()],
    );

    start["candidateCommit"] = json!(candidate);
    f.event(start).unwrap();
    let link = json!({
        "source": {
            "stageId":"general", "findingId":"reuse", "baseCommit":f.base,
            "candidateCommit":original["candidateCommit"], "attemptId":original["attemptId"],
            "snapshotId":original["snapshotId"]
        },
        "candidateCommit": candidate,
        "attemptId": f.attempt()["attemptId"],
        "convention": "AGENTS.md",
        "fix": "app.txt reuses support.txt",
        "check": command
    })
    .to_string();
    verification["artifacts"]["correction"] = json!({"content":link,"digest":digest(&link)});
    verification["checks"]["tests"]["evidence"] =
        json!([{"type":"artifact","artifactId":"correction"}]);
    let recorded = f.event(verification).unwrap();
    assert_eq!(
        recorded["implementation"]["attempts"]
            .as_array()
            .unwrap()
            .last()
            .unwrap()["runs"]["verifier"]["harness"],
        "fixture-builder"
    );
    assert_eq!(
        recorded["implementation"]["attempts"]
            .as_array()
            .unwrap()
            .last()
            .unwrap()["artifacts"]["correction"]["content"],
        link
    );
    assert!(f.attempt()["blockers"]
        .as_array()
        .unwrap()
        .contains(&json!({"type":"finding","id":"reuse"})));

    let resolution = json!({
        "findingId":"reuse", "rationale":"Verified the candidate against the project's convention",
        "fixReference":candidate, "evidence":[{"type":"artifact","artifactId":"correction"}]
    });
    f.event(f.review(json!([]), json!([resolution]))).unwrap();
    f.event(json!({"type":"seal"})).unwrap();
    f.decide(approve()).unwrap();
}

#[test]
fn replay_and_concurrent_writers_preserve_a_single_snapshot() {
    let f = Fixture::new();
    let start = f.envelope(f.start());
    let first = f.send(&start).unwrap();
    let original = fs::read(f.project.file(SESSION)).unwrap();
    assert_eq!(f.send(&start).unwrap(), first);
    assert_eq!(fs::read(f.project.file(SESSION)).unwrap(), original);
    let mut other = start;
    other["event"]["designNotApplicable"] = json!("different content");
    fails(f.send(&other), "different content");

    let seal = json!({"type":"seal","attemptId":f.attempt()["attemptId"]});
    let file1 = f.project.file("first.json");
    let file2 = f.project.file("second.json");
    fs::write(
        &file1,
        serde_json::to_vec(&f.envelope(seal.clone())).unwrap(),
    )
    .unwrap();
    fs::write(&file2, serde_json::to_vec(&f.envelope(seal)).unwrap()).unwrap();
    let a = f
        .project
        .command("implementation", &[ID, string(&json!(file1))])
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .spawn()
        .unwrap();
    let b = reply(output(
        &mut f
            .project
            .command("implementation", &[ID, string(&json!(file2))]),
    ));
    let a = reply(a.wait_with_output().unwrap());
    assert_ne!(a.is_ok(), b.is_ok());
    assert_eq!(
        f.status()["implementation"]["attempts"]
            .as_array()
            .unwrap()
            .len(),
        1
    );
    assert!(f.attempt()["snapshotId"].is_string());
}

#[test]
fn approved_design_must_still_match_for_emergency_completion() {
    let f = Fixture::new();
    let mut design = Design::start(&f.project, ID, Some("pen"));
    let path = "artifact.pen";
    f.project.write(path, "design");
    design.record(json!({"type":"directions","path":path,"context":"Project design","pages":[{"id":"first","name":"First"}]}));
    design.record(
        json!({"type":"feedback","choice":{"selection":"pick","pageIds":["first"],"feedback":""}}),
    );
    design.record(json!({"type":"candidate","page":{"id":"second","name":"Second"},"fingerprint":digest("design"),"changes":"New revision","review":{"method":"manual","evidence":"png","findings":"Reviewed","limitation":"Fixture"}}));
    let revision = design.latest()["revision"].clone();
    fails(f.event(f.start()), "design is pending");
    design.record(json!({"type":"decision","decision":{"decision":"approve","revision":revision}}));
    let mut start = f.start();
    start.as_object_mut().unwrap().remove("designNotApplicable");
    start["approvedDesignRevision"] = revision;
    f.event(start).unwrap();
    f.event(json!({"type":"seal"})).unwrap();
    f.decide(json!({"type":"exception","approver":"owner","reason":"Restore service","kind":"emergency","waivers":f.attempt()["blockers"]})).unwrap();
    f.project.write(path, "changed");
    fails(f.complete(), "stale or unreadable");
    assert!(f.attempt()["bindingError"].is_string());
}

#[test]
fn legacy_adoption_is_explicit_and_sealed_evidence_is_immutable() {
    let f = Fixture::new();
    let mut session = f.project.read_json(SESSION);
    session["implementationProgress"] = json!("completed");
    f.project.write_json(SESSION, &session);
    let original = fs::read(f.project.file(SESSION)).unwrap();
    assert_eq!(
        f.project.run("resume", &[ID]).unwrap()["implementationStatus"]["completion"],
        "legacy_unverified"
    );
    f.project.run("list", &[]).unwrap();
    assert_eq!(fs::read(f.project.file(SESSION)).unwrap(), original);
    let started = f.event(f.start()).unwrap();
    assert_eq!(started["implementation"]["legacyProgress"], "completed");
    assert_eq!(started["implementationProgress"], "in_progress");
    f.event(f.verification()).unwrap();
    f.event(json!({"type":"seal"})).unwrap();
    let mut session = f.project.read_json(SESSION);
    session["implementation"]["attempts"][0]["checks"]["tests"]["result"] = json!("edited");
    f.project.write_json(SESSION, &session);
    fails(
        f.project.run("status", &[ID]),
        "Sealed implementation evidence changed",
    );
}

#[test]
fn design_lock_serializes_implementation_and_duplicate_slots_are_rejected() {
    let f = Fixture::new();
    let start = f.envelope(f.start());
    let directory = f.project.file(".muaddib/design-sessions");
    fs::create_dir_all(&directory).unwrap();
    let mut lock = rusqlite::Connection::open(directory.join("feature.json.lock.sqlite")).unwrap();
    let transaction = lock
        .transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)
        .unwrap();
    let original = fs::read(f.project.file(SESSION)).unwrap();
    fails(f.send(&start), "Session is being updated");
    assert_eq!(fs::read(f.project.file(SESSION)).unwrap(), original);
    transaction.commit().unwrap();
    f.send(&start).unwrap();
    let raw = format!(
        r#"{{"opId":"{}","expectedCheckpoint":{},"event":{{"type":"attach","attemptId":{},"artifacts":{{"repeated":{{"content":"one","digest":"x"}},"repeated":{{"content":"two","digest":"y"}}}}}}}}"#,
        Uuid::new_v4(),
        f.attempt()["checkpoint"],
        f.attempt()["attemptId"],
    );
    f.project.write("duplicate.json", raw);
    fails(
        f.project.run(
            "implementation",
            &[ID, f.project.file("duplicate.json").to_str().unwrap()],
        ),
        "Duplicate result ID",
    );
}

#[test]
fn new_candidate_requires_new_verification_and_rejects_late_results() {
    let f = Fixture::new();
    f.event(f.start()).unwrap();
    f.event(f.verification()).unwrap();
    f.event(f.review(json!([]), json!([]))).unwrap();
    f.event(json!({"type":"seal"})).unwrap();
    f.decide(approve()).unwrap();
    let old = f.attempt();
    f.project.write("app.txt", "first\ncorrected\nlast\n");
    git(&f.project, &["add", "app.txt"]);
    git(&f.project, &["commit", "-qm", "correction"]);
    let mut start = f.start();
    start.as_object_mut().unwrap().remove("policy");
    start["candidateCommit"] = json!(git(&f.project, &["rev-parse", "HEAD"]));
    f.event(start).unwrap();
    let mut late_result = f.verification();
    late_result["attemptId"] = old["attemptId"].clone();
    fails(f.send(&f.envelope(late_result)), "sealed or superseded");
    f.event(json!({"type":"seal"})).unwrap();
    fails(f.decide(approve()), "Implementation is blocked");
    fails(
        f.event(json!({"type":"complete","snapshotId":old["snapshotId"]})),
        "stale",
    );
}

#[test]
fn discovered_project_skills_must_be_applied_before_approval() {
    let f = Fixture::new();
    f.event(f.start()).unwrap();
    f.event(f.verification()).unwrap();
    let mut review = f.review(json!([]), json!([]));
    let project = &mut review["stages"]["project_skills"];
    project.as_object_mut().unwrap().remove("waiverReason");
    project["status"] = json!("completed");
    project["discovery"]["applicable"] = json!(["project-style"]);
    fails(
        f.event(review.clone()),
        "apply the relevant discovered skills",
    );
    review["stages"]["project_skills"]["skills"] = json!(["project-style"]);
    f.event(review).unwrap();
    f.event(json!({"type":"seal"})).unwrap();
    f.decide(approve()).unwrap();
}

#[test]
fn uncertain_isolation_and_pending_specialist_review_each_block_approval() {
    for pending in [false, true] {
        let f = Fixture::new();
        f.event(f.start()).unwrap();
        f.event(f.verification()).unwrap();
        let mut review = f.review(json!([]), json!([]));
        if pending {
            review["stages"]["general"]["status"] = json!("incomplete");
            review["stages"]["general"]["summary"] = json!("Security review required");
        } else {
            let context = &mut review["runs"]["reviewer"]["controls"]["context"];
            context["effective"] = json!("unknown");
            context["source"] = json!("unverified");
            context["limitations"] = json!(["History boundary unverified"]);
        }
        f.event(review).unwrap();
        f.event(json!({"type":"seal"})).unwrap();
        fails(f.decide(approve()), "Implementation is blocked");
    }
}

fn managed(command: Value) -> Value {
    json!({"type":"managed","command":command})
}

impl Fixture {
    fn begin_managed(&self) -> Reply {
        let start = self.start();
        self.send(&self.envelope(managed(json!({
            "type":"begin","baseCommit":self.base,
            "worktree":self.project.path(),
            "specHash":start["specHash"],"versionId":start["versionId"],
            "designNotApplicable":start["designNotApplicable"],"policy":start["policy"]
        }))))
    }

    fn command(&self, command: Value) -> Reply {
        self.send(&self.envelope(managed(command)))
    }

    fn reserve(&self, kind: &str) -> Reply {
        self.command(json!({"type":"reserve","kind":kind}))
    }

    fn delivery(&self, mut event: Value) -> Value {
        if event["type"] != "start" {
            event["attemptId"] = self.attempt()["attemptId"].clone();
        }
        let mut envelope = self.envelope(event);
        envelope["dispatchId"] = self.attempt()["managed"]["dispatch"]["dispatchId"].clone();
        envelope
    }

    fn managed_start(&self, candidate: &str) -> Value {
        let mut start = self.start();
        start.as_object_mut().unwrap().remove("policy");
        start["candidateCommit"] = json!(candidate);
        start
    }

    fn observe(&self, native_id: &str) -> Reply {
        self.command(json!({
            "type":"observe","dispatchId":self.attempt()["managed"]["dispatch"]["dispatchId"],
            "nativeId":native_id
        }))
    }

    fn interrupt(&self) -> Reply {
        self.command(json!({
            "type":"interrupt","dispatchId":self.attempt()["managed"]["dispatch"]["dispatchId"],
            "reason":"native activity could not be recovered"
        }))
    }

    fn managed_review(&self, native_id: &str, findings: Value, resolutions: Value) -> Value {
        let mut review = self.review(findings, resolutions);
        let run = &mut review["runs"]["reviewer"];
        run["harness"] = json!("codex");
        run["nativeId"] = json!(native_id);
        for (name, scope) in [
            ("read", "scoped_read"),
            ("delegation", "disabled"),
            ("worktree", "disabled"),
        ] {
            run["controls"][name] = json!({
                "requested":scope,"effective":"enforced","scope":scope,"mechanism":"fixture runtime",
                "source":"native","evidence":{"type":"artifact","artifactId":"verifications"},"limitations":[]
            });
        }
        review
    }
}

#[test]
fn managed_dispatch_recovers_empty_slots_and_rejects_stale_review_inputs() {
    let f = Fixture::new();
    f.begin_managed().unwrap();
    assert_eq!(f.attempt()["nextAction"], "recover_dispatch");
    let delivery = f.delivery(f.managed_start(&f.candidate));
    f.interrupt().unwrap();
    assert_eq!(f.attempt()["nextAction"], "dispatch_build");
    fails(f.send(&delivery), "checkpoint changed");
    f.reserve("build").unwrap();
    let mut replaced = delivery.clone();
    replaced["expectedCheckpoint"] = f.attempt()["checkpoint"].clone();
    fails(
        f.send(&replaced),
        "Dispatch is missing, interrupted or superseded",
    );
    let delivery = f.delivery(f.managed_start(&f.candidate));
    let start = f.send(&delivery).unwrap();
    assert_eq!(f.send(&delivery).unwrap(), start);

    f.reserve("verify").unwrap();
    let mut verification = f.verification();
    let evaluations = verification
        .as_object_mut()
        .unwrap()
        .remove("evaluations")
        .unwrap();
    f.send(&f.delivery(verification)).unwrap();
    let delivery = f.delivery(json!({"type":"attach","evaluations":evaluations}));
    f.interrupt().unwrap();
    assert_eq!(f.attempt()["managed"]["nextAction"], "blocked");
    assert_eq!(f.attempt()["managed"]["budgetBlocked"], "transient");
    fails(f.send(&delivery), "checkpoint changed");
    let extend = f.envelope(managed(json!({"type":"extend","extension":{
        "budget":"transient","authorizedBy":"owner","reason":"verification worker interrupted","quantity":2
    }})));
    let extended = f.send(&extend).unwrap();
    assert_eq!(f.send(&extend).unwrap(), extended);
    assert_eq!(
        f.attempt()["managed"]["budgets"]["transient"],
        json!({"used":1,"limit":3})
    );
    f.reserve("verify").unwrap();
    fails(
        f.send(&f.delivery(f.verification())),
        "result slot already exists",
    );
    f.send(&f.delivery(json!({"type":"attach","evaluations":evaluations})))
        .unwrap();

    f.reserve("review").unwrap();
    f.observe("fixture-review").unwrap();
    let mut review = f.managed_review("fixture-review", json!([]), json!([]));
    let delivery = f.delivery(review.clone());
    let saved = fs::read(f.project.file(SESSION)).unwrap();
    let mut drift: Value = serde_json::from_slice(&saved).unwrap();
    drift["implementation"]["attempts"][0]["evaluations"]["acceptance"]["rationale"] =
        json!("changed");
    f.project
        .write(SESSION, serde_json::to_vec(&drift).unwrap());
    fails(f.send(&delivery), "Review inputs changed");
    f.project.write(SESSION, saved);
    let mut uncertain = review.clone();
    uncertain["runs"]["reviewer"]["controls"]["worktree"]["effective"] = json!("unknown");
    fails(
        f.send(&f.delivery(uncertain)),
        "proven native Codex controls",
    );
    f.interrupt().unwrap();
    f.reserve("review").unwrap();
    fails(f.send(&delivery), "checkpoint changed");
    fails(
        f.observe("fixture-review"),
        "native session already appears",
    );
    f.observe("fixture-review-retry").unwrap();
    review["runs"]["reviewer"]["nativeId"] = json!("fixture-review-retry");
    f.send(&f.delivery(review)).unwrap();
    f.event(json!({"type":"seal"})).unwrap();
    assert_eq!(f.attempt()["nextAction"], "await_decision");
    f.decide(approve()).unwrap();
    f.complete().unwrap();
    assert_eq!(f.attempt()["nextAction"], "completed");
}

#[test]
fn managed_corrections_keep_origin_and_budget_across_attempts() {
    let f = Fixture::new();
    f.begin_managed().unwrap();
    f.send(&f.delivery(f.managed_start(&f.candidate))).unwrap();
    let mut candidate = f.candidate.clone();
    for round in 0..=3 {
        f.reserve("verify").unwrap();
        let mut verification = f.verification();
        if round > 0 {
            let correction = f.attempt()["managed"]["dispatch"]["origin"].clone();
            assert_eq!(correction["candidateCommit"], candidate);
            let status = f.status();
            let dispatches = status["managedExecution"]["dispatches"].as_array().unwrap();
            let dispatched = dispatches
                .iter()
                .rev()
                .find(|d| d["kind"] == "correct")
                .unwrap();
            let link = json!({
                "source":dispatched["findings"][0], "attemptId":f.attempt()["attemptId"],"candidateCommit":candidate,
                "fix":"Changed the application output","evidence":[{"type":"code","location":location("candidate","app.txt",2)}]
            }).to_string();
            verification["artifacts"]["correction"] =
                json!({"content":link,"digest":digest(&link)});
            verification["checks"]["tests"]["evidence"] =
                json!([{"type":"artifact","artifactId":"correction"}]);
        }
        f.send(&f.delivery(verification)).unwrap();
        f.reserve("review").unwrap();
        f.observe(&format!("fixture-review-{round}")).unwrap();
        let new_findings = if round < 3 {
            json!([finding(
                &format!("defect-{round}"),
                "high",
                location("candidate", "app.txt", 2),
                "changed"
            )])
        } else {
            json!([])
        };
        let resolutions = if round == 0 {
            json!([])
        } else {
            json!([{"findingId":format!("defect-{}",round-1),"rationale":"Verified correction","fixReference":candidate,
                "evidence":[{"type":"artifact","artifactId":"correction"}]}])
        };
        let mut review = f.managed_review(
            &format!("fixture-review-{round}"),
            new_findings,
            resolutions,
        );
        if round == 0 {
            review["stages"]["general"]["status"] = json!("failed");
        }
        if round == 1 {
            let mut reused = review.clone();
            reused["runs"]["reviewer"]["nativeId"] = json!("fixture-review-0");
            fails(
                f.send(&f.delivery(reused)),
                "native session already appears",
            );
        }
        f.send(&f.delivery(review)).unwrap();
        f.event(json!({"type":"seal"})).unwrap();
        if round == 3 {
            break;
        }
        if round == 2 {
            assert_eq!(f.attempt()["managed"]["budgetBlocked"], "correction");
            fails(
                f.command(json!({"type":"reserve","kind":"correct","findingIds":["defect-2"]})),
                "budget exhausted",
            );
            f.command(json!({"type":"extend","extension":{
                "budget":"correction","authorizedBy":"owner","reason":"Additional defect","quantity":1
            }})).unwrap();
        }

        let original = f.attempt();
        if round == 0 {
            assert!(original["blockers"]
                .as_array()
                .unwrap()
                .contains(&json!({"type":"finding","id":"defect-0"})));
            assert!(original["blockers"]
                .as_array()
                .unwrap()
                .contains(&json!({"type":"review","id":"general"})));
            fails(f.decide(approve()), "Implementation is blocked");
        }
        f.command(
            json!({"type":"reserve","kind":"correct","findingIds":[format!("defect-{round}")]}),
        )
        .unwrap();
        fails(
            f.send(&f.delivery(f.managed_start(&candidate))),
            "new candidate commit",
        );
        f.project
            .write("app.txt", format!("first\ncorrection {round}\nlast\n"));
        git(&f.project, &["add", "app.txt"]);
        git(&f.project, &["commit", "-qm", "fix: correct output"]);
        candidate = git(&f.project, &["rev-parse", "HEAD"]);
        f.send(&f.delivery(f.managed_start(&candidate))).unwrap();
        fails(
            f.event(
                json!({"type":"decide","snapshotId":original["snapshotId"],"decision":approve()}),
            ),
            "snapshot is stale",
        );
    }
    assert_eq!(
        f.attempt()["managed"]["budgets"]["correction"],
        json!({"used":3,"limit":3})
    );
    assert_eq!(
        f.attempt()["managed"]["budgets"]["transient"],
        json!({"used":0,"limit":1})
    );
    f.project.write("app.txt", "unrelated work");
    let checkout = Project::new();
    git(
        &f.project,
        &[
            "worktree",
            "add",
            "--detach",
            checkout.path().to_str().unwrap(),
            &candidate,
        ],
    );
    assert_eq!(
        fs::read_to_string(checkout.file("app.txt")).unwrap(),
        "first\ncorrection 2\nlast\n"
    );
    assert_eq!(
        fs::read_to_string(f.project.file("app.txt")).unwrap(),
        "unrelated work"
    );
    f.decide(approve()).unwrap();
    f.complete().unwrap();
}

#[test]
fn managed_required_review_pauses_retry_and_requires_exact_intervention() {
    let f = Fixture::new();
    f.begin_managed().unwrap();
    f.send(&f.delivery(f.managed_start(&f.candidate))).unwrap();
    f.reserve("verify").unwrap();
    f.send(&f.delivery(f.verification())).unwrap();
    f.reserve("review").unwrap();
    f.observe("fixture-specialist-pause").unwrap();
    let mut review = f.managed_review("fixture-specialist-pause", json!([]), json!([]));
    let required = json!({"general":["human","specialist"]});
    review["stages"]["general"]["requiredReviews"] = required["general"].clone();
    fails(
        f.send(&f.delivery(review.clone())),
        "must leave the stage incomplete",
    );
    review["stages"]["general"]["status"] = json!("incomplete");
    f.send(&f.delivery(review)).unwrap();
    f.event(json!({"type":"seal"})).unwrap();
    let paused = f.attempt();
    assert_eq!(paused["nextAction"], "await_review_intervention");
    assert_eq!(paused["managed"]["pendingReviews"], required);
    fails(f.reserve("retry"), "not the next action");
    fails(f.reserve("correct"), "not the next action");
    fails(f.decide(approve()), "Implementation is blocked");
    assert_eq!(f.attempt(), paused);
    let content = "Recorded human and specialist review of the presented candidate";
    let intervention = json!({
        "type":"record_review_intervention","attemptId":paused["attemptId"],
        "snapshotId":paused["snapshotId"],"reviews":required,"authorizedBy":"owner",
        "evidence":{"content":content,"digest":digest(content)}
    });
    let mut invalid = intervention.clone();
    invalid["snapshotId"] = json!("stale");
    fails(f.command(invalid), "snapshot is stale");
    let mut partial = intervention.clone();
    partial["reviews"]["general"] = json!(["human"]);
    fails(
        f.command(partial),
        "exactly the pending review requirements",
    );
    let mut changed = intervention.clone();
    changed["evidence"]["content"] = json!("changed");
    fails(f.command(changed), "digest does not match");
    assert_eq!(f.attempt(), paused);
    let envelope = f.envelope(managed(intervention));
    let accepted = f.send(&envelope).unwrap();
    assert_eq!(f.send(&envelope).unwrap(), accepted);
    assert_eq!(f.attempt()["nextAction"], "await_retry_disposition");
    fails(f.decide(approve()), "Implementation is blocked");
    fails(f.reserve("retry"), "not the next action");
    f.command(transient_failure(
        &f.attempt(),
        "Independent reviewer disconnected after the required intervention",
    ))
    .unwrap();
    f.reserve("retry").unwrap();
}

#[test]
fn managed_human_change_requests_route_by_explicit_scope() {
    for scope in ["implementation", "architecture", "specification", "design"] {
        let f = Fixture::new();
        f.begin_managed().unwrap();
        f.send(&f.delivery(f.managed_start(&f.candidate))).unwrap();
        f.reserve("verify").unwrap();
        f.send(&f.delivery(f.verification())).unwrap();
        f.reserve("review").unwrap();
        f.observe("fixture-change-request").unwrap();
        let review = f.managed_review("fixture-change-request", json!([]), json!([]));
        f.send(&f.delivery(review)).unwrap();
        f.event(json!({"type":"seal"})).unwrap();
        let sealed = f.attempt();
        f.decide(json!({"type":"request_changes","approver":"owner","scope":scope,"feedback":"Adjust the output"})).unwrap();
        if scope == "implementation" {
            assert_eq!(f.attempt()["nextAction"], "dispatch_correction");
            f.reserve("correct").unwrap();
            let dispatch = f.attempt()["managed"]["dispatch"].clone();
            assert_eq!(dispatch["origin"]["snapshotId"], sealed["snapshotId"]);
            assert_eq!(dispatch["findings"], json!([]));
            assert_eq!(f.attempt()["managed"]["budgets"]["correction"]["used"], 1);
            fails(
                f.send(&f.delivery(f.managed_start(&f.candidate))),
                "new candidate commit",
            );
            f.project.write("app.txt", "first\nadjusted\nlast\n");
            git(&f.project, &["add", "app.txt"]);
            let candidate = {
                git(&f.project, &["commit", "-qm", "fix: adjust output"]);
                git(&f.project, &["rev-parse", "HEAD"])
            };
            f.send(&f.delivery(f.managed_start(&candidate))).unwrap();
            assert_eq!(f.attempt()["nextAction"], "dispatch_verification");
            assert!(f.attempt()["decision"].is_null());
        } else {
            assert_eq!(f.attempt()["nextAction"], "changes_requested");
            fails(f.reserve("correct"), "not the next action");
            fails(f.reserve("retry"), "not the next action");
        }
    }
}

#[test]
fn managed_unscoped_changes_hold_before_retry_or_finding_correction() {
    for with_finding in [false, true] {
        let f = Fixture::new();
        f.begin_managed().unwrap();
        f.send(&f.delivery(f.managed_start(&f.candidate))).unwrap();
        f.reserve("verify").unwrap();
        let mut verification = f.verification();
        if !with_finding {
            verification["checks"]["tests"]["status"] = json!("failed");
        }
        f.send(&f.delivery(verification)).unwrap();
        if with_finding {
            f.reserve("review").unwrap();
            f.observe("fixture-unscoped").unwrap();
            let review = f.managed_review(
                "fixture-unscoped",
                json!([finding(
                    "defect",
                    "high",
                    location("candidate", "app.txt", 2),
                    "changed"
                )]),
                json!([]),
            );
            f.send(&f.delivery(review)).unwrap();
        }
        f.event(json!({"type":"seal"})).unwrap();
        let decision =
            json!({"type":"request_changes","approver":"owner","feedback":"Adjust output"});
        f.decide(decision.clone()).unwrap();
        let paused = f.attempt();
        assert_eq!(paused["nextAction"], "changes_requested");
        assert_eq!(paused["decision"], decision);
        fails(f.reserve("retry"), "not the next action");
        fails(f.reserve("correct"), "not the next action");
        fails(
            f.command(transient_failure(&paused, "Worker disconnected")),
            "not awaiting",
        );
        let classification = json!({
            "type":"classify_change_request","attemptId":paused["attemptId"],
            "snapshotId":paused["snapshotId"],"authorizedBy":"owner","scope":"implementation"
        });
        let mut stale = classification.clone();
        stale["snapshotId"] = json!("stale");
        fails(f.command(stale), "snapshot is stale");
        f.command(classification.clone()).unwrap();
        fails(f.command(classification), "no unclassified change request");
        assert_eq!(f.attempt()["decision"], decision);
        assert_eq!(f.attempt()["managed"]["changeScope"], "implementation");
        f.reserve("correct").unwrap();
        assert_eq!(f.attempt()["managed"]["budgets"]["transient"]["used"], 0);
    }
}

#[test]
fn managed_failed_required_checks_and_evaluations_await_disposition() {
    for (group, slot) in [("checks", "tests"), ("evaluations", "acceptance")] {
        let f = Fixture::new();
        f.begin_managed().unwrap();
        f.send(&f.delivery(f.managed_start(&f.candidate))).unwrap();
        f.reserve("verify").unwrap();
        let mut verification = f.verification();
        verification[group][slot]["status"] = json!("failed");
        f.send(&f.delivery(verification)).unwrap();
        f.event(json!({"type":"seal"})).unwrap();
        let paused = f.attempt();
        assert_eq!(paused["nextAction"], "await_retry_disposition");
        fails(f.reserve("retry"), "not the next action");
        fails(f.reserve("correct"), "not the next action");
        assert_eq!(f.attempt(), paused);
        f.decide(json!({"type":"request_changes","approver":"owner","feedback":"Fix deterministic failure","scope":"implementation"})).unwrap();
        f.reserve("correct").unwrap();
        assert_eq!(f.attempt()["managed"]["budgets"]["transient"]["used"], 0);
    }
}

fn transient_failure(attempt: &Value, content: &str) -> Value {
    json!({
        "type":"record_transient_failure","attemptId":attempt["attemptId"],
        "snapshotId":attempt["snapshotId"],"authorizedBy":"owner",
        "evidence":{"content":content,"digest":digest(content)}
    })
}

#[test]
fn managed_retry_budget_is_consumed_by_reservation_across_processes() {
    let f = Fixture::new();
    f.begin_managed().unwrap();
    f.send(&f.delivery(f.managed_start(&f.candidate))).unwrap();
    for round in 0..=1 {
        f.reserve("verify").unwrap();
        let mut verification = f.verification();
        verification["checks"]["tests"]["status"] = json!("incomplete");
        verification["checks"]["tests"]["result"] = json!("worker lost connection");
        f.send(&f.delivery(verification)).unwrap();
        f.event(json!({"type":"seal"})).unwrap();
        let paused = f.attempt();
        assert_eq!(paused["nextAction"], "await_retry_disposition");
        fails(f.reserve("retry"), "not the next action");
        let basis = transient_failure(&paused, "Worker transport log shows a one-off disconnect");
        let mut invalid = basis.clone();
        invalid["snapshotId"] = json!("stale");
        fails(f.command(invalid), "snapshot is stale");
        let mut invalid = basis.clone();
        invalid["evidence"]["content"] = json!("changed");
        fails(f.command(invalid), "digest does not match");
        assert_eq!(f.attempt(), paused);
        let event = f.envelope(managed(basis));
        let classified = f.send(&event).unwrap();
        assert_eq!(f.send(&event).unwrap(), classified);
        if round == 0 {
            f.reserve("retry").unwrap();
            f.send(&f.delivery(f.managed_start(&f.candidate))).unwrap();
        }
    }
    assert_eq!(f.attempt()["managed"]["budgetBlocked"], "transient");
    assert_eq!(
        f.attempt()["managed"]["budgets"]["correction"],
        json!({"used":0,"limit":2})
    );
    fails(f.reserve("retry"), "budget exhausted");
    f.command(json!({"type":"extend","extension":{
        "budget":"transient","authorizedBy":"owner","reason":"Repeated worker transport interruption","quantity":1
    }})).unwrap();
    f.reserve("retry").unwrap();
}

#[test]
fn managed_design_handoff_drift_pauses_and_needs_new_approval() {
    let f = Fixture::new();
    let mut design = Design::start(&f.project, ID, Some("pen"));
    let path = "artifact.pen";
    f.project.write(path, "design");
    design.record(json!({"type":"directions","path":path,"context":"Project design","pages":[{"id":"first","name":"First"}]}));
    design.record(
        json!({"type":"feedback","choice":{"selection":"pick","pageIds":["first"],"feedback":""}}),
    );
    design.record(json!({"type":"candidate","page":{"id":"second","name":"Second"},"fingerprint":digest("design"),"changes":"New revision","review":{"method":"manual","evidence":"png","findings":"Reviewed","limitation":"Fixture"}}));
    let revision = design.latest()["revision"].clone();
    design.record(json!({"type":"decision","decision":{"decision":"approve","revision":revision}}));
    let handoff = format!(
        "{path} Second second {} {} implementation notes",
        string(&revision),
        digest("design")
    );
    f.project.write("handoff.md", &handoff);
    design.record(json!({"type":"handoff","path":"handoff.md"}));

    let start = f.start();
    let begin = json!({
        "type":"begin","baseCommit":f.base,"worktree":f.project.path(),
        "specHash":start["specHash"],"versionId":start["versionId"],"policy":start["policy"],
        "approvedDesignRevision":revision,"handoffDigest":digest(&handoff)
    });
    let mut stale = begin.clone();
    stale["handoffDigest"] = json!(digest("different"));
    fails(f.command(stale), "design handoff changed");
    f.command(begin.clone()).unwrap();

    f.project.write("handoff.md", "changed notes");
    assert_eq!(f.attempt()["nextAction"], "blocked");
    let mut start = f.managed_start(&f.candidate);
    start.as_object_mut().unwrap().remove("designNotApplicable");
    start["approvedDesignRevision"] = revision.clone();
    fails(f.send(&f.delivery(start)), "design handoff changed");
    f.interrupt().unwrap();
    fails(
        f.command(
            json!({"type":"refresh_design","approvedDesignRevision":revision,
        "handoffDigest":digest("changed notes")}),
        ),
        "newly approved revision",
    );
    fails(f.reserve("build"), "design handoff changed");

    f.project.write("handoff.md", handoff);
    f.reserve("build").unwrap();
    assert_eq!(f.attempt()["managed"]["dispatch"]["kind"], "build");
}

#[test]
fn concurrent_managed_reservations_have_one_winner() {
    let f = Fixture::new();
    f.begin_managed().unwrap();
    f.send(&f.delivery(f.managed_start(&f.candidate))).unwrap();
    let one = f.envelope(managed(json!({"type":"reserve","kind":"verify"})));
    let mut two = one.clone();
    two["opId"] = json!(Uuid::new_v4().to_string());
    let outcomes = std::thread::scope(|scope| {
        let left = scope.spawn(|| f.send(&one));
        let right = scope.spawn(|| f.send(&two));
        [left.join().unwrap(), right.join().unwrap()]
    });
    assert_eq!(outcomes.iter().filter(|result| result.is_ok()).count(), 1);
    assert_eq!(
        f.status()["managedExecution"]["dispatches"]
            .as_array()
            .unwrap()
            .len(),
        2
    );
}
