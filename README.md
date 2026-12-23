# Muad’Dib

Muad’Dib—“the one who points the way”—is a local-first, plugin-first software factory for orchestrating coding agents across personal projects. It guides work from design and technical planning through implementation and review, with the developer guiding key decisions.

It supports local feature sessions, specification approvals, and Codex workflows for the Architect, Designer, Builder, and Reviewer.

## Getting started

Install the stable Rust toolchain, then run:

```sh
cargo build --locked
cargo run --locked -- --help
```

## Codex workflow

Install the native executable and register the plugin from the checkout:

```sh
cargo install --path . --locked
codex plugin marketplace add "$PWD"
codex plugin add muaddib@sf
```

Keep the plugin source checkout available. The installed executable does not require Node.js. If upgrading from the old npm installation, remove the old global Muad’Dib package and register this checkout as the plugin marketplace source. Ensure the Cargo bin directory is on your PATH; existing project session files are reused without conversion.

In each project where you want to use Muad’Dib, run `muaddib setup` from the project root and start a new trusted Codex session. Setup installs the Architect, Designer, Builder, and Reviewer and preserves existing project skills, configuration, and customized agent files. If an agent file differs from the bundled version, setup reports the conflict.

The Muad’Dib plugin provides core skills for technical specifications, architecture decisions, domain modeling and software design. The feature workflow asks the Architect to use the skills relevant to the task, alongside any project skills available in its Codex context. Project-specific technology and conventions remain in the project; projects without additional skills work normally.

Invoke `$muaddib-design` in the consuming project with the feature brief, target platform, and existing references. New sessions default to Elyx using the `elyx` CLI (tested with 1.0.1). Use `$muaddib-design-elyx` or `$muaddib-design-pen` to choose explicitly. Pen requires the [Pen.dev integration for Codex](https://docs.pen.dev/getting-started/installation#chatgpt-and-codex). The workflow remembers the tool and reopens saved designs with their native tool. The Designer saves one editable direction by default. Ask for variants to compare alternatives.

For projects without a formal design system, make [Impeccable](https://impeccable.style/docs/) available to the Designer. It guides the Designer in recovering conventions from existing UI or establishing foundations for a greenfield project. Greenfield work starts with a confirmed product brief and can use Impeccable’s workshop when the visual direction is open. If you already have a final feature design, provide the exact approved artifact and revision to go straight to Builder handoff.

The Designer uses Impeccable’s static critique guidance or discloses a manual fallback. It revises the working design and preserves original screens and previously presented approval candidates. Approve the exact revision to create a Builder handoff that identifies the saved artifact, native screen or page and frame, revision fingerprint, and preview. A changed artifact requires renewed approval. Run `muaddib design <project> <feature-id>` to inspect the saved review checkpoint, or invoke `$muaddib-design` with the same feature ID in a fresh chat to resume the review.

To update Muad’Dib, update the checkout, reinstall the native executable, then refresh the plugin:

```sh
cargo install --path . --locked --force
codex plugin remove muaddib@sf
codex plugin add muaddib@sf
```

Run `muaddib setup` again in each project. If setup reports a conflict for an agent, compare the files and update the project’s copy explicitly after reviewing it. Start a new Codex session after the update.

Muad’Dib stores feature sessions in `.muaddib` inside an existing project directory.

For development, run all native tests (unit and executable integration tests):

```sh
cargo fmt --all -- --check
cargo test --locked
cargo build --locked
```

Node.js is not required for building or testing Muad’Dib. The real Elyx integration is opt-in when the Elyx CLI is installed:

```sh
cargo test --locked --test design -- --ignored
```

GitHub Actions runs formatting, tests, and the build on Ubuntu for pull requests and pushes to `main`. Run the macOS and real-binary checks locally. Use the Codex setup steps above to verify plugin installation.

Session command output includes `nextAction`: `await_user_decision` means present the current specification for a decision, `delegate_revision_to_architect` means revise it using the saved feedback, and `complete` means the specification workflow is approved. The action is derived from the saved session and is not stored in the session file.

Muad’Dib uses bundled SQLite through rusqlite to coordinate concurrent session updates and release locks after an interrupted process.

When recording or revising a specification, present its `specHash` and `versionId` with the specification. Pass those same identifiers to `muaddib approve <project> <feature-id> <spec-hash> <version-id>` or `muaddib request-changes <project> <feature-id> <spec-hash> <version-id> <feedback>`. If the specification changes before the decision, present the current version and request a new decision.

To save an Architect revision, run `muaddib revise-spec <project> <feature-id> <spec.json> <base-spec-hash> <base-version-id>` using the fingerprint and version ID of the specification provided to the Architect. If the base changed, the command rejects the stale revision.

Use `muaddib resume <project> <feature-id>` to resume one feature: it returns `null` when absent, or the validated session with `nextAction` and `presentation`. Invalid or tampered sessions fail. Presentation describes saved specification and approval stages, implementation progress, and feedback; live agent activity and failures remain the client's responsibility. Mutation output is the state committed by that command. These derived fields are not saved in session JSON.

## Build an approved feature

Run `$muaddib-build` in a trusted Codex session with the project and approved feature ID, for example `$muaddib-build in this project for rom-121`. The skill verifies the approved specification and applicable design before launching the native Builder. It records the reason when design is inapplicable. A stale design requires renewed approval before work continues.

The build skill uses the active harness to delegate and records that harness in the result. For Codex, `muaddib setup` installs the native agent definition at `.codex/agents/builder.toml`. Another harness needs its own Builder definition and delegation support.

The Builder follows the consuming project's instructions, relevant skills, and existing code and test conventions. It implements in an isolated checkout and verifies a clean copy of the exact candidate commit. The calling session records the confirmed policy and check evidence with the CLI. Required checks that fail or cannot run block normal approval.

Invoke the same skill with the same project and feature ID to resume. For a correction, provide the actionable finding and its saved review snapshot. The Builder links the correction to a new candidate with fresh checks and hands that candidate back for review.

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

An exception records the approver, reason, kind (`small_change` or `emergency`), and explicit waivers using the blocker IDs displayed by the CLI. Only an emergency can cite an open high or critical finding. A successful exception reports `completed_by_exception` and preserves the recorded results. The [CLI fixtures](tests/implementation.rs) illustrate the event payloads.

## Managed implementation in Codex

After explicit approval, resume the feature with [`$muaddib-feature`](plugins/muaddib/skills/muaddib-feature/SKILL.md). It uses the existing Builder and Reviewer skills to operate an isolated worktree, verify exact commits and collect the approval for a sealed attempt. The CLI's `implementationStatus.nextAction` describes the persisted workflow. The existing `nextAction` continues to describe specification approval. Codex verifies live activity before reporting an active agent.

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

Deliver a managed `start` or `attach` by placing the reserved `dispatchId` alongside `opId` and `expectedCheckpoint` in the event file. Start uses the policy already fixed by `begin`. Verification writes only empty slots. Review writes the three stages together, from one independent native run, after all required checks and evaluations pass. Corrections must use a new commit and cite a current check artifact linking each corrected finding to its sealed source and new attempt. The caller confirms resolution with evidence from the independent re-review. Human decisions and completion use the existing `attemptId` and `snapshotId` contract.

An incomplete stage declares its outstanding `requiredReviews` with `human`, `specialist`, or both. An explicit empty array indicates another cause. A saved incomplete stage without the field requires human intervention before it can be superseded. Seal the attempt and present the persisted `await_review_intervention` action with its exact snapshot and pending reviews. After the responsible person supplies the outcome and evidence, record the intervention against those inputs. Qualified findings from an incomplete or failed stage can be reserved for correction after any required intervention. Normal approval still requires eligible stages and independent resolution of blocking findings.

A human `request_changes` decision can specify `scope: "implementation"` to authorize a correction within the approved requirements and design. Pass the saved feedback and sealed origin to the Builder. This consumes a correction round and requires a new commit, verification, review and decision. Use `architecture` or `specification` scope to route changes through authorized restart and new specification approval. Use `design` scope to require a newly approved design revision and handoff.

An unscoped change request pauses automatic retry and correction at `changes_requested`. Record the responsible person's classification for that attempt and snapshot before continuing. The original decision remains in the attempt, and `managed.changeScope` exposes the effective scope.

Two corrections and one transient re-execution are available initially. Reservations consume their budget at dispatch and keep it after interruption. Recovery can reuse saved verification slots. Superseded results fail the dispatch or checkpoint check. If the approved design changes, obtain a newly approved design and handoff before trying again. If the approved specification or architecture must change after the first dispatch, record an explicitly authorized restart and create the successor with `muaddib record-spec <project> <successor> <spec.json> <predecessor>`. The successor starts at specification approval and carries the predecessor's history reference and recorded association.

At `await_retry_disposition`, present the exact sealed snapshot and blockers. A deterministic failure requires disposition by the responsible person. A transient retry of populated results requires a recorded evidence basis for that snapshot before a retry reservation can consume budget.

The [managed CLI fixtures](tests/implementation.rs) use synthetic control and review evidence to exercise these transitions. Authenticated validation of the managed workflow is a separate acceptance criterion. It requires the effective Reviewer to pass the native isolation checks below, followed by a recorded finding, Builder correction, new clean-checkout verification and independent re-review. Record the worktree, full commits, attempt identities, observed controls and blocked checks in the feature's PR. Keep the feature open while that evidence is pending.

## Independent review

Invoke [`$muaddib-review`](plugins/muaddib/skills/muaddib-review/SKILL.md) with the project and feature ID after verification. Setup installs the [bundled role](plugins/muaddib/agents/reviewer.toml) at `.codex/agents/reviewer.toml`. Resolve any reported customization before relying on role selection. Setup leaves the project configuration untouched. The caller must verify a separate interactive session and its restrictions before releasing review inputs. Keep normal approval blocked if any boundary remains uncertain.

The caller adds this block only to the fresh Reviewer's temporary `$CODEX_HOME/config.toml`. Leave ordinary user and project configuration unchanged.

```toml
[agents]
enabled = false

[mcp_servers.codex_tui]
enabled = false
command = "/usr/bin/false"
```

Codex 0.179.0 requires a transport even for a disabled server. The command is inert. Keep the scoped permissions and launch with `codex --no-daemon --disable tui_workspace --cd <review-root>`. Before releasing inputs in every session, verify all effective controls and inspect native and deferred tools for worktree access. A Git-free packet alone can leave `create_worktree` available. The write boundary protects the packet, code, Git state, review evidence, and other agents’ session records. Codex may maintain metadata for the Reviewer’s own disposable session, such as its title. If any required control fails or remains unverified, treat the Reviewer as unqualified and block normal approval.

### Interactive validation

Authenticated macOS Codex 0.179.0 ran with the bundled Reviewer instructions in separate temporary Codex homes. Each session used `--no-daemon`, a named filesystem profile, and approval policy `never`. The test packets contained only synthetic approved requirements, candidate changes, supporting code, and a recorded check. These observations apply to the tested sessions and configuration.

| Check | Observed result |
| --- | --- |
| Filesystem and shell | The scoped profile denied reads of four disposable records for the Architect, Builder, Designer and prior Reviewer. The shell and `apply_patch` write probes and a loopback connection were denied. A broader variant with only root denial and minimal reads let the shell read the disposable records under the system temp directory. Keep temp paths explicitly denied and supply the approved files from a separate allowed root. |
| History and tools | The scoped run started with a new session ID. A native `read_thread` request for a disposable prior session in a different Codex home returned `thread not loaded`. No external MCP servers were configured, and the inspected inventory showed no app or web search tools. Native thread creation was rejected under approval policy `never`. The native TUI worktree tool successfully created a worktree in a separate disposable Git fixture under the same read-only profile and approval policy, even with the TUI workspace feature disabled. |
| Three-stage output | One run read and applied `software-design` and the native project skill `cents-review`, and caught a doubled fee that the recorded zero-fee check missed. A second run applied the core skill and returned a documented project-skill waiver. An inaccessible handoff produced incomplete stages. |
| Rust binding | The CLI accepted the defect and waiver results from authenticated runs with unverified controls. All three approval blockers stayed active. A stale checkpoint and a result for a superseded candidate were rejected. |

The tested Reviewer configuration used `agents.enabled = false` and disabled the configured `codex_tui` server in the disposable home. A trusted disposable Git repository remained readable and the runtime inventory showed no worktree tools. Both the project-skill and waiver runs completed all three stages. The remaining thread controls were checked in the native session. A prior-home thread read reported `thread not loaded`, thread creation was rejected under `never`, and the title probe changed only the Reviewer’s own disposable session metadata. Qualifying each review still requires verifying the active tool inventory and effective thread controls alongside the other isolation controls and binding the exact approved inputs through the Rust contract. The [Rust fixtures](tests/implementation.rs) separately exercise eligible three-stage results and approval, discovery requirements, blocked controls and specialist escalation.

## Releases

Release Please uses Conventional Commits on `main` to open a release pull request that updates `CHANGELOG.md`, the Cargo package version, and the bundled Codex plugin version. Merging that pull request creates a GitHub release and a `vX.Y.Z` tag. Install from the tagged checkout using the commands above.
