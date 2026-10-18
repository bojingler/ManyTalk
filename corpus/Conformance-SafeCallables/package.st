"Conformance tests for safe callables (spec §6.9), the rows F-34.3-143 to F-34.3-153 and
F-34.3-157: ordinary blocks inadmissible at every boundary without asSafeCallable (143), capture
validation of immutable bindings and mutable cells (144, 145), owned and owner-bound captures
rejected (146; its actor leg arrived with M3 in Conformance-Actors, its borrowed leg —
testBorrowedCapturesAreRejected, a callable built in a structured child over borrowed storage —
with M4, a skeleton of WS-D4 that skips until WS-A6 and WS-F3.6 land), a captured SharedReference
keeping its mode (147), invocation-private cells initialised from the immutable template,
synchronous invocation in the caller's process with its dynamic bindings, handlers and
allocation domain, rejection of lexical non-local returns before construction, the limits of
reflection, and the validation of invocation results at the boundary they reach (157). Rows 154
to 156 need transactions; the future leg of 157 lives in Conformance-Closures and the
transfer-receiver leg of 146 in Conformance-Transfer (ADR-011). Every other test here passes
since M2 slice 1, which the CLI's test_cmd test relies on."
Package { #name : #'Conformance-SafeCallables', #requires : [ #SUnit, #'Kernel-Ownership', #'Kernel-Shared', #'Kernel-Concurrency', #'Kernel-Structured' ] }
