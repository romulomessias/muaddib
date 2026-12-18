import assert from "node:assert/strict"
import { execFileSync } from "node:child_process"
import { createHash } from "node:crypto"
import { mkdirSync, mkdtempSync, readFileSync, realpathSync, rmSync, writeFileSync, chmodSync } from "node:fs"
import { tmpdir } from "node:os"
import { join, delimiter } from "node:path"
import test from "node:test"
import { cli } from "./native.mjs"

const digest = value => createHash("sha256").update(value).digest("hex")
const run = (args, env = process.env) => execFileSync(cli, args, { encoding: "utf8", env, stdio: ["ignore", "pipe", "pipe"] })

test("resumes and approves a legacy TypeScript session without rewriting it on read", (t) => {
  const project = mkdtempSync(join(tmpdir(), "muaddib-legacy-spec-"))
  t.after(() => rmSync(project, { recursive: true, force: true }))
  const dir = join(project, ".muaddib", "sessions")
  mkdirSync(dir, { recursive: true })
  // The prior API permitted arbitrary JSON specs, hashed with JSON.stringify.
  const spec = { summary: "Ação — ✓", details: { "10": -0, "2": 1e-7, a: 1e21 }, values: [true, null, 3.14] }
  const fixture = {
    featureId: "legacy", phase: "awaiting_approval", implementationProgress: "not_started",
    spec, specHash: digest(JSON.stringify(spec)), versionId: "883ddbef-2c0e-4ce5-8c2a-6fbcba9d7ceb", feedback: "",
    previousVersions: [{ phase: "changes_requested", spec: { summary: "Older" }, specHash: digest(JSON.stringify({summary: "Older"})), versionId: "04bfaebd-aea6-4fb3-af77-9ea42aa43efa", feedback: "Clarify" }],
  }
  const file = join(dir, "legacy.json")
  const bytes = JSON.stringify(fixture, null, 2) + "\n"
  writeFileSync(file, bytes)
  const { nextAction, presentation, ...resumed } = JSON.parse(run(["resume", project, "legacy"]))
  assert.equal(nextAction, "await_user_decision")
  assert.equal(presentation.activeStage, "approval")
  assert.deepEqual(resumed, JSON.parse(bytes))
  assert.equal(readFileSync(file, "utf8"), bytes)
  // The former Zod UUID schema rejected invalid RFC variant/version bits.
  writeFileSync(file, JSON.stringify({ ...fixture, versionId: "883ddbef-2c0e-0ce5-cc2a-6fbcba9d7ceb" }))
  assert.throws(() => run(["resume", project, "legacy"]), /Invalid UUID/)
  writeFileSync(file, bytes)
  const approved = JSON.parse(run(["approve", project, "legacy", fixture.specHash, fixture.versionId]))
  assert.equal(approved.phase, "approved")
  assert.equal(approved.specHash, fixture.specHash)
  assert.equal(approved.versionId, fixture.versionId)
  assert.deepEqual(approved.previousVersions, fixture.previousVersions)
  assert.deepEqual(approved.spec, JSON.parse(JSON.stringify(spec)))
  assert.equal(JSON.parse(run(["status", project, "legacy"])).phase, "approved")
})

test("Elyx fingerprint matches the previous byte-level contract and approval rejects changed imports", { skip: process.platform === "win32" }, (t) => {
  const project = realpathSync(mkdtempSync(join(tmpdir(), "muaddib-elyx-contract-")))
  t.after(() => rmSync(project, { recursive: true, force: true }))
  const root = join(project, "design"), bin = join(project, "bin")
  mkdirSync(root); mkdirSync(bin)
  // Test double operates on the exact CLI contract, including warning exit code,
  // absolute path localization, imported inputs and binary preview bytes.
  const fake = join(bin, "elyx")
  writeFileSync(fake, "#!" + process.execPath + "\n" + `
const fs = require("node:fs")
const path = require("node:path")
const assert = require("node:assert/strict")
const [cmd, file, ...args] = process.argv.slice(2)
const root = process.cwd()
const imported = fs.readFileSync(path.join(root, "tokens.elyx"), "utf8")
switch (cmd) {
  case "project-config": assert.deepEqual(args, []); console.log(JSON.stringify({status:"ok", projectRoot:root, configPath:path.join(root,"config.elyx")})); break
  case "diagnostics": assert.deepEqual(args, []); console.log(JSON.stringify({summary:{errors:0,warnings:1}})); process.exitCode=1; break
  case "tree": assert.deepEqual(args, ["--ref","pickup","--depth","full"]); console.log(JSON.stringify({file,imported})); break
  case "css": assert.deepEqual(args, ["--ref","pickup","--format","json"]); console.log(JSON.stringify({file,imported,kind:"css"})); break
  case "render": assert.deepEqual(args, ["--ref","pickup","-o","-"]); process.stdout.write(Buffer.from([137,80,78,71,0,255])); break
  default: throw new Error("Unexpected command")
}
`)
  chmodSync(fake, 0o755)
  const env = { ...process.env, PATH: bin + delimiter + process.env.PATH }
  const screen = "design/pickup.elyx", page = {id:"pickup",name:"Pickup",path:screen}
  const source = Buffer.from("import token library\n")
  writeFileSync(join(project, screen), source)
  const tokensPath = join(root, "tokens.elyx")
  const imported = "accent: blue"
  writeFileSync(tokensPath, imported)
  const preview = "design/pickup.png", png = Buffer.from([137,80,78,71,0,255])
  writeFileSync(join(project, preview), png)
  // Exact previous TypeScript fingerprint algorithm on known CLI output.
  const localize = value => value.replaceAll(JSON.stringify(root).slice(1,-1) + "/", "./")
  const file = join(project, screen)
  const hash = createHash("sha256")
  for (const part of ["design", screen, page.id, source,
    localize(JSON.stringify({file,imported}) + "\n"),
    localize(JSON.stringify({file,imported,kind:"css"}) + "\n"), png]) {
    hash.update(`${Buffer.byteLength(part)}:`).update(part)
  }
  const expected = hash.digest("hex")
  const fingerprint = () => run(["design-fingerprint", project, "design", screen, page.id], env).trim()
  assert.equal(fingerprint(), expected)
  const event = join(project, "event.json")
  let state
  function record(value) {
    writeFileSync(event, JSON.stringify({...(state ? {expectedCheckpoint:state.checkpoint} : {}), ...value}))
    state = JSON.parse(run(["design", project, "pickup", event], env))
    return state
  }
  record({type:"start",brief:"Pickup status"})
  record({type:"directions",elyxProject:"design",pages:[page],context:"Status"})
  record({type:"candidate",page,fingerprint:expected,preview,changes:"Saved screen",review:{method:"manual",evidence:"png",findings:"Checked",limitation:"Fixture"}})
  assert.equal(state.nextAction,"review_revision")
  const revision = state.revisions[0].revision
  writeFileSync(tokensPath,"accent: red")
  assert.notEqual(fingerprint(), expected)
  assert.throws(() => record({type:"decision",decision:{decision:"approve",revision}}), /stale or unreadable/)
  writeFileSync(tokensPath, imported)
  record({type:"decision",decision:{decision:"approve",revision}})
  assert.equal(state.nextAction,"write_handoff")
})
