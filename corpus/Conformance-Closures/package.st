"Conformance tests for capture plans and boundary validation at closure boundaries (spec §6.8,
§7; ADR-011 D; docs/conformance.md 'Stage 2 plan', rows F-34.3-034 to F-34.3-038, F-34.3-041,
F-34.3-042). The capture engine (mt_interp::capture) is shared by safe-callable construction and
independent creation, so the manifest and plan rules are asserted through asSafeCallableSnapshotting:
now; the legs that create a child (BlockClosure >> future, futureSnapshotting:, Future >>
awaitOutcome) are written against ADR-011 H.1 and fail until childCreate lands (WS-A)."
Package { #name : #'Conformance-Closures', #requires : [ #SUnit, #'Kernel-Shared', #'Kernel-Concurrency' ] }
