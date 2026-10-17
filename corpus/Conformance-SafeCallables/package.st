"Conformance tests for safe callables (spec §6.9), the rows F-34.3-144, F-34.3-145, F-34.3-147,
F-34.3-148 to F-34.3-153 and F-34.3-157: capture validation of immutable bindings and mutable
cells, a captured SharedReference keeping its mode, invocation-private cells initialised from
the immutable template, synchronous invocation in the caller's process with its dynamic
bindings, handlers and allocation domain, rejection of lexical non-local returns before
construction, the limits of reflection, and the validation of invocation results at the boundary
they reach. Rows 143 and 146 need the concurrency facilities, 154 to 156 transactions; the
future leg of 157 lives in Conformance-Closures with the other tests that wait for childCreate
(ADR-011)."
Package { #name : #'Conformance-SafeCallables', #requires : [ #SUnit, #'Kernel-Ownership', #'Kernel-Shared' ] }
