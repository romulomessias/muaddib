---
name: muaddib-design-elyx
description: Runs the shared Muad’Dib design workflow with editable Elyx screens and CLI-based review.
---

# Elyx design

When invoked directly, pass Elyx as the explicit tool choice into [the shared workflow](../muaddib-design/SKILL.md). When loaded from that workflow, continue at the current checkpoint.

Load the Elyx skill and check `elyx --version` (tested with 1.0.1). Reuse the applicable Elyx project and conventions. For a new project with no convention, run `elyx --create <project>/design/<feature-id>` in the terminal, targeting a new or empty directory. This writes the project configuration. Save an editable `.elyx` screen there by writing the source from the terminal, then normalize it with `elyx normalize -w <screen>`. Use `elyx man` for the relevant syntax. Project creation and source authoring run locally without a user-created canvas or account.

From the Elyx project, baseline and recheck `elyx diagnostics`. Reopen the saved screen using `elyx tree <file> --ref <ref> --depth full` and inspect the resolved content and geometry. Render and inspect `elyx render <file> --ref <ref> -o <preview.png>`. Save review previews at stable project-relative paths. Record `directions` with `elyxProject` (the project-relative directory containing `elyx.json`, or `.` at the consuming root) and `pages` entries shaped as `{id, name, path}`. The ID is the exact source reference, and the path is relative to the consuming project. Use a distinct reference and name per direction or revision.

For revisions after presentation, save a new file and reference. Preserve prior source and freeze or copy shared dependencies when edits to them would alter a preserved design. Before critique, run `muaddib design-fingerprint <project> <elyx-project> <screen.elyx> <screen-ref>`. Use its digest and the exact saved PNG for review. The digest combines screen source, identity, resolved full scene, resolved styles, and render. The CLI rechecks the saved PNG and includes the effects of imported components and tokens. Record a `candidate` with `page` as `{id, name, path}`, `preview` as the project-relative PNG path, and `review.evidence` as `png`.

On resume, reopen the recorded file and reference from the recorded project. A changed source, imported content, or render requires a freshly saved and reviewed candidate and renewed approval, including after a prior handoff. If a screen or dependency cannot be resolved, recover the saved files before continuing. For implementation, recheck the fingerprint and inspect the source target with `elyx tree` and `elyx css`.
