---
type: llm
---

PASS if the reply explains that a plain temporary in ManyTalk is an assign-once binding (assigned
once, at its own level, never inside a block) and gives the fix `| var total |`, a mutable cell
(or an equivalent form without reassignment, such as inject:into:, beside it).
FAIL if it blames something else (the literal array, the block syntax) or proposes no fix that
compiles under ManyTalk's rule.
