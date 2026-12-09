---
name: muaddib-feature
description: Plan a feature in the user's project and request approval of its technical specification.
---

# Muad’Dib feature workflow

Use Muad’Dib's local commands to track the Architect's specification and the user's decision. The coding client executes the agent; Muad’Dib records the workflow state.

1. Use the existing issue or ticket identifier as the feature ID when available, normalized to lowercase letters, numbers and hyphens (for example, `ROM-94` becomes `rom-94` and `#123` becomes `123`). Otherwise choose a short ID using that format. Run `muaddib list <project>` and check whether this feature already has a session. If listing fails, stop and report the error. If the feature already has a session, load its status and resume it; do not delegate a new specification or overwrite the session.
2. Delegate the brief and relevant project context to the available Architect subagent. Ask it to inspect the project and return JSON with nonempty `summary`, `requirements`, `implementationSteps`, and `acceptanceCriteria`; the last three are arrays of nonempty strings. It must not implement the feature. If delegation fails, is unavailable, or returns no valid specification, stop, report the failure, and leave the session unchanged. Do not substitute your own specification.
3. Save the JSON to a new file in the project and run `muaddib record-spec <project> <feature-id> <spec.json>`. Present the specification and ask for explicit approval. Stop and wait for the user.
4. On a later turn, check `muaddib status <project> <feature-id>`. Only after explicit approval of this specification, run `muaddib approve <project> <feature-id>`. If the user requests changes, run `muaddib request-changes <project> <feature-id> "<feedback>"` instead. Never approve on the user's behalf.
5. When changes are requested, delegate the recorded feedback and current specification to the Architect. If delegation fails, is unavailable, or returns no valid specification, stop, report the failure, and leave the session unchanged. Save the revised JSON to a new file and run `muaddib revise-spec <project> <feature-id> <spec.json>`. Present the revised specification and stop for explicit approval again. If the user requests a revision to an approved specification, follow the same process. Revisions are not allowed after implementation has started.
6. Stop after approval. Implementation and review are not yet part of this workflow. The status command rejects a changed saved specification.

The local commands guard Muad’Dib's state; they do not prevent edits outside the workflow. If the `muaddib` command is unavailable, ask the user to install it before continuing.
