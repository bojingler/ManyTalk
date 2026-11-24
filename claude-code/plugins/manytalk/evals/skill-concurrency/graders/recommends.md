---
type: llm
---

PASS if the reply recommends a structured construct of ManyTalk for data parallelism — a
parallel collection or a reduction over the shapes (parallelCollect:, parallelReduce:initial: or
the like), or a task scope whose children it awaits — rather than bare processes or forks without
a scope, and says what crosses into the children: values and immutable (assign-once) bindings
by copy, a mutable `var` cell only through an `under:` plan, or not at all.
FAIL if it proposes an unstructured fork with a shared mutable variable updated from every child,
or says nothing about what the children may capture.
