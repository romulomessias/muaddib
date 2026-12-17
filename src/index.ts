#!/usr/bin/env node
import { constants } from "node:fs"
import { copyFile, mkdir, readFile } from "node:fs/promises"
import { resolve } from "node:path"
import { fileURLToPath } from "node:url"
import {
  elyxProjectPath,
  elyxScreenPath,
  readDesignSession,
  recordDesignEvent,
} from "./design-session.js"
import { fingerprintElyxScreen } from "./elyx-design.js"
import { architectSpec } from "./spec.js"
import {
  assertProjectDirectory,
  createSession,
  decideSession,
  resumeSession,
  listSessions,
  loadSession,
  reviseSession,
  setProgress,
} from "./session.js"
import type { Session } from "./session.js"
import { nextAction, presentation } from "./workflow.js"

const presentSession = (session: Session) => ({
  ...session,
  nextAction: nextAction(session),
  presentation: presentation(session),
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
    "Usage: muaddib setup | design <project> <feature-id> [event.json] | design-fingerprint <project> <elyx-project> <screen.elyx> <screen-ref> | record-spec <project> <feature-id> <spec.json> | revise-spec <project> <feature-id> <spec.json> <base-spec-hash> <base-version-id> | list <project> | resume <project> <feature-id> | status <project> <feature-id> | approve <project> <feature-id> <spec-hash> <version-id> | request-changes <project> <feature-id> <spec-hash> <version-id> <feedback> | progress <project> <feature-id> <not_started|in_progress|completed>"
  if (args.length === 0 || (args.length === 1 && args[0] === "--help")) {
    console.log(usage)
    return
  }
  if (args[0] === "setup") {
    if (args.length !== 1) {
      throw new Error(usage)
    }
    const agents = resolve(".codex", "agents")
    await mkdir(agents, { recursive: true })
    const conflicts: string[] = []
    for (const agent of ["Architect", "Designer"]) {
      const filename = `${agent.toLowerCase()}.toml`
      const source = fileURLToPath(
        new URL(`../.codex/agents/${filename}`, import.meta.url),
      )
      const target = resolve(agents, filename)
      try {
        await copyFile(source, target, constants.COPYFILE_EXCL)
        console.log(`Installed the Muad’Dib ${agent} for this project.`)
      } catch (error) {
        if ((error as NodeJS.ErrnoException).code !== "EEXIST") {
          throw error
        }
        if ((await readFile(source)).equals(await readFile(target))) {
          console.log(
            `The Muad’Dib ${agent} is already installed for this project.`,
          )
        } else {
          conflicts.push(
            `A project ${agent} already exists at ${target}. Compare it with ${source} before updating it.`,
          )
        }
      }
    }
    if (conflicts.length > 0) {
      throw new Error(conflicts.join("\n"))
    }
    return
  }
  const [command, directory, featureId, value] = args
  if (directory) {
    await assertProjectDirectory(resolve(directory))
  }
  if (command === "design-fingerprint") {
    const [, , elyxProject, screen, ref] = args
    if (!directory || !ref || args.length !== 5) {
      throw new Error(
        "Usage: muaddib design-fingerprint <project> <elyx-project> <screen.elyx> <screen-ref>",
      )
    }
    console.log(
      await fingerprintElyxScreen(
        resolve(directory),
        elyxProjectPath.parse(elyxProject),
        elyxScreenPath.parse(screen),
        ref,
      ),
    )
    return
  }
  if (command === "design") {
    if (!directory || !featureId || args.length > 4) {
      throw new Error(usage)
    }
    const project = resolve(directory)
    const design = value
      ? await recordDesignEvent(
          project,
          featureId,
          JSON.parse(await readFile(value, "utf8")),
        )
      : await readDesignSession(project, featureId)
    console.log(JSON.stringify(design, null, 2))
    return
  }
  if (
    directory &&
    featureId &&
    value &&
    isSpecificationCommand(command, args)
  ) {
    const spec = architectSpec.parse(JSON.parse(await readFile(value, "utf8")))
    const session =
      command === "record-spec"
        ? await createSession(resolve(directory), featureId, spec)
        : await reviseSession(
            resolve(directory),
            featureId,
            spec,
            args[4]!,
            args[5]!,
          )
    console.log(JSON.stringify(presentSession(session), null, 2))
    return
  }
  if (directory && command === "list" && args.length === 2) {
    console.log(
      JSON.stringify(
        (await listSessions(resolve(directory))).map(presentSession),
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
  const resume = async (): Promise<Session | null> => {
    if (args.length !== 3) {
      throw new Error(usage)
    }
    return resumeSession(project, featureId)
  }
  const status = async (): Promise<Session> => {
    if (args.length !== 3) {
      throw new Error(usage)
    }
    return loadSession(project, featureId)
  }
  const approve = async (): Promise<Session> => {
    if (!value || !args[4] || args.length !== 5) {
      throw new Error(usage)
    }
    return decideSession(project, featureId, "approved", "", value, args[4])
  }
  const requestChanges = async (): Promise<Session> => {
    if (!value || !args[4] || args.length < 6) {
      throw new Error(usage)
    }
    return decideSession(
      project,
      featureId,
      "changes_requested",
      args.slice(5).join(" "),
      value,
      args[4],
    )
  }
  const progress = async (): Promise<Session> => {
    if (
      args.length !== 4 ||
      (value !== "not_started" &&
        value !== "in_progress" &&
        value !== "completed")
    ) {
      throw new Error(usage)
    }
    return setProgress(project, featureId, value)
  }
  const handlers: Record<string, (() => Promise<Session | null>) | undefined> =
    {
      resume,
      status,
      approve,
      "request-changes": requestChanges,
      progress,
    }
  const handler =
    command && Object.hasOwn(handlers, command) ? handlers[command] : undefined
  if (!handler) {
    throw new Error(usage)
  }
  const session = await handler()
  console.log(JSON.stringify(session ? presentSession(session) : null, null, 2))
}

main().catch((error) => {
  console.error(error instanceof Error ? error.message : error)
  process.exitCode = 1
})
