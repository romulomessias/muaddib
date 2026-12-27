mod common;
use common::*;
use serde_json::json;
use std::{fs, path::Path, process::Command};

#[test]
fn commands_require_existing_project_directory_without_creating_one() {
    let p = Project::new();
    let missing = p.file("missing-project");
    let file = p.file("not-a-project");
    p.write("not-a-project", "keep me");
    p.write_json("spec.json", &spec("Example"));
    let input = p.file("spec.json");
    assert_eq!(p.run("list", &[]).unwrap(), json!([]));
    for path in [&missing, &file] {
        for (cmd, args) in [
            ("list", vec![]),
            ("record-spec", vec!["task", input.to_str().unwrap()]),
            (
                "revise-spec",
                vec!["task", input.to_str().unwrap(), "hash", "version"],
            ),
            ("status", vec!["task"]),
            ("approve", vec!["task", "hash", "version"]),
            (
                "request-changes",
                vec!["task", "hash", "version", "feedback"],
            ),
            ("progress", vec!["task", "not_started"]),
        ] {
            fails(
                reply(output(Command::new(CLI).arg(cmd).arg(path).args(args))),
                "Project must be an existing directory",
            );
        }
    }
    assert!(!missing.exists());
    assert_eq!(fs::read_to_string(file).unwrap(), "keep me");
}

#[test]
fn setup_installs_agents_and_preserves_project_customizations() {
    let p = Project::new();
    let source = Path::new(env!("CARGO_MANIFEST_DIR")).join(".codex/agents");
    let architect = ".codex/agents/architect.toml";
    let designer = ".codex/agents/designer.toml";
    let builder = ".codex/agents/builder.toml";
    p.write(".codex/agents/custom.toml", "project agent");
    p.write(".codex/config.toml", "project configuration");
    p.write(".agents/skills/project/SKILL.md", "project skill");
    let run = || output(Command::new(CLI).arg("setup").current_dir(p.path()));
    let installed = run();
    assert!(installed.status.success());
    let stdout = String::from_utf8(installed.stdout).unwrap();
    for name in ["Architect", "Designer", "Builder", "Reviewer"] {
        assert!(stdout.contains(&format!("Installed the Muad’Dib {name}")));
    }
    assert_eq!(
        fs::read(p.file(architect)).unwrap(),
        fs::read(source.join("architect.toml")).unwrap()
    );
    assert_eq!(
        fs::read(p.file(designer)).unwrap(),
        fs::read(source.join("designer.toml")).unwrap()
    );
    assert_eq!(
        fs::read_to_string(p.file(".codex/config.toml")).unwrap(),
        "project configuration"
    );
    assert_eq!(
        fs::read_to_string(p.file(".agents/skills/project/SKILL.md")).unwrap(),
        "project skill"
    );
    assert_eq!(
        fs::read(p.file(builder)).unwrap(),
        fs::read(source.join("builder.toml")).unwrap()
    );
    let reviewer = ".codex/agents/reviewer.toml";
    assert_eq!(
        fs::read(p.file(reviewer)).unwrap(),
        fs::read(
            Path::new(env!("CARGO_MANIFEST_DIR")).join("plugins/muaddib/agents/reviewer.toml")
        )
        .unwrap()
    );
    let repeated = run();
    assert!(repeated.status.success());
    let stdout = String::from_utf8(repeated.stdout).unwrap();
    assert!(stdout.contains("Architect is already installed"));
    assert!(stdout.contains("Designer is already installed"));
    assert!(stdout.contains("Builder is already installed"));
    assert!(stdout.contains("Reviewer is already installed"));
    p.write(reviewer, "custom reviewer");
    fails(reply(run()), "Reviewer already exists");
    assert_eq!(fs::read(p.file(reviewer)).unwrap(), b"custom reviewer");
    assert_eq!(
        fs::read(p.file(".codex/config.toml")).unwrap(),
        b"project configuration"
    );
    assert_eq!(
        fs::read(p.file(".agents/skills/project/SKILL.md")).unwrap(),
        b"project skill"
    );
    p.write(builder, "existing project Builder");
    fs::remove_file(p.file(designer)).unwrap();
    fails(reply(run()), "Builder already exists");
    assert_eq!(
        fs::read(p.file(designer)).unwrap(),
        fs::read(source.join("designer.toml")).unwrap()
    );
    assert_eq!(
        fs::read(p.file(builder)).unwrap(),
        b"existing project Builder"
    );
    assert_eq!(
        fs::read(p.file(".codex/agents/custom.toml")).unwrap(),
        b"project agent"
    );
    p.write(architect, "existing project Architect");
    fs::remove_file(p.file(designer)).unwrap();
    fails(reply(run()), "Architect already exists");
    assert_eq!(
        fs::read(p.file(designer)).unwrap(),
        fs::read(source.join("designer.toml")).unwrap()
    );
    p.write(designer, "existing project Designer");
    fails(reply(run()), "Designer already exists");
    assert_eq!(
        fs::read_to_string(p.file(architect)).unwrap(),
        "existing project Architect"
    );
    assert_eq!(
        fs::read_to_string(p.file(designer)).unwrap(),
        "existing project Designer"
    );
    fails(
        reply(output(
            Command::new(CLI)
                .args(["setup", "other-project"])
                .current_dir(p.path()),
        )),
        "Usage:",
    );
}

#[test]
fn package_contains_executable_marketplace_skills_and_agents() {
    let cargo = std::env::var_os("CARGO").unwrap_or_else(|| "cargo".into());
    let files = success(
        Command::new(cargo)
            .args(["package", "--list", "--locked", "--allow-dirty"])
            .current_dir(env!("CARGO_MANIFEST_DIR")),
    );
    for path in [
        "Cargo.toml",
        "src/main.rs",
        "src/session.rs",
        "src/spec.rs",
        ".agents/plugins/marketplace.json",
        ".codex/agents/architect.toml",
        ".codex/agents/designer.toml",
        ".codex/agents/builder.toml",
        "plugins/muaddib/agents/reviewer.toml",
        "plugins/muaddib/docs/cli-reference.md",
        "plugins/muaddib/skills/muaddib-review/SKILL.md",
        "plugins/muaddib/plugin.json",
        "plugins/muaddib/skills/muaddib-design/SKILL.md",
        "plugins/muaddib/skills/muaddib-design-elyx/SKILL.md",
        "plugins/muaddib/skills/muaddib-design-pen/SKILL.md",
        "plugins/muaddib/skills/muaddib-feature/SKILL.md",
        "plugins/muaddib/skills/muaddib-build/SKILL.md",
        "plugins/muaddib/skills/architecture-decisions/SKILL.md",
        "plugins/muaddib/skills/architecture-decisions/references/decision-prompts.md",
        "plugins/muaddib/skills/domain-modeling/SKILL.md",
        "plugins/muaddib/skills/domain-modeling/references/modeling-prompts.md",
        "plugins/muaddib/skills/software-design/SKILL.md",
        "plugins/muaddib/skills/software-design/references/data-and-algorithms.md",
        "plugins/muaddib/skills/technical-specification/SKILL.md",
        "tests/fixtures/elyx.rs",
    ] {
        assert!(
            files.lines().any(|entry| entry == path),
            "Package missing {path}"
        );
    }
}
