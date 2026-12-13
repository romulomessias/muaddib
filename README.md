# Muad’Dib

Muad’Dib—“the one who points the way”—is a local-first, plugin-first software factory for orchestrating coding agents across personal projects. It guides work from design and technical planning through implementation and review, with the developer guiding key decisions.

It currently supports local feature sessions, specification approvals, and a Codex workflow for working with the Architect.

## Getting started

Install Node.js 22.13 or later in the 22.x series, or Node.js 23.4 or later, and Yarn, then run:

```sh
yarn install --immutable
yarn build
node dist/index.js
```

Run the TypeScript check with:

```sh
yarn typecheck
```

## Codex workflow

Build and pack Muad’Dib, then install the package independently of this checkout:

```sh
yarn build
archive=$(npm pack)
npm install --global "./$archive"
codex plugin marketplace add "$(npm root --global)/muaddib"
codex plugin add muaddib@sf
```

In each project where you want to use Muad’Dib, run `muaddib setup` from the project root and start a new trusted Codex session. Setup installs the Architect without changing the project’s skills or configuration. If the project already has a different `.codex/agents/architect.toml`, setup leaves it unchanged and reports the conflict.

The Muad’Dib plugin provides core skills for technical specifications, architecture decisions, domain modeling and software design. The feature workflow asks the Architect to use the skills relevant to the task, alongside any project skills available in its Codex context. Project-specific technology and conventions remain in the project; projects without additional skills work normally.

To update Muad’Dib, build and install the new package, then refresh the plugin:

```sh
codex plugin remove muaddib@sf
codex plugin add muaddib@sf
```

Run `muaddib setup` again in each project. If the bundled Architect differs from the project’s copy, compare the files and update the project’s copy explicitly after reviewing it. Start a new Codex session after the update.

Muad’Dib stores feature sessions in `.muaddib` inside an existing project directory.

For development, run `yarn lint` and `yarn format:check` to check the code and formatting. Use `yarn lint:fix` and `yarn format` to apply automatic fixes. The build uses TypeScript 7; the TypeScript 6 compatibility package provides the API required by ESLint.

Run `yarn fix` to apply automatic lint and formatting fixes, then validate lint, formatting, types and tests. Run `yarn check` to validate without modifying files; CI runs the same checks on pull requests and pushes to `main`.

Session command output includes `nextAction`: `await_user_decision` means present the current specification for a decision, `delegate_revision_to_architect` means revise it using the saved feedback, and `complete` means the specification workflow is approved. The action is derived from the saved session and is not stored in the session file.

Muad’Dib uses Node.js’s experimental built-in SQLite module to coordinate concurrent session updates and release locks after an interrupted process.

When recording or revising a specification, present its `specHash` and `versionId` with the specification. Pass those same identifiers to `muaddib approve <project> <feature-id> <spec-hash> <version-id>` or `muaddib request-changes <project> <feature-id> <spec-hash> <version-id> <feedback>`. If the specification changes before the decision, present the current version and request a new decision.

To save an Architect revision, run `muaddib revise-spec <project> <feature-id> <spec.json> <base-spec-hash> <base-version-id>` using the fingerprint and version ID of the specification provided to the Architect. If the base changed, the command rejects the stale revision.

Use `muaddib resume <project> <feature-id>` to resume one feature: it returns `null` when absent, or the validated session with `nextAction` and `presentation`. Invalid or tampered sessions fail. Presentation describes saved specification and approval stages, implementation progress, and feedback; live agent activity and failures remain the client's responsibility. Mutation output is the state committed by that command. These derived fields are not saved in session JSON.

## Releases

Release Please uses Conventional Commits on `main` to open a release pull request that updates `CHANGELOG.md`, the npm package version, and the bundled Codex plugin version. Merging that pull request creates a GitHub release and a `vX.Y.Z` tag. Build and pack the tagged checkout using the commands above to install that release.

Register a private [GitHub App](https://github.com/settings/apps/new) with webhooks disabled and **Read and write** repository permissions for **Contents**, **Issues**, and **Pull requests**. Install it on Muad’Dib only. In the repository’s **Settings → Secrets and variables → Actions**, add the app’s Client ID as the variable `RELEASE_PLEASE_APP_CLIENT_ID` and its generated private key as the secret `RELEASE_PLEASE_APP_PRIVATE_KEY`.

Keep **Allow GitHub Actions to create and approve pull requests** disabled. The app opens the release pull request under its own identity. The `main` ruleset and `.github/CODEOWNERS` require code-owner approval for changes to the release manifest.
