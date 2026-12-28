---
name: muaddib-review
description: Run a managed independent native Codex review of an exact candidate without inherited conversation.
---

# Review one candidate

In every handoff instruct the Reviewer not to use any tool, resource, connector, search, shell command, or file path to list, read, resume, fork, or otherwise retrieve other sessions or context from the caller, Architect, Designer, Builder, or previous Reviewers. This includes Codex task and thread tools such as `codex_tui`. Ask the caller for missing approved material. The calling session owns isolation, packet construction and writes. A fixture can start from persisted verification without invoking a Builder. Use one fresh Reviewer for all three stages. Never resume, fork or reuse a Reviewer, even for the same commit.

## Managed review

Freeze the approved inputs and exact candidate as described below. Reserve the saved review dispatch, then create a fresh native Reviewer with the host's explicit no-history option; for Codex use `fork_turns: "none"`. If no equivalent is available, stop and report the limitation. Record the native session ID through `observe` and include it in the attachment. Pass only the approved handoff and the instruction above. Record evidence of the actual no-history delegation; do not claim that it technically prevents access to other data.

Do not compare startup text, temporary paths or tool inventories, and do not require sandbox qualification unless an explicitly saved stricter policy requires it. If the Reviewer reports receiving prior conversation, interrupt the dispatch and do not use its result. Respect all controls explicitly required by a saved policy; never claim unverified controls are enforced.

## Freeze inputs

1. At the original absolute project run `muaddib resume <project> <feature-id>`, `muaddib design <project> <feature-id>` and `muaddib implementation <project> <feature-id>`. Repeat [Build preflight](../muaddib-build/SKILL.md), including native fingerprint and latest approval checks. Require approved phase and matching specHash and versionId. Require verified approvedDesignRevision and identical handoff digest and notes, or successful null design and saved designNotApplicable reason.
2. Require the expected open attempt and full baseCommit and candidateCommit, confirmed saved policy and successful required checks and evaluations matching every command and criterion. Verify artifact SHA-256 against exact text. Freeze the above plus attemptId, checkSnapshotId, checkpoint, result IDs, producers, values and evidence. Keep the full comparison record private.
3. Assemble a new empty review root by positive selection. Include only the approved spec body and IDs, exact verified local design materials and identity or saved reason, full commits, `git diff --no-ext-diff --no-textconv <base> <candidate> --`, focused supporting blobs at those revisions, and required revision-bound checks and evaluations with identifiers and evidence. Extract test output only from designated persisted artifacts and retain provenance. Include the attempt and check snapshot identifiers. If design needs a connector, supply verified local exports sufficient for fidelity review.
4. Inspect the handoff for approved material and exclude conversations, other agents’ records, secrets and unrelated files. Record the handoff manifest and digests. Project and runtime instructions may be supplied by the host; do not treat their mere presence as inherited conversation.

## Supply this response contract

Return only a JSON object with a stages object keyed by general, engineering and project_skills. The Reviewer need not copy commit or snapshot identifiers; the calling session binds its response to the dispatch and frozen check snapshot. For each give status (completed, failed or incomplete), summary, evidence references, skills actually applied and findings. Every completed or waived stage needs evidence. For a waiver cite the discovery record.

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

Validate output against the [CLI reference](../../docs/cli-reference.md#implementation-results). Preserve findings for Rust validation and ordering. Map citations to digest-bound artifacts. Record one reviewer run with harness codex, harnessVersion, installed adapterVersion and nativeId, and native evidence of the no-history delegation. Record any other controls required by the saved policy accurately; do not assert controls that were not verified. Include handoff inspection evidence.

Bind the response to the reserved dispatch and its frozen candidateCommit and checkSnapshotId; populate the stage checkSnapshotId from that frozen state, not from copied Reviewer output. Preserve the raw response or a digest-bound artifact before parsing so malformed output can be diagnosed. Repeat all reads and digest comparisons immediately before writing. Compare evaluations separately because checkSnapshotId covers checks only. Reject any drift or checkpoint conflict and require fresh review. Submit `muaddib implementation <project> <feature-id> <event.json>` with fresh opId UUID, frozen expectedCheckpoint and event containing type attach, attemptId, runs, artifacts (content and SHA-256 digest) and stages. Bind all three to the same runId and frozen checkSnapshotId. On re-review the Reviewer reports whether the exact fix was verified and cites the evidence. The caller records a resolution only in the finding's original stage with that independent confirmation, a fix reference and the correction artifact. Leave other resolutions empty. Only replay the identical envelope for the same write.

On interruption, malformed results, control gaps or escalation, persist failed or incomplete stages with reasons only when valid evidence and bindings exist. Otherwise leave slots missing and report the blocker. Never invent a run. Require sealing and a new attempt for retries of populated slots. Route actionable findings through Build rework. Leave sealing, resolutions, explicit human decisions, exceptions and completion to their owners.
