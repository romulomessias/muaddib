import { execFile } from "node:child_process"
import { createHash } from "node:crypto"
import { readFile, realpath } from "node:fs/promises"
import { isAbsolute, relative, resolve, sep } from "node:path"
import { promisify } from "node:util"

const run = promisify(execFile)

async function elyx(cwd: string, ...args: string[]) {
  return (
    await run("elyx", args, {
      cwd,
      encoding: "buffer",
      maxBuffer: 64 * 1024 * 1024,
      timeout: 60_000,
    })
  ).stdout
}

export async function inspectElyxScreen(
  project: string,
  elyxProject: string,
  path: string,
  ref: string,
) {
  const root = await realpath(resolve(project, elyxProject))
  const file = await realpath(resolve(project, path))
  const within = relative(root, file)
  if (within === ".." || within.startsWith(`..${sep}`) || isAbsolute(within)) {
    throw new Error("The screen must be inside its Elyx project.")
  }
  const config = JSON.parse(
    (await elyx(root, "project-config", file)).toString(),
  )
  if (
    config.status !== "ok" ||
    config.projectRoot !== root ||
    !config.configPath
  ) {
    throw new Error(
      "The saved screen does not resolve to the recorded Elyx project.",
    )
  }
  try {
    await elyx(root, "diagnostics", file)
  } catch (error) {
    // The CLI exits 1 for warnings as well as errors. Keep existing warnings visible
    // in the design review while blocking a screen with errors or a failed scan.
    const failure = error as { code?: number; stdout?: Buffer }
    if (
      failure.code !== 1 ||
      !failure.stdout?.length ||
      JSON.parse(failure.stdout.toString()).summary?.errors !== 0
    ) {
      throw error
    }
  }
  const tree = await elyx(root, "tree", file, "--ref", ref, "--depth", "full")
  return { file, root, tree }
}

export async function fingerprintElyxScreen(
  project: string,
  elyxProject: string,
  path: string,
  ref: string,
  preview?: string,
) {
  const source = await readFile(resolve(project, path))
  const { file, root, tree } = await inspectElyxScreen(
    project,
    elyxProject,
    path,
    ref,
  )
  const css = await elyx(root, "css", file, "--ref", ref, "--format", "json")
  const png = await elyx(root, "render", file, "--ref", ref, "-o", "-")
  if (!source.equals(await readFile(file))) {
    throw new Error(
      "The Elyx source changed during verification. Retry from the saved screen.",
    )
  }
  if (preview && !png.equals(await readFile(resolve(project, preview)))) {
    throw new Error(
      "The preview differs from the saved Elyx screen. Render it again.",
    )
  }
  // The CLI resolves imported components and tokens in the scene and styles.
  // Pixels also bind visual inputs such as images and fonts.
  const localize = (value: Buffer) =>
    value.toString().replaceAll(JSON.stringify(root).slice(1, -1) + "/", "./")
  const hash = createHash("sha256")
  for (const part of [
    elyxProject,
    path,
    ref,
    source,
    localize(tree),
    localize(css),
    png,
  ]) {
    hash.update(`${Buffer.byteLength(part)}:`).update(part)
  }
  return hash.digest("hex")
}
