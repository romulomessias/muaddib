import assert from "node:assert/strict"
import { mkdtemp, readFile, readdir, rm, writeFile } from "node:fs/promises"
import { tmpdir } from "node:os"
import { spawn } from "node:child_process"
import { once } from "node:events"
import { pathToFileURL } from "node:url"
import { join } from "node:path"
import test from "node:test"
import {
  createSession,
  decideSession,
  listSessions,
  loadSession,
  reviseSession,
  setProgress,
} from "../dist/session.js"

const decide = async (project, id, decision, feedback) => {
  const s = await loadSession(project, id)
  return decideSession(project, id, decision, feedback, s.specHash, s.versionId)
}
const revise = async (project, id, spec) => {
  const s = await loadSession(project, id)
  return reviseSession(project, id, spec, s.specHash, s.versionId)
}

test("decisions survive reload and protect the saved specification", async () => {
  const project = await mkdtemp(join(tmpdir(), "muaddib-session-"))
  try {
    await createSession(project, "task", { summary: "Add a task" })
    await assert.rejects(
      createSession(project, "task", { summary: "Overwrite" }),
      /EEXIST/,
    )
    const original = await loadSession(project, "task")
    for (const feedback of ["", "  "]) {
      await assert.rejects(
        decide(project, "task", "changes_requested", feedback),
        /Invalid workflow transition/,
      )
      assert.deepEqual(await loadSession(project, "task"), original)
    }
    await decide(project, "task", "approved", "")
    assert.equal((await loadSession(project, "task")).phase, "approved")
    await assert.rejects(
      decide(project, "task", "approved", ""),
      /Invalid workflow transition/,
    )
    const path = join(project, ".muaddib", "sessions", "task.json")
    const edited = JSON.parse(await readFile(path, "utf8"))
    edited.spec.summary = "Altered"
    await writeFile(path, JSON.stringify(edited))
    await assert.rejects(loadSession(project, "task"), /spec changed/)
  } finally {
    await rm(project, { recursive: true, force: true })
  }
})

test("records a valid request for changes", async () => {
  const project = await mkdtemp(join(tmpdir(), "muaddib-session-"))
  try {
    await createSession(project, "task", { summary: "Add a task" })
    await decide(project, "task", "changes_requested", "Clarify the plan")
    const session = await loadSession(project, "task")
    assert.equal(session.phase, "changes_requested")
    assert.equal(session.feedback, "Clarify the plan")
  } finally {
    await rm(project, { recursive: true, force: true })
  }
})

test("features have independent approvals and progress", async () => {
  const project = await mkdtemp(join(tmpdir(), "muaddib-features-"))
  try {
    await Promise.all(
      ["first", "second"].map((id) =>
        createSession(project, id, { summary: id }),
      ),
    )
    await assert.rejects(
      createSession(project, "../escape", {}),
      /Invalid feature ID/,
    )
    await assert.rejects(
      setProgress(project, "first", "in_progress"),
      /Invalid workflow transition/,
    )
    await Promise.all([
      decide(project, "first", "approved", ""),
      decide(project, "second", "changes_requested", "Clarify"),
    ])
    await setProgress(project, "first", "in_progress")
    assert.deepEqual(
      (await listSessions(project)).map((s) => [
        s.featureId,
        s.phase,
        s.implementationProgress,
      ]),
      [
        ["first", "approved", "in_progress"],
        ["second", "changes_requested", "not_started"],
      ],
    )
  } finally {
    await rm(project, { recursive: true, force: true })
  }
})

test("revisions preserve decisions and require approval again", async () => {
  const project = await mkdtemp(join(tmpdir(), "muaddib-revision-"))
  try {
    await createSession(project, "task", { summary: "Original" })
    await decide(project, "task", "changes_requested", "Clarify")
    await assert.rejects(
      revise(project, "task", { summary: "Original" }),
      /Invalid workflow transition/,
    )
    await revise(project, "task", { summary: "Revised" })
    let session = await loadSession(project, "task")
    assert.equal(session.phase, "awaiting_approval")
    assert.equal(session.feedback, "")
    assert.equal(session.previousVersions[0].feedback, "Clarify")
    assert.deepEqual(session.previousVersions[0].spec, { summary: "Original" })
    await assert.rejects(
      setProgress(project, "task", "in_progress"),
      /Invalid workflow transition/,
    )
    await decide(project, "task", "approved", "")
    await revise(project, "task", { summary: "Revised again" })
    session = await loadSession(project, "task")
    assert.equal(session.phase, "awaiting_approval")
    assert.equal(session.previousVersions[1].phase, "approved")
    await decide(project, "task", "approved", "")
    await setProgress(project, "task", "in_progress")
    await assert.rejects(
      revise(project, "task", { summary: "Too late" }),
      /Invalid workflow transition/,
    )
    assert.equal(
      (await loadSession(project, "task")).spec.summary,
      "Revised again",
    )
  } finally {
    await rm(project, { recursive: true, force: true })
  }
})

test("concurrent creation preserves one complete session without overwriting", async () => {
  const project = await mkdtemp(join(tmpdir(), "muaddib-create-"))
  try {
    const results = await Promise.allSettled([
      createSession(project, "task", { summary: "First" }),
      createSession(project, "task", { summary: "Second" }),
    ])
    assert.equal(
      results.filter((result) => result.status === "fulfilled").length,
      1,
    )
    const failure = results.find((result) => result.status === "rejected")
    assert.equal(failure.reason.code, "EEXIST")
    const session = await loadSession(project, "task")
    assert.ok(["First", "Second"].includes(session.spec.summary))
    assert.deepEqual(await readdir(join(project, ".muaddib", "sessions")), [
      "task.json",
    ])
  } finally {
    await rm(project, { recursive: true, force: true })
  }
})

test("progress cannot reset after starting, and completed work can be reopened", async () => {
  const project = await mkdtemp(join(tmpdir(), "muaddib-progress-"))
  try {
    await createSession(project, "task", { summary: "Original" })
    await setProgress(project, "task", "not_started")
    await decide(project, "task", "approved", "")
    await setProgress(project, "task", "in_progress")
    await setProgress(project, "task", "in_progress")
    await assert.rejects(
      setProgress(project, "task", "not_started"),
      /Invalid workflow transition/,
    )
    await assert.rejects(
      revise(project, "task", { summary: "Changed" }),
      /Invalid workflow transition/,
    )
    await setProgress(project, "task", "completed")
    await setProgress(project, "task", "completed")
    await assert.rejects(
      setProgress(project, "task", "not_started"),
      /Invalid workflow transition/,
    )
    await setProgress(project, "task", "in_progress")
    assert.equal(
      (await loadSession(project, "task")).implementationProgress,
      "in_progress",
    )
    await createSession(project, "direct", { summary: "Other" })
    await decide(project, "direct", "approved", "")
    await setProgress(project, "direct", "completed")
    assert.equal(
      (await loadSession(project, "direct")).implementationProgress,
      "completed",
    )
  } finally {
    await rm(project, { recursive: true, force: true })
  }
})

test(
  "a killed updater releases its lock, preserves JSON and allows retry",
  { skip: process.platform === "win32", timeout: 10000 },
  async () => {
    const project = await mkdtemp(join(tmpdir(), "muaddib-lock-"))
    let holder
    try {
      await createSession(project, "task", { summary: "Original" })
      const before = await loadSession(project, "task")
      const sessionPath = join(project, ".muaddib", "sessions", "task.json")
      const moduleUrl = pathToFileURL(
        join(process.cwd(), "dist", "session.js"),
      ).href
      const script = `
      const fs = require("node:fs/promises");
      fs.rename = async () => { console.log("locked"); await new Promise(() => setInterval(() => {}, 1000)); };
      require("node:module").syncBuiltinESMExports();
      import(process.argv[2]).then(m => m.loadSession(process.argv[1], "task").then(s => m.decideSession(process.argv[1], "task", "approved", "", s.specHash, s.versionId)));
    `
      holder = spawn(
        process.execPath,
        ["--no-warnings", "-e", script, project, moduleUrl],
        { stdio: ["ignore", "pipe", "pipe"] },
      )
      const event = await Promise.race([
        once(holder.stdout, "data").then(([chunk]) => chunk.toString().trim()),
        once(holder, "exit").then(([code]) => `exited:${code}`),
      ])
      assert.equal(event, "locked")
      await assert.rejects(
        decide(project, "task", "approved", ""),
        /Session is being updated/,
      )
      assert.deepEqual(await listSessions(project), [before])
      const exited = once(holder, "exit")
      holder.kill("SIGKILL")
      await exited
      holder = undefined
      assert.deepEqual(JSON.parse(await readFile(sessionPath, "utf8")), before)
      await decide(project, "task", "approved", "")
      assert.equal((await loadSession(project, "task")).phase, "approved")
      assert.deepEqual(
        (await listSessions(project)).map((session) => session.featureId),
        ["task"],
      )
    } finally {
      if (holder && holder.exitCode === null && holder.signalCode === null) {
        const exited = once(holder, "exit")
        holder.kill("SIGKILL")
        await exited
      }
      await rm(project, { recursive: true, force: true })
    }
  },
)

test("concurrent updates in one process fail promptly without losing state", async () => {
  const project = await mkdtemp(join(tmpdir(), "muaddib-concurrent-update-"))
  try {
    await createSession(project, "task", { summary: "Original" })
    const results = await Promise.allSettled([
      decide(project, "task", "approved", ""),
      decide(project, "task", "approved", ""),
    ])
    assert.equal(
      results.filter((result) => result.status === "fulfilled").length,
      1,
    )
    assert.match(
      results.find((result) => result.status === "rejected").reason.message,
      /Session is being updated/,
    )
    assert.equal((await loadSession(project, "task")).phase, "approved")
  } finally {
    await rm(project, { recursive: true, force: true })
  }
})

test("decisions reject a stale presented specification", async () => {
  const project = await mkdtemp(join(tmpdir(), "muaddib-stale-decision-"))
  try {
    await createSession(project, "task", { summary: "Original" })
    const original = await loadSession(project, "task")
    await revise(project, "task", { summary: "Revised" })
    const revised = await loadSession(project, "task")
    for (const [decision, feedback] of [
      ["approved", ""],
      ["changes_requested", "Clarify"],
    ]) {
      await assert.rejects(
        decideSession(
          project,
          "task",
          decision,
          feedback,
          original.specHash,
          original.versionId,
        ),
        /Invalid workflow transition/,
      )
      assert.deepEqual(await loadSession(project, "task"), revised)
    }
    await assert.rejects(
      decideSession(project, "task", "approved", ""),
      /Invalid workflow transition/,
    )
    await decideSession(
      project,
      "task",
      "changes_requested",
      "Clarify",
      revised.specHash,
      revised.versionId,
    )
    assert.equal(
      (await loadSession(project, "task")).phase,
      "changes_requested",
    )
  } finally {
    await rm(project, { recursive: true, force: true })
  }
})

test("approved specifications accept change requests only before implementation", async () => {
  const project = await mkdtemp(join(tmpdir(), "muaddib-approved-request-"))
  try {
    await createSession(project, "task", { summary: "Original" })
    await decide(project, "task", "approved", "")
    const approved = await loadSession(project, "task")
    await decideSession(
      project,
      "task",
      "changes_requested",
      "Clarify",
      approved.specHash,
      approved.versionId,
    )
    const requested = await loadSession(project, "task")
    assert.equal(requested.phase, "changes_requested")
    assert.equal(requested.feedback, "Clarify")
    assert.equal(requested.previousVersions[0].phase, "approved")
    assert.equal(requested.previousVersions[0].specHash, approved.specHash)
    await assert.rejects(
      setProgress(project, "task", "in_progress"),
      /Invalid workflow transition/,
    )
    await reviseSession(
      project,
      "task",
      { summary: "Revised" },
      approved.specHash,
      approved.versionId,
    )
    const revised = await loadSession(project, "task")
    assert.equal(revised.phase, "awaiting_approval")
    assert.deepEqual(
      revised.previousVersions.map((v) => v.phase),
      ["approved", "changes_requested"],
    )
    await decide(project, "task", "approved", "")
    await setProgress(project, "task", "in_progress")
    const started = await loadSession(project, "task")
    await assert.rejects(
      decideSession(
        project,
        "task",
        "changes_requested",
        "Revise",
        started.specHash,
        started.versionId,
      ),
      /Invalid workflow transition/,
    )
    assert.deepEqual(await loadSession(project, "task"), started)
  } finally {
    await rm(project, { recursive: true, force: true })
  }
})

test("stale Architect revisions cannot replace a newer approved specification", async () => {
  const project = await mkdtemp(join(tmpdir(), "muaddib-stale-revision-"))
  try {
    await createSession(project, "task", { summary: "Original" })
    const old = await loadSession(project, "task")
    await reviseSession(
      project,
      "task",
      { summary: "Newer" },
      old.specHash,
      old.versionId,
    )
    await decide(project, "task", "approved", "")
    const approved = await loadSession(project, "task")
    await assert.rejects(
      reviseSession(
        project,
        "task",
        { summary: "Stale" },
        old.specHash,
        old.versionId,
      ),
      /Invalid workflow transition/,
    )
    assert.deepEqual(await loadSession(project, "task"), approved)
  } finally {
    await rm(project, { recursive: true, force: true })
  }
})

test("reverted content is a new version and rejects stale decisions and revisions", async () => {
  const project = await mkdtemp(join(tmpdir(), "muaddib-aba-"))
  try {
    await createSession(project, "task", { summary: "A" })
    const first = await loadSession(project, "task")
    await decideSession(
      project,
      "task",
      "approved",
      "",
      first.specHash,
      first.versionId,
    )
    await reviseSession(
      project,
      "task",
      { summary: "B" },
      first.specHash,
      first.versionId,
    )
    const second = await loadSession(project, "task")
    await reviseSession(
      project,
      "task",
      { summary: "A" },
      second.specHash,
      second.versionId,
    )
    const reverted = await loadSession(project, "task")
    assert.equal(reverted.specHash, first.specHash)
    assert.notEqual(reverted.versionId, first.versionId)
    for (const [decision, feedback] of [
      ["approved", ""],
      ["changes_requested", "Clarify"],
    ]) {
      await assert.rejects(
        decideSession(
          project,
          "task",
          decision,
          feedback,
          first.specHash,
          first.versionId,
        ),
        /Invalid workflow transition/,
      )
      assert.deepEqual(await loadSession(project, "task"), reverted)
    }
    await assert.rejects(
      reviseSession(
        project,
        "task",
        { summary: "Stale" },
        first.specHash,
        first.versionId,
      ),
      /Invalid workflow transition/,
    )
    assert.deepEqual(await loadSession(project, "task"), reverted)
    await decideSession(
      project,
      "task",
      "approved",
      "",
      reverted.specHash,
      reverted.versionId,
    )
    assert.equal((await loadSession(project, "task")).phase, "approved")
  } finally {
    await rm(project, { recursive: true, force: true })
  }
})

test("a session missing its required version is rejected without changing its file", async () => {
  const project = await mkdtemp(join(tmpdir(), "muaddib-invalid-version-"))
  try {
    await createSession(project, "task", { summary: "Existing" })
    const path = join(project, ".muaddib", "sessions", "task.json")
    const invalid = JSON.parse(await readFile(path, "utf8"))
    delete invalid.versionId
    const bytes = JSON.stringify(invalid)
    await writeFile(path, bytes)
    await assert.rejects(loadSession(project, "task"))
    await assert.rejects(
      decideSession(
        project,
        "task",
        "approved",
        "",
        invalid.specHash,
        "missing",
      ),
    )
    assert.equal(await readFile(path, "utf8"), bytes)
  } finally {
    await rm(project, { recursive: true, force: true })
  }
})

test("mutation returns its committed snapshot even after a subsequent update", async () => {
  const project = await mkdtemp(join(tmpdir(), "muaddib-result-"))
  try {
    const created = await createSession(project, "task", {
      summary: "Original",
    })
    const approved = await decideSession(
      project,
      "task",
      "approved",
      "",
      created.specHash,
      created.versionId,
    )
    const progressed = await setProgress(project, "task", "in_progress")
    assert.equal(approved.implementationProgress, "not_started")
    assert.equal(progressed.implementationProgress, "in_progress")
    assert.deepEqual(progressed, await loadSession(project, "task"))
  } finally {
    await rm(project, { recursive: true, force: true })
  }
})
