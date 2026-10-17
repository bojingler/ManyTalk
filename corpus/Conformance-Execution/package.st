"Conformance tests for sequential execution (spec §5.1, §5.4) and the enforced immutable-binding
form of §6.8.4 (ADR-004, ADR-012): ordinary mutation surviving an exception (row F-34.3-001)
together with the order of handler and ensure: blocks, CannotReturn for a non-local return into a
home activation that has returned, the rejection of a store into a binding-block parameter at
compile time and of a reflective store into an argument at run time, and the assign-once rule of
plain temporaries with its reflective counterpart."
Package { #name : #'Conformance-Execution', #requires : [ #SUnit ] }
