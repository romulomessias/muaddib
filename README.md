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

Register this repository as a local Codex marketplace and install the plugin:

```sh
codex plugin marketplace add /absolute/path/to/muaddib
codex plugin add muaddib@local
```

After building, run `npm link` from this repository to make the `muaddib` command available, then start a new Codex session. Native Architect definitions must also be available in the target project.

Muad’Dib stores feature sessions in `.muaddib` inside an existing project directory.

Muad’Dib uses Node.js’s experimental built-in SQLite module to coordinate concurrent session updates and release locks after an interrupted process.

When recording or revising a specification, present its `specHash` and `versionId` with the specification. Pass those same identifiers to `muaddib approve <project> <feature-id> <spec-hash> <version-id>` or `muaddib request-changes <project> <feature-id> <spec-hash> <version-id> <feedback>`. If the specification changes before the decision, present the current version and request a new decision.

To save an Architect revision, run `muaddib revise-spec <project> <feature-id> <spec.json> <base-spec-hash> <base-version-id>` using the fingerprint and version ID of the specification provided to the Architect. If the base changed, the command rejects the stale revision.
