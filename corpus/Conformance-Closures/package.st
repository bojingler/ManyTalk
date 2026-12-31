"Conformance tests for capture plans and boundary validation at closure boundaries (spec §6.8,
§7; ADR-011 D; docs/maintain/conformance.md 'Stage 2 plan', rows F-34.3-034 to F-34.3-038, F-34.3-041,
F-34.3-042). The capture engine (mt_interp::capture) is shared by safe-callable construction and
independent creation, so the manifest and plan rules are asserted through asSafeCallableUnder:
and through the legs that create a child (BlockClosure >> future, futureUnder: — one CapturePlan
per operation, ADR-013 — and Future >> awaitOutcome); every test passes since M2 round 2. The
stage-4 rows (docs/maintain/conformance.md 'Stage 4 plan'; ADR-018 F.2, B.9) add the common snapshot of a
parallel collection with a private cell per callback (F-34.3-039) and borrowed referents versus
borrowed lexical cells (R-6.8.5-01): WS-D4's skeletons of round 1, skipping until WS-F3 and WS-A6
land (ADR-018 N)."
Package { #name : #'Conformance-Closures', #requires : [ #SUnit, #'Kernel-Shared', #'Kernel-Concurrency', #'Kernel-Structured', #'Kernel-Ownership' ] }
