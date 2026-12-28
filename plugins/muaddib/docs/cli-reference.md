# CLI reference

## Feature sessions

Session command output includes `nextAction`: `await_user_decision` means present the current specification for a decision, `delegate_revision_to_architect` means revise it using the saved feedback, and `complete` means the specification workflow is approved. The action is derived from the saved session and is not stored in the session file.

Muad’Dib uses bundled SQLite through rusqlite to coordinate concurrent session updates and release locks after an interrupted process.

When recording or revising a specification, present its `specHash` and `versionId` with the specification. Pass those same identifiers to `muaddib approve <project> <feature-id> <spec-hash> <version-id>` or `muaddib request-changes <project> <feature-id> <spec-hash> <version-id> <feedback>`. If the specification changes before the decision, present the current version and request a new decision.

To save an Architect revision, run `muaddib revise-spec <project> <feature-id> <spec.json> <base-spec-hash> <base-version-id>` using the fingerprint and version ID of the specification provided to the Architect. If the base changed, the command rejects the stale revision.

Use `muaddib resume <project> <feature-id>` to resume one feature: it returns `null` when absent, or the validated session with `nextAction` and `presentation`. Invalid or tampered sessions fail. Presentation describes saved specification and approval stages, implementation progress, and feedback. The client reports live agent activity and failures. Mutation output is the state committed by that command. These derived fields are not saved in session JSON.

## Implementation results

After specification approval, use `muaddib implementation <project> <feature-id>` to read the effective attempt and its history. Pass a JSON file as the final argument to submit an event. Each event file contains a UUID `opId`, the current `expectedCheckpoint` (null for the first attempt), and an `event` object.

| Event type | Required data |
| --- | --- |
| `start` | Full `baseCommit` and `candidateCommit`, approved `specHash` and `versionId`, and either `approvedDesignRevision` or a `designNotApplicable` reason. The first attempt also receives `policy` with `confirmedBy`, required `checks`, and required `evaluations`. An optional `reviewControls` map can require a stricter reviewer shell mode. |
| `attach` | `attemptId` and one or more maps of `runs`, `artifacts`, `checks`, `evaluations`, or review `stages`. Record checks before review. Each review records the `checkSnapshotId` it received. |
| `seal` | `attemptId`. Sealing returns a `snapshotId` and freezes the evidence, including incomplete work. |
| `decide` | `attemptId`, `snapshotId`, and a human decision of type `approve`, `request_changes`, or `exception`. |
| `complete` | The same `attemptId` and `snapshotId` approved in the decision. The CLI verifies the requirements again before completion. |

Inspect `implementationStatus` for the active checkpoint, review input ID, open blockers, and completion. An exact replay returns the current snapshot without writing. To retry, seal the current attempt and start a new one with the same base and a current candidate. Legacy completion appears as `legacy_unverified`.

An exception records the approver, reason, kind (`small_change` or `emergency`), and explicit waivers using the blocker IDs displayed by the CLI. Only an emergency can cite an open high or critical finding. A successful exception reports `completed_by_exception` and preserves the recorded results. The Muad’Dib repository has event payload examples in `tests/implementation.rs`.

## Managed implementation in Codex

After explicit approval, resume the feature with [`$muaddib-feature`](../skills/muaddib-feature/SKILL.md). It uses the existing Builder and Reviewer skills to operate an isolated worktree, verify exact commits and collect the approval for a sealed attempt. The CLI's `implementationStatus.nextAction` describes the persisted workflow. The existing `nextAction` continues to describe specification approval. Codex verifies live activity before reporting an active agent.

The managed `pullRequestStatus` is `pending` until the verified candidate has a sealed, eligible review with no remaining blockers, `ready` when it can be submitted for human decision, and `associated` when a pull request URL has already been recorded. This status does not control GitHub itself.

Managed commands use the existing event file. For example, reserve verification when the current state returns `dispatch_verification`.

```json
{
  "opId": "<new UUID>",
  "expectedCheckpoint": "<current checkpoint>",
  "event": {"type": "managed", "command": {"type": "reserve", "kind": "verify"}}
}
```

| Managed command | Fields in `event.command` |
| --- | --- |
| `begin` | `baseCommit`, absolute `worktree`, `specHash`, `versionId`, confirmed `policy`, and either `designNotApplicable` or `approvedDesignRevision` plus `handoffDigest`. Optional `pullRequest`. Use a null checkpoint. The command reserves the first Builder dispatch. |
| `reserve` | `kind` of `build`, `verify`, `review`, `correct` or `retry`. A correction needs `findingIds` from sealed origin attempts or a saved change request scoped to implementation. |
| `record_review_intervention` | Exact sealed `attemptId`, `snapshotId`, stage-to-review-kind map `reviews` from `pendingReviews`, `authorizedBy`, and `evidence` with `content` and its SHA-256 `digest`. Record the outcome of the required review before continuing. |
| `record_transient_failure` | Exact sealed `attemptId`, `snapshotId`, `authorizedBy`, and `evidence` with `content` explaining the observed transient cause and its SHA-256 `digest`. Use when the workflow awaits retry disposition. |
| `classify_change_request` | Exact sealed `attemptId`, `snapshotId`, `authorizedBy`, and explicit `scope` of a saved unscoped change request. |
| `observe` | Active `dispatchId` and observed `nativeId`. Reviewer results must use that ID. |
| `interrupt` | Active `dispatchId` and observed `reason`. |
| `extend` | An `extension` object with `budget` of `correction` or `transient`, `authorizedBy`, `reason` and positive `quantity`. |
| `associate_pull_request` | `pullRequest` when the association becomes known. |
| `refresh_design` | Newly approved `approvedDesignRevision` and `handoffDigest`. |
| `authorize_restart` | New feature ID `successor`, `authorizedBy` and `reason`. Seal any prior attempt and settle dispatches first. |

New managed sessions require native evidence of a fresh Reviewer with independent context. The confirmed policy may require additional controls through `reviewControls`; existing sessions keep their saved policy. Reviewers must follow the handoff instructions and leave other sessions untouched. No-history delegation is not a technical guarantee against accessing other data.

Deliver a managed `start` or `attach` by placing the reserved `dispatchId` alongside `opId` and `expectedCheckpoint` in the event file. Start uses the policy already fixed by `begin`. Verification writes only empty slots. Review writes the three stages together, from one independent native run, after all required checks and evaluations pass. Corrections must use a new commit and cite a current check artifact linking each corrected finding to its sealed source and new attempt. The caller confirms resolution with evidence from the independent re-review. Human decisions and completion use the existing `attemptId` and `snapshotId` contract.

An incomplete stage declares its outstanding `requiredReviews` with `human`, `specialist`, or both. An explicit empty array indicates another cause. A saved incomplete stage without the field requires human intervention before it can be superseded. Seal the attempt and present the persisted `await_review_intervention` action with its exact snapshot and pending reviews. After the responsible person supplies the outcome and evidence, record the intervention against those inputs. Qualified findings from an incomplete or failed stage can be reserved for correction after any required intervention. Normal approval still requires eligible stages and independent resolution of blocking findings.

A human `request_changes` decision can specify `scope: "implementation"` to authorize a correction within the approved requirements and design. Pass the saved feedback and sealed origin to the Builder. This consumes a correction round and requires a new commit, verification, review and decision. Use `architecture` or `specification` scope to route changes through authorized restart and new specification approval. Use `design` scope to require a newly approved design revision and handoff.

An unscoped change request pauses automatic retry and correction at `changes_requested`. Record the responsible person's classification for that attempt and snapshot before continuing. The original decision remains in the attempt, and `managed.changeScope` exposes the effective scope.

Two corrections and one transient re-execution are available initially. Reservations consume their budget at dispatch and keep it after interruption. Recovery can reuse saved verification slots. Superseded results fail the dispatch or checkpoint check. If the approved design changes, obtain a newly approved design and handoff before trying again. If the approved specification or architecture must change after the first dispatch, record an explicitly authorized restart and create the successor with `muaddib record-spec <project> <successor> <spec.json> <predecessor>`. The successor starts at specification approval and carries the predecessor's history reference and recorded association.

At `await_retry_disposition`, present the exact sealed snapshot and blockers. A deterministic failure requires disposition by the responsible person. A transient retry of populated results requires a recorded evidence basis for that snapshot before a retry reservation can consume budget.

The managed CLI fixtures in `tests/implementation.rs` use synthetic control and review evidence to exercise these transitions. Authenticated validation of the managed workflow is a separate acceptance criterion. It requires the effective Reviewer to pass a fresh no-history Reviewer as described in the [Reviewer skill](../skills/muaddib-review/SKILL.md), followed by a recorded finding, Builder correction, new clean-checkout verification and independent re-review. Record the worktree, full commits, attempt identities, observed controls and blocked checks in the feature's PR. Keep the feature open while that evidence is pending.
