---
name: technical-specification
description: Translate a feature brief and architectural analysis into an actionable technical specification. Use when the Architect prepares or revises a specification for implementation.
---

# Technical specification

1. Inspect the brief, relevant code, tests and project conventions. Separate requirements, observations and assumptions; resolve or flag material ambiguity.
2. Describe the smallest coherent solution, affected components and interfaces, relevant decisions and alternatives, and important error or edge cases. Include domain and data reasoning when applicable.
3. Provide ordered implementation steps and observable acceptance criteria, including appropriate validation. Identify risks and unresolved decisions without prescribing irrelevant implementation details.
4. Follow the consuming workflow's specification contract and format. For the Muad’Dib feature workflow, return nonempty `summary`, `requirements`, `implementationSteps` and `acceptanceCriteria` in the requested JSON shape.

The Architect designs the solution; implementation and independent review belong to their respective roles.
