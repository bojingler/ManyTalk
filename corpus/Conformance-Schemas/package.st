"Conformance tests for escape schemas and the trusted failure encoder (spec §19.2–19.11, §33.3;
ADR-011 F; docs/maintain/conformance.md 'Stage 2 plan', rows F-34.3-173 to F-34.3-179, F-34.3-182,
F-34.3-183, F-34.3-185, F-34.3-186, F-34.3-188): tag identity, schemaless subclasses, extraction without running methods
of the exception, reconstruction without constructors, typed delivery caught by class, omissions,
complete value payloads, descriptive delivery, bounded causal chains and non-resumable
reconstructions — exercised through FailureDescription class >> of: and reconstruct, which run the
same encoder a child's settlement runs — and, for F-34.3-188, through a future's awaitOutcome and
value (ADR-011 F.3). The fixture exception classes declare their schemas in #escapeSchema headers
and keep their counters in SharedStorage created at boot (ADR-009 P1).

Stage 5 (ADR-019 L, Q.1; docs/maintain/conformance.md 'Stage 5 plan'): ConformanceTransactionExportTest
exercises the schemas across a transaction's abort boundary — a value payload keeping its non-key
fields (F-34.3-055), a value embedding a discarded identity delivered descriptively (F-34.3-056,
F-34.3-180), reconstruction running no constructor, accessor or printer (F-34.3-057, with the
fixture ConformanceCountingValue, which counts its constructor's calls through checkpoint
arrivals), surviving references validated against the receiving boundary (F-34.3-181) and schema
establishment refused inside a transaction (F-34.3-187). Written by WS-D5 in M5's round 1; they
run since WS-X1.1 (export and reconstruction), F-34.3-187 since WS-T1.3's effect gate refuses the
establishment.

Stage 6 (ADR-020 R.3; docs/maintain/conformance.md 'Stage 6 plan'): F-34.3-181's child-abort leg — an
allocation of the parent attempt surviving an atomicNested: layer's abort with its identity, one
of the layer refused (ConformanceTransactionExportTest >> testAParentAllocationSurvivesALayersAbort)
—, written by WS-D6 in M6's round 1, running since WS-T3.1 and WS-X2.1 have merged.

M7 (ADR-021 I; slice WS-D7.2): F-34.3-187's declaration route — an exception class declared at run
time with Behavior primDefine: (WS-A11.1's classDefine) has its schema validated completely before
the class exists, its declaration refused inside a transaction, its schema immutable afterwards
(ConformanceTransactionExportTest >> testARunTimeDeclaredSchemaIsValidatedBeforeTheClassExists);
and F-34.3-186's layout-change leg — a value class's #fields changed through PackageManager,
refused as an ordinary header change (a ClassUpdate) and routed to a new class and descriptor as
a new version (ConformanceSchemasTest >> testALayoutChangeIsRoutedToANewClassAndDescriptor),
skipping until WS-C8.2 applies class definitions.

Since 0.10.0: ConformanceValueSizeTest, the limits of a payload and of a projection counted by the
representation size of values (§1.4, §19.3, §19.8, §19.11.9; F-34.3-360 to F-34.3-366), with the
fixtures ConformanceMeasured and ConformanceMeasuredFailure; and ConformanceRestartOfferTest, what a
failure tells of the restarts that were on offer, and what the summary in it leaves out (§19.12.3,
§19.12.11; ADR-041 H; F-34.3-641, F-34.3-650, F-34.3-690, F-34.3-695, F-34.3-696, F-34.3-698 to
F-34.3-700, F-34.3-702, F-34.3-703, F-34.3-705 to F-34.3-707), and ConformanceFallbackOfferTest, that an
offer whose summary has no field is answered like any other (F-34.3-701), with the fixtures
ConformanceOfferedFailure, ConformanceOfferedCondition, ConformanceComputedCondition,
ConformanceComputedLocalCondition and ConformanceProjectedValue, and of the kernel's resumable exceptions ConformanceOfferedWarning, ConformanceOfferedNotification
and ConformanceOfferedNotUnderstood.

Slice WS-LY3: ConformanceLayoutChangeTest, the change of an identity class's instance variables while its
instances exist (§28.3; F-34.3-248, F-34.3-591 to F-34.3-593, F-34.3-596), and such changes beside
processes that make, read, copy, lend and transact over instances."
Package { #name : #'Conformance-Schemas', #requires : [ #SUnit, #'Kernel-Shared', #'Kernel-Concurrency', #'Kernel-Ownership', #'Kernel-Transfer', #'Kernel-Structured', #'Kernel-Transactions', #'Kernel-Actors', #'Conformance-Values' ] }
