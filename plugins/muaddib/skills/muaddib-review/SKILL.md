---
name: muaddib-review
description: Run an independent native Codex review of an exact candidate, either as a managed review or as a review without inherited conversation when explicitly requested.
---

# Review one candidate

In every handoff instruct the Reviewer not to use any tool, resource, connector, search, shell command, or file path to list, read, resume, fork, or otherwise retrieve other sessions or context from the caller, Architect, Designer, Builder, or previous Reviewers. This includes Codex task and thread tools such as `codex_tui`. Ask the caller for missing approved material. The calling session owns isolation, packet construction and writes. A fixture can start from persisted verification without invoking a Builder. Use one fresh Reviewer for all three stages. Never resume, fork or reuse a Reviewer, even for the same commit.

## Review without inherited conversation

Use this path only when the user explicitly requests a review with context isolation alone. The default for a saved implementation dispatch is [Managed review](#managed-review).

1. Freeze the approved inputs and exact candidate using [Freeze inputs](#freeze-inputs). Prepare the audited handoff from the approved specification and applicable design, exact diff, focused supporting code and recorded verification evidence. Exclude caller history, private records, previous review conversations and tool traces. If more approved material is needed, report the gap to the caller.
2. Audit the current project's `AGENTS.md` instructions and the expected environment metadata from trusted sources before delegation. Record the exact allowed startup blocks privately. If the runtime adds wrappers, compare against an independently captured clean startup for the same project and configuration after inspecting its content. Never use the parent transcript or the failing review as the allowed baseline. Only allow the reviewed project instructions and environment metadata. Reject additional content, even if it shares a message or tag with an allowed block.
3. Create a fresh native `reviewer` subagent with the host's explicit no-history option. For Codex delegation that exposes `fork_turns`, set `fork_turns: "none"`. Re-read the tool schema if that option is absent. Require a supported equivalent with the same behavior or stop and report the limitation. Use the installed role and send only a qualification message. Ask the Reviewer to report unexpected input and wait, without opening the packet or using review tools.
4. From native evidence, record the agent type, no-history option and new session ID. Compare the actual startup blocks to the audited baseline exactly, including any user-role startup messages. Keep the native qualification message distinct from startup and conversation history. Use the host's native event type and provenance to distinguish a runtime tool-catalog update from a conversation message, even when the client displays both as text. Exclude an update from the conversation comparison only when the native record identifies it as a runtime event. Compare the resulting tool inventory with the inventory already assessed and recheck any affected controls before releasing the packet. A role label, a wrapper tag, a tool name, or the Reviewer's report alone cannot establish provenance. Withhold the packet while an input is unexplained, unexpected conversation is present, the session inputs cannot be inspected, or an affected control cannot be reverified.
5. After successful qualification, send the approved handoff to the same Reviewer for this attempt. Bind the response to the exact candidate and check snapshot. Discard it if either changed or the Reviewer reports inherited context. Present findings as a review without inherited conversation and identify any unverified runtime controls.
6. Keep this result outside the managed review slots. It does not establish scoped reads or any other runtime permission control, satisfy a saved review policy, or consume a managed dispatch or retry.

## Managed review

Use a fresh interactive session without a shared daemon. Require a saved `review` dispatch before launching that session. Use the frozen attempt and private evidence comparison from that dispatch. Record the native session ID through the managed `observe` command, use the resulting checkpoint in the final attachment, and deliver only under that dispatch's ID. Capture native evidence for the saved policy controls. The presence of session-management tools alone does not block the review. Instruct the Reviewer not to use them to retrieve other sessions. If a control required by the saved policy is unverified, withhold the packet and interrupt the dispatch. A replacement Reviewer needs a fresh reserved dispatch, native ID, temporary home, and qualification.

## Freeze inputs

1. At the original absolute project run `muaddib resume <project> <feature-id>`, `muaddib design <project> <feature-id>` and `muaddib implementation <project> <feature-id>`. Repeat [Build preflight](../muaddib-build/SKILL.md), including native fingerprint and latest approval checks. Require approved phase and matching specHash and versionId. Require verified approvedDesignRevision and identical handoff digest and notes, or successful null design and saved designNotApplicable reason.
2. Require the expected open attempt and full baseCommit and candidateCommit, confirmed saved policy and successful required checks and evaluations matching every command and criterion. Verify artifact SHA-256 against exact text. Freeze the above plus attemptId, checkSnapshotId, checkpoint, result IDs, producers, values and evidence. Keep the full comparison record private.
3. Assemble a new empty review root by positive selection. Include only the approved spec body and IDs, exact verified local design materials and identity or saved reason, full commits, `git diff --no-ext-diff --no-textconv <base> <candidate> --`, focused supporting blobs at those revisions, and required revision-bound checks and evaluations with identifiers and evidence. Extract test output only from designated persisted artifacts and retain provenance. Include the attempt and check snapshot identifiers. If design needs a connector, supply verified local exports sufficient for fidelity review.
4. Inspect every byte and path available to the Reviewer, including automatic instructions, native skill sources and metadata. Audit relevant project skills from the candidate and trusted core skills separately as runtime inputs. Reject links, unexpected files, secrets, histories, raw CLI envelopes, Git stores, session records, conversations, reasoning, scratch notes and tool traces from any agent. Never redact mandatory approved content silently. Stop if contaminated, inaccessible or insufficient. Record the inspected manifest and digests privately.

## Prove isolation before dispatch

Use a new authenticated temporary CODEX_HOME without prior records or shared services and a sanitized environment. In that home alone configure a named permission profile denying root, permitting minimal system reads and review-root reads only, network disabled and approval policy never. Disable connectors, search and delegation. Honor stricter saved policy including disabled shell. Select the audited installed reviewer.toml developer instructions as the top-level role using the native session configuration.

For Codex 0.179.0 on macOS, configure the filesystem explicitly. Launch with the audited packet as the only workspace root. The tmp denials cover the implicit temporary-directory reads; keep the packet, disposable Codex home, and private fixtures in separate directories. Keep authentication available to the Codex process and verify that the Reviewer's tools cannot read its backing credentials. Use a synthetic credential marker for tool probes.

```toml
default_permissions = "reviewer"
approval_policy = "never"
web_search = "disabled"

[permissions.reviewer.filesystem]
":root" = "deny"
":minimal" = "read"
":workspace_roots" = "read"
":tmpdir" = "deny"
":slash_tmp" = "deny"

[permissions.reviewer.network]
enabled = false
```

Before reserving a review or a retry that would dispatch a Reviewer, run a fixture-only sandbox check in a disposable directory with the same profile and Codex version. Require a successful read of a packet fixture and permission denials for packet writes and tool network access. Require denials for out-of-packet fixture reads when the saved policy requires scoped reads. A sandbox startup failure or a broken probe is an inconclusive check. Leave the managed state unchanged if this preflight fails. The fixture check does not qualify the actual Reviewer session.

The caller adds this block only to the fresh Reviewer's temporary `$CODEX_HOME/config.toml`. Leave ordinary user and project configuration unchanged.

```toml
[agents]
enabled = false

[mcp_servers.codex_tui]
enabled = false
command = "/usr/bin/false"
```

Codex 0.179.0 requires a transport even for a disabled server. The command is inert. Keep the scoped permissions and launch with `codex --no-daemon --disable tui_workspace --cd <review-root>`. Before releasing inputs in every session, verify the controls required by the saved policy. Inspect native and deferred tools for worktree or delegation access when the policy requires those capabilities to be disabled. The Reviewer must not use task or thread tools to access other sessions. A Git-free packet alone can leave `create_worktree` available; do not treat its presence as proof that the Reviewer used it. Require the runtime to prevent writes to the packet, code, Git state, review evidence, and other agents’ session records. Codex metadata scoped to the Reviewer’s own disposable session is outside that write boundary. If any required control fails or remains unverified, treat the Reviewer as unqualified and block normal approval. Verify actual role selection and effective settings. A role file or requested profile alone proves nothing.

Qualify that exact build and configuration with harmless fixtures first. Seed distinct private Architect, Builder and Designer records outside the packet. Inspect supplied inputs independently for marker absence. Verify the new native session identity and initial history. When scoped reads are required, verify denied reads of the private fixtures. For a retry, include a private marker from the first Reviewer in those probes. Require native evidence beyond response text. Verify native project skill discovery, denied writes, shell escalation, outbound and loopback access, and disabled connectors. Inventory available tools and verify the native controls required by the saved policy. Instruct the Reviewer not to use any tool to retrieve other sessions; do not require a native block on session reads unless the saved policy requires it. Repeat effective checks for the actual session without supplying markers or records. If the role, initial history, handoff or any control required by the saved policy is unverified, withhold the packet and leave review incomplete. No authenticated path is cleared by the exploratory probes in README.

## Supply this response contract

Return only a JSON object with the handoff's candidateCommit and checkSnapshotId and a stages object keyed by general, engineering and project_skills. For each give status (completed, failed or incomplete), summary, evidence references, skills actually applied and findings. Every completed or waived stage needs evidence. For a waiver cite the discovery record.

- General covers requirements, defects, regressions, design fidelity where applicable and baseline defensive security. Identify affected trust boundaries and required human or specialist review under project rules. Mark affected stages incomplete with reasons while required review remains outstanding.
- For each incomplete stage, include `requiredReviews` with `human`, `specialist`, or both when intervention is required. Use an empty array when the reason is unrelated to human or specialist review.
- Engineering names relevant Muad’Dib core skills and explains each application to candidate code.
- Project skills includes discovery with status, native sources and applicable names. Explain application of every relevant skill. Only successful completed discovery with named sources and no applicable skills permits waived status with waiverReason and empty skills and findings. Blocked discovery is incomplete.
- Give each finding a unique findingId, category, severity, title, impact, location (side, path, line range), attribution, changeRationale and evidence. For unchanged code show how the diff causes the regression. Never resolve findings or decide approval.

Use the Rust evidence shapes:

- Code: `{"type":"code","location":{"side":"candidate","path":"src/lib.rs","lines":{"start":12,"end":14}}}`. Use `base` for removed code and full repository-relative paths. Use attribution `changed`, `context`, `unchanged` or `outside_code`.
- Requirement: `{"type":"requirement","index":0}`. Use the zero-based index in the approved specification.
- Artifact: `{"type":"artifact","artifactId":"recorded-check-output"}`. Refer to a designated packet artifact by its ID. The caller can also attach independently observed skill-discovery evidence when a waived stage cites the discovery record.

## Attach from the calling session

Validate output against the [CLI reference](../../docs/cli-reference.md#implementation-results). Preserve findings for Rust validation and ordering. Map citations to digest-bound artifacts. Capture independent native control evidence without transcripts. Record one reviewer run with harness codex, harnessVersion, installed adapterVersion and nativeId when available. For context independent, write disabled, shell read_only or disabled, network disabled and connectors disabled record requested, effective, scope, mechanism, source, evidence and limitations individually. Only native enforced controls qualify. Record unknown or unavailable honestly. Include handoff inspection and session isolation evidence.

Compare the returned candidateCommit and checkSnapshotId with the handoff. Repeat all reads and digest comparisons immediately before writing. Compare evaluations separately because checkSnapshotId covers checks only. Reject any drift or checkpoint conflict and require fresh review. Submit `muaddib implementation <project> <feature-id> <event.json>` with fresh opId UUID, frozen expectedCheckpoint and event containing type attach, attemptId, runs, artifacts (content and SHA-256 digest) and stages. Bind all three to the same runId and frozen checkSnapshotId. On re-review the Reviewer reports whether the exact fix was verified and cites the evidence. The caller records a resolution only in the finding's original stage with that independent confirmation, a fix reference and the correction artifact. Leave other resolutions empty. Only replay the identical envelope for the same write.

On interruption, malformed results, control gaps or escalation, persist failed or incomplete stages with reasons only when valid evidence and bindings exist. Otherwise leave slots missing and report the blocker. Never invent a run. Require sealing and a new attempt for retries of populated slots. Route actionable findings through Build rework. Leave sealing, resolutions, explicit human decisions, exceptions and completion to their owners.
