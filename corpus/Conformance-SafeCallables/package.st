"Conformance tests for safe callables (spec §6.9), the non-concurrent rows F-34.3-144, F-34.3-145
and F-34.3-148 to F-34.3-153: capture validation of immutable bindings and mutable cells,
invocation-private cells initialised from the immutable template, synchronous invocation in the
caller's process with its dynamic bindings, handlers and allocation domain, rejection of lexical
non-local returns before construction, and the limits of reflection. Rows 143, 146, 147 and 154
to 157 need concurrency facilities or transactions and belong to later stages."
Package { #name : #'Conformance-SafeCallables', #requires : [ #SUnit, #'Kernel-Ownership' ] }
