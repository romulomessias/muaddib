---
name: muaddib-feature
description: Plan a feature in the user's project and request approval of its technical specification.
---

# Muad’Dib feature workflow

Use Muad’Dib's local commands to track the Architect's specification and the user's decision. The coding client executes the agent; Muad’Dib records the workflow state.

Use the CLI's `nextAction` when resuming or after a successful command: `await_user_decision` means present the current specification and wait for an explicit decision; `delegate_revision_to_architect` means delegate the saved feedback and specification as described below; `complete` means stop the specification workflow unless the user explicitly requests changes to an approved version. A user's explicit decision on a previously presented version is handled using that version's identifiers as in step 4, rather than requesting the decision again. Do not infer an agent is running until delegation starts. If the action is missing or unrecognized, stop and report the error.

## Progress in Codex

After checking for an existing session, show a short Markdown specification progress block and update it whenever a stage or agent starts, finishes, fails, or needs a user decision. Include the active stage and agent; say when no stage or agent is active. Use the actual command results and delegation events, not assumed agent activity. The stages are **Specification** and **Approval**; use pending, active, completed, or failed as appropriate.

- For a new feature with no saved session, both stages are pending before the Architect starts. While the Architect is drafting or revising, Specification is active with Architect as the active agent; Approval is pending.
- After `record-spec` or `revise-spec` succeeds, Specification is completed and Approval is active, waiting for the user; no agent is active. After `approve` succeeds, both are completed and no agent is active.
- After `request-changes` succeeds, show Specification and Approval as pending, the saved feedback, and no active agent until the Architect actually starts the revision.
- On resume, derive the block from the loaded session: `awaiting_approval` means Specification completed and Approval active; `changes_requested` means both pending with the saved feedback; `approved` means both completed. In all three cases, show the saved `implementationProgress` separately and do not imply the feature itself is complete; no agent is active unless one has actually been started in the current execution.
- If a command or delegation fails, identify the failed stage and error, stop, and report that the last saved session is unchanged when applicable. Failure and live agent activity are not persisted, so do not claim they survive resumption.

Example while awaiting approval:

```markdown
**Specification progress**
- Specification: completed
- Approval: active — waiting for your decision
- Active stage: Approval; active agent: none
- Implementation: not started (saved state)
```

1. Resolve the selected project root to an existing absolute directory and use it as `<absolute-project-path>` in every command. Use the existing issue or ticket identifier as the feature ID when available, normalized to lowercase letters, numbers and hyphens (for example, `TEAM-123` becomes `team-123` and `#123` becomes `123`). Otherwise choose a short ID using that format. Run `muaddib list <absolute-project-path>` and check whether this feature already has a session. If listing fails, stop and report the error. If the feature already has a session, load its status and resume it; do not delegate a new specification or overwrite the session.
2. Delegate to the available Architect subagent with a focused handoff: the feature ID, absolute project root, task requirements and constraints, relevant artifact or issue references, and the expected JSON output. Include any necessary decisions from the conversation; do not copy the full conversation by default. When the native delegation tool supports excluding parent conversation history, select that option and provide all required context explicitly. If it does not, use the focused handoff anyway and do not claim the agent is context-isolated. A separate session or an instruction to ignore history does not guarantee isolation. Ask it to discover and apply relevant Muad’Dib core skills (`technical-specification`, `architecture-decisions`, `domain-modeling`, and `software-design`) and project skills available in its own context; use each when its activation criteria apply. Ask it to inspect the project and return JSON with nonempty `summary`, `requirements`, `implementationSteps`, and `acceptanceCriteria`; the last three are arrays of nonempty strings. It must not implement the feature. If delegation fails, is unavailable, or returns no valid specification, stop, report the failure, and leave the session unchanged. Do not substitute your own specification.
3. Save the JSON to a new file in the project and run `muaddib record-spec <absolute-project-path> <feature-id> <spec.json>`. Present the specification together with its `specHash` and `versionId` from the command output and ask for explicit approval of that version. Stop and wait for the user.
4. On a later turn, use the `specHash` and `versionId` that were presented with the specification the user is responding to; never substitute newly fetched identifiers. Only after explicit approval of that specification, run `muaddib approve <absolute-project-path> <feature-id> <presented-spec-hash> <presented-version-id>`. If the user requests changes, run `muaddib request-changes <absolute-project-path> <feature-id> <presented-spec-hash> <presented-version-id> "<feedback>"` instead. If either presented identifier is unavailable or the command rejects the decision, load and present the current specification and its identifiers, then wait for a new decision. Never approve on the user's behalf.
5. When changes are requested, delegate a focused handoff to the Architect with the feature ID, absolute project root, relevant requirements and artifact references, recorded feedback, current specification, and its base `specHash` and `versionId`. Apply the same native history control and fallback as in step 2. Retain those base identifiers independently for the revision command. Ask it to apply the relevant core and project skills as in step 2. If delegation fails, is unavailable, or returns no valid specification, stop, report the failure, and leave the session unchanged. Save the revised JSON to a new file and run `muaddib revise-spec <absolute-project-path> <feature-id> <spec.json> <base-spec-hash> <base-version-id>` using those retained identifiers. If the revision is rejected, load the current session and ask the user how to proceed. Present the revised specification and its `specHash` and `versionId`, then stop for explicit approval again. If the user requests a revision to an approved specification, follow the same process. Revisions are not allowed after implementation has started.
6. Stop after approval. Implementation and review are not yet part of this workflow. The status command rejects a changed saved specification.

The local commands guard Muad’Dib's state; they do not prevent edits outside the workflow. If the `muaddib` command is unavailable, ask the user to install it before continuing.
