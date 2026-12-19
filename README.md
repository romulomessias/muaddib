# Muad’Dib

Muad’Dib—“the one who points the way”—is a local-first, plugin-first software factory for orchestrating coding agents across personal projects. It guides work from design and technical planning through implementation and review, with the developer guiding key decisions.

It supports local feature sessions, specification approvals, and Codex workflows for the Architect and Designer.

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

In each project where you want to use Muad’Dib, run `muaddib setup` from the project root and start a new trusted Codex session. Setup installs the Architect and Designer and preserves existing project skills, configuration, and customized agent files. If an agent file differs from the bundled version, setup reports the conflict.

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

Run `muaddib setup` again in each project. If setup reports a conflict for either agent, compare the files and update the project’s copy explicitly after reviewing it. Start a new Codex session after the update.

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

CI validates the native tests on Linux and macOS on pull requests and pushes to `main`.

Session command output includes `nextAction`: `await_user_decision` means present the current specification for a decision, `delegate_revision_to_architect` means revise it using the saved feedback, and `complete` means the specification workflow is approved. The action is derived from the saved session and is not stored in the session file.

Muad’Dib uses bundled SQLite through rusqlite to coordinate concurrent session updates and release locks after an interrupted process.

When recording or revising a specification, present its `specHash` and `versionId` with the specification. Pass those same identifiers to `muaddib approve <project> <feature-id> <spec-hash> <version-id>` or `muaddib request-changes <project> <feature-id> <spec-hash> <version-id> <feedback>`. If the specification changes before the decision, present the current version and request a new decision.

To save an Architect revision, run `muaddib revise-spec <project> <feature-id> <spec.json> <base-spec-hash> <base-version-id>` using the fingerprint and version ID of the specification provided to the Architect. If the base changed, the command rejects the stale revision.

Use `muaddib resume <project> <feature-id>` to resume one feature: it returns `null` when absent, or the validated session with `nextAction` and `presentation`. Invalid or tampered sessions fail. Presentation describes saved specification and approval stages, implementation progress, and feedback; live agent activity and failures remain the client's responsibility. Mutation output is the state committed by that command. These derived fields are not saved in session JSON.

## Releases

Release Please uses Conventional Commits on `main` to open a release pull request that updates `CHANGELOG.md`, the Cargo package version, and the bundled Codex plugin version. Merging that pull request creates a GitHub release and a `vX.Y.Z` tag. Install from the tagged checkout using the commands above.
