#!/usr/bin/env node
import { readFile } from "node:fs/promises";
import { resolve } from "node:path";
import { architectSpec } from "./spec.js";
import { createSession, decideSession, listSessions, loadSession, migrateSession, reviseSession, setProgress } from "./session.js";

async function main() {
  const args = process.argv.slice(2);
  const usage = "Usage: maestro <record-spec|revise-spec> <project> <feature-id> <spec.json> | list <project> | <status|approve|migrate> <project> <feature-id> | request-changes <project> <feature-id> <feedback> | progress <project> <feature-id> <not_started|in_progress|completed>";
  if (args.length === 0 || (args.length === 1 && args[0] === "--help")) {
    console.log(usage);
    return;
  }
  const [command, directory, featureId, value] = args;
  if ((command === "record-spec" || command === "revise-spec") && directory && featureId && value && args.length === 4) {
    const spec = architectSpec.parse(JSON.parse(await readFile(value, "utf8")));
    if (command === "record-spec") await createSession(resolve(directory), featureId, spec);
    else await reviseSession(resolve(directory), featureId, spec);
    console.log(JSON.stringify(await loadSession(resolve(directory), featureId), null, 2));
    return;
  }
  if (directory && command === "list" && args.length === 2) {
    console.log(JSON.stringify(await listSessions(resolve(directory)), null, 2));
    return;
  }
  if (!directory || !featureId) throw new Error(usage);
  const project = resolve(directory);
  if (command === "status" && args.length === 3) {
    console.log(JSON.stringify(await loadSession(project, featureId), null, 2));
    return;
  }
  if (command === "migrate" && args.length === 3) {
    await migrateSession(project, featureId);
  } else if (command === "approve" && args.length === 3) {
    await decideSession(project, featureId, "approved", "");
  } else if (command === "request-changes" && args.length >= 4) {
    await decideSession(project, featureId, "changes_requested", args.slice(3).join(" "));
  } else if (command === "progress" && args.length === 4 && (value === "not_started" || value === "in_progress" || value === "completed")) {
    await setProgress(project, featureId, value);
  } else {
    throw new Error(usage);
  }
  console.log(JSON.stringify(await loadSession(project, featureId), null, 2));
}

main().catch(error => {
  console.error(error instanceof Error ? error.message : error);
  process.exitCode = 1;
});
