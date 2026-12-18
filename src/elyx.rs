use anyhow::{bail, ensure, Context, Result};
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::{
    fs,
    io::{BufReader, Read},
    path::{Path, PathBuf},
    process::{Command, ExitStatus, Stdio},
    thread,
    time::Duration,
};
use wait_timeout::ChildExt;

const MAX_BUFFER: u64 = 64 * 1024 * 1024;
struct Output {
    status: ExitStatus,
    stdout: Vec<u8>,
    stderr: Vec<u8>,
}

fn read_bounded(reader: impl Read) -> Result<Vec<u8>> {
    let mut data = Vec::new();
    BufReader::new(reader)
        .take(MAX_BUFFER + 1)
        .read_to_end(&mut data)?;
    ensure!(
        data.len() as u64 <= MAX_BUFFER,
        "Elyx output exceeds 64 MiB."
    );
    Ok(data)
}
fn elyx(root: &Path, args: &[&str]) -> Result<Output> {
    let mut child = Command::new("elyx")
        .args(args)
        .current_dir(root)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .context("Unable to start Elyx")?;
    let stdout = child.stdout.take().context("Missing Elyx stdout")?;
    let stderr = child.stderr.take().context("Missing Elyx stderr")?;
    let out = thread::spawn(move || read_bounded(stdout));
    let err = thread::spawn(move || read_bounded(stderr));
    let status = match child.wait_timeout(Duration::from_secs(60))? {
        Some(status) => status,
        None => {
            let _ = child.kill();
            let _ = child.wait();
            bail!("Elyx timed out after 60 seconds.");
        }
    };
    let stdout = out
        .join()
        .map_err(|_| anyhow::anyhow!("Elyx stdout reader failed."))??;
    let stderr = err
        .join()
        .map_err(|_| anyhow::anyhow!("Elyx stderr reader failed."))??;
    Ok(Output {
        status,
        stdout,
        stderr,
    })
}
fn successful(output: Output) -> Result<Vec<u8>> {
    ensure!(
        output.status.success(),
        "Elyx failed ({}): {}",
        output.status,
        String::from_utf8_lossy(&output.stderr)
    );
    Ok(output.stdout)
}
fn path_string(path: &Path) -> Result<&str> {
    path.to_str().context("Elyx path must be valid UTF-8.")
}
pub fn inspect(
    project: &Path,
    elyx_project: &str,
    path: &str,
    reference: &str,
) -> Result<(PathBuf, PathBuf, Vec<u8>)> {
    let root = dunce::canonicalize(project.join(elyx_project))?;
    let file = dunce::canonicalize(project.join(path))?;
    ensure!(
        file.starts_with(&root),
        "The screen must be inside its Elyx project."
    );
    let file_arg = path_string(&file)?;
    let config: Value =
        serde_json::from_slice(&successful(elyx(&root, &["project-config", file_arg])?)?)?;
    ensure!(
        config["status"] == "ok"
            && config["projectRoot"].as_str() == Some(path_string(&root)?)
            && config["configPath"].as_str().is_some_and(|s| !s.is_empty()),
        "The saved screen does not resolve to the recorded Elyx project."
    );
    let diagnostics = elyx(&root, &["diagnostics", file_arg])?;
    if !diagnostics.status.success() {
        let warnings_only = diagnostics.status.code() == Some(1)
            && serde_json::from_slice::<Value>(&diagnostics.stdout)
                .ok()
                .is_some_and(|v| v["summary"]["errors"].as_u64() == Some(0));
        if !warnings_only {
            successful(diagnostics)?;
        }
    }
    let tree = successful(elyx(
        &root,
        &["tree", file_arg, "--ref", reference, "--depth", "full"],
    )?)?;
    Ok((file, root, tree))
}
pub fn fingerprint(
    project: &Path,
    elyx_project: &str,
    path: &str,
    reference: &str,
    preview: Option<&str>,
) -> Result<String> {
    let source = fs::read(project.join(path))?;
    let (file, root, tree) = inspect(project, elyx_project, path, reference)?;
    let file_arg = path_string(&file)?;
    let css = successful(elyx(
        &root,
        &["css", file_arg, "--ref", reference, "--format", "json"],
    )?)?;
    let png = successful(elyx(
        &root,
        &["render", file_arg, "--ref", reference, "-o", "-"],
    )?)?;
    ensure!(
        source == fs::read(&file)?,
        "The Elyx source changed during verification. Retry from the saved screen."
    );
    if let Some(preview) = preview {
        ensure!(
            png == fs::read(project.join(preview))?,
            "The preview differs from the saved Elyx screen. Render it again."
        );
    }
    let encoded = serde_json::to_string(path_string(&root)?)?;
    let prefix = format!("{}/", &encoded[1..encoded.len() - 1]);
    let localize = |bytes: &[u8]| String::from_utf8_lossy(bytes).replace(&prefix, "./");
    let tree = localize(&tree);
    let css = localize(&css);
    let mut hash = Sha256::new();
    for part in [
        elyx_project.as_bytes(),
        path.as_bytes(),
        reference.as_bytes(),
        &source,
        tree.as_bytes(),
        css.as_bytes(),
        &png,
    ] {
        hash.update(format!("{}:", part.len()).as_bytes());
        hash.update(part);
    }
    Ok(format!("{:x}", hash.finalize()))
}
