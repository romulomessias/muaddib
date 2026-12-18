import assert from "node:assert/strict"
import { spawnSync } from "node:child_process"
import { createHash } from "node:crypto"
import { test } from "node:test"
import { fileURLToPath } from "node:url"
import { transition } from "../../dist/workflow.js"

const manifest = fileURLToPath(new URL("Cargo.toml", import.meta.url))
const args = ["run", "--quiet", "--locked", "--manifest-path", manifest]
const runPolicy = (input) =>
  spawnSync("cargo", args, {
    input,
    encoding: "utf8",
    maxBuffer: 1024 * 1024,
  })

const phases = ["awaiting_approval", "changes_requested", "approved"]
const progressValues = ["not_started", "in_progress", "completed"]
const eventNames = [
  "approve",
  "request_changes",
  "revise",
  ...progressValues.map((value) => `progress_${value}`),
]
const fingerprint = (value) =>
  createHash("sha256").update(JSON.stringify(value)).digest("hex")

function eventFor(name, session, flags) {
  const [hashMatches, versionMatches, hasFeedback, changed] = flags
  const revision = {
    hash: hashMatches ? session.specHash : "stale",
    version: versionMatches
      ? session.versionId
      : "00000000-0000-4000-8000-000000000002",
  }
  switch (name) {
    case "approve":
      return { type: "APPROVE", ...revision, feedback: "" }
    case "request_changes":
      return {
        type: "REQUEST_CHANGES",
        ...revision,
        feedback: hasFeedback ? "Please revise" : " \t\n",
      }
    case "revise":
      return {
        type: "REVISE",
        ...revision,
        spec: changed ? { summary: "new" } : session.spec,
      }
    default:
      return { type: "PROGRESS", progress: name.slice("progress_".length) }
  }
}

test("Rust policy matches existing XState acceptance and resulting state", () => {
  const inputs = []
  const expected = []
  const spec = { summary: "base" }
  for (const phase of phases) {
    for (const progress of progressValues) {
      const session = {
        phase,
        implementationProgress: progress,
        featureId: "example",
        spec,
        specHash: fingerprint(spec),
        versionId: "00000000-0000-4000-8000-000000000001",
        feedback: "",
      }
      for (const name of eventNames) {
        for (let mask = 0; mask < 16; mask++) {
          const flags = [0, 1, 2, 3].map((bit) => (mask >> bit) & 1)
          const event = eventFor(name, session, flags)
          inputs.push(["v1", phase, progress, name, ...flags].join(" "))
          try {
            const result = transition(session, event)
            expected.push(
              `allow ${result.phase} ${result.implementationProgress}`,
            )
          } catch (error) {
            assert.match(error.message, /^Invalid workflow transition\.$/)
            expected.push("deny")
          }
        }
      }
    }
  }
  const result = runPolicy(inputs.join("\n") + "\n")
  assert.ifError(result.error)
  assert.equal(result.status, 0, result.stderr)
  const actual = result.stdout.trimEnd().split("\n")
  assert.equal(actual.length, expected.length)
  assert.equal(expected.length, 864)
  expected.forEach((value, index) => {
    assert.equal(actual[index], value, inputs[index])
  })
})

test("malformed input fails closed without publishing partial results", () => {
  const result = runPolicy(
    "v1 awaiting_approval not_started approve 1 1 0 0\ninvalid\n",
  )
  assert.ifError(result.error)
  assert.notEqual(result.status, 0)
  assert.equal(result.stdout, "")
  assert.match(result.stderr, /line 2:/)
})
