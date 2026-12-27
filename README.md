# Muad’Dib

Muad’Dib helps you plan, build, and review software with coding agents. It saves feature progress locally so you can resume in a new session and see which decisions are waiting for you.

## Install

Install the stable Rust toolchain and Codex. From the Muad’Dib checkout, run

```sh
cargo install --path . --locked
codex plugin marketplace add "$PWD"
codex plugin add muaddib@sf
```

Keep the checkout available and ensure Cargo’s bin directory is on your PATH. In each project, run `muaddib setup` from the project root, then open a new trusted Codex session. Setup installs the Architect, Designer, Builder, and Reviewer and reports conflicts with customized agent files.

If you are upgrading from the old npm package, remove that global installation before installing the Rust executable.

## Plan and approve a feature

Invoke `$muaddib-feature` with a brief or issue ID. Review the Architect’s specification and approve the version presented or request changes.

For a feature that needs design, invoke `$muaddib-design` with the brief, target platform, and any references. New designs default to Elyx. Use `$muaddib-design-elyx` or `$muaddib-design-pen` to choose a tool. Pen requires the [Pen.dev integration for Codex](https://docs.pen.dev/getting-started/installation#chatgpt-and-codex). [Impeccable](https://impeccable.style/docs/) can help establish UI foundations if your project has no design system. If you have an approved design, provide the exact artifact and revision.

## Build and review

After approving the specification, invoke `$muaddib-feature` again with the same feature ID to continue through implementation, checks, and independent review. Muad’Dib keeps the work in an isolated Git checkout. If you want to start a stage directly, use `$muaddib-build` for an approved feature or `$muaddib-review` for a verified candidate.

Review the recorded checks, findings, and blockers before deciding whether to accept the candidate. Required checks and isolated review must be verified before normal approval. Muad’Dib pauses when it needs a decision from you or runs out of authorized correction rounds or retries. Approval applies to the exact version you reviewed.

## Check progress and resume

Use the same project and feature ID when you return to a feature. New features store their state under `~/.muaddib/<project>/state`, with separate files for each feature. The project directory name includes a fingerprint of the resolved project path so different checkouts with the same name stay separate. Set `MUADDIB_STATE_DIR` to an absolute path to use a different storage root. Existing features stored under a project’s `.muaddib` directory continue to use those files.

| To see | Run |
| --- | --- |
| Saved feature status and next action | `muaddib resume <project> <feature-id>` |
| The saved design and its review status | `muaddib design <project> <feature-id>` |
| The candidate commit, recorded checks, findings, and approval blockers | `muaddib implementation <project> <feature-id>` |

See the [CLI reference](plugins/muaddib/docs/cli-reference.md) for command output and event payloads. The [Reviewer validation report](docs/reviewer-validation.md) describes the tested runtime and its limitations.

## Update

Update the Muad’Dib checkout and run

```sh
cargo install --path . --locked --force
codex plugin remove muaddib@sf
codex plugin add muaddib@sf
```

Run `muaddib setup` again in each project and start a new Codex session. If setup reports an agent file conflict, compare the bundled and project versions before updating the project’s copy.

## Development

```sh
cargo fmt --all -- --check
cargo test --locked
cargo build --locked
```

Node.js is not required. If the Elyx CLI is installed, run `cargo test --locked --test design -- --ignored` to exercise the real integration. GitHub Actions runs formatting, tests, and the build on Ubuntu.

Release Please uses Conventional Commits on `main` to prepare release PRs. Install a released version by checking out its Git tag and following the install steps above.
