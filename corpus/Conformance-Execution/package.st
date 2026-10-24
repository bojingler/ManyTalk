"Conformance tests for sequential execution (spec §5.1, §5.4) and the enforced immutable-binding
form of §6.8.4 (ADR-004, ADR-012): ordinary mutation surviving an exception (row F-34.3-001)
together with the order of handler and ensure: blocks, CannotReturn for a non-local return into a
home activation that has returned, the rejection of a store into a binding-block parameter at
compile time and of a reflective store into an argument at run time, and the assign-once rule of
plain temporaries with its reflective counterpart; and the two roots of Object (spec §1, ADR-021
F.7, row R-1-01): ObjectBranchesTest asserts that Object subclasses is exactly ValueObject and
IdentityObject, and that a run-time class definition under Object (Behavior primDefine:, slice
WS-A11.1's classDefine) is refused before effect."
Package { #name : #'Conformance-Execution', #requires : [ #SUnit ] }
