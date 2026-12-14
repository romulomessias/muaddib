---
name: muaddib-design
description: Runs standalone Muad’Dib design with the native Designer, from foundations and editable Pen.dev directions through feedback, static critique, revision approval, and Builder handoff.
---

# Muad’Dib design workflow

Use the consuming project root and identify the feature. Prefer a normalized issue ID as the feature ID. Start with the user's brief, project guidance, and any supplied design references.

Run `muaddib design <project> <feature-id>` before asking questions or editing designs. If the command returns a session, report its next action and resume that step from the saved brief, context, pages, choices, and decisions. If it returns `null`, follow the confirmed-final path when applicable. Otherwise record a `start` event once the brief or a durable reference is available.

## Confirmed final design

Handle a supplied final design before checking design-work prerequisites. Resolve the exact artifact, page or equivalent target, and revision. If the version or the user's approval is unclear, show the resolved target and ask for confirmation. Once the user has confirmed that exact version for implementation, open it using the appropriate editor. For a saved `.pen` file, verify the page through Pen.dev and fingerprint the file so the Builder can identify the same revision. Compare any recorded revision and fingerprint with the current artifact before handoff. If the artifact or confirmed page cannot be opened, report the blocker. If the artifact differs from the approved revision, present the current revision for a new decision.

After verification, go directly to [Builder handoff](#builder-handoff). Skip the product interview, design foundations, direction round, and critique.

## Design inputs and foundations

Start the native `designer` agent with a focused handoff containing the project root, feature ID, brief, relevant references, and user decisions. Exclude the parent conversation history when Codex supports that option. If the native agent is unavailable, report the blocker and point to `muaddib setup` and a fresh trusted Codex chat. Route questions through the parent chat. Establish the audience, goal or job, platform, constraints, and first flow. Reuse settled answers and ask about missing facts or preferences that can change the design.

Have the Designer inspect the feature's project boundaries and visual evidence before choosing a path.

- **Established design system.** Use its documented and implemented tokens, components, and interaction patterns. Verify relevant guidance against the existing UI and raise conflicts that affect the feature. Explore layout, hierarchy, or interaction within the system.
- **Existing UI without a formal system.** Load Impeccable and apply its `document` scan guidance to the feature's representative screens, components, and states. Cross-check shared components, theme and style sources, and rendered output where available. Use current screenshots or fixtures if rendering is unavailable and identify any behavior that could not be verified. Report each proposed convention with its evidence and where it applies. Flag conflicting patterns with their locations, effects on the feature, and a recommendation. Bring material choices into the direction review. After agreement, record reusable conventions in the project's design guidance, using `DESIGN.md` when there is no established location. Keep feature-specific decisions in the feature handoff.
- **Greenfield.** Reuse an adequate brief or ask focused questions about the missing facts. Present the audience, goal or job, platform, constraints, and first flow for explicit user confirmation before proposing foundations. When using Impeccable seed mode, capture the agreed durable context in `PRODUCT.md`. Keep the feature's first flow in its brief. If the confirmed brief leaves the visual identity open, use Impeccable's workshop guidance to explore it. Bring the recommended direction into Pen.dev and show alternatives only if the user requests variants. Record the agreed reusable foundations in a directional `DESIGN.md` seed. Capture established visual rules and leave unresolved implementation choices explicit. Refresh the document from the implementation once it exists.

Use Impeccable's available project-scoped guidance for scan and seed. If the needed guidance is unavailable, report the affected step and what is missing. Preserve existing project documents and ask before replacing them.

## Editable directions

Follow the consuming project's conventions for where Pen.dev files live, which features share a `.pen` file, and how pages are named. Open the document designated for the feature. If the project has no convention, use `design/<feature-id>/<feature-id>.pen`. Verify the intended document and feature pages through Pen.dev before editing. Confirm how to continue before changing existing directions and preserve unrelated pages.

Ask the Designer for one editable direction by default, showing the relevant foundations in the first flow and its important states. Produce a second direction only when the user requests variants. Use the same audience, task, and content for alternatives, with one named page per direction. If the user supplies existing pages, verify and reuse the pages relevant to the request. Save through Pen.dev and verify the pages and their contents. Record the `directions` event with the project-relative file path, each page name and ID, and the confirmed context or references needed to resume. If access, save, or verification fails, report the last verified work and the blocker.

For a single direction, proceed to critique and use the candidate review for feedback and approval. When the user requests alternatives, present both previews with trade-offs and a recommendation. Reuse an existing direction as the baseline when possible and create only the requested alternative. Ask which direction to develop, which elements to combine, or whether to explore again. Record the choice and feedback before developing a variant. If the user requests another pass, record `another_pass` and create one direction unless they ask for alternatives. Carry agreed foundations into the revised design and handoff.

## Revision and critique

When the session calls for a revision, give the Designer the active direction, user feedback, and relevant constraints. Work on one candidate and iterate on that working frame through critique. The initial direction page can itself be the first candidate when it has no previously presented approval revision. When revising an existing original or a candidate already presented for approval, preserve that target and use one newly named page or one duplicate frame on the active page, according to the user's preference. Create competing variants only when requested. Keep shared components, variables, and imports from altering preserved designs. Verify the saved target and preserved designs by ID.

The native Designer owns the revision and the review together. Give it the brief, target task, agreed foundations, and authorized feedback. Have it apply Impeccable's `critique` guidance to the UX walkthrough and `layout` guidance to the UI. The Designer reviews the saved Pen.dev frames or PNGs from that same revision. If Impeccable is unavailable, the Designer reports why and reviews both UX and UI using a manual fallback.

Ask the Designer to return evidence from the user-task walkthrough and the layout inspection, including details such as container insets, row gaps, scrollbar clearance, and clipping on repeated or scrollable regions. It must report what it fixed and rechecked, any open findings for the user's decision, and the exact reviewed file, page, and frame. If visual evidence is unavailable, pause at the last verified checkpoint. If either the UX or UI review is missing, return the candidate to the Designer to complete it before presenting approval.

Have the Designer capture the whole-file SHA-256 before the final review and include it in the candidate event so the CLI can reject changes made since review. Record the review method and evidence as reported by the Designer. Verify the revision target and the originals through Pen.dev before recording the candidate. Confirm that a same-page candidate is a newly duplicated frame with its own ID.

## Revision decision

Show the preview, project-relative file path, page name and ID, frame name and ID when applicable, generated revision ID, the changes made from feedback, and any remaining review findings. Ask whether to approve this exact revision or request changes. The direction choice authorizes revision only. The parent chat records approval only when the user explicitly approves the candidate being presented.

Record the user's decision with the checkpoint and revision ID shown for that candidate. Reopen and verify the candidate in Pen.dev before submitting the decision. If stale, changed, or unreadable, recover the file and reassess the current candidate. A changed target needs a newly saved and critiqued duplicate frame or revision page. When edits elsewhere in the file changed its fingerprint, compare the pending target with the evidence from the previous review. If the target is identical, record a fresh candidate against the saved file with `revalidates` set to its previous revision ID and describe the comparison in the review findings. Bind approval to the current file and target. A request for changes returns to revision with the recorded feedback. If a chat resumes after approval, continue to handoff using the saved approval once the file and revision target are verified.

## Builder handoff

Use the project's handoff location, or `design/<feature-id>/handoff.md` by default. Record the approved artifact path, page and frame names and IDs where applicable, revision identifier and fingerprint when available, and notes on implementation scope, constraints, components, interactions, states, and asset dependencies. For work developed in this workflow, link the agreed foundations and explain how they apply to the approved design. Check the saved approval and candidate before writing and verify the design target and handoff references afterward. Record the `handoff` event for a persisted workflow when the references resolve to the approved design. Report the handoff location to the user.

## Recording checkpoints

Use `muaddib design <project> <feature-id> <event.json>` to submit one event. Each event after `start` includes `expectedCheckpoint` from the state the corresponding action or question was based on. Preserve the checkpoint shown for a pending decision. If it becomes stale, reload and present the current choice or candidate again before recording an answer. Keep event files temporary. Muad'Dib stores the session in `.muaddib/design-sessions/` in the consuming project.

| Event `type` | Other fields                                                                                                                                                                                                                                                                                                                 |
| ------------ | ---------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `start`      | `brief` with the brief or a durable reference                                                                                                                                                                                                                                                                                |
| `directions` | `path`, `pages` with one `{id, name}` entry by default or two when variants were requested, and `context` with confirmed inputs and usable references                                                                                                                                                                        |
| `feedback`   | `choice` with `selection` (`pick`, `combine`, or `another_pass`) and `feedback`. Include `pageIds` with the selected page for `pick`, or both pages and the elements to combine for `combine`. For `another_pass` include what to explore in `feedback`                                                                      |
| `candidate`  | `page` as `{id, name}`, optional `frame` as `{id, name}` for a duplicate on the selected page, lowercase SHA-256 `fingerprint` of the file, `changes`, and `review` with `method` (`impeccable` or `manual`), `evidence` (`frames` or `png`), and `findings`. Include `limitation` explaining the fallback for manual review |
| `decision`   | `decision` with `decision` (`approve` or `request_changes`) and the candidate UUID as `revision`. Include `feedback` for requested changes                                                                                                                                                                                   |
| `handoff`    | Project-relative `path` of the verified written handoff                                                                                                                                                                                                                                                                      |
