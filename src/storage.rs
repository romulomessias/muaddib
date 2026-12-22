use anyhow::{bail, ensure, Context, Result};
use rusqlite::{Connection, ErrorCode, TransactionBehavior};
use serde::{de::DeserializeOwned, Serialize};
use std::{
    fs,
    io::{self, Write},
    path::{Path, PathBuf},
    time::Duration,
};
use tempfile::NamedTempFile;

pub fn project_directory(path: &Path) -> Result<PathBuf> {
    let absolute = if path.is_absolute() {
        path.to_owned()
    } else {
        std::env::current_dir()?.join(path)
    };
    ensure!(
        absolute.is_dir(),
        "Project must be an existing directory: {}",
        absolute.display()
    );
    Ok(absolute)
}

pub fn feature_id(id: &str) -> Result<()> {
    ensure!(
        id.split('-').all(|part| !part.is_empty()
            && part
                .bytes()
                .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit())),
        "Invalid feature ID."
    );
    Ok(())
}

pub fn session_path(project: &Path, folder: &str, id: &str) -> Result<PathBuf> {
    feature_id(id)?;
    Ok(project
        .join(".muaddib")
        .join(folder)
        .join(format!("{id}.json")))
}

pub fn read_json<T: DeserializeOwned>(path: &Path) -> Result<T> {
    let bytes = fs::read(path)?;
    Ok(serde_json::from_slice(&bytes)?)
}

pub fn not_found(error: &anyhow::Error) -> bool {
    error
        .downcast_ref::<io::Error>()
        .is_some_and(|e| e.kind() == io::ErrorKind::NotFound)
}

fn publish_json<T: Serialize>(path: &Path, value: &T, create: bool) -> Result<()> {
    let parent = path.parent().context("Missing session directory")?;
    let mut temp = NamedTempFile::new_in(parent)?;
    serde_json::to_writer_pretty(temp.as_file_mut(), value)?;
    temp.write_all(b"\n")?;
    temp.flush()?;
    if create {
        if let Err(e) = fs::hard_link(temp.path(), path) {
            if e.kind() == io::ErrorKind::AlreadyExists {
                bail!("EEXIST: session already exists: {}", path.display());
            }
            return Err(e.into());
        }
    } else {
        temp.persist(path).map_err(|e| e.error)?;
    }
    Ok(())
}

pub fn create<T: Serialize>(path: &Path, value: &T) -> Result<()> {
    fs::create_dir_all(path.parent().context("Missing session directory")?)?;
    publish_json(path, value, true)
}

pub fn with_lock<T>(path: &Path, action: impl FnOnce() -> Result<T>) -> Result<T> {
    fs::create_dir_all(path.parent().context("Missing session directory")?)?;
    let mut lock_name = path.as_os_str().to_os_string();
    lock_name.push(".lock.sqlite");
    let mut lock = Connection::open(PathBuf::from(lock_name))?;
    lock.busy_timeout(Duration::ZERO)?;
    let transaction = match lock.transaction_with_behavior(TransactionBehavior::Immediate) {
        Ok(transaction) => transaction,
        Err(e) if e.sqlite_error_code() == Some(ErrorCode::DatabaseBusy) => {
            bail!("Session is being updated. Try again.")
        }
        Err(e) => return Err(e.into()),
    };
    let result = action()?;
    transaction.commit()?;
    Ok(result)
}

pub fn update<T: Serialize>(path: &Path, change: impl FnOnce() -> Result<T>) -> Result<T> {
    update_with_related(path, None, || change().map(|next| (next, true)))
}

pub fn update_with_related<T: Serialize>(
    path: &Path,
    related: Option<&Path>,
    change: impl FnOnce() -> Result<(T, bool)>,
) -> Result<T> {
    with_lock(path, || {
        let publish = || {
            let (next, changed) = change()?;
            if changed {
                publish_json(path, &next, false)?;
            }
            Ok(next)
        };
        match related {
            Some(path) => with_lock(path, publish),
            None => publish(),
        }
    })
}
