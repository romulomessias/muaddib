import { createHash, randomUUID } from "node:crypto"
import { readFile } from "node:fs/promises"
import { join, posix, win32 } from "node:path"
import { inspectElyxScreen, fingerprintElyxScreen } from "./elyx-design.js"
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
export const elyxProjectPath = z.union([z.literal("."), projectPath])
export const elyxScreenPath = projectPath.refine((path) =>
  path.endsWith(".elyx"),
)
const tool = z.enum(["elyx", "pen"])
const fingerprint = z.string().regex(/^[a-f0-9]{64}$/)
const page = z.strictObject({
  id: text,
  name: text,
  path: elyxScreenPath.optional(),
})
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
  preview: projectPath.optional(),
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
  z.strictObject({
    type: z.literal("start"),
    brief: text,
    tool: tool.optional(),
  }),
  z.strictObject({ type: z.literal("select_tool"), ...checkpoint, tool }),
  z.strictObject({
    type: z.literal("directions"),
    ...checkpoint,
    path: penPath.optional(),
    elyxProject: elyxProjectPath.optional(),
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
  tool: tool.optional(),
  elyxProject: elyxProjectPath.optional(),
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

const selectedTool = (session: DesignSession) =>
  session.tool ?? (session.path ? "pen" : "elyx")

async function revisionFingerprint(
  project: string,
  session: DesignSession,
  target: Pick<z.infer<typeof candidate>, "page" | "preview">,
) {
  if (session.elyxProject && target.page.path) {
    return fingerprintElyxScreen(
      project,
      session.elyxProject,
      target.page.path,
      target.page.id,
      target.preview,
    )
  }
  if (!session.path) {
    throw new Error("A saved design file is required.")
  }
  return hashDesign(project, session.path)
}

async function artifactStatus(project: string, session: DesignSession) {
  const latest = session.revisions.at(-1)
  if (!latest) {
    return null
  }
  try {
    return (await revisionFingerprint(project, session, latest)) ===
      latest.fingerprint
      ? "verified"
      : "changed"
  } catch {
    return "unreadable"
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
    tool: selectedTool(session),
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
      tool: update.tool ?? "elyx",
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
        ({ id, name, path }) =>
          id === entry.id ||
          name === entry.name ||
          (!!path && path === entry.path),
      )
    const next = { ...session, checkpoint: randomUUID() }
    const nativeTool = selectedTool(session)
    switch (update.type) {
      case "select_tool": {
        if (session.path || session.elyxProject) {
          if (update.tool !== nativeTool) {
            throw new Error(
              "Reopen the saved artifact with its native design tool.",
            )
          }
          return session
        }
        return sessionSchema.parse({ ...next, tool: update.tool })
      }
      case "directions": {
        if (stage !== "prepare_directions") {
          break
        }
        if (nativeTool === "elyx") {
          if (
            !update.elyxProject ||
            update.path ||
            (session.elyxProject && session.elyxProject !== update.elyxProject)
          ) {
            throw new Error("Use the same Elyx project for all directions.")
          }
          for (const screen of update.pages) {
            if (!screen.path) {
              throw new Error("Record the saved .elyx file for each screen.")
            }
            await inspectElyxScreen(
              project,
              update.elyxProject,
              screen.path,
              screen.id,
            )
          }
        } else {
          if (
            !update.path ||
            update.elyxProject ||
            update.pages.some(({ path }) => path)
          ) {
            throw new Error("Record the saved .pen file and its page IDs.")
          }
          await hashDesign(project, update.path)
        }
        const [first, second] = update.pages
        const conflictsWithExisting = (entry: z.infer<typeof page>) =>
          previousPages.some(
            ({ id, name, path }) =>
              (id === entry.id ||
                name === entry.name ||
                (!!path && path === entry.path)) &&
              (id !== entry.id || name !== entry.name || path !== entry.path),
          )
        if (
          (session.path && session.path !== update.path) ||
          first.id === second?.id ||
          first.name === second?.name ||
          (first.path && first.path === second?.path) ||
          update.pages.every(pageAlreadyUsed) ||
          update.pages.some(conflictsWithExisting)
        ) {
          throw new Error(
            nativeTool === "elyx"
              ? "Use distinct direction screens and files and add at least one new screen."
              : "Use distinct direction pages in the same design file and add at least one new page.",
          )
        }
        return sessionSchema.parse({
          ...next,
          path: update.path,
          elyxProject: update.elyxProject,
          tool: nativeTool,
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
          (!session.path && !session.elyxProject) ||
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
        if (
          nativeTool === "elyx"
            ? !update.page.path ||
              !!update.frame ||
              !!update.revalidates ||
              !update.preview ||
              update.review.evidence !== "png"
            : !!update.page.path || !!update.frame?.path
        ) {
          throw new Error(
            "Record the native candidate target and review evidence for the selected tool.",
          )
        }
        const pages = session.directionRounds.at(-1)
        const direction = pages?.find(
          ({ id, name, path }) =>
            id === update.page.id &&
            name === update.page.name &&
            path === update.page.path,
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
            nativeTool === "elyx"
              ? "Use a separate file with a new screen reference and name for each revision."
              : "Use a separate page with a new ID and name for each revision.",
          )
        }
        if (
          (await revisionFingerprint(project, session, update)) !==
          update.fingerprint
        ) {
          throw new Error(
            "The saved design differs from the reviewed revision.",
          )
        }
        const revision = {
          page: update.page,
          frame: update.frame,
          revalidates: update.revalidates,
          fingerprint: update.fingerprint,
          preview: update.preview,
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
        if (stage !== "write_handoff" || !current) {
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
            ...(session.elyxProject
              ? [`Elyx project: ${session.elyxProject}`, current.page.path!]
              : [session.path!]),
            ...(current.preview ? [current.preview] : []),
            current.page.name,
            current.page.id,
            current.revision,
            current.fingerprint,
            ...(current.frame ? [current.frame.id, current.frame.name] : []),
          ].every((value) => handoff.includes(value))
        ) {
          throw new Error(
            "The handoff must identify the approved artifact, target, revision, fingerprint, recorded preview, and frame when applicable.",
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
