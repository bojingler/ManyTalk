"Conformance tests for shared storage and transfer (spec §4.14, §4.17–4.20, §33.5; ADR-011 E,
C.4, H.3; docs/conformance.md 'Stage 2 plan'): shared writes rejected before mutation (F-34.3-017),
the owner-bound storage control, globals as shared storage (ADR-011 E.3), transfer-unit
definition and dissolution, and the §33.5 construction helper TransferResult build:
(TransferResultBuildTest, R-33.5-01). The endpoint rows (F-34.3-011, 026, 028 to 033, 112,
C-6-003, C-6-010, C-6-015, C-6-016) arrive with transferReceiverCreate, claim and abandon (WS-F
round 2)."
Package { #name : #'Conformance-Transfer', #requires : [ #SUnit, #'Kernel-Shared', #'Kernel-Transfer', #'Kernel-Ownership' ] }
