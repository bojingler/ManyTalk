"Conformance tests for futures, tasks, outcome observation, the §8.11 handles and process
lifecycle (spec §8.8, §8.11, §9, §9.8; Companion §1; ADR-011 A.1, C.4, C.5; docs/conformance.md
'Stage 2 plan', rows F-34.3-006, F-34.3-013, F-34.3-106 to F-34.3-110, F-34.3-131 to F-34.3-133,
C-6-001, C-6-002). Multi-process tests report through SharedStorage cells, the observation channel
of the harness; the interleaving rows (F-34.3-013, F-34.3-106, F-34.3-108, F-34.3-109, C-6-002)
are scripted with runSchedule:during:, one test method per order, the roles bound to process
names. The legs that need Future >> awaitOutcome, the Outcome protocol or the runtime-internal
checkpoint #regionCreateBeforeAcceptance are forward-written against ADR-011 and fail until the
M2 corpus and facility streams land."
Package { #name : #'Conformance-Concurrency', #requires : [ #SUnit, #'Kernel-Shared', #'Kernel-Concurrency', #'Kernel-Ownership' ] }
