"Conformance tests for safe callables (spec §6.9), the rows F-34.3-143 to F-34.3-153 and
F-34.3-157: ordinary blocks inadmissible at every boundary without asSafeCallable (143), capture
validation of immutable bindings and mutable cells (144, 145), owned and owner-bound captures
rejected (146; its actor leg arrived with M3 in Conformance-Actors, its borrowed leg —
testBorrowedCapturesAreRejected, a callable built in a structured child over borrowed storage —
with M4, a skeleton of WS-D4 that runs since WS-F3.6), a captured SharedReference
keeping its mode (147), invocation-private cells initialised from the immutable template,
synchronous invocation in the caller's process with its dynamic bindings, handlers and
allocation domain, rejection of lexical non-local returns before construction, the limits of
reflection, and the validation of invocation results at the boundary they reach (157). The
future leg of 157 lives in Conformance-Closures and the transfer-receiver leg of 146 in
Conformance-Transfer (ADR-011). Every test of SafeCallableTest passes since M2 slice 1, which the
CLI's test_cmd test relies on. The rows that need transactions, 154 to 156, are
ConformanceTransactionalCallableTest's (stage 5; ADR-019 C.8, L.3, Q.1): a shareable callable
reaching no forbidden effect (154), a callable built in a retried or an aborted attempt discarded
with it (155, the retry scripted) and a failure carrying a callable of the aborted attempt
delivered descriptively (156, the fixture ConformanceCallableFailure); written by WS-D5 in M5's
round 1, they skip until the slices they name merge: 155's abort leg runs since WS-T1.1 and 156
since WS-X1.1; 154 waits for WS-T1.3 and 155's retry for WS-T1.2 with WS-T2.1."
Package { #name : #'Conformance-SafeCallables', #requires : [ #SUnit, #'Kernel-Ownership', #'Kernel-Shared', #'Kernel-Concurrency', #'Kernel-Structured' ] }
