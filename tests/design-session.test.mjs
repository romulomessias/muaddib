import assert from "node:assert/strict"
import { execFile } from "node:child_process"
import { createHash } from "node:crypto"
import { mkdtemp, rm, writeFile } from "node:fs/promises"
import { tmpdir } from "node:os"
import { join } from "node:path"
import test from "node:test"
import { fileURLToPath } from "node:url"
import { promisify } from "node:util"
import { recordDesignEvent } from "../dist/design-session.js"
import { createSession } from "../dist/session.js"

const run = promisify(execFile)
const cli = fileURLToPath(new URL("../dist/index.js", import.meta.url))
const digest = (contents) => createHash("sha256").update(contents).digest("hex")

test("one direction goes straight to critique and variants remain available on request", async (t) => {
  const project = await mkdtemp(join(tmpdir(), "muaddib-one-direction-"))
  t.after(() => rm(project, { recursive: true, force: true }))
  const path = "booking.pen"
  const page = { id: "board", name: "Day Board" }
  const contents = "Saved booking design fixture"
  await writeFile(join(project, path), contents)
  let state = await recordDesignEvent(project, "booking", {
    type: "start",
    brief: "Book a drop-off slot.",
  })
  const record = async (event) => {
    state = await recordDesignEvent(project, "booking", {
      expectedCheckpoint: state.checkpoint,
      ...event,
    })
  }
  await record({
    type: "directions",
    path,
    pages: [page],
    context: "Counter tablet",
  })
  assert.equal(state.nextAction, "prepare_revision")
  const candidate = {
    type: "candidate",
    page,
    fingerprint: digest(contents),
    changes: "Prepared the booking flow.",
    review: {
      method: "impeccable",
      evidence: "frames",
      findings: "Reviewed slot selection and spacing.",
    },
  }
  await record(candidate)
  assert.equal(state.nextAction, "review_revision")
  await assert.rejects(record(candidate), /separate page/)
  const firstRevision = state.revisions[0].revision
  const changedContents = "Edits on another design page"
  await writeFile(join(project, path), changedContents)
  const revalidation = {
    ...candidate,
    revalidates: firstRevision,
    fingerprint: digest(changedContents),
  }
  await assert.rejects(
    record({ ...revalidation, page: { id: "different", name: "Different" } }),
    /exact pending target/,
  )
  await record(revalidation)
  assert.equal(state.revisions[1].revalidates, firstRevision)
  assert.notEqual(state.revisions[1].revision, firstRevision)
  await assert.rejects(
    record({
      type: "decision",
      decision: { decision: "approve", revision: firstRevision },
    }),
    /stale or unreadable/,
  )
  await record({
    type: "feedback",
    choice: { selection: "another_pass", feedback: "Compare a second layout." },
  })
  assert.equal(state.nextAction, "prepare_directions")
  await record({
    type: "directions",
    path,
    pages: [page, { id: "calendar", name: "Calendar" }],
    context: "Two requested alternatives for the same tablet flow.",
  })
  assert.equal(state.nextAction, "choose_direction")
  assert.deepEqual(state.directionRounds.at(-1)[0], page)
  assert.equal(state.revisions.length, 2)
})

test("the design CLI resumes review and binds approval and handoff to the saved file", async (t) => {
  const project = await mkdtemp(join(tmpdir(), "muaddib-design-"))
  t.after(() => rm(project, { recursive: true, force: true }))
  const path = "booking-directions.pen"
  const artifact = join(project, path)
  const eventFile = join(project, "design-event.json")
  const read = async (event) => {
    const args = [cli, "design", project, "booking"]
    if (event) {
      await writeFile(eventFile, JSON.stringify(event))
      args.push(eventFile)
    }
    return JSON.parse((await run(process.execPath, args)).stdout)
  }
  let state
  const record = async (event) => {
    state = await read({ expectedCheckpoint: state.checkpoint, ...event })
  }

  await createSession(project, "booking", { summary: "Book a drop-off" })
  assert.equal(await read(), null)
  state = await read({ type: "start", brief: "Book a drop-off slot." })
  await writeFile(artifact, "Design fixture before any revision")
  await record({
    type: "directions",
    path,
    context: "A library member books a drop-off slot on desktop.",
    pages: [
      { id: "queue", name: "Guided Queue" },
      { id: "board", name: "Day Board" },
    ],
  })
  const directionCheckpoint = state.checkpoint
  await record({
    type: "feedback",
    choice: {
      selection: "pick",
      pageIds: ["board"],
      feedback: "Show the next available slot.",
    },
  })
  await assert.rejects(
    read({
      type: "feedback",
      expectedCheckpoint: directionCheckpoint,
      choice: { selection: "pick", pageIds: ["queue"], feedback: "" },
    }),
    /checkpoint changed/,
  )
  assert.deepEqual(await read(), state)
  assert.equal(state.nextAction, "prepare_revision")

  const critique = {
    method: "manual",
    evidence: "png",
    findings: "The earliest available slot is visible on the selection frame.",
    limitation: "Impeccable is unavailable in the fixture.",
  }
  const revision = {
    type: "candidate",
    page: { id: "revision-one", name: "Day Board — revision 1" },
    fingerprint: digest("Revision 1"),
    changes: "Highlighted the earliest slot.",
    review: critique,
  }
  await writeFile(artifact, "Revision 1")
  await assert.rejects(
    record({ ...revision, page: state.directionRounds[0][1] }),
    /separate page/,
  )
  await record(revision)
  const first = state.revisions[0]
  await writeFile(artifact, "External edit after review")
  assert.equal((await read()).nextAction, "recover_revision")
  await assert.rejects(
    record({
      type: "decision",
      decision: { decision: "approve", revision: first.revision },
    }),
    /stale or unreadable/,
  )
  await writeFile(artifact, "Revision 1")
  await record({
    type: "decision",
    decision: {
      decision: "request_changes",
      revision: first.revision,
      feedback: "Label the highlighted slot as the earliest available.",
    },
  })
  assert.equal((await read()).nextAction, "prepare_revision")

  await writeFile(artifact, "Revision 2")
  const duplicateFrame = { id: "revision-two", name: "Day Board — revision 2" }
  await assert.rejects(
    record({
      ...revision,
      page: state.directionRounds[0][0],
      frame: duplicateFrame,
      fingerprint: digest("Revision 2"),
    }),
    /selected direction page/,
  )
  await record({
    ...revision,
    page: state.directionRounds[0][1],
    frame: duplicateFrame,
    fingerprint: digest("Revision 2"),
  })
  const latest = state.revisions[1]
  await assert.rejects(
    record({
      type: "decision",
      decision: { decision: "approve", revision: first.revision },
    }),
    /stale or unreadable/,
  )
  await record({
    type: "decision",
    decision: { decision: "approve", revision: latest.revision },
  })
  assert.equal((await read()).nextAction, "write_handoff")
  const handoff = join(project, "handoff.md")
  const pageReferences = [
    path,
    latest.page.name,
    latest.page.id,
    latest.revision,
    latest.fingerprint,
  ]
  await writeFile(handoff, pageReferences.join("\n"))
  await assert.rejects(
    record({ type: "handoff", path: "handoff.md" }),
    /frame when applicable/,
  )
  await writeFile(
    handoff,
    [...pageReferences, duplicateFrame.id, duplicateFrame.name].join("\n"),
  )
  await writeFile(artifact, "Changed after approval")
  await assert.rejects(
    record({ type: "handoff", path: "handoff.md" }),
    /approved design is stale/,
  )
  await writeFile(artifact, "Revision 2")
  await record({ type: "handoff", path: "handoff.md" })
  assert.equal((await read()).nextAction, "complete")
  assert.equal(state.directionRounds.length, 1)
  assert.equal(state.revisions.length, 2)
})
