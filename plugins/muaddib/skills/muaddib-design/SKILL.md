---
name: muaddib-design
description: Runs standalone Muad’Dib design with the native Designer, establishes foundations when needed, and creates editable Pen.dev directions or hands off a confirmed final design.
---

# Muad’Dib design workflow

Use the consuming project root and identify the feature. Prefer a normalized issue ID as the feature ID. Start with the user's brief, project guidance, and any supplied design references.

## Confirmed final design

Handle a supplied final design before checking design-work prerequisites. Resolve the exact artifact, page or equivalent target, and revision. If the version or the user's approval is unclear, show the resolved target and ask for confirmation. Once the user has confirmed that exact version for implementation, open it using the appropriate editor. For a saved `.pen` file, verify the page through Pen.dev and fingerprint the file so the Builder can identify the same revision. Compare any recorded revision and fingerprint with the current artifact before handoff. If the artifact or confirmed page cannot be opened, report the blocker. If the artifact differs from the approved revision, present the current revision for a new decision.

After verification, go directly to [Builder handoff](#builder-handoff). Skip the product interview, design foundations, direction round, and critique.

## Design inputs and foundations

Start the native `designer` agent with a focused handoff containing the project root, feature ID, brief, relevant references, and user decisions. Exclude the parent conversation history when Codex supports that option. If the native agent is unavailable, report the blocker and point to `muaddib setup` and a fresh trusted Codex chat. Route questions through the parent chat. Establish the audience, goal or job, platform, constraints, and first flow. Reuse settled answers and ask about missing facts or preferences that can change the design.

Have the Designer inspect the feature's project boundaries and visual evidence before choosing a path.

- **Established design system.** Use its documented and implemented tokens, components, and interaction patterns. Verify relevant guidance against the existing UI and raise conflicts that affect the feature. Explore layout, hierarchy, or interaction within the system.
- **Existing UI without a formal system.** Load Impeccable and apply its `document` scan guidance to the feature's representative screens, components, and states. Cross-check shared components, theme and style sources, and rendered output where available. Use current screenshots or fixtures if rendering is unavailable and identify any behavior that could not be verified. Report each proposed convention with its evidence and where it applies. Flag conflicting patterns with their locations, effects on the feature, and a recommendation. Bring material choices into the direction review. After agreement, record reusable conventions in the project's design guidance, using `DESIGN.md` when there is no established location. Keep feature-specific decisions in the feature handoff.
- **Greenfield.** Reuse an adequate brief or ask focused questions about the missing facts. Present the audience, goal or job, platform, constraints, and first flow for explicit user confirmation before proposing foundations. When using Impeccable seed mode, capture the agreed durable context in `PRODUCT.md`. Keep the feature's first flow in its brief. If the confirmed brief leaves the visual identity open, use Impeccable's workshop guidance to explore it. Use Pen.dev for the direction decision, bringing the workshop ideas into the editable directions before asking the user to choose. Once chosen, record the agreed reusable foundations in a directional `DESIGN.md` seed. Capture established visual rules and leave unresolved implementation choices explicit. Refresh the document from the implementation once it exists.

Use Impeccable's available project-scoped guidance for scan and seed. If the needed guidance is unavailable, report the affected step and what is missing. Preserve existing project documents and ask before replacing them.

## Editable directions

Follow the consuming project's conventions for where Pen.dev files live, which features share a `.pen` file, and how pages are named. Open the document designated for the feature. If the project has no convention, use `design/<feature-id>/<feature-id>.pen`. Verify the intended document and feature pages through Pen.dev before editing. Confirm how to continue before changing existing directions and preserve unrelated pages.

Ask the Designer for two substantively distinct directions using the same audience, task, and content. Show the relevant foundations in the first flow and its important states. Create each direction as editable frames on its own named page. Save through Pen.dev and reopen the file to verify both pages and their contents. Record the project-relative file path and both page IDs. If access, save, or verification fails, report the last verified work and the blocker.

Present both pages with previews where available, trade-offs, and a recommendation. Explain how each direction uses existing conventions or proposed foundations. Ask which direction to develop, which elements to combine, or whether to explore again. Use the decision to update the agreed design foundations. Carry those rules into the revised design and handoff once that revision is explicitly approved.

## Builder handoff

Use the project's handoff location, or `design/<feature-id>/handoff.md` by default. Record the approved artifact path, page name and ID where applicable, revision identifier and fingerprint when available, and any existing notes on implementation scope, constraints, components, interactions, and states. For work developed in this workflow, link the agreed foundations and explain how they apply to the approved design. Reopen the handoff and verify that its references resolve to the approved design. Report the handoff location to the user.
