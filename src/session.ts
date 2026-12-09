import { createHash, randomUUID } from "node:crypto";
import { mkdir, readFile, readdir, rename, rm, writeFile } from "node:fs/promises";
import { join } from "node:path";
import { z } from "zod";

const idSchema = z.string().regex(/^[a-z0-9]+(?:-[a-z0-9]+)*$/, "Invalid feature ID.");
const legacySchema = z.strictObject({
  phase: z.enum(["awaiting_approval", "approved", "changes_requested"]),
  spec: z.unknown(),
  specHash: z.string(),
  feedback: z.string(),
});
const sessionSchema = legacySchema.extend({
  featureId: idSchema,
  implementationProgress: z.enum(["not_started", "in_progress", "completed"]),
  previousVersions: z.array(legacySchema).optional(),
});
type Session = z.infer<typeof sessionSchema>;
const fingerprint = (spec: unknown) => createHash("sha256").update(JSON.stringify(spec)).digest("hex");
const folderFor = (directory: string) => join(directory, ".maestro", "sessions");
const pathFor = (directory: string, featureId: string) => join(folderFor(directory), `${idSchema.parse(featureId)}.json`);

export async function createSession(directory: string, featureId: string, spec: unknown) {
  const path = pathFor(directory, featureId);
  await mkdir(folderFor(directory), { recursive: true });
  const session = { featureId, phase: "awaiting_approval", implementationProgress: "not_started", spec, specHash: fingerprint(spec), feedback: "" };
  await writeFile(path, JSON.stringify(session, null, 2) + "\n", { flag: "wx" });
}

export async function loadSession(directory: string, featureId: string) {
  const session = sessionSchema.parse(JSON.parse(await readFile(pathFor(directory, featureId), "utf8")));
  if (session.featureId !== featureId) throw new Error("Feature ID does not match the session filename.");
  if (session.specHash !== fingerprint(session.spec)) throw new Error("The spec changed after the session was saved.");
  return session;
}

export async function listSessions(directory: string) {
  let names: string[];
  try { names = await readdir(folderFor(directory)); }
  catch (error) {
    if ((error as NodeJS.ErrnoException).code === "ENOENT") return [];
    throw error;
  }
  return Promise.all(names.filter(name => name.endsWith(".json")).sort().map(name => loadSession(directory, name.slice(0, -5))));
}

async function updateSession(directory: string, featureId: string, change: (session: Session) => Session) {
  const path = pathFor(directory, featureId);
  const lock = path + ".lock";
  // shortcut: a crash can leave this lock behind; add stale-lock recovery before unattended runs.
  await writeFile(lock, "", { flag: "wx" });
  const temp = path + `.${randomUUID()}.tmp`;
  try {
    const next = sessionSchema.parse(change(await loadSession(directory, featureId)));
    await writeFile(temp, JSON.stringify(next, null, 2) + "\n", { flag: "wx" });
    await rename(temp, path);
  } finally {
    await rm(temp, { force: true });
    await rm(lock, { force: true });
  }
}

export async function decideSession(directory: string, featureId: string, decision: "approved" | "changes_requested", feedback: string) {
  if (decision === "changes_requested" && !feedback.trim()) throw new Error("Feedback is required when requesting changes.");
  await updateSession(directory, featureId, session => {
    if (session.phase !== "awaiting_approval") throw new Error("This specification already has a decision.");
    return { ...session, phase: decision, feedback };
  });
}

export async function reviseSession(directory: string, featureId: string, spec: unknown) {
  await updateSession(directory, featureId, session => {
    if (session.implementationProgress !== "not_started") throw new Error("Cannot revise a specification after implementation has started.");
    const specHash = fingerprint(spec);
    if (specHash === session.specHash) throw new Error("The revised specification is unchanged.");
    const previous = { phase: session.phase, spec: session.spec, specHash: session.specHash, feedback: session.feedback };
    return { ...session, spec, specHash, phase: "awaiting_approval", feedback: "", previousVersions: [...(session.previousVersions ?? []), previous] };
  });
}

export async function setProgress(directory: string, featureId: string, progress: Session["implementationProgress"]) {
  await updateSession(directory, featureId, session => {
    if (session.phase !== "approved" && progress !== "not_started") throw new Error("The specification must be approved before implementation.");
    return { ...session, implementationProgress: progress };
  });
}

export async function migrateSession(directory: string, featureId: string) {
  const path = pathFor(directory, featureId);
  const legacy = legacySchema.parse(JSON.parse(await readFile(join(directory, ".maestro", "session.json"), "utf8")));
  if (legacy.specHash !== fingerprint(legacy.spec)) throw new Error("The spec changed after the session was saved.");
  await mkdir(folderFor(directory), { recursive: true });
  await writeFile(path, JSON.stringify({ ...legacy, featureId, implementationProgress: "not_started" }, null, 2) + "\n", { flag: "wx" });
}
