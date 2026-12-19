mod common;
use common::*;
use serde_json::{json, Value};
use std::{fs, path::Path, process::Command};

fn candidate(page: &Value, contents: &str) -> Value {
    json!({"type":"candidate","page":page,"fingerprint":digest(contents),"changes":"Prepared the booking flow.","review":{"method":"impeccable","evidence":"frames","findings":"Reviewed slot selection and spacing."}})
}
fn decision(revision: &Value, feedback: Option<&str>) -> Value {
    match feedback {
        Some(feedback) => {
            json!({"type":"decision","decision":{"decision":"request_changes","revision":revision,"feedback":feedback}})
        }
        None => json!({"type":"decision","decision":{"decision":"approve","revision":revision}}),
    }
}
#[test]
fn one_direction_goes_straight_to_critique_and_variants_remain_available() {
    let p = Project::new();
    let path = "booking.pen";
    let page = json!({"id":"board","name":"Day Board"});
    let contents = "Saved booking design fixture";
    p.write(path, contents);
    let mut d = Design::start(&p, "booking", Some("pen"));
    d.record(json!({"type":"directions","path":path,"pages":[page],"context":"Counter tablet"}));
    assert_eq!(d.state["nextAction"], "prepare_revision");
    let c = candidate(&page, contents);
    d.record(c.clone());
    assert_eq!(d.state["nextAction"], "review_revision");
    fails(d.event(c.clone()), "separate page");
    let first = d.latest()["revision"].clone();
    let changed = "Edits on another design page";
    p.write(path, changed);
    let mut revalidation = c.clone();
    revalidation["revalidates"] = first.clone();
    revalidation["fingerprint"] = json!(digest(changed));
    let mut wrong = revalidation.clone();
    wrong["page"] = json!({"id":"different","name":"Different"});
    fails(d.event(wrong), "exact pending target");
    d.record(revalidation);
    assert_eq!(d.state["revisions"][1]["revalidates"], first);
    assert_ne!(d.latest()["revision"], first);
    fails(d.event(decision(&first, None)), "stale or unreadable");
    d.record(json!({"type":"feedback","choice":{"selection":"another_pass","feedback":"Compare a second layout."}}));
    assert_eq!(d.state["nextAction"], "prepare_directions");
    d.record(json!({"type":"directions","path":path,"pages":[page,{"id":"calendar","name":"Calendar"}],"context":"Two requested alternatives"}));
    assert_eq!(d.state["nextAction"], "choose_direction");
    assert_eq!(d.state["directionRounds"][1][0], page);
    assert_eq!(d.state["revisions"].as_array().unwrap().len(), 2);
}

#[test]
fn design_cli_resumes_review_and_binds_approval_handoff_to_saved_artifact() {
    let p = Project::new();
    let path = "booking-directions.pen";
    p.create("booking", "Book a drop-off");
    assert!(p.design_status("booking").is_null());
    let mut d = Design::start(&p, "booking", Some("pen"));
    p.write(path, "Design fixture before any revision");
    let queue = json!({"id":"queue","name":"Guided Queue"});
    let board = json!({"id":"board","name":"Day Board"});
    d.record(json!({"type":"directions","path":path,"context":"A library member books a drop-off slot on desktop.","pages":[queue,board]}));
    let old = d.state["checkpoint"].clone();
    d.record(json!({"type":"feedback","choice":{"selection":"pick","pageIds":["board"],"feedback":"Show the next available slot."}}));
    fails(d.event(json!({"type":"feedback","expectedCheckpoint":old,"choice":{"selection":"pick","pageIds":["queue"],"feedback":""}})),"checkpoint changed");
    assert_eq!(d.read(), d.state);
    assert_eq!(d.state["nextAction"], "prepare_revision");
    let c = json!({"type":"candidate","page":{"id":"revision-one","name":"Day Board — revision 1"},"fingerprint":digest("Revision 1"),"changes":"Highlighted earliest slot.","review":{"method":"manual","evidence":"png","findings":"Earliest slot is visible.","limitation":"Impeccable unavailable in fixture."}});
    p.write(path, "Revision 1");
    let mut wrong = c.clone();
    wrong["page"] = board.clone();
    fails(d.event(wrong), "separate page");
    d.record(c.clone());
    let first = d.latest()["revision"].clone();
    p.write(path, "External edit after review");
    assert_eq!(d.read()["nextAction"], "recover_revision");
    fails(d.event(decision(&first, None)), "stale or unreadable");
    p.write(path, "Revision 1");
    d.record(decision(&first, Some("Label the earliest available slot.")));
    assert_eq!(d.read()["nextAction"], "prepare_revision");
    p.write(path, "Revision 2");
    let frame = json!({"id":"revision-two","name":"Day Board — revision 2"});
    let mut next = c;
    next["page"] = queue.clone();
    next["frame"] = frame.clone();
    next["fingerprint"] = json!(digest("Revision 2"));
    fails(d.event(next.clone()), "selected direction page");
    next["page"] = board.clone();
    d.record(next);
    let latest = d.latest();
    fails(d.event(decision(&first, None)), "stale or unreadable");
    d.record(decision(&latest["revision"], None));
    assert_eq!(d.read()["nextAction"], "write_handoff");
    let references = [
        path,
        string(&latest["page"]["name"]),
        string(&latest["page"]["id"]),
        string(&latest["revision"]),
        string(&latest["fingerprint"]),
    ]
    .join("\n");
    p.write("handoff.md", &references);
    fails(
        d.event(json!({"type":"handoff","path":"handoff.md"})),
        "frame when applicable",
    );
    p.write(
        "handoff.md",
        format!(
            "{references}\n{}\n{}",
            string(&frame["id"]),
            string(&frame["name"])
        ),
    );
    p.write(path, "Changed after approval");
    fails(
        d.event(json!({"type":"handoff","path":"handoff.md"})),
        "approved design is stale",
    );
    p.write(path, "Revision 2");
    d.record(json!({"type":"handoff","path":"handoff.md"}));
    assert_eq!(d.read()["nextAction"], "complete");
    assert_eq!(d.state["directionRounds"].as_array().unwrap().len(), 1);
    assert_eq!(d.state["revisions"].as_array().unwrap().len(), 2);
}

#[test]
fn legacy_pen_sessions_resolve_native_tool_and_reject_switching_after_save() {
    let p = Project::new();
    let mut d = Design::start(&p, "legacy", None);
    assert_eq!(d.state["tool"], "elyx");
    d.record(json!({"type":"select_tool","tool":"pen"}));
    assert_eq!(d.read()["tool"], "pen");
    p.write("legacy.pen", "Saved document");
    d.record(json!({"type":"directions","path":"legacy.pen","pages":[{"id":"legacy-page","name":"Legacy page"}],"context":"Existing document"}));
    let mut legacy = d.read();
    assert_eq!(legacy["tool"], "pen");
    assert!(legacy["artifactStatus"].is_null());
    legacy.as_object_mut().unwrap().remove("tool");
    legacy.as_object_mut().unwrap().remove("artifactStatus");
    p.write_json(".muaddib/design-sessions/legacy.json", &legacy);
    assert_eq!(d.read()["tool"], "pen");
    fails(
        d.event(
            json!({"type":"select_tool","tool":"elyx","expectedCheckpoint":legacy["checkpoint"]}),
        ),
        "native design tool",
    );
}

fn elyx_candidate(page: &Value, preview: &str, fingerprint: &str) -> Value {
    json!({"type":"candidate","page":page,"preview":preview,"fingerprint":fingerprint,"changes":"Saved the pickup status.","review":{"method":"manual","evidence":"png","findings":"Fixture for automated revision check.","limitation":"This fixture exercises the CLI state machine."}})
}
fn handoff(d: &mut Design<'_>) {
    let latest = d.latest();
    let fields = [
        "Elyx project: design",
        string(&latest["page"]["path"]),
        string(&latest["page"]["id"]),
        string(&latest["page"]["name"]),
        string(&latest["preview"]),
        string(&latest["revision"]),
        string(&latest["fingerprint"]),
    ];
    d.project.write("handoff.md", fields.join("\n"));
    d.record(json!({"type":"handoff","path":"handoff.md"}));
}

fn elyx(root: &Path, args: &[&str]) -> String {
    success(Command::new("elyx").args(args).current_dir(root))
}
fn screen(p: &Project, id: &str) -> Value {
    let path = format!("design/{id}.elyx");
    p.write(
        &path,
        format!("import \"./status.elyx\" as library\n{id} = frame : library.status {{}}\n"),
    );
    elyx(
        &p.file("design"),
        &["normalize", "-w", p.file(&path).to_str().unwrap()],
    );
    json!({"id":id,"path":path,"name":id})
}
fn snapshot(p: &Project, page: &Value) -> (String, String) {
    let id = string(&page["id"]);
    let path = string(&page["path"]);
    let preview = format!("design/{id}.png");
    elyx(
        &p.file("design"),
        &[
            "render",
            p.file(path).to_str().unwrap(),
            "--ref",
            id,
            "-o",
            p.file(&preview).to_str().unwrap(),
        ],
    );
    (preview, p.fingerprint("design", path, id))
}

// Deliberately opt-in: the real external Elyx executable isn't available on hosted CI.
#[test]
#[ignore = "requires the real Elyx CLI; run cargo test --locked --test design -- --ignored"]
fn elyx_cli_authoring_approval_and_handoff_bind_imported_screen() {
    success(Command::new("elyx").arg("--version"));
    let p = Project::new();
    let root = p.file("design");
    success(Command::new("elyx").args(["--create", root.to_str().unwrap()]));
    elyx(&root, &["diagnostics"]);
    p.write(
        "design/tokens.elyx",
        "export colors = tokens {accent: #17598A}\n",
    );
    let component = r#"import "./tokens.elyx" as theme
export status = frame {
  width: 320px,
  height: 100px,
  fill: theme.colors.accent,
  children: [label]
}
label = text {contents: "Ready for pickup", fill: #FFFFFF}
"#;
    p.write("design/status.elyx", component);
    let mut d = Design::start(&p, "status", None);
    assert_eq!(d.state["tool"], "elyx");
    let first = screen(&p, "pickup");
    d.record(json!({"type":"directions","elyxProject":"design","pages":[first],"context":"Warehouse status"}));
    assert_eq!(d.read(), d.state);
    assert_eq!(d.state["nextAction"], "prepare_revision");
    let (preview, hash) = snapshot(&p, &first);
    d.record(elyx_candidate(&first, &preview, &hash));
    let revision = d.latest()["revision"].clone();
    d.record(decision(&revision, None));
    handoff(&mut d);
    assert_eq!(d.read()["nextAction"], "complete");
    p.write(
        "design/tokens.elyx",
        "export colors = tokens {accent: #124934}\n",
    );
    assert_eq!(d.read()["nextAction"], "recover_revision");
    assert_ne!(snapshot(&p, &first).1, hash);
    let second = screen(&p, "pickupRevision");
    let (preview, hash) = snapshot(&p, &second);
    d.record(elyx_candidate(&second, &preview, &hash));
    p.write(
        "design/status.elyx",
        component.replace("Ready for pickup", "Pickup confirmed"),
    );
    let revision = d.latest()["revision"].clone();
    fails(d.event(decision(&revision, None)), "stale or unreadable");
    assert_eq!(d.read()["nextAction"], "recover_revision");
    assert_ne!(snapshot(&p, &second).1, hash);
    let final_screen = screen(&p, "pickupFinal");
    let (preview, hash) = snapshot(&p, &final_screen);
    d.record(elyx_candidate(&final_screen, &preview, &hash));
    let revision = d.latest()["revision"].clone();
    d.record(decision(&revision, None));
    handoff(&mut d);
    assert_eq!(d.read()["nextAction"], "complete");
    elyx(&root, &["diagnostics"]);
}

#[test]
fn elyx_fingerprint_matches_legacy_bytes_and_rejects_changed_imports() {
    let mut p = Project::new();
    let root = dunce::canonicalize(p.path()).unwrap().join("design");
    let bin = p.file("bin");
    fs::create_dir_all(&bin).unwrap();
    let executable = bin.join(if cfg!(windows) { "elyx.exe" } else { "elyx" });
    let rustc = std::env::var_os("RUSTC").unwrap_or_else(|| "rustc".into());
    success(
        Command::new(rustc)
            .arg("--edition=2021")
            .arg(Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/elyx.rs"))
            .arg("-o")
            .arg(&executable),
    );
    let mut paths = vec![bin];
    paths.extend(std::env::split_paths(
        &std::env::var_os("PATH").unwrap_or_default(),
    ));
    p.path_override = Some(std::env::join_paths(paths).unwrap());
    let screen = "design/pickup.elyx";
    let page = json!({"id":"pickup","name":"Pickup","path":screen});
    p.write(screen, "import token library\n");
    let preview = "design/pickup.png";
    p.write(preview, [137, 80, 78, 71, 0, 255]);
    let config = json!({"status":"ok","projectRoot":root,"configPath":root.join("config.elyx")});
    p.write_json("design/config.fixture.json", &config);
    let outputs = |imported: &str| {
        let file = root.join("pickup.elyx");
        p.write(
            "design/tree.fixture.json",
            format!("{}\n", json!({"file":file,"imported":imported})),
        );
        p.write(
            "design/css.fixture.json",
            format!(
                "{}\n",
                json!({"file":file,"imported":imported,"kind":"css"})
            ),
        );
    };
    outputs("accent: blue");
    // Frozen expected digest from the original TypeScript byte-level contract.
    let expected = "5b7c5b28cce3f63e88d1e0f2e78f2c215ff7de7fbd8c4a356be963413664516a";
    assert_eq!(p.fingerprint("design", screen, "pickup"), expected);
    let mut d = Design::start(&p, "pickup", None);
    d.record(json!({"type":"directions","elyxProject":"design","pages":[page],"context":"Status"}));
    d.record(elyx_candidate(&page, preview, expected));
    assert_eq!(d.state["nextAction"], "review_revision");
    let revision = d.latest()["revision"].clone();
    outputs("accent: red");
    assert_ne!(p.fingerprint("design", screen, "pickup"), expected);
    fails(d.event(decision(&revision, None)), "stale or unreadable");
    outputs("accent: blue");
    d.record(decision(&revision, None));
    assert_eq!(d.state["nextAction"], "write_handoff");
}
