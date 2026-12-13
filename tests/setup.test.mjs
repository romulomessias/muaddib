import assert from "node:assert/strict"
import { execFileSync } from "node:child_process"
import { mkdir, mkdtemp, readFile, rm, writeFile } from "node:fs/promises"
import { tmpdir } from "node:os"
import { join, resolve } from "node:path"
import test from "node:test"

const cli = resolve("dist/index.js")
const source = resolve(".codex/agents/architect.toml")

test("setup installs Architect without changing project skills or configuration", async () => {
  const project = await mkdtemp(join(tmpdir(), "muaddib-setup-"))
  const agents = join(project, ".codex", "agents")
  const architect = join(agents, "architect.toml")
  const config = join(project, ".codex", "config.toml")
  const skill = join(project, ".agents", "skills", "project", "SKILL.md")
  const run = (...args) =>
    execFileSync(process.execPath, [cli, ...args], {
      cwd: project,
      encoding: "utf8",
      stdio: ["ignore", "pipe", "pipe"],
    })
  try {
    await mkdir(join(project, ".agents", "skills", "project"), {
      recursive: true,
    })
    await mkdir(join(project, ".codex"), { recursive: true })
    await writeFile(config, "project configuration")
    await writeFile(skill, "project skill")
    assert.match(run("setup"), /Installed/)
    assert.deepEqual(await readFile(architect), await readFile(source))
    assert.equal(await readFile(config, "utf8"), "project configuration")
    assert.equal(await readFile(skill, "utf8"), "project skill")
    assert.match(run("setup"), /already installed/)
    await writeFile(architect, "existing project Architect")
    assert.throws(() => run("setup"), /Architect already exists/)
    assert.equal(
      await readFile(architect, "utf8"),
      "existing project Architect",
    )
    assert.throws(() => run("setup", "other-project"), /Usage:/)
  } finally {
    await rm(project, { recursive: true, force: true })
  }
})

test("package contains the executable, marketplace, skill and Architect", async () => {
  const cache = await mkdtemp(join(tmpdir(), "muaddib-package-cache-"))
  try {
    const result = execFileSync(
      "npm",
      ["pack", "--dry-run", "--json", "--ignore-scripts"],
      {
        cwd: process.cwd(),
        encoding: "utf8",
        env: { ...process.env, npm_config_cache: cache },
        stdio: ["ignore", "pipe", "pipe"],
      },
    )
    const files = new Set(JSON.parse(result)[0].files.map((file) => file.path))
    for (const path of [
      "dist/index.js",
      "dist/session.js",
      "dist/spec.js",
      ".agents/plugins/marketplace.json",
      ".codex/agents/architect.toml",
      "plugins/muaddib/plugin.json",
      "plugins/muaddib/skills/muaddib-feature/SKILL.md",
      "plugins/muaddib/skills/architecture-decisions/SKILL.md",
      "plugins/muaddib/skills/architecture-decisions/references/decision-prompts.md",
      "plugins/muaddib/skills/domain-modeling/SKILL.md",
      "plugins/muaddib/skills/domain-modeling/references/modeling-prompts.md",
      "plugins/muaddib/skills/software-design/SKILL.md",
      "plugins/muaddib/skills/software-design/references/data-and-algorithms.md",
      "plugins/muaddib/skills/technical-specification/SKILL.md",
    ]) {
      assert.ok(files.has(path), `Package is missing ${path}`)
    }
  } finally {
    await rm(cache, { recursive: true, force: true })
  }
})
