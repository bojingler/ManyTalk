"Conformance tests for capture plans and boundary validation at closure boundaries (spec §6.8,
§7; ADR-011 D; docs/conformance.md 'Stage 2 plan', rows F-34.3-034 to F-34.3-038, F-34.3-041,
F-34.3-042). The capture engine (mt_interp::capture) is shared by safe-callable construction and
independent creation, so the manifest and plan rules are asserted through asSafeCallableUnder:
and through the legs that create a child (BlockClosure >> future, futureUnder: — one CapturePlan
per operation, ADR-013 — and Future >> awaitOutcome); every test passes since M2 round 2."
Package { #name : #'Conformance-Closures', #requires : [ #SUnit, #'Kernel-Shared', #'Kernel-Concurrency' ] }
