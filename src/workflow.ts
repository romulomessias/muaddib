import { createHash, randomUUID } from "node:crypto"
import { assign, createActor, setup } from "xstate"
import type { Session } from "./session.js"

type Event =
  | { type: "APPROVE"; hash: string; version: string; feedback: string }
  | { type: "REQUEST_CHANGES"; hash: string; version: string; feedback: string }
  | { type: "REVISE"; hash: string; version: string; spec: unknown }
  | { type: "PROGRESS"; progress: Session["implementationProgress"] }

const fingerprint = (spec: unknown) =>
  createHash("sha256").update(JSON.stringify(spec)).digest("hex")
const matches = (session: Session, event: { hash: string; version: string }) =>
  session.specHash === event.hash && session.versionId === event.version
const previous = (session: Session) => ({
  phase: session.phase,
  spec: session.spec,
  specHash: session.specHash,
  versionId: session.versionId,
  feedback: session.feedback,
})

type WorkflowArgs = { context: Session; event: Event }

const canDecide = ({ context, event }: WorkflowArgs) => {
  if (event.type !== "APPROVE" && event.type !== "REQUEST_CHANGES") {
    return false
  }
  if (!matches(context, event)) {
    return false
  }
  if (event.type === "APPROVE") {
    return true
  }
  return (
    !!event.feedback.trim() &&
    (context.phase !== "approved" ||
      context.implementationProgress === "not_started")
  )
}

const canRevise = ({ context, event }: WorkflowArgs) =>
  event.type === "REVISE" &&
  matches(context, event) &&
  context.implementationProgress === "not_started" &&
  fingerprint(event.spec) !== context.specHash

const canUpdateProgress = ({ context, event }: WorkflowArgs) => {
  if (event.type !== "PROGRESS") {
    return false
  }
  if (context.phase !== "approved" && event.progress !== "not_started") {
    return false
  }
  return (
    context.implementationProgress === "not_started" ||
    event.progress !== "not_started"
  )
}

const approve = ({ context, event }: WorkflowArgs): Session =>
  event.type === "APPROVE"
    ? { ...context, phase: "approved", feedback: event.feedback }
    : context

const requestChanges = ({ context, event }: WorkflowArgs): Session => {
  if (event.type !== "REQUEST_CHANGES") {
    return context
  }
  return {
    ...context,
    phase: "changes_requested",
    feedback: event.feedback,
    ...(context.phase === "approved"
      ? {
          previousVersions: [
            ...(context.previousVersions ?? []),
            previous(context),
          ],
        }
      : {}),
  }
}

const revise = ({ context, event }: WorkflowArgs): Session => {
  if (event.type !== "REVISE") {
    return context
  }
  return {
    ...context,
    phase: "awaiting_approval",
    spec: event.spec,
    specHash: fingerprint(event.spec),
    versionId: randomUUID(),
    feedback: "",
    previousVersions: [...(context.previousVersions ?? []), previous(context)],
  }
}

const updateProgress = ({ context, event }: WorkflowArgs): Session =>
  event.type === "PROGRESS"
    ? { ...context, implementationProgress: event.progress }
    : context

const machine = setup({
  types: {} as { context: Session; input: Session; events: Event },
  guards: {
    decision: canDecide,
    revise: canRevise,
    progress: canUpdateProgress,
  },
  actions: {
    approve: assign(approve),
    requestChanges: assign(requestChanges),
    revise: assign(revise),
    progress: assign(updateProgress),
  },
}).createMachine({
  id: "specification",
  initial: "awaiting_approval",
  context: ({ input }) => input,
  on: {
    REVISE: {
      target: ".awaiting_approval",
      guard: "revise",
      actions: "revise",
    },
    PROGRESS: { guard: "progress", actions: "progress" },
  },
  states: {
    awaiting_approval: {
      meta: { nextAction: "await_user_decision" },
      on: {
        APPROVE: { target: "approved", guard: "decision", actions: "approve" },
        REQUEST_CHANGES: {
          target: "changes_requested",
          guard: "decision",
          actions: "requestChanges",
        },
      },
    },
    changes_requested: {
      meta: { nextAction: "delegate_revision_to_architect" },
    },
    approved: {
      meta: { nextAction: "complete" },
      on: {
        REQUEST_CHANGES: {
          target: "changes_requested",
          guard: "decision",
          actions: "requestChanges",
        },
      },
    },
  },
})

// The existing versioned session is the persisted contract; resolve it into an actor
// under the session lock so old sessions do not need a destructive migration.
export function transition(session: Session, event: Event): Session {
  const snapshot = machine.resolveState({
    value: session.phase,
    context: session,
  })
  const actor = createActor(machine, { input: session, snapshot }).start()
  try {
    if (!actor.getSnapshot().can(event)) {
      throw new Error("Invalid workflow transition.")
    }
    actor.send(event)
    return actor.getSnapshot().context
  } finally {
    actor.stop()
  }
}

export function nextAction(session: Session) {
  const action = machine.states[session.phase]?.meta?.nextAction
  if (typeof action !== "string") {
    throw new Error("Workflow state has no next action.")
  }
  return action
}

// Only persisted state belongs here; live agent activity and failures belong to the client.
export function presentation(session: Session) {
  const stages = {
    awaiting_approval: {
      specification: "completed",
      approval: "active",
      activeStage: "approval",
    },
    changes_requested: {
      specification: "pending",
      approval: "pending",
      activeStage: null,
    },
    approved: {
      specification: "completed",
      approval: "completed",
      activeStage: null,
    },
  } as const
  return {
    ...stages[session.phase],
    implementation: session.implementationProgress,
    feedback: session.feedback,
  }
}
