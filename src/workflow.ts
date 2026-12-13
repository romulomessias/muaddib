import { createHash, randomUUID } from "node:crypto";
import { assign, createActor, setup } from "xstate";
import type { Session } from "./session.js";

type Event =
  | { type: "APPROVE"; hash: string; version: string; feedback: string }
  | { type: "REQUEST_CHANGES"; hash: string; version: string; feedback: string }
  | { type: "REVISE"; hash: string; version: string; spec: unknown }
  | { type: "PROGRESS"; progress: Session["implementationProgress"] };

const fingerprint = (spec: unknown) => createHash("sha256").update(JSON.stringify(spec)).digest("hex");
const matches = (session: Session, event: {hash: string; version: string}) => session.specHash === event.hash && session.versionId === event.version;
const previous = (session: Session) => ({ phase: session.phase, spec: session.spec, specHash: session.specHash, versionId: session.versionId, feedback: session.feedback });

const machine = setup({
  types: {} as { context: Session; input: Session; events: Event },
  guards: {
    decision: ({context, event}) => (event.type === "APPROVE" || event.type === "REQUEST_CHANGES") && matches(context, event) && (event.type !== "REQUEST_CHANGES" || (!!event.feedback.trim() && (context.phase !== "approved" || context.implementationProgress === "not_started"))),
    revise: ({context, event}) => event.type === "REVISE" && matches(context, event) && context.implementationProgress === "not_started" && fingerprint(event.spec) !== context.specHash,
    progress: ({context, event}) => event.type === "PROGRESS" && (context.phase === "approved" || event.progress === "not_started") && !(context.implementationProgress !== "not_started" && event.progress === "not_started"),
  },
  actions: {
    approve: assign(({context, event}) => event.type === "APPROVE" ? {...context, phase: "approved" as const, feedback: event.feedback} : context),
    requestChanges: assign(({context, event}) => event.type === "REQUEST_CHANGES" ? {...context, phase: "changes_requested" as const, feedback: event.feedback, ...(context.phase === "approved" ? {previousVersions: [...(context.previousVersions ?? []), previous(context)]} : {})} : context),
    revise: assign(({context, event}) => event.type === "REVISE" ? {...context, phase: "awaiting_approval" as const, spec: event.spec, specHash: fingerprint(event.spec), versionId: randomUUID(), feedback: "", previousVersions: [...(context.previousVersions ?? []), previous(context)]} : context),
    progress: assign(({context, event}) => event.type === "PROGRESS" ? {...context, implementationProgress: event.progress} : context),
  },
}).createMachine({
  id: "specification", initial: "awaiting_approval", context: ({input}) => input,
  on: { REVISE: {target: ".awaiting_approval", guard: "revise", actions: "revise"}, PROGRESS: {guard: "progress", actions: "progress"} },
  states: {
    awaiting_approval: {meta: {nextAction: "await_user_decision"}, on: { APPROVE: {target: "approved", guard: "decision", actions: "approve"}, REQUEST_CHANGES: {target: "changes_requested", guard: "decision", actions: "requestChanges"} }},
    changes_requested: {meta: {nextAction: "delegate_revision_to_architect"}},
    approved: {meta: {nextAction: "complete"}, on: { REQUEST_CHANGES: {target: "changes_requested", guard: "decision", actions: "requestChanges"} }},
  },
});

// The existing versioned session is the persisted contract; resolve it into an actor
// under the session lock so old sessions do not need a destructive migration.
export function transition(session: Session, event: Event): Session {
  const snapshot = machine.resolveState({value: session.phase, context: session});
  const actor = createActor(machine, {input: session, snapshot}).start();
  try {
    if (!actor.getSnapshot().can(event)) throw new Error("Invalid workflow transition.");
    actor.send(event);
    return actor.getSnapshot().context;
  } finally { actor.stop(); }
}

export function nextAction(session: Session) {
  const action = machine.states[session.phase]?.meta?.nextAction;
  if (typeof action !== "string") throw new Error("Workflow state has no next action.");
  return action;
}
