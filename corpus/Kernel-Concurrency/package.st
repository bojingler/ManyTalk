"Independent concurrency (spec §6.1, §8 incl. §8.11, §9; ADR-011): the observation handle
Future, the owner-bound control handle Task, the bearer CancellationCapability, the read-only
Outcome with its FailureDescription and CancellationDescription, LiveOffer, the handle of a pending
restart offer, with the condition RestartOffered that delivers it (§19.12.9), IndependentFailure, and
ProducerCancelled, the cancelled-producer condition value, join and claim signal (§9.3 as revised on
2026-10-19). A block
becomes an independent child through the childCreate primitive (BlockClosure >> future and its
variants, Task class >> execute:): its captures are boundary validated, the obligation lives in
the admission ledger from acceptance to settlement, and the handles carry the terminal outcome
afterwards, so settlement allocates nothing (§27.6.8). A child's unhandled exception is published
through the trusted encoder as a FailureDescription (§9.7, §19.11): value re-delivers it as a
typed reconstruction or as IndependentFailure, awaitOutcome answers it as data (§9.8). A field
declared #projection crosses as a ProjectedDescription value (ADR-016 §3).
futureTransferTo: and Task class >> execute:transferTo: create a child in transfer-result mode
whose exclusive result moves through a Kernel-Transfer TransferReceiver (§4.18, §9.5).
Processor fork: and Process terminate are not provided (ADR-009 P9). Task class >> execute:on: takes the
pool, #secondary where one is configured (§6.6), and Task >> priority: one of the priorities 0 to 2 (§8.11.6)."
Package { #name : #'Kernel-Concurrency', #requires : [ #'Kernel-Closures', #'Kernel-Exceptions' ] }
