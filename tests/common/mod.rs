#![allow(dead_code)]
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::{
    ffi::OsString,
    fs,
    io::Write,
    path::{Path, PathBuf},
    process::{Command, Output},
};
use tempfile::{NamedTempFile, TempDir};

pub const CLI: &str = env!("CARGO_BIN_EXE_muaddib");
pub const INVALID: &str = "Invalid workflow transition";
pub type Reply = Result<Value, String>;
pub fn spec(summary: &str) -> Value {
    json!({"summary":summary,"requirements":["One"],"implementationSteps":["Two"],"acceptanceCriteria":["Three"]})
}
pub fn digest(contents: impl AsRef<[u8]>) -> String {
    format!("{:x}", Sha256::digest(contents.as_ref()))
}
pub fn string(value: &Value) -> &str {
    value.as_str().expect("expected string")
}
pub fn reply(output: Output) -> Reply {
    if output.status.success() {
        Ok(serde_json::from_slice(&output.stdout).expect("CLI returned invalid JSON"))
    } else {
        Err(String::from_utf8_lossy(&output.stderr).into_owned())
    }
}
pub fn output(command: &mut Command) -> Output {
    command.output().expect("start command")
}
pub fn success(command: &mut Command) -> String {
    let result = output(command);
    assert!(
        result.status.success(),
        "{:?}: {}",
        command,
        String::from_utf8_lossy(&result.stderr)
    );
    String::from_utf8(result.stdout).unwrap()
}
pub fn fails(result: Reply, expected: &str) {
    let message = result.expect_err("command unexpectedly succeeded");
    assert!(
        message.contains(expected),
        "expected {expected:?}, got {message:?}"
    );
}
pub fn persisted(value: &Value) -> Value {
    let mut value = value.clone();
    let map = value.as_object_mut().unwrap();
    map.remove("nextAction");
    map.remove("presentation");
    value
}
pub struct Project {
    pub dir: TempDir,
    pub state_root: TempDir,
    pub path_override: Option<OsString>,
}
impl Project {
    pub fn new() -> Self {
        Self {
            dir: tempfile::tempdir().unwrap(),
            state_root: tempfile::tempdir().unwrap(),
            path_override: None,
        }
    }
    pub fn path(&self) -> &Path {
        self.dir.path()
    }
    pub fn file(&self, path: &str) -> PathBuf {
        self.path().join(path)
    }
    pub fn state_file(&self, path: &str) -> PathBuf {
        muaddib::storage::project_state_directory(self.state_root.path(), self.path())
            .unwrap()
            .join(path)
    }
    pub fn read_state_json(&self, path: &str) -> Value {
        serde_json::from_slice(&fs::read(self.state_file(path)).unwrap()).unwrap()
    }
    pub fn write_state(&self, path: &str, bytes: impl AsRef<[u8]>) {
        let file = self.state_file(path);
        fs::create_dir_all(file.parent().unwrap()).unwrap();
        fs::write(file, bytes).unwrap();
    }
    pub fn write_state_json(&self, path: &str, value: &Value) {
        self.write_state(path, serde_json::to_vec(value).unwrap());
    }
    pub fn write(&self, path: &str, bytes: impl AsRef<[u8]>) {
        let file = self.file(path);
        fs::create_dir_all(file.parent().unwrap()).unwrap();
        fs::write(file, bytes).unwrap();
    }
    pub fn write_json(&self, path: &str, value: &Value) {
        self.write(path, serde_json::to_vec(value).unwrap());
    }
    pub fn read_json(&self, path: &str) -> Value {
        serde_json::from_slice(&fs::read(self.file(path)).unwrap()).unwrap()
    }
    pub fn command(&self, cmd: &str, args: &[&str]) -> Command {
        let mut command = Command::new(CLI);
        command
            .arg(cmd)
            .arg(self.path())
            .args(args)
            .env("MUADDIB_STATE_DIR", self.state_root.path());
        if let Some(path) = &self.path_override {
            command.env("PATH", path);
        }
        command
    }
    pub fn run(&self, cmd: &str, args: &[&str]) -> Reply {
        reply(output(&mut self.command(cmd, args)))
    }
    pub fn input(&self, cmd: &str, id: &str, value: &Value, tokens: &[&str]) -> Reply {
        let mut file = NamedTempFile::new_in(self.path()).unwrap();
        file.write_all(&serde_json::to_vec(value).unwrap()).unwrap();
        self.run(
            cmd,
            &[&[id, file.path().to_str().unwrap()], tokens].concat(),
        )
    }
    pub fn record(&self, id: &str, value: &Value) -> Reply {
        self.input("record-spec", id, value, &[])
    }
    pub fn create(&self, id: &str, summary: &str) -> Value {
        self.record(id, &spec(summary)).unwrap()
    }
    pub fn status(&self, id: &str) -> Value {
        self.run("status", &[id]).unwrap()
    }
    pub fn revise(&self, id: &str, value: &Value, base: &Value) -> Reply {
        self.input(
            "revise-spec",
            id,
            value,
            &[string(&base["specHash"]), string(&base["versionId"])],
        )
    }
    pub fn decide(&self, id: &str, base: &Value, feedback: Option<&str>) -> Reply {
        let mut args = vec![id, string(&base["specHash"]), string(&base["versionId"])];
        if let Some(feedback) = feedback {
            args.push(feedback);
            self.run("request-changes", &args)
        } else {
            self.run("approve", &args)
        }
    }
    pub fn approve(&self, id: &str) -> Value {
        self.decide(id, &self.status(id), None).unwrap()
    }
    pub fn progress(&self, id: &str, value: &str) -> Reply {
        self.run("progress", &[id, value])
    }
    pub fn design(&self, id: &str, event: &Value) -> Reply {
        self.input("design", id, event, &[])
    }
    pub fn design_status(&self, id: &str) -> Value {
        self.run("design", &[id]).unwrap()
    }
    pub fn fingerprint(&self, root: &str, path: &str, id: &str) -> String {
        success(&mut self.command("design-fingerprint", &[root, path, id]))
            .trim()
            .to_owned()
    }
}
pub struct Design<'a> {
    pub project: &'a Project,
    pub id: &'a str,
    pub state: Value,
}
impl<'a> Design<'a> {
    pub fn start(project: &'a Project, id: &'a str, tool: Option<&str>) -> Self {
        let mut event = json!({"type":"start","brief":"Book a drop-off slot."});
        if let Some(tool) = tool {
            event["tool"] = json!(tool);
        }
        let state = project.design(id, &event).unwrap();
        Self { project, id, state }
    }
    pub fn event(&self, mut event: Value) -> Reply {
        if event.get("expectedCheckpoint").is_none() {
            event["expectedCheckpoint"] = self.state["checkpoint"].clone();
        }
        self.project.design(self.id, &event)
    }
    pub fn record(&mut self, event: Value) {
        self.state = self.event(event).unwrap();
    }
    pub fn read(&self) -> Value {
        self.project.design_status(self.id)
    }
    pub fn latest(&self) -> Value {
        self.state["revisions"]
            .as_array()
            .unwrap()
            .last()
            .unwrap()
            .clone()
    }
}
