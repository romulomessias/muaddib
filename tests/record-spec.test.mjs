import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import { mkdtemp, rm, writeFile } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join } from "node:path";
import test from "node:test";

test("records a valid specification and preserves it across commands", async () => {
  const project = await mkdtemp(join(tmpdir(), "muaddib-record-"));
  const input = join(project, "spec.json");
  const run = (...args) => execFileSync(process.execPath, ["dist/index.js", ...args], { encoding: "utf8", stdio: ["ignore", "pipe", "pipe"] });
  try {
    await writeFile(input, JSON.stringify({ summary: "Example" }));
    assert.throws(() => run("record-spec", project, "example", input));
    await writeFile(input, JSON.stringify({ summary: "Example", requirements: ["One"], implementationSteps: ["Two"], acceptanceCriteria: ["Three"] }));
    assert.equal(JSON.parse(run("record-spec", project, "example", input)).phase, "awaiting_approval");
    assert.throws(() => run("record-spec", project, "example", input));
    assert.equal(JSON.parse(run("approve", project, "example")).phase, "approved");
    assert.equal(JSON.parse(run("status", project, "example")).phase, "approved");
    await writeFile(input, JSON.stringify({ summary: "Invalid revision" }));
    assert.throws(() => run("revise-spec", project, "example", input));
    assert.equal(JSON.parse(run("status", project, "example")).phase, "approved");
    await writeFile(input, JSON.stringify({ summary: "Updated", requirements: ["One"], implementationSteps: ["Two"], acceptanceCriteria: ["Three"] }));
    const revised = JSON.parse(run("revise-spec", project, "example", input));
    assert.equal(revised.phase, "awaiting_approval");
    assert.equal(revised.previousVersions[0].phase, "approved");
    assert.equal(JSON.parse(run("approve", project, "example")).phase, "approved");
  } finally {
    await rm(project, { recursive: true, force: true });
  }
});
