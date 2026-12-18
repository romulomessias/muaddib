import { execFile } from "node:child_process"
import { mkdtemp, writeFile, rm } from "node:fs/promises"
import { tmpdir } from "node:os"
import { join } from "node:path"
import { fileURLToPath } from "node:url"
import { promisify } from "node:util"

export const cli = fileURLToPath(new URL("../target/debug/muaddib" + (process.platform === "win32" ? ".exe" : ""), import.meta.url))
const run = promisify(execFile)
async function native(...args) {
  try { return JSON.parse((await run(cli, args)).stdout) }
  catch (error) { if (error.stderr?.includes("EEXIST")) error.code = "EEXIST"; throw error }
}
const strip = ({ nextAction, presentation, ...session }) => session
async function input(value, execute) {
  const dir = await mkdtemp(join(tmpdir(), "muaddib-input-"))
  try {
    const file = join(dir, "input.json")
    await writeFile(file, JSON.stringify(value))
    return await execute(file)
  } finally { await rm(dir, { recursive: true, force: true }) }
}
const fullSpec = (value) => ({ summary: "Example", requirements: ["Requirement"], implementationSteps: ["Step"], acceptanceCriteria: ["Criterion"], ...value })
export const createSession = (project, id, spec) => input(fullSpec(spec), async file => strip(await native("record-spec", project, id, file)))
export const reviseSession = (project, id, spec, hash, version) => input(fullSpec(spec), async file => strip(await native("revise-spec", project, id, file, hash, version)))
export async function decideSession(project, id, decision, feedback, hash, version) {
  if (!hash || !version) throw Error("Invalid workflow transition: missing version.")
  return strip(await (decision === "approved" ? native("approve", project, id, hash, version) : native("request-changes", project, id, hash, version, feedback)))
}
export const listSessions = async project => (await native("list", project)).map(strip)
export const loadSession = async (project, id) => strip(await native("status", project, id))
export const setProgress = async (project, id, progress) => strip(await native("progress", project, id, progress))
export const recordDesignEvent = (project, id, event) => input(event, file => native("design", project, id, file))
