"Conformance tests for futures, tasks, outcome observation, the §8.11 handles and process
lifecycle (spec §8.8, §8.11, §9, §9.8; Companion §1; ADR-011 A.1, C.4, C.5; docs/maintain/conformance.md
'Stage 2 plan', rows F-34.3-006, F-34.3-013, F-34.3-106 to F-34.3-110, F-34.3-131 to F-34.3-133,
C-6-001, C-6-002). Multi-process tests report through SharedStorage cells, the observation channel
of the harness; the interleaving rows (F-34.3-013, F-34.3-106, F-34.3-108, F-34.3-109, C-6-002)
are scripted with runSchedule:during:, one test method per order, the roles bound to process
names. A child's failure arrives typed when its class has a typed escape schema (ADR-011 F.3):
the tests expect BoundaryViolation for an inadmissible result, not IndependentFailure. Every test
passes since M2 round 2 (WS-F2, WS-C and the #regionCreateBeforeAcceptance checkpoint)."
Package { #name : #'Conformance-Concurrency', #requires : [ #SUnit, #'Kernel-Shared', #'Kernel-Concurrency', #'Kernel-Ownership' ] }
