---
name: domain-modeling
description: Model business concepts, rules and state transitions when a feature has meaningful domain behavior or invariants. Use when domain terminology, ownership or consistency boundaries affect the design.
---

# Domain modeling

1. Inspect the brief and existing code for the language, actors, rules and ownership already in use. Flag ambiguous terms and unsupported assumptions.
2. Identify only the concepts, states, transitions and invariants needed by the feature; describe invalid cases and consistency boundaries.
3. Place behavior where its rules can be enforced, respecting existing boundaries. Consider entities, value objects or bounded contexts only when they clarify a real responsibility or invariant.
4. Carry the relevant rules and examples into the specification and acceptance criteria. Ask for clarification when a missing business decision would materially change the solution.

For simple data handling, a small data structure and explicit validation may be sufficient. Consult [modeling prompts](references/modeling-prompts.md) for complex domains.
