"I will enforce the assign-once rule of plain temporaries (ADR-012 §2; ADR-021 B.1), the mirror
of mt_compiler::bindings: under the package policy #temporaries : #immutable a plain | x | is bound
by exactly one assignment statement at its declaring level, before any read and any block that
references it, and an initialised binding | x := expr | is never assigned — the six error kinds
#reassignedBinding, #assignmentInsideBlock, #assignmentInExpression, #useBeforeAssignment,
#captureBeforeAssignment and #unassignedBinding, each a PolicyError whose message names the fix
(declare | var x |) —, under #classic every plain temporary a cell (one branch, B.6); and the
inlining exclusions of ADR-004's reader notes (a captured to:do: variable, a binding block in a
loop whose parameter a closure captures, a re-executed inlined block whose binding a closure
captures compile as ordinary sends). The rule is syntactic and local to one method, so the Rust
compiler and I implement it identically and the fixpoint (B.4) proves it. A skeleton in slice
WS-B6.1; slice WS-B6.2 builds me, with BindingRulesTest over both policies (ADR-021 J.3)."
Class {
	#name : #BindingRules,
	#superclass : #IdentityObject,
	#category : 'Kernel-Compiler'
}
