---
name: muaddib-design
description: Runs standalone Muad’Dib design with the native Designer, from foundations and editable Elyx or Pen.dev directions through feedback, static critique, revision approval, and Builder handoff.
---

# Muad’Dib design workflow

Use the consuming project root and identify the feature. Prefer a normalized issue ID as the feature ID. Start with the user's brief, project guidance, and any supplied design references.

Run `muaddib design <project> <feature-id>` before asking questions or editing designs. Resolve the native tool from a recorded or supplied artifact first (`.elyx` or `.pen`). Otherwise use the explicit choice from the user or tool-specific invocation, then the saved choice, then Elyx. If an explicit choice conflicts with the native tool of an existing artifact, explain the conflict and reopen the artifact with its native tool. A different tool needs a separate design session and artifact. Never guess a target if multiple artifacts could be the feature's current design.

If there is a session, use its next action and resume from its saved brief, context, directions, choices, and decisions. Use `select_tool` to persist an explicit change or the supplied artifact's native tool before the first artifact is recorded. If there is no session, handle a confirmed final design first. Otherwise record `start` with the brief and the resolved tool. An omitted tool defaults to Elyx. Existing sessions with a saved `.pen` path reopen with Pen.dev.

Read the native procedure in [Elyx](../muaddib-design-elyx/SKILL.md) or [Pen.dev](../muaddib-design-pen/SKILL.md) and give the Designer the selected tool and saved artifact references. The tool-specific skills enter this same workflow.

## Confirmed final design

Handle a supplied final design before checking design-work prerequisites. Resolve the exact artifact, page or equivalent target, and revision. If the version or the user's approval is unclear, show the resolved target and ask for confirmation. Once the user has confirmed that exact version for implementation, open it using the appropriate editor. Follow the native procedure to verify and fingerprint the target and capture its preview. Compare any recorded revision and fingerprint with the current artifact before handoff. If the artifact or confirmed page cannot be opened, report the blocker. If the artifact differs from the approved revision, present the current revision for a new decision.

After verification, go directly to [Builder handoff](#builder-handoff). Skip the product interview, design foundations, direction round, and critique.

## Design inputs and foundations

Start the native `designer` agent with a focused handoff containing the project root, feature ID, brief, relevant references, and user decisions. Exclude the parent conversation history when Codex supports that option. If the native agent is unavailable, report the blocker and point to `muaddib setup` and a fresh trusted Codex chat. Route questions through the parent chat. Establish the audience, goal or job, platform, constraints, and first flow. Reuse settled answers and ask about missing facts or preferences that can change the design.

Have the Designer inspect the feature's project boundaries and visual evidence before choosing a path.

- **Established design system.** Use its documented and implemented tokens, components, and interaction patterns. Verify relevant guidance against the existing UI and raise conflicts that affect the feature. Explore layout, hierarchy, or interaction within the system.
- **Existing UI without a formal system.** Load Impeccable and apply its `document` scan guidance to the feature's representative screens, components, and states. Cross-check shared components, theme and style sources, and rendered output where available. Use current screenshots or fixtures if rendering is unavailable and identify any behavior that could not be verified. Report each proposed convention with its evidence and where it applies. Flag conflicting patterns with their locations, effects on the feature, and a recommendation. Bring material choices into the direction review. After agreement, record reusable conventions in the project's design guidance, using `DESIGN.md` when there is no established location. Keep feature-specific decisions in the feature handoff.
- **Greenfield.** Reuse an adequate brief or ask focused questions about the missing facts. Present the audience, goal or job, platform, constraints, and first flow for explicit user confirmation before proposing foundations. When using Impeccable seed mode, capture the agreed durable context in `PRODUCT.md`. Keep the feature's first flow in its brief. If the confirmed brief leaves the visual identity open, use Impeccable's workshop guidance to explore it. Save the recommended direction in the selected tool and show alternatives only if the user requests variants. Record the agreed reusable foundations in a directional `DESIGN.md` seed. Capture established visual rules and leave unresolved implementation choices explicit. Refresh the document from the implementation once it exists.

Use Impeccable's available project-scoped guidance for scan and seed. If the needed guidance is unavailable, report the affected step and what is missing. Preserve existing project documents and ask before replacing them.

## Editable directions

Ask the Designer for one editable direction by default, showing the relevant foundations in the first flow and its important states. Produce a second direction only when the user requests variants. Use the same audience, task, and content for alternatives. Verify and reuse relevant existing targets. Follow the native procedure to save, reopen, and record the directions and context. If access, save, or verification fails, report the last verified work and the blocker.

For a single direction, proceed to critique and use the candidate review for feedback and approval. When the user requests alternatives, present both previews with trade-offs and a recommendation. Reuse an existing direction as the baseline when possible and create only the requested alternative. Ask which direction to develop, which elements to combine, or whether to explore again. Record the choice and feedback before developing a variant. If the user requests another pass, record `another_pass` and create one direction unless they ask for alternatives. Carry agreed foundations into the revised design and handoff.

## Revision and critique

When the session calls for a revision, give the Designer the active direction, user feedback, and relevant constraints. Work on one candidate and iterate on that working frame through critique. The initial direction can itself be the first candidate when it has no previously presented approval revision. When revising an existing original or a candidate already presented for approval, preserve that target and use one new native revision target as described in the tool-specific procedure. Create competing variants only when requested. Keep shared components, variables, and imports from altering preserved designs. Verify the saved target and preserved designs by their native references.

The native Designer owns the revision and the review together. Give it the brief, target task, agreed foundations, and authorized feedback. Have it apply Impeccable's `critique` guidance to the UX walkthrough and `layout` guidance to the UI. The Designer reviews the saved native frames or PNGs from that same revision. If Impeccable is unavailable, the Designer reports why and reviews both UX and UI using a manual fallback.

Ask the Designer to return evidence from the user-task walkthrough and the layout inspection, including details such as container insets, row gaps, scrollbar clearance, and clipping on repeated or scrollable regions. It must report what it fixed and rechecked, any open findings for the user's decision, and the exact reviewed artifact and native target. If visual evidence is unavailable, pause at the last verified checkpoint. If either the UX or UI review is missing, return the candidate to the Designer to complete it before presenting approval.

Have the Designer fingerprint the saved candidate before final review using the native procedure. Record that fingerprint, review method, evidence, and findings in the candidate event. Verify the revision and any preserved targets before recording it.

## Revision decision

Show the preview, native tool, artifact, target, fingerprint, generated revision ID, the changes made from feedback, and any remaining review findings. Ask whether to approve this exact revision or request changes. The direction choice authorizes revision only. The parent chat records approval only when the user explicitly approves the candidate being presented.

Record the user's decision with the checkpoint and revision ID shown for that candidate. Reopen and verify the candidate with its native tool before submitting the decision. If stale, changed, or unreadable, recover the artifact and reassess the current candidate. Follow the tool-specific recovery instructions and obtain renewed approval for the newly presented revision. A request for changes returns to revision with the recorded feedback. If a chat resumes after approval, continue to handoff using the saved approval once the file and revision target are verified.

## Builder handoff

Use the project's handoff location, or `design/<feature-id>/handoff.md` by default. Use the same structure for both tools with sections for **Artifact** (tool and project-relative editable file, plus a line of the form `Elyx project: <path>` for Elyx), **Target** (Elyx screen reference or Pen page and optional frame names and IDs), **Revision** (revision ID and SHA-256), **Preview** (saved render or verified preview reference), and **Implementation notes** (scope, constraints, components, interactions, states, and dependencies). The Builder reopens the native target and verifies its fingerprint before using the handoff. For work developed in this workflow, link the agreed foundations and explain how they apply to the approved design. Check the saved approval and candidate before writing and verify the design target and handoff references afterward. Record the `handoff` event for a persisted workflow when the references resolve to the approved design. Report the handoff location to the user.

## Recording checkpoints

Use `muaddib design <project> <feature-id> <event.json>` to submit one event. Each event after `start` includes `expectedCheckpoint` from the state the corresponding action or question was based on. Preserve the checkpoint shown for a pending decision. If it becomes stale, reload and present the current choice or candidate again before recording an answer. Keep event files temporary. Muad'Dib stores the session in `.muaddib/design-sessions/` in the consuming project.

| Event         | Other fields                                                                                                                                                                                                                           |
| ------------- | -------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `start`       | `brief` with the brief or a durable reference, optional `tool` (`elyx` or `pen`)                                                                                                                                                       |
| `select_tool` | `tool` before the first saved artifact                                                                                                                                                                                                 |
| `directions`  | `context` with confirmed inputs and references, `pages` with one target by default or two on request, and the native artifact fields                                                                                                   |
| `feedback`    | `choice` with `selection` (`pick`, `combine`, or `another_pass`) and `feedback`. Include `pageIds` with one selected target ID for `pick`, or both IDs and the elements to combine for `combine`                                       |
| `candidate`   | Native target and preview fields, lowercase SHA-256 `fingerprint`, `changes`, and `review` with `method` (`impeccable` or `manual`), `evidence` (`frames` or `png`), and `findings`. Include `limitation` explaining a manual fallback |
| `decision`    | `decision` with `decision` (`approve` or `request_changes`) and the candidate UUID as `revision`. Include `feedback` for requested changes                                                                                             |
| `handoff`     | Project-relative `path` of the verified written handoff                                                                                                                                                                                |
