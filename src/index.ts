#!/usr/bin/env node
import { constants } from "node:fs"
import { copyFile, mkdir, readFile } from "node:fs/promises"
import { resolve } from "node:path"
import { fileURLToPath } from "node:url"
import { architectSpec } from "./spec.js"
import {
  assertProjectDirectory,
  createSession,
  decideSession,
  listSessions,
  loadSession,
  reviseSession,
  setProgress,
} from "./session.js"
import type { Session } from "./session.js"
import { nextAction } from "./workflow.js"

const withNextAction = (session: Session) => ({
  ...session,
  nextAction: nextAction(session),
})

const specificationCommands: Record<
  string,
  { argumentCount: number; requiresBaseVersion: boolean }
> = {
  "record-spec": { argumentCount: 4, requiresBaseVersion: false },
  "revise-spec": { argumentCount: 6, requiresBaseVersion: true },
}

const isSpecificationCommand = (
  command: string | undefined,
  args: string[],
) => {
  const config = command ? specificationCommands[command] : undefined
  const [, , , , baseSpecHash, baseVersionId] = args
  const hasExpectedArgumentCount = config
    ? args.length === config.argumentCount
    : false
  const hasRequiredBaseVersion = config
    ? !config.requiresBaseVersion || (!!baseSpecHash && !!baseVersionId)
    : false

  return hasExpectedArgumentCount && hasRequiredBaseVersion
}

async function main() {
  const args = process.argv.slice(2)
  const usage =
    "Usage: muaddib setup | record-spec <project> <feature-id> <spec.json> | revise-spec <project> <feature-id> <spec.json> <base-spec-hash> <base-version-id> | list <project> | status <project> <feature-id> | approve <project> <feature-id> <spec-hash> <version-id> | request-changes <project> <feature-id> <spec-hash> <version-id> <feedback> | progress <project> <feature-id> <not_started|in_progress|completed>"
  if (args.length === 0 || (args.length === 1 && args[0] === "--help")) {
    console.log(usage)
    return
  }
  if (args[0] === "setup") {
    if (args.length !== 1) {
      throw new Error(usage)
    }
    const source = fileURLToPath(
      new URL("../.codex/agents/architect.toml", import.meta.url),
    )
    const agents = resolve(".codex", "agents")
    const target = resolve(agents, "architect.toml")
    await mkdir(agents, { recursive: true })
    try {
      await copyFile(source, target, constants.COPYFILE_EXCL)
      console.log("Installed the Muad’Dib Architect for this project.")
    } catch (error) {
      if ((error as NodeJS.ErrnoException).code !== "EEXIST") {
        throw error
      }
      if (!(await readFile(source)).equals(await readFile(target))) {
        throw new Error(
          `An Architect already exists at ${target}. Compare it with ${source} before updating it.`,
          { cause: error },
        )
      }
      console.log(
        "The Muad’Dib Architect is already installed for this project.",
      )
    }
    return
  }
  const [command, directory, featureId, value] = args
  if (directory) {
    await assertProjectDirectory(resolve(directory))
  }
  if (
    directory &&
    featureId &&
    value &&
    isSpecificationCommand(command, args)
  ) {
    const spec = architectSpec.parse(JSON.parse(await readFile(value, "utf8")))
    if (command === "record-spec") {
      await createSession(resolve(directory), featureId, spec)
    } else {
      await reviseSession(
        resolve(directory),
        featureId,
        spec,
        args[4]!,
        args[5]!,
      )
    }
    console.log(
      JSON.stringify(
        withNextAction(await loadSession(resolve(directory), featureId)),
        null,
        2,
      ),
    )
    return
  }
  if (directory && command === "list" && args.length === 2) {
    console.log(
      JSON.stringify(
        (await listSessions(resolve(directory))).map(withNextAction),
        null,
        2,
      ),
    )
    return
  }
  if (!directory || !featureId) {
    throw new Error(usage)
  }
  const project = resolve(directory)
  if (command === "status" && args.length === 3) {
    console.log(
      JSON.stringify(
        withNextAction(await loadSession(project, featureId)),
        null,
        2,
      ),
    )
    return
  }
  if (command === "approve" && value && args[4] && args.length === 5) {
    await decideSession(project, featureId, "approved", "", value, args[4])
  } else if (
    command === "request-changes" &&
    value &&
    args[4] &&
    args.length >= 6
  ) {
    await decideSession(
      project,
      featureId,
      "changes_requested",
      args.slice(5).join(" "),
      value,
      args[4],
    )
  } else if (
    command === "progress" &&
    args.length === 4 &&
    (value === "not_started" ||
      value === "in_progress" ||
      value === "completed")
  ) {
    await setProgress(project, featureId, value)
  } else {
    throw new Error(usage)
  }
  console.log(
    JSON.stringify(
      withNextAction(await loadSession(project, featureId)),
      null,
      2,
    ),
  )
}

main().catch((error) => {
  console.error(error instanceof Error ? error.message : error)
  process.exitCode = 1
})
