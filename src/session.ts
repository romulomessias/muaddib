import { createHash, randomUUID } from "node:crypto"
import { readFile, readdir, stat } from "node:fs/promises"
import { join } from "node:path"
import { z } from "zod"
import { transition } from "./workflow.js"
import {
  createSessionFile,
  featureIdSchema,
  updateSessionFile,
} from "./session-storage.js"
const legacySchema = z.strictObject({
  phase: z.enum(["awaiting_approval", "approved", "changes_requested"]),
  spec: z.unknown(),
  specHash: z.string(),
  versionId: z.string().uuid(),
  feedback: z.string(),
})
const sessionSchema = legacySchema.extend({
  featureId: featureIdSchema,
  implementationProgress: z.enum(["not_started", "in_progress", "completed"]),
  previousVersions: z.array(legacySchema).optional(),
})
export type Session = z.infer<typeof sessionSchema>
const fingerprint = (spec: unknown) =>
  createHash("sha256").update(JSON.stringify(spec)).digest("hex")
const folderFor = (directory: string) => join(directory, ".muaddib", "sessions")
const pathFor = (directory: string, featureId: string) =>
  join(folderFor(directory), `${featureIdSchema.parse(featureId)}.json`)

export async function createSession(
  directory: string,
  featureId: string,
  spec: unknown,
) {
  const path = pathFor(directory, featureId)
  const session = sessionSchema.parse({
    featureId,
    phase: "awaiting_approval",
    implementationProgress: "not_started",
    spec,
    specHash: fingerprint(spec),
    versionId: randomUUID(),
    feedback: "",
  })
  await createSessionFile(path, session)
  return session
}

export async function resumeSession(directory: string, featureId: string) {
  await assertProjectDirectory(directory)
  try {
    return await loadSession(directory, featureId)
  } catch (error) {
    if ((error as NodeJS.ErrnoException).code === "ENOENT") {
      return null
    }
    throw error
  }
}

export async function loadSession(directory: string, featureId: string) {
  const session = sessionSchema.parse(
    JSON.parse(await readFile(pathFor(directory, featureId), "utf8")),
  )
  if (session.featureId !== featureId) {
    throw new Error("Feature ID does not match the session filename.")
  }
  if (session.specHash !== fingerprint(session.spec)) {
    throw new Error("The spec changed after the session was saved.")
  }
  return session
}

export async function assertProjectDirectory(directory: string) {
  try {
    if ((await stat(directory)).isDirectory()) {
      return
    }
  } catch (error) {
    if (
      (error as NodeJS.ErrnoException).code !== "ENOENT" &&
      (error as NodeJS.ErrnoException).code !== "ENOTDIR"
    ) {
      throw error
    }
  }
  throw new Error(`Project must be an existing directory: ${directory}`)
}

export async function listSessions(directory: string) {
  await assertProjectDirectory(directory)
  let names: string[]
  try {
    names = await readdir(folderFor(directory))
  } catch (error) {
    if ((error as NodeJS.ErrnoException).code === "ENOENT") {
      return []
    }
    throw error
  }
  return Promise.all(
    names
      .filter((name) => name.endsWith(".json"))
      .sort()
      .map((name) => loadSession(directory, name.slice(0, -5))),
  )
}

async function updateSession(
  directory: string,
  featureId: string,
  change: (session: Session) => Session,
) {
  return updateSessionFile(pathFor(directory, featureId), async () =>
    sessionSchema.parse(change(await loadSession(directory, featureId))),
  )
}

export async function decideSession(
  directory: string,
  featureId: string,
  decision: "approved" | "changes_requested",
  feedback: string,
  expectedSpecHash: string,
  expectedVersionId: string,
) {
  const type = decision === "approved" ? "APPROVE" : "REQUEST_CHANGES"
  return updateSession(directory, featureId, (session) =>
    transition(session, {
      type,
      hash: expectedSpecHash,
      version: expectedVersionId,
      feedback,
    }),
  )
}

export async function reviseSession(
  directory: string,
  featureId: string,
  spec: unknown,
  expectedSpecHash: string,
  expectedVersionId: string,
) {
  return updateSession(directory, featureId, (session) =>
    transition(session, {
      type: "REVISE",
      hash: expectedSpecHash,
      version: expectedVersionId,
      spec,
    }),
  )
}

export async function setProgress(
  directory: string,
  featureId: string,
  progress: Session["implementationProgress"],
) {
  return updateSession(directory, featureId, (session) =>
    transition(session, { type: "PROGRESS", progress }),
  )
}
