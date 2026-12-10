import assert from "node:assert/strict";
import { mkdtemp, readFile, readdir, rm, writeFile } from "node:fs/promises";
import { tmpdir } from "node:os";
import { spawn } from "node:child_process";
import { once } from "node:events";
import { pathToFileURL } from "node:url";
import { join } from "node:path";
import test from "node:test";
import { createSession, decideSession, listSessions, loadSession, reviseSession, setProgress } from "../dist/session.js";

test("decisions survive reload and protect the saved specification", async () => {
  const project = await mkdtemp(join(tmpdir(), "muaddib-session-"));
  try {
    await createSession(project, "task", { summary: "Add a task" });
    await assert.rejects(createSession(project, "task", { summary: "Overwrite" }), /EEXIST/);
    const original = await loadSession(project, "task");
    for (const feedback of ["", "  "]) {
      await assert.rejects(decideSession(project, "task", "changes_requested", feedback), /Feedback is required/);
      assert.deepEqual(await loadSession(project, "task"), original);
    }
    await decideSession(project, "task", "approved", "");
    assert.equal((await loadSession(project, "task")).phase, "approved");
    await assert.rejects(decideSession(project, "task", "approved", ""), /already/);
    const path = join(project, ".muaddib", "sessions", "task.json");
    const edited = JSON.parse(await readFile(path, "utf8"));
    edited.spec.summary = "Altered";
    await writeFile(path, JSON.stringify(edited));
    await assert.rejects(loadSession(project, "task"), /spec changed/);
  } finally {
    await rm(project, { recursive: true, force: true });
  }
});

test("records a valid request for changes", async () => {
  const project = await mkdtemp(join(tmpdir(), "muaddib-session-"));
  try {
    await createSession(project, "task", { summary: "Add a task" });
    await decideSession(project, "task", "changes_requested", "Clarify the plan");
    const session = await loadSession(project, "task");
    assert.equal(session.phase, "changes_requested");
    assert.equal(session.feedback, "Clarify the plan");
  } finally {
    await rm(project, { recursive: true, force: true });
  }
});

test("features have independent approvals and progress", async () => {
  const project = await mkdtemp(join(tmpdir(), "muaddib-features-"));
  try {
    await Promise.all(["first", "second"].map(id => createSession(project, id, { summary: id })));
    await assert.rejects(createSession(project, "../escape", {}), /Invalid feature ID/);
    await assert.rejects(setProgress(project, "first", "in_progress"), /approved/);
    await Promise.all([
      decideSession(project, "first", "approved", ""),
      decideSession(project, "second", "changes_requested", "Clarify")
    ]);
    await setProgress(project, "first", "in_progress");
    assert.deepEqual((await listSessions(project)).map(s => [s.featureId, s.phase, s.implementationProgress]), [
      ["first", "approved", "in_progress"], ["second", "changes_requested", "not_started"]
    ]);
  } finally {
    await rm(project, { recursive: true, force: true });
  }
});

test("revisions preserve decisions and require approval again", async () => {
  const project = await mkdtemp(join(tmpdir(), "muaddib-revision-"));
  try {
    await createSession(project, "task", { summary: "Original" });
    await decideSession(project, "task", "changes_requested", "Clarify");
    await assert.rejects(reviseSession(project, "task", { summary: "Original" }), /unchanged/);
    await reviseSession(project, "task", { summary: "Revised" });
    let session = await loadSession(project, "task");
    assert.equal(session.phase, "awaiting_approval");
    assert.equal(session.feedback, "");
    assert.equal(session.previousVersions[0].feedback, "Clarify");
    assert.deepEqual(session.previousVersions[0].spec, { summary: "Original" });
    await assert.rejects(setProgress(project, "task", "in_progress"), /approved/);
    await decideSession(project, "task", "approved", "");
    await reviseSession(project, "task", { summary: "Revised again" });
    session = await loadSession(project, "task");
    assert.equal(session.phase, "awaiting_approval");
    assert.equal(session.previousVersions[1].phase, "approved");
    await decideSession(project, "task", "approved", "");
    await setProgress(project, "task", "in_progress");
    await assert.rejects(reviseSession(project, "task", { summary: "Too late" }), /implementation has started/);
    assert.equal((await loadSession(project, "task")).spec.summary, "Revised again");
  } finally {
    await rm(project, { recursive: true, force: true });
  }
});


test("concurrent creation preserves one complete session without overwriting", async () => {
  const project = await mkdtemp(join(tmpdir(), "muaddib-create-"));
  try {
    const results = await Promise.allSettled([
      createSession(project, "task", { summary: "First" }),
      createSession(project, "task", { summary: "Second" }),
    ]);
    assert.equal(results.filter(result => result.status === "fulfilled").length, 1);
    const failure = results.find(result => result.status === "rejected");
    assert.equal(failure.reason.code, "EEXIST");
    const session = await loadSession(project, "task");
    assert.ok(["First", "Second"].includes(session.spec.summary));
    assert.deepEqual(await readdir(join(project, ".muaddib", "sessions")), ["task.json"]);
  } finally {
    await rm(project, { recursive: true, force: true });
  }
});


test("progress cannot reset after starting, and completed work can be reopened", async () => {
  const project = await mkdtemp(join(tmpdir(), "muaddib-progress-"));
  try {
    await createSession(project, "task", { summary: "Original" });
    await setProgress(project, "task", "not_started");
    await decideSession(project, "task", "approved", "");
    await setProgress(project, "task", "in_progress");
    await setProgress(project, "task", "in_progress");
    await assert.rejects(setProgress(project, "task", "not_started"), /Cannot reset/);
    await assert.rejects(reviseSession(project, "task", { summary: "Changed" }), /implementation has started/);
    await setProgress(project, "task", "completed");
    await setProgress(project, "task", "completed");
    await assert.rejects(setProgress(project, "task", "not_started"), /Cannot reset/);
    await setProgress(project, "task", "in_progress");
    assert.equal((await loadSession(project, "task")).implementationProgress, "in_progress");
    await createSession(project, "direct", { summary: "Other" });
    await decideSession(project, "direct", "approved", "");
    await setProgress(project, "direct", "completed");
    assert.equal((await loadSession(project, "direct")).implementationProgress, "completed");
  } finally {
    await rm(project, { recursive: true, force: true });
  }
});


test("a killed updater releases its lock, preserves JSON and allows retry", { skip: process.platform === "win32", timeout: 10000 }, async () => {
  const project = await mkdtemp(join(tmpdir(), "muaddib-lock-"));
  let holder;
  try {
    await createSession(project, "task", { summary: "Original" });
    const before = await loadSession(project, "task");
    const sessionPath = join(project, ".muaddib", "sessions", "task.json");
    const moduleUrl = pathToFileURL(join(process.cwd(), "dist", "session.js")).href;
    const script = `
      const fs = require("node:fs/promises");
      fs.rename = async () => { console.log("locked"); await new Promise(() => setInterval(() => {}, 1000)); };
      require("node:module").syncBuiltinESMExports();
      import(process.argv[2]).then(m => m.decideSession(process.argv[1], "task", "approved", ""));
    `;
    holder = spawn(process.execPath, ["--no-warnings", "-e", script, project, moduleUrl], { stdio: ["ignore", "pipe", "pipe"] });
    const event = await Promise.race([
      once(holder.stdout, "data").then(([chunk]) => chunk.toString().trim()),
      once(holder, "exit").then(([code]) => `exited:${code}`),
    ]);
    assert.equal(event, "locked");
    await assert.rejects(decideSession(project, "task", "approved", ""), /Session is being updated/);
    assert.deepEqual(await listSessions(project), [before]);
    const exited = once(holder, "exit");
    holder.kill("SIGKILL");
    await exited;
    holder = undefined;
    assert.deepEqual(JSON.parse(await readFile(sessionPath, "utf8")), before);
    await decideSession(project, "task", "approved", "");
    assert.equal((await loadSession(project, "task")).phase, "approved");
    assert.deepEqual((await listSessions(project)).map(session => session.featureId), ["task"]);
  } finally {
    if (holder && holder.exitCode === null && holder.signalCode === null) { const exited = once(holder, "exit"); holder.kill("SIGKILL"); await exited; }
    await rm(project, { recursive: true, force: true });
  }
});

test("concurrent updates in one process fail promptly without losing state", async () => {
  const project = await mkdtemp(join(tmpdir(), "muaddib-concurrent-update-"));
  try {
    await createSession(project, "task", { summary: "Original" });
    const results = await Promise.allSettled([
      decideSession(project, "task", "approved", ""),
      decideSession(project, "task", "approved", ""),
    ]);
    assert.equal(results.filter(result => result.status === "fulfilled").length, 1);
    assert.match(results.find(result => result.status === "rejected").reason.message, /Session is being updated/);
    assert.equal((await loadSession(project, "task")).phase, "approved");
  } finally {
    await rm(project, { recursive: true, force: true });
  }
});
