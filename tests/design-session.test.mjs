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
    tool: "pen",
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
  state = await read({
    type: "start",
    tool: "pen",
    brief: "Book a drop-off slot.",
  })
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
  assert.deepEqual(await read(), JSON.parse(JSON.stringify(state)))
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

test("legacy Pen sessions resolve their native tool and reject switching after save", async (t) => {
  const project = await mkdtemp(join(tmpdir(), "muaddib-legacy-pen-"))
  t.after(() => rm(project, { recursive: true, force: true }))
  const read = async () =>
    JSON.parse(
      (await run(process.execPath, [cli, "design", project, "legacy"])).stdout,
    )
  const started = await recordDesignEvent(project, "legacy", {
    type: "start",
    brief: "Review the existing Pen document.",
  })
  assert.equal(started.tool, "elyx")
  const selected = await recordDesignEvent(project, "legacy", {
    type: "select_tool",
    expectedCheckpoint: started.checkpoint,
    tool: "pen",
  })
  assert.equal((await read()).tool, "pen")
  await writeFile(join(project, "legacy.pen"), "Saved document")
  await recordDesignEvent(project, "legacy", {
    type: "directions",
    expectedCheckpoint: selected.checkpoint,
    path: "legacy.pen",
    pages: [{ id: "legacy-page", name: "Legacy page" }],
    context: "Existing document",
  })
  const { tool, artifactStatus, ...legacy } = await read()
  assert.equal(tool, "pen")
  assert.equal(artifactStatus, null)
  await writeFile(
    join(project, ".muaddib", "design-sessions", "legacy.json"),
    JSON.stringify(legacy),
  )
  assert.equal((await read()).tool, "pen")
  await assert.rejects(
    recordDesignEvent(project, "legacy", {
      type: "select_tool",
      expectedCheckpoint: legacy.checkpoint,
      tool: "elyx",
    }),
    /native design tool/,
  )
})

test("Elyx CLI authoring, approval, and handoff bind the imported screen", async (t) => {
  try {
    await run("elyx", ["--version"])
  } catch (error) {
    if (error.code !== "ENOENT") {
      throw error
    }
    t.skip("Elyx CLI is not installed")
    return
  }
  const project = await mkdtemp(join(tmpdir(), "muaddib-elyx-"))
  t.after(() => rm(project, { recursive: true, force: true }))
  const elyxProject = "design"
  const root = join(project, elyxProject)
  const shell = (...args) => run("elyx", args, { cwd: root })
  await run("elyx", ["--create", root])
  await shell("diagnostics")

  const tokens = join(root, "tokens.elyx")
  const component = join(root, "status.elyx")
  await writeFile(tokens, "export colors = tokens {accent: #17598A}\n")
  const componentSource = `import "./tokens.elyx" as theme
export status = frame {
  width: 320px,
  height: 100px,
  fill: theme.colors.accent,
  children: [label]
}
label = text {contents: "Ready for pickup", fill: #FFFFFF}
`
  await writeFile(component, componentSource)

  let state = await recordDesignEvent(project, "status", {
    type: "start",
    brief: "Show the pickup status.",
  })
  assert.equal(state.tool, "elyx")
  const record = async (event) => {
    state = await recordDesignEvent(project, "status", {
      expectedCheckpoint: state.checkpoint,
      ...event,
    })
  }
  const read = async () =>
    JSON.parse(
      (await run(process.execPath, [cli, "design", project, "status"])).stdout,
    )
  const saveScreen = async (id) => {
    const path = `design/${id}.elyx`
    const file = join(project, path)
    await writeFile(
      file,
      `import "./status.elyx" as library\n${id} = frame : library.status {}\n`,
    )
    await shell("normalize", "-w", file)
    return { id, path, name: id }
  }
  const snapshot = async (page) => {
    const preview = `design/${page.id}.png`
    await shell(
      "render",
      join(project, page.path),
      "--ref",
      page.id,
      "-o",
      join(project, preview),
    )
    const { stdout } = await run(process.execPath, [
      cli,
      "design-fingerprint",
      project,
      elyxProject,
      page.path,
      page.id,
    ])
    return { preview, fingerprint: stdout.trim() }
  }
  const screen = await saveScreen("pickup")
  await record({
    type: "directions",
    elyxProject,
    pages: [screen],
    context: "Warehouse status",
  })
  assert.deepEqual(await read(), JSON.parse(JSON.stringify(state)))
  assert.equal(state.nextAction, "prepare_revision")
  const snapshotOne = await snapshot(screen)
  const candidate = async (page, revision) =>
    record({
      type: "candidate",
      page,
      ...revision,
      changes: "Saved the pickup status.",
      review: {
        method: "manual",
        evidence: "png",
        findings: "Fixture for the automated revision check.",
        limitation: "This fixture exercises the CLI state machine.",
      },
    })
  await candidate(screen, snapshotOne)
  const approve = () =>
    record({
      type: "decision",
      decision: {
        decision: "approve",
        revision: state.revisions.at(-1).revision,
      },
    })
  await approve()
  const handoff = "handoff.md"
  const writeHandoff = async () => {
    const { page, preview, revision, fingerprint } = state.revisions.at(-1)
    await writeFile(
      join(project, handoff),
      [
        `Elyx project: ${elyxProject}`,
        page.path,
        page.id,
        preview,
        revision,
        fingerprint,
      ].join("\n"),
    )
    await record({ type: "handoff", path: handoff })
  }
  await writeHandoff()
  assert.equal((await read()).nextAction, "complete")
  await writeFile(tokens, "export colors = tokens {accent: #124934}\n")
  assert.equal((await read()).nextAction, "recover_revision")
  assert.notEqual((await snapshot(screen)).fingerprint, snapshotOne.fingerprint)

  const newScreen = await saveScreen("pickupRevision")
  const snapshotTwo = await snapshot(newScreen)
  await candidate(newScreen, snapshotTwo)
  await writeFile(
    component,
    componentSource.replace("Ready for pickup", "Pickup confirmed"),
  )
  await assert.rejects(approve(), /stale or unreadable/)
  assert.equal((await read()).nextAction, "recover_revision")
  assert.notEqual(
    (await snapshot(newScreen)).fingerprint,
    snapshotTwo.fingerprint,
  )
  const finalScreen = await saveScreen("pickupFinal")
  await candidate(finalScreen, await snapshot(finalScreen))
  await approve()
  await writeHandoff()
  assert.equal((await read()).nextAction, "complete")
  await shell("diagnostics")
})
