# Muad’Dib

Muad’Dib—“the one who points the way”—is a local-first, plugin-first software factory for orchestrating coding agents across personal projects. It guides work from design and technical planning through implementation and review, with the developer guiding key decisions.

It currently supports local feature sessions, specification approvals, and a Codex workflow for working with the Architect.

## Getting started

Install Node.js and Yarn, then run:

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
codex plugin add muaddib@muaddib-local
```

After building, run `npm link` from this repository to make the `muaddib` command available, then start a new Codex session. Native Architect definitions must also be available in the target project.

Muad’Dib stores feature sessions in `.muaddib`. Existing `.maestro` data is left untouched and is not loaded automatically.
