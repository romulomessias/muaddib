---
name: software-design
description: Design feature components, interfaces and dependencies, and select design patterns where justified. Use when a technical solution needs structural design or a meaningful abstraction decision.
---

# Software design

1. Inspect the existing implementation and identify the responsibility and collaboration required by the feature.
2. Design the smallest change that satisfies the requirements. Apply SOLID as context-sensitive guidance: assess responsibility, coupling, substitutability and dependency direction without adding interfaces or indirection by default.
3. Consider a design pattern only for an observed problem. Compare it with direct code, explain its benefits and costs, and name the conditions that justify it. Avoid speculative extension points.
4. Specify the affected components, contracts and error behavior at the level needed for implementation and validation.

Consult [data and algorithm reasoning](references/data-and-algorithms.md) when data shape, growth or computational cost materially affects the design. Use project skills for language and platform specifics.
