use anyhow::{bail, ensure, Result};
use muaddib::{design, elyx, session, spec, storage, workflow::Progress};
use serde::Serialize;
use serde_json::Value;
use std::{
    fs::{self, OpenOptions},
    io::{self, Write},
    path::Path,
    process::ExitCode,
};

const USAGE: &str = "Usage: muaddib spec-schema | setup | design <project> <feature-id> [event.json] | design-fingerprint <project> <elyx-project> <screen.elyx> <screen-ref> | record-spec <project> <feature-id> <spec.json> [predecessor-feature-id] | revise-spec <project> <feature-id> <spec.json> <base-spec-hash> <base-version-id> | list <project> | resume <project> <feature-id> | status <project> <feature-id> | approve <project> <feature-id> <spec-hash> <version-id> | request-changes <project> <feature-id> <spec-hash> <version-id> <feedback> | implementation <project> <feature-id> [event.json] | progress <project> <feature-id> <not_started|in_progress|completed>";

fn emit(value: &impl Serialize) -> Result<()> {
    let mut out = io::stdout().lock();
    serde_json::to_writer_pretty(&mut out, value)?;
    writeln!(out)?;
    Ok(())
}
fn setup() -> Result<()> {
    let agents = std::env::current_dir()?.join(".codex").join("agents");
    fs::create_dir_all(&agents)?;
    let mut conflicts = Vec::new();
    for (agent, filename, contents) in [
        (
            "Architect",
            "architect.toml",
            include_bytes!("../.codex/agents/architect.toml").as_slice(),
        ),
        (
            "Builder",
            "builder.toml",
            include_bytes!("../.codex/agents/builder.toml").as_slice(),
        ),
        (
            "Designer",
            "designer.toml",
            include_bytes!("../.codex/agents/designer.toml").as_slice(),
        ),
        (
            "Reviewer",
            "reviewer.toml",
            include_bytes!("../plugins/muaddib/agents/reviewer.toml").as_slice(),
        ),
    ] {
        let target = agents.join(filename);
        match OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&target)
        {
            Ok(mut file) => {
                file.write_all(contents)?;
                println!("Installed the Muad’Dib {agent} for this project.");
            }
            Err(error) if error.kind() == io::ErrorKind::AlreadyExists => {
                if fs::read(&target)? == contents {
                    println!("The Muad’Dib {agent} is already installed for this project.");
                } else {
                    conflicts.push(format!("A project {agent} already exists at {}. Compare it with Muad’Dib's bundled {filename} before updating it.", target.display()));
                }
            }
            Err(error) => return Err(error.into()),
        }
    }
    ensure!(conflicts.is_empty(), "{}", conflicts.join("\n"));
    Ok(())
}
fn main_command(args: &[String]) -> Result<()> {
    let a: Vec<&str> = args.iter().map(String::as_str).collect();
    match a.as_slice() {
        [] | ["--help"] => {
            println!("{USAGE}");
            return Ok(());
        }
        ["spec-schema"] => return emit(&spec::schema()),
        ["setup"] => return setup(),
        ["setup", ..] => bail!("{USAGE}"),
        _ => {}
    }
    if let Some(directory) = a.get(1).filter(|d| !d.is_empty()) {
        storage::project_directory(Path::new(directory))?;
    }
    let ["design-fingerprint", directory, elyx_project, screen, reference] = a.as_slice() else {
        return commands(&a);
    };
    ensure!(!directory.is_empty() && !reference.is_empty(), "{USAGE}");
    let project = storage::project_directory(Path::new(directory))?;
    let mut elyx_project = (*elyx_project).to_owned();
    let mut screen = (*screen).to_owned();
    design::elyx_project_path(&mut elyx_project)?;
    design::screen_path(&mut screen)?;
    println!(
        "{}",
        elyx::fingerprint(&project, &elyx_project, &screen, reference, None)?
    );
    Ok(())
}
fn commands(a: &[&str]) -> Result<()> {
    let [command, directory, ..] = a else {
        bail!("{USAGE}");
    };
    ensure!(!directory.is_empty(), "{USAGE}");
    let project = storage::project_directory(Path::new(directory))?;
    match a {
        ["list", _] => emit(
            &session::list(&project)?
                .iter()
                .map(|s| s.present(&project))
                .collect::<Vec<_>>(),
        ),
        ["design", _, id] if !id.is_empty() => emit(&design::read(&project, id)?),
        ["design", _, id, file] if !id.is_empty() && !file.is_empty() => emit(&design::record(
            &project,
            id,
            storage::read_json(Path::new(file))?,
        )?),
        ["design", _, id, ""] if !id.is_empty() => emit(&design::read(&project, id)?),
        ["record-spec", _, id, file] if !id.is_empty() && !file.is_empty() => {
            let spec = spec::validate(storage::read_json::<Value>(Path::new(file))?)?;
            emit(&session::create(&project, id, spec)?.present(&project))
        }
        ["record-spec", _, id, file, predecessor]
            if [id, file, predecessor].iter().all(|s| !s.is_empty()) =>
        {
            let spec = spec::validate(storage::read_json::<Value>(Path::new(file))?)?;
            emit(&session::create_successor(&project, id, spec, predecessor)?.present(&project))
        }
        ["revise-spec", _, id, file, hash, version]
            if [id, file, hash, version].iter().all(|s| !s.is_empty()) =>
        {
            let spec = spec::validate(storage::read_json::<Value>(Path::new(file))?)?;
            emit(&session::revise(&project, id, spec, hash, version)?.present(&project))
        }
        ["resume", _, id] if !id.is_empty() => {
            emit(&session::resume(&project, id)?.map(|s| s.present(&project)))
        }
        ["status" | "implementation", _, id] if !id.is_empty() => {
            emit(&session::load(&project, id)?.present(&project))
        }
        ["implementation", _, id, file] if !id.is_empty() && !file.is_empty() => {
            emit(&session::implementation_event(&project, id, Path::new(file))?.present(&project))
        }
        ["approve", _, id, hash, version] if [id, hash, version].iter().all(|s| !s.is_empty()) => {
            emit(&session::decide(&project, id, true, "", hash, version)?.present(&project))
        }
        ["request-changes", _, id, hash, version, feedback @ ..]
            if [id, hash, version].iter().all(|s| !s.is_empty()) && !feedback.is_empty() =>
        {
            emit(
                &session::decide(&project, id, false, &feedback.join(" "), hash, version)?
                    .present(&project),
            )
        }
        ["progress", _, id, value] if !id.is_empty() => {
            let progress = match *value {
                "not_started" => Progress::NotStarted,
                "in_progress" => Progress::InProgress,
                "completed" => Progress::Completed,
                _ => bail!("{USAGE}"),
            };
            emit(&session::progress(&project, id, progress)?.present(&project))
        }
        _ => {
            let _ = command;
            bail!("{USAGE}")
        }
    }
}
fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match main_command(&args) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("{error:#}");
            ExitCode::FAILURE
        }
    }
}
