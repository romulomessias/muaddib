import assert from "node:assert/strict";
import { mkdtemp, readFile, rm, writeFile } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join } from "node:path";
import test from "node:test";
import { createSession, decideSession, listSessions, loadSession, migrateSession, reviseSession, setProgress } from "../dist/session.js";

test("decisions survive reload and protect the saved specification", async () => {
  const project = await mkdtemp(join(tmpdir(), "maestro-session-"));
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
    const path = join(project, ".maestro", "sessions", "task.json");
    const edited = JSON.parse(await readFile(path, "utf8"));
    edited.spec.summary = "Altered";
    await writeFile(path, JSON.stringify(edited));
    await assert.rejects(loadSession(project, "task"), /spec changed/);
  } finally {
    await rm(project, { recursive: true, force: true });
  }
});

test("records a valid request for changes", async () => {
  const project = await mkdtemp(join(tmpdir(), "maestro-session-"));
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
  const project = await mkdtemp(join(tmpdir(), "maestro-features-"));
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

test("migration preserves the original session and refuses to overwrite", async () => {
  const project = await mkdtemp(join(tmpdir(), "maestro-migrate-"));
  try {
    await createSession(project, "old", { summary: "Existing" });
    await decideSession(project, "old", "approved", "");
    const current = await loadSession(project, "old");
    const { featureId, implementationProgress, ...legacy } = current;
    const legacyPath = join(project, ".maestro", "session.json");
    await writeFile(legacyPath, JSON.stringify(legacy));
    await migrateSession(project, "migrated");
    assert.equal((await loadSession(project, "migrated")).phase, "approved");
    assert.deepEqual(JSON.parse(await readFile(legacyPath, "utf8")), legacy);
    await assert.rejects(migrateSession(project, "migrated"), /EEXIST/);
  } finally {
    await rm(project, { recursive: true, force: true });
  }
});

test("revisions preserve decisions and require approval again", async () => {
  const project = await mkdtemp(join(tmpdir(), "maestro-revision-"));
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
