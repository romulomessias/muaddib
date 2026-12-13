import assert from "node:assert/strict"
import { execFileSync } from "node:child_process"
import { access, mkdtemp, rm, writeFile } from "node:fs/promises"
import { tmpdir } from "node:os"
import { join } from "node:path"
import test from "node:test"
import { listSessions } from "../dist/session.js"

test("commands require an existing project directory and do not create one", async () => {
  const root = await mkdtemp(join(tmpdir(), "muaddib-project-"))
  const missing = join(root, "missing-project")
  const file = join(root, "not-a-project")
  const spec = join(root, "spec.json")
  const run = (...args) =>
    execFileSync(process.execPath, ["dist/index.js", ...args], {
      encoding: "utf8",
      stdio: ["ignore", "pipe", "pipe"],
    })
  try {
    await writeFile(file, "keep me")
    await writeFile(
      spec,
      JSON.stringify({
        summary: "Example",
        requirements: ["One"],
        implementationSteps: ["Two"],
        acceptanceCriteria: ["Three"],
      }),
    )
    assert.deepEqual(await listSessions(root), [])
    assert.deepEqual(JSON.parse(run("list", root)), [])
    for (const path of [missing, file]) {
      await assert.rejects(
        listSessions(path),
        /Project must be an existing directory/,
      )
      for (const args of [
        ["list", path],
        ["record-spec", path, "task", spec],
        ["revise-spec", path, "task", spec, "hash", "version"],
        ["status", path, "task"],
        ["approve", path, "task", "hash", "version"],
        ["request-changes", path, "task", "hash", "version", "feedback"],
        ["progress", path, "task", "not_started"],
      ]) {
        assert.throws(
          () => run(...args),
          /Project must be an existing directory/,
        )
      }
    }
    await assert.rejects(access(missing), { code: "ENOENT" })
  } finally {
    await rm(root, { recursive: true, force: true })
  }
})
