---
name: muaddib-design-pen
description: Runs the shared Muad’Dib design workflow with editable Pen.dev documents and page or frame review.
---

# Pen.dev design

When invoked directly, pass Pen as the explicit tool choice (`pen`) into [the shared workflow](../muaddib-design/SKILL.md). When loaded from that workflow, continue at the current checkpoint.

Use the Pen.dev integration to inspect the app and open the exact saved document, or create the first document at the project's designated path. The default is `design/<feature-id>/<feature-id>.pen`. Verify the intended document and page IDs before editing and preserve unrelated pages. Use the Pen.dev integration to open and edit encrypted `.pen` contents. After saving, reopen and verify the contents and IDs. Record `directions` with the project-relative `path` and `pages` entries shaped as `{id, name}`. If the integration cannot create or reopen the document, report the last verified checkpoint and the blocker.

For changes to an existing original or previously presented candidate, use a new named page or a duplicate frame on the selected page, according to the user's preference. Verify the saved target and preserved originals by ID. Record a `candidate` with `page` and optional `frame` as `{id, name}`, and capture the whole-file SHA-256 before final review. Review saved frames or a preview from that revision. Include the project-relative `preview` path when a PNG is saved, or give a verified preview reference in the handoff.

Before decision or handoff, reopen the exact target and compare the current whole-file SHA-256. A changed target needs a new saved and critiqued revision page or duplicate frame. If only unrelated file content changed while approval is pending, compare the target against the previous evidence. For an identical target, record a fresh candidate with `revalidates` set to its previous revision ID and document the comparison. Present the current fingerprint for approval. Previously approved files with a changed fingerprint require a newly reviewed candidate and renewed approval.
