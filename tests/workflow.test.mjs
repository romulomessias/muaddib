import { test } from "node:test"
import assert from "node:assert/strict"
import { createHash, randomUUID } from "node:crypto"
import { transition } from "../dist/workflow.js"

test("XState rejects stale and invalid transitions without changing the session", () => {
  const spec = { summary: "existing legacy specification" }
  const session = {
    featureId: "example",
    phase: "awaiting_approval",
    implementationProgress: "not_started",
    spec,
    specHash: createHash("sha256").update(JSON.stringify(spec)).digest("hex"),
    versionId: randomUUID(),
    feedback: "",
  }
  const before = structuredClone(session)
  assert.throws(
    () =>
      transition(session, {
        type: "APPROVE",
        hash: session.specHash,
        version: randomUUID(),
        feedback: "",
      }),
    /Invalid workflow transition/,
  )
  assert.throws(
    () => transition(session, { type: "PROGRESS", progress: "in_progress" }),
    /Invalid workflow transition/,
  )
  assert.deepEqual(session, before)
  const approved = transition(session, {
    type: "APPROVE",
    hash: session.specHash,
    version: session.versionId,
    feedback: "",
  })
  assert.equal(approved.phase, "approved")
  assert.deepEqual(session, before)
  assert.throws(
    () =>
      transition(approved, {
        type: "APPROVE",
        hash: approved.specHash,
        version: approved.versionId,
        feedback: "",
      }),
    /Invalid workflow transition/,
  )
})
