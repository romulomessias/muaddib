import assert from "node:assert/strict"
import test from "node:test"
import { architectSpec } from "../dist/spec.js"

test("validates the Architect specification contract", () => {
  const valid = {
    summary: " Summary ",
    requirements: [" Requirement "],
    implementationSteps: [" Step "],
    acceptanceCriteria: [" Criterion "],
  }
  assert.deepEqual(architectSpec.parse(valid), {
    summary: "Summary",
    requirements: ["Requirement"],
    implementationSteps: ["Step"],
    acceptanceCriteria: ["Criterion"],
  })

  for (const invalid of [
    null,
    {},
    { ...valid, extra: true },
    { ...valid, summary: "  " },
    ...["requirements", "implementationSteps", "acceptanceCriteria"].flatMap(
      (field) => [
        { ...valid, [field]: [] },
        { ...valid, [field]: [" "] },
        { ...valid, [field]: [1] },
        { ...valid, [field]: "text" },
      ],
    ),
  ]) {
    assert.equal(architectSpec.safeParse(invalid).success, false)
  }
})
