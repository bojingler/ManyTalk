"Independent concurrency (spec §6.1, §8 incl. §8.11, §9; ADR-011): the observation handle
Future, the owner-bound control handle Task, the bearer CancellationCapability, the read-only
Outcome with its FailureDescription and CancellationDescription, and IndependentFailure. A block
becomes an independent child through the childCreate primitive (BlockClosure >> future and its
variants, Task class >> execute:): its captures are boundary validated, the obligation lives in
the admission ledger from acceptance to settlement, and the handles carry the terminal outcome
afterwards, so settlement allocates nothing (§27.6.8). Processor fork: and Process terminate are
not provided (ADR-009 P9). M2 slice 1 provides BlockClosure future and futureSnapshotting:,
Future state value join result and the state tests, Task execute: execute:snapshotting:
observation and cancel; the rest of the protocol arrives with the M2 corpus stream (ADR-011
H.1)."
Package { #name : #'Kernel-Concurrency', #requires : [ #'Kernel-Closures', #'Kernel-Exceptions' ] }
