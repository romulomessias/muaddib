import { createHash, randomUUID } from "node:crypto"
import { readFile } from "node:fs/promises"
import { join, posix, win32 } from "node:path"
import { z } from "zod"
import {
  createSessionFile,
  featureIdSchema,
  updateSessionFile,
} from "./session-storage.js"

const text = z.string().trim().min(1)
const projectPath = text.refine(
  (path) =>
    !posix.isAbsolute(path) &&
    !win32.isAbsolute(path) &&
    !path.includes("\\") &&
    !path.includes(":") &&
    path.split("/").every((part) => !["", ".", ".."].includes(part)),
  "Use a project-relative path.",
)
const penPath = projectPath.refine((path) => path.endsWith(".pen"))
const fingerprint = z.string().regex(/^[a-f0-9]{64}$/)
const page = z.strictObject({ id: text, name: text })
const directions = z.union([z.tuple([page]), z.tuple([page, page])])
const review = z
  .strictObject({
    method: z.enum(["impeccable", "manual"]),
    evidence: z.enum(["frames", "png"]),
    findings: text,
    limitation: text.optional(),
  })
  .refine(
    (review) => review.method !== "manual" || !!review.limitation,
    "Record why Impeccable was unavailable for a manual review.",
  )
const candidate = z.strictObject({
  page,
  frame: page.optional(),
  revalidates: z.uuid().optional(),
  fingerprint,
  changes: text,
  review,
  revision: z.uuid(),
})
const checkpoint = { expectedCheckpoint: z.uuid() }
const choice = z.discriminatedUnion("selection", [
  z.strictObject({
    selection: z.literal("pick"),
    pageIds: z.tuple([text]),
    feedback: z.string().trim(),
  }),
  z.strictObject({
    selection: z.literal("combine"),
    pageIds: z.tuple([text, text]),
    feedback: text,
  }),
  z.strictObject({ selection: z.literal("another_pass"), feedback: text }),
])
const decision = z.discriminatedUnion("decision", [
  z.strictObject({ decision: z.literal("approve"), revision: z.uuid() }),
  z.strictObject({
    decision: z.literal("request_changes"),
    revision: z.uuid(),
    feedback: text,
  }),
])
const event = z.discriminatedUnion("type", [
  z.strictObject({ type: z.literal("start"), brief: text }),
  z.strictObject({
    type: z.literal("directions"),
    ...checkpoint,
    path: penPath,
    pages: directions,
    context: text,
  }),
  z.strictObject({ type: z.literal("feedback"), ...checkpoint, choice }),
  candidate
    .omit({ revision: true })
    .extend({ type: z.literal("candidate"), ...checkpoint }),
  z.strictObject({ type: z.literal("decision"), ...checkpoint, decision }),
  z.strictObject({
    type: z.literal("handoff"),
    ...checkpoint,
    path: projectPath,
  }),
])

const sessionSchema = z.strictObject({
  featureId: featureIdSchema,
  checkpoint: z.uuid(),
  nextAction: z.enum([
    "prepare_directions",
    "choose_direction",
    "prepare_revision",
    "review_revision",
    "write_handoff",
    "complete",
  ]),
  brief: text,
  context: text.optional(),
  path: penPath.optional(),
  directionRounds: z.array(directions),
  choices: z.array(choice),
  revisions: z.array(candidate),
  decisions: z.array(decision),
  handoff: projectPath.optional(),
})
type DesignSession = z.infer<typeof sessionSchema>
const sessionFile = (project: string, featureId: string) =>
  join(
    project,
    ".muaddib",
    "design-sessions",
    `${featureIdSchema.parse(featureId)}.json`,
  )

async function loadDesignSession(path: string, featureId: string) {
  const session = sessionSchema.parse(JSON.parse(await readFile(path, "utf8")))
  if (session.featureId !== featureId) {
    throw new Error("Feature ID does not match the design session filename.")
  }
  return session
}

async function hashDesign(project: string, path: string) {
  return createHash("sha256")
    .update(await readFile(join(project, path)))
    .digest("hex")
}

async function artifactStatus(project: string, session: DesignSession) {
  const latest = session.revisions.at(-1)
  if (!session.path || !latest) {
    return null
  }
  try {
    return (await hashDesign(project, session.path)) === latest.fingerprint
      ? "verified"
      : "changed"
  } catch (error) {
    if ((error as NodeJS.ErrnoException).code) {
      return "unreadable"
    }
    throw error
  }
}

async function presentDesign(project: string, session: DesignSession) {
  const artifact = await artifactStatus(project, session)
  const needsVerification = [
    "review_revision",
    "write_handoff",
    "complete",
  ].includes(session.nextAction)
  return {
    ...session,
    nextAction:
      needsVerification && artifact !== "verified"
        ? "recover_revision"
        : session.nextAction,
    artifactStatus: artifact,
  }
}

export async function readDesignSession(project: string, featureId: string) {
  const path = sessionFile(project, featureId)
  let session: DesignSession
  try {
    session = await loadDesignSession(path, featureId)
  } catch (error) {
    if ((error as NodeJS.ErrnoException).code === "ENOENT") {
      return null
    }
    throw error
  }
  return presentDesign(project, session)
}

export async function recordDesignEvent(
  project: string,
  featureId: string,
  input: unknown,
) {
  const eventPath = sessionFile(project, featureId)
  const update = event.parse(input)
  if (update.type === "start") {
    const session: DesignSession = {
      featureId,
      checkpoint: randomUUID(),
      nextAction: "prepare_directions",
      brief: update.brief,
      directionRounds: [],
      choices: [],
      revisions: [],
      decisions: [],
    }
    await createSessionFile(eventPath, session)
    return presentDesign(project, session)
  }

  const saved = await updateSessionFile(eventPath, async () => {
    const session = await loadDesignSession(eventPath, featureId)
    if (session.checkpoint !== update.expectedCheckpoint) {
      throw new Error(
        "The design checkpoint changed. Resume before continuing.",
      )
    }
    const stage = session.nextAction
    const current = session.revisions.at(-1)
    const previousPages = [
      ...session.directionRounds.flat(),
      ...session.revisions.map(({ page }) => page),
    ]
    const pageAlreadyUsed = (entry: z.infer<typeof page>) =>
      previousPages.some(
        ({ id, name }) => id === entry.id || name === entry.name,
      )
    const next = { ...session, checkpoint: randomUUID() }
    switch (update.type) {
      case "directions": {
        if (stage !== "prepare_directions") {
          break
        }
        const [first, second] = update.pages
        const conflictsWithExisting = (entry: z.infer<typeof page>) =>
          previousPages.some(
            ({ id, name }) =>
              (id === entry.id || name === entry.name) &&
              (id !== entry.id || name !== entry.name),
          )
        if (
          (session.path && session.path !== update.path) ||
          first.id === second?.id ||
          first.name === second?.name ||
          update.pages.every(pageAlreadyUsed) ||
          update.pages.some(conflictsWithExisting)
        ) {
          throw new Error(
            "Use distinct direction pages in the same design file and add at least one new page.",
          )
        }
        await hashDesign(project, update.path)
        return sessionSchema.parse({
          ...next,
          path: update.path,
          context: update.context,
          directionRounds: [...session.directionRounds, update.pages],
          nextAction: second ? "choose_direction" : "prepare_revision",
        })
      }
      case "feedback": {
        const pages = session.directionRounds.at(-1)
        const selected = update.choice
        if (
          !pages ||
          !(
            stage === "choose_direction" ||
            stage === "prepare_revision" ||
            (stage === "review_revision" &&
              selected.selection === "another_pass")
          )
        ) {
          break
        }
        if (
          selected.selection !== "another_pass" &&
          (new Set(selected.pageIds).size !== selected.pageIds.length ||
            selected.pageIds.some(
              (id) => !pages.some((page) => page.id === id),
            ))
        ) {
          throw new Error("Choose from the presented direction pages.")
        }
        return sessionSchema.parse({
          ...next,
          choices: [...session.choices, selected],
          nextAction:
            selected.selection === "another_pass"
              ? "prepare_directions"
              : "prepare_revision",
        })
      }
      case "candidate": {
        if (
          !session.path ||
          stage === "choose_direction" ||
          stage === "prepare_directions"
        ) {
          break
        }
        if (
          (stage === "write_handoff" || stage === "complete") &&
          (await artifactStatus(project, session)) === "verified"
        ) {
          break
        }
        const pages = session.directionRounds.at(-1)
        const direction = pages?.find(
          ({ id, name }) => id === update.page.id && name === update.page.name,
        )
        if (update.revalidates) {
          if (
            stage !== "review_revision" ||
            !current ||
            current.revision !== update.revalidates ||
            current.fingerprint === update.fingerprint ||
            current.page.id !== update.page.id ||
            current.page.name !== update.page.name ||
            current.frame?.id !== update.frame?.id ||
            current.frame?.name !== update.frame?.name
          ) {
            throw new Error(
              "Revalidate the exact pending target against the changed design file.",
            )
          }
        } else if (update.frame) {
          const selected = session.choices.at(-1)
          if (
            !direction ||
            (pages?.length !== 1 &&
              (!selected ||
                selected.selection === "another_pass" ||
                !selected.pageIds.some((id) => id === direction.id))) ||
            previousPages.some(({ id }) => id === update.frame?.id) ||
            session.revisions.some(
              ({ frame }) => frame?.id === update.frame?.id,
            )
          ) {
            throw new Error(
              "Use a new duplicate frame on a selected direction page.",
            )
          }
        } else if (
          pageAlreadyUsed(update.page) &&
          !(
            pages?.length === 1 &&
            direction &&
            !session.revisions.some(({ page }) => page.id === direction.id)
          )
        ) {
          throw new Error(
            "Use a separate page with a new ID and name for each revision.",
          )
        }
        if ((await hashDesign(project, session.path)) !== update.fingerprint) {
          throw new Error(
            "The saved design differs from the reviewed revision.",
          )
        }
        const revision = {
          page: update.page,
          frame: update.frame,
          revalidates: update.revalidates,
          fingerprint: update.fingerprint,
          changes: update.changes,
          review: update.review,
          revision: randomUUID(),
        }
        return sessionSchema.parse({
          ...next,
          handoff: undefined,
          revisions: [...session.revisions, revision],
          nextAction: "review_revision",
        })
      }
      case "decision": {
        if (stage !== "review_revision" || !current) {
          break
        }
        if (
          update.decision.revision !== current.revision ||
          (await artifactStatus(project, session)) !== "verified"
        ) {
          throw new Error(
            "The presented revision is stale or unreadable. Present a verified revision again.",
          )
        }
        return sessionSchema.parse({
          ...next,
          decisions: [...session.decisions, update.decision],
          nextAction:
            update.decision.decision === "approve"
              ? "write_handoff"
              : "prepare_revision",
        })
      }
      case "handoff": {
        if (stage !== "write_handoff" || !current || !session.path) {
          break
        }
        if ((await artifactStatus(project, session)) !== "verified") {
          throw new Error(
            "The approved design is stale or unreadable. Review it again before handoff.",
          )
        }
        const handoff = await readFile(join(project, update.path), "utf8")
        if (
          ![
            session.path,
            current.page.name,
            current.page.id,
            current.revision,
            current.fingerprint,
            ...(current.frame ? [current.frame.id, current.frame.name] : []),
          ].every((value) => handoff.includes(value))
        ) {
          throw new Error(
            "The handoff must identify the approved file, page, revision, fingerprint, and frame when applicable.",
          )
        }
        return sessionSchema.parse({
          ...next,
          handoff: update.path,
          nextAction: "complete",
        })
      }
    }
    throw new Error(
      `Cannot record ${update.type} while the design is at ${stage}.`,
    )
  })
  return presentDesign(project, saved)
}
