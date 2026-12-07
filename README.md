# Maestro

Maestro is a local-first, plugin-first software factory for orchestrating coding agents across personal projects. Its goal is to help take software from design and technical planning through implementation and review, with the developer guiding key decisions.

Maestro is at an early stage: the repository contains a TypeScript scaffold with build and typecheck commands. Agent execution, workflows, and client integrations are not yet implemented.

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

