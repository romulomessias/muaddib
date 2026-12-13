import assert from "node:assert/strict"
import { execFileSync } from "node:child_process"
import { mkdtemp, readFile, rm, writeFile } from "node:fs/promises"
import { tmpdir } from "node:os"
import { join } from "node:path"
import test from "node:test"

const tokens = ({ specHash, versionId }) => [specHash, versionId]

test("CLI reports the next action across the specification lifecycle", async () => {
  const project = await mkdtemp(join(tmpdir(), "muaddib-next-action-"))
  const input = join(project, "spec.json")
  const run = (...args) =>
    JSON.parse(
      execFileSync(process.execPath, ["dist/index.js", ...args], {
        encoding: "utf8",
        stdio: ["ignore", "pipe", "pipe"],
      }),
    )
  try {
    const spec = {
      summary: "Original",
      requirements: ["One"],
      implementationSteps: ["Two"],
      acceptanceCriteria: ["Three"],
    }
    await writeFile(input, JSON.stringify(spec))
    const initial = run("record-spec", project, "task", input)
    assert.equal(initial.nextAction, "await_user_decision")
    assert.equal(
      run("status", project, "task").nextAction,
      "await_user_decision",
    )
    assert.equal(run("list", project)[0].nextAction, "await_user_decision")
    const requested = run(
      "request-changes",
      project,
      "task",
      ...tokens(initial),
      "Clarify",
    )
    assert.equal(requested.nextAction, "delegate_revision_to_architect")
    assert.equal(
      run("status", project, "task").nextAction,
      "delegate_revision_to_architect",
    )
    await writeFile(input, JSON.stringify({ ...spec, summary: "Revised" }))
    const revised = run(
      "revise-spec",
      project,
      "task",
      input,
      ...tokens(requested),
    )
    assert.equal(revised.nextAction, "await_user_decision")
    assert.equal(
      run("approve", project, "task", ...tokens(revised)).nextAction,
      "complete",
    )
    assert.equal(run("status", project, "task").nextAction, "complete")
    const saved = JSON.parse(
      await readFile(
        join(project, ".muaddib", "sessions", "task.json"),
        "utf8",
      ),
    )
    assert.equal("nextAction" in saved, false)
  } finally {
    await rm(project, { recursive: true, force: true })
  }
})

test("records a valid specification and preserves it across commands", async () => {
  const project = await mkdtemp(join(tmpdir(), "muaddib-record-"))
  const input = join(project, "spec.json")
  const run = (...args) =>
    execFileSync(process.execPath, ["dist/index.js", ...args], {
      encoding: "utf8",
      stdio: ["ignore", "pipe", "pipe"],
    })
  try {
    await writeFile(input, JSON.stringify({ summary: "Example" }))
    assert.throws(() => run("record-spec", project, "example", input))
    await writeFile(
      input,
      JSON.stringify({
        summary: "Example",
        requirements: ["One"],
        implementationSteps: ["Two"],
        acceptanceCriteria: ["Three"],
      }),
    )
    assert.equal(
      JSON.parse(run("record-spec", project, "example", input)).phase,
      "awaiting_approval",
    )
    assert.throws(() => run("record-spec", project, "example", input))
    assert.equal(
      JSON.parse(
        run(
          "approve",
          project,
          "example",
          ...tokens(JSON.parse(run("status", project, "example"))),
        ),
      ).phase,
      "approved",
    )
    assert.equal(
      JSON.parse(run("status", project, "example")).phase,
      "approved",
    )
    await writeFile(input, JSON.stringify({ summary: "Invalid revision" }))
    assert.throws(() =>
      run(
        "revise-spec",
        project,
        "example",
        input,
        ...tokens(JSON.parse(run("status", project, "example"))),
      ),
    )
    assert.equal(
      JSON.parse(run("status", project, "example")).phase,
      "approved",
    )
    await writeFile(
      input,
      JSON.stringify({
        summary: "Updated",
        requirements: ["One"],
        implementationSteps: ["Two"],
        acceptanceCriteria: ["Three"],
      }),
    )
    const revised = JSON.parse(
      run(
        "revise-spec",
        project,
        "example",
        input,
        ...tokens(JSON.parse(run("status", project, "example"))),
      ),
    )
    assert.equal(revised.phase, "awaiting_approval")
    assert.equal(revised.previousVersions[0].phase, "approved")
    assert.equal(
      JSON.parse(
        run(
          "approve",
          project,
          "example",
          ...tokens(JSON.parse(run("status", project, "example"))),
        ),
      ).phase,
      "approved",
    )
  } finally {
    await rm(project, { recursive: true, force: true })
  }
})

test("CLI rejects decisions for an older presented specification", async () => {
  const project = await mkdtemp(join(tmpdir(), "muaddib-stale-cli-"))
  const input = join(project, "spec.json")
  const run = (...args) =>
    execFileSync(process.execPath, ["dist/index.js", ...args], {
      encoding: "utf8",
      stdio: ["ignore", "pipe", "pipe"],
    })
  try {
    const original = {
      summary: "Original",
      requirements: ["One"],
      implementationSteps: ["Two"],
      acceptanceCriteria: ["Three"],
    }
    await writeFile(input, JSON.stringify(original))
    const old = JSON.parse(run("record-spec", project, "task", input))
    await writeFile(input, JSON.stringify({ ...original, summary: "Revised" }))
    const revised = JSON.parse(
      run("revise-spec", project, "task", input, old.specHash, old.versionId),
    )
    assert.throws(
      () => run("approve", project, "task", old.specHash, old.versionId),
      /Invalid workflow transition/,
    )
    assert.throws(
      () =>
        run(
          "request-changes",
          project,
          "task",
          old.specHash,
          old.versionId,
          "Clarify",
        ),
      /Invalid workflow transition/,
    )
    assert.deepEqual(JSON.parse(run("status", project, "task")), revised)
    assert.equal(
      JSON.parse(
        run(
          "request-changes",
          project,
          "task",
          revised.specHash,
          revised.versionId,
          "Clarify",
        ),
      ).phase,
      "changes_requested",
    )
  } finally {
    await rm(project, { recursive: true, force: true })
  }
})

test("CLI safely handles changes after approval and stale revisions", async () => {
  const project = await mkdtemp(
    join(tmpdir(), "muaddib-approved-revision-cli-"),
  )
  const input = join(project, "spec.json")
  const run = (...args) =>
    execFileSync(process.execPath, ["dist/index.js", ...args], {
      encoding: "utf8",
      stdio: ["ignore", "pipe", "pipe"],
    })
  try {
    const original = {
      summary: "Original",
      requirements: ["One"],
      implementationSteps: ["Two"],
      acceptanceCriteria: ["Three"],
    }
    await writeFile(input, JSON.stringify(original))
    const old = JSON.parse(run("record-spec", project, "task", input))
    run("approve", project, "task", old.specHash, old.versionId)
    const requested = JSON.parse(
      run(
        "request-changes",
        project,
        "task",
        old.specHash,
        old.versionId,
        "Clarify",
      ),
    )
    assert.equal(requested.phase, "changes_requested")
    assert.equal(requested.previousVersions[0].phase, "approved")
    await writeFile(input, JSON.stringify({ ...original, summary: "Newer" }))
    const newer = JSON.parse(
      run("revise-spec", project, "task", input, old.specHash, old.versionId),
    )
    const approved = JSON.parse(
      run("approve", project, "task", newer.specHash, newer.versionId),
    )
    await writeFile(input, JSON.stringify({ ...original, summary: "Stale" }))
    assert.throws(
      () =>
        run("revise-spec", project, "task", input, old.specHash, old.versionId),
      /Invalid workflow transition/,
    )
    assert.deepEqual(JSON.parse(run("status", project, "task")), approved)
    run("progress", project, "task", "in_progress")
    assert.throws(
      () =>
        run(
          "request-changes",
          project,
          "task",
          newer.specHash,
          newer.versionId,
          "Clarify again",
        ),
      /Invalid workflow transition/,
    )
  } finally {
    await rm(project, { recursive: true, force: true })
  }
})

test("CLI rejects an old version even if the specification returns to identical content", async () => {
  const project = await mkdtemp(join(tmpdir(), "muaddib-aba-cli-"))
  const input = join(project, "spec.json")
  const run = (...args) =>
    execFileSync(process.execPath, ["dist/index.js", ...args], {
      encoding: "utf8",
      stdio: ["ignore", "pipe", "pipe"],
    })
  try {
    const original = {
      summary: "A",
      requirements: ["One"],
      implementationSteps: ["Two"],
      acceptanceCriteria: ["Three"],
    }
    await writeFile(input, JSON.stringify(original))
    const first = JSON.parse(run("record-spec", project, "task", input))
    run("approve", project, "task", first.specHash, first.versionId)
    await writeFile(input, JSON.stringify({ ...original, summary: "B" }))
    const second = JSON.parse(
      run(
        "revise-spec",
        project,
        "task",
        input,
        first.specHash,
        first.versionId,
      ),
    )
    await writeFile(input, JSON.stringify(original))
    const reverted = JSON.parse(
      run(
        "revise-spec",
        project,
        "task",
        input,
        second.specHash,
        second.versionId,
      ),
    )
    assert.equal(reverted.specHash, first.specHash)
    assert.notEqual(reverted.versionId, first.versionId)
    assert.throws(
      () => run("approve", project, "task", first.specHash, first.versionId),
      /Invalid workflow transition/,
    )
    assert.throws(
      () =>
        run(
          "request-changes",
          project,
          "task",
          first.specHash,
          first.versionId,
          "Clarify",
        ),
      /Invalid workflow transition/,
    )
    assert.throws(
      () =>
        run(
          "revise-spec",
          project,
          "task",
          input,
          first.specHash,
          first.versionId,
        ),
      /Invalid workflow transition/,
    )
    assert.deepEqual(JSON.parse(run("status", project, "task")), reverted)
    assert.equal(
      JSON.parse(
        run("approve", project, "task", reverted.specHash, reverted.versionId),
      ).phase,
      "approved",
    )
  } finally {
    await rm(project, { recursive: true, force: true })
  }
})

test("targeted resume distinguishes absence from invalid sessions and preserves presentation", async () => {
  const project = await mkdtemp(join(tmpdir(), "muaddib-find-"))
  const input = join(project, "spec.json")
  const run = (...args) =>
    JSON.parse(
      execFileSync(process.execPath, ["dist/index.js", ...args], {
        encoding: "utf8",
        stdio: ["ignore", "pipe", "pipe"],
      }),
    )
  try {
    assert.equal(run("resume", project, "task"), null)
    assert.throws(() => run("resume", project, "../bad"))
    assert.throws(() => run("resume", join(project, "missing"), "task"))
    await writeFile(
      input,
      JSON.stringify({
        summary: "Original",
        requirements: ["One"],
        implementationSteps: ["Two"],
        acceptanceCriteria: ["Three"],
      }),
    )
    const original = run("record-spec", project, "task", input)
    assert.deepEqual(original.presentation, {
      specification: "completed",
      approval: "active",
      activeStage: "approval",
      implementation: "not_started",
      feedback: "",
    })
    assert.deepEqual(run("resume", project, "task"), original)
    const requested = run(
      "request-changes",
      project,
      "task",
      ...tokens(original),
      "Clarify",
    )
    assert.deepEqual(requested.presentation, {
      specification: "pending",
      approval: "pending",
      activeStage: null,
      implementation: "not_started",
      feedback: "Clarify",
    })
    assert.deepEqual(run("resume", project, "task"), requested)
    assert.throws(() => run("approve", project, "task", ...tokens(original)))
    const path = join(project, ".muaddib", "sessions", "task.json")
    const saved = JSON.parse(await readFile(path, "utf8"))
    assert.equal("presentation" in saved, false)
    saved.spec.summary = "tampered"
    await writeFile(path, JSON.stringify(saved))
    assert.throws(() => run("resume", project, "task"), /spec changed/)
    await writeFile(path, "{")
    assert.throws(() => run("resume", project, "task"))
  } finally {
    await rm(project, { recursive: true, force: true })
  }
})
