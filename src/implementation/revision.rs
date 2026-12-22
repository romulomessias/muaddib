use anyhow::{ensure, Context, Result};
use serde::{Deserialize, Serialize};
use std::{ffi::OsStr, path::Path, process::Command};

#[derive(Clone, Copy, Debug, Deserialize, Eq, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Side {
    Base,
    Candidate,
}

#[derive(Clone, Debug, Deserialize, Eq, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Location {
    pub side: Side,
    pub path: String,
    pub lines: Option<Lines>,
}

#[derive(Clone, Debug, Deserialize, Eq, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Lines {
    pub start: usize,
    pub end: usize,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Attribution {
    Changed,
    Context,
    Unchanged,
    OutsideCode,
}

pub fn validate(project: &Path, base: &str, candidate: &str) -> Result<()> {
    let format = git(project, ["rev-parse", "--show-object-format"])?;
    let length = match format.as_slice() {
        b"sha1\n" => 40,
        b"sha256\n" => 64,
        _ => anyhow::bail!("Unsupported Git object format."),
    };
    for commit in [base, candidate] {
        ensure!(
            commit.len() == length
                && commit
                    .bytes()
                    .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b)),
            "Expected a full lowercase Git commit ID."
        );
        ensure!(
            git(project, ["cat-file", "-t", commit])? == b"commit\n",
            "Object is not a commit."
        );
    }
    git(project, ["merge-base", "--is-ancestor", base, candidate])
        .context("The base must be an ancestor of the candidate.")?;
    Ok(())
}

pub fn locate(
    project: &Path,
    base: &str,
    candidate: &str,
    location: &Location,
) -> Result<Attribution> {
    let path = &location.path;
    ensure!(
        !path.contains(['\\', '\0']) && !path.split('/').any(|p| matches!(p, "" | "." | "..")),
        "Invalid repository-relative evidence path."
    );
    let commit = match location.side {
        Side::Base => base,
        Side::Candidate => candidate,
    };
    let entry = git(
        project,
        ["--literal-pathspecs", "ls-tree", "-z", commit, "--", path],
    )?;
    let (header, listed_path) = entry.split_at(
        entry
            .iter()
            .position(|b| *b == b'\t')
            .context("Evidence path does not exist on that side.")?,
    );
    ensure!(
        listed_path
            .strip_prefix(b"\t")
            .and_then(|p| p.strip_suffix(b"\0"))
            == Some(path.as_bytes()),
        "Evidence path does not exist on that side."
    );
    let mut metadata = std::str::from_utf8(header)?.split_whitespace();
    let mode = metadata.next().context("Missing Git file mode.")?;
    ensure!(
        metadata.next() == Some("blob"),
        "Evidence location must name a file."
    );
    let blob = git(
        project,
        [
            "cat-file",
            "blob",
            metadata.next().context("Missing blob ID.")?,
        ],
    )?;
    let textual = mode != "120000" && !blob.contains(&0) && std::str::from_utf8(&blob).is_ok();
    if textual {
        let count = blob.split_inclusive(|b| *b == b'\n').count();
        let lines = location
            .lines
            .as_ref()
            .context("Text evidence requires an inclusive line range.")?;
        ensure!(
            lines.start > 0 && lines.end >= lines.start && lines.end <= count,
            "Evidence lines are outside the blob."
        );
    } else {
        ensure!(
            location.lines.is_none(),
            "Binary and link evidence must use a file location."
        );
    }
    let diff = git(
        project,
        [
            "--literal-pathspecs",
            "diff",
            "--no-color",
            "--no-ext-diff",
            "--no-textconv",
            "--no-renames",
            "--no-indent-heuristic",
            "-U0",
            base,
            candidate,
            "--",
            path,
        ],
    )?;
    if diff.is_empty() {
        return Ok(Attribution::Unchanged);
    }
    let Some(lines) = &location.lines else {
        return Ok(Attribution::Changed);
    };
    for line in diff
        .split(|b| *b == b'\n')
        .filter(|line| line.starts_with(b"@@ "))
    {
        let text = std::str::from_utf8(line).unwrap_or_default();
        let field = text
            .split_whitespace()
            .nth(if location.side == Side::Base { 1 } else { 2 });
        if let Some(range) = field.and_then(|value| value.get(1..)) {
            let (start, count) = range.split_once(',').unwrap_or((range, "1"));
            if let (Ok(start), Ok(count)) = (start.parse::<usize>(), count.parse::<usize>()) {
                if count != 0 && start <= lines.end && lines.start < start.saturating_add(count) {
                    return Ok(Attribution::Changed);
                }
            }
        }
    }
    Ok(Attribution::Context)
}

fn git<I, S>(project: &Path, args: I) -> Result<Vec<u8>>
where
    I: IntoIterator<Item = S>,
    S: AsRef<OsStr>,
{
    let output = Command::new("git")
        .current_dir(project)
        .env_remove("GIT_DIR")
        .env_remove("GIT_WORK_TREE")
        .env("GIT_NO_REPLACE_OBJECTS", "1")
        .env("GIT_NO_LAZY_FETCH", "1")
        .args(args)
        .output()
        .context("Could not run Git.")?;
    ensure!(
        output.status.success(),
        "Git rejected the revision or location: {}",
        String::from_utf8_lossy(&output.stderr).trim()
    );
    Ok(output.stdout)
}
