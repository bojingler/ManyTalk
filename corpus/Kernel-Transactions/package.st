"Transactions (spec §16–19; ADR-019): Transaction, whose class side runs atomic: — an atomic,
isolated block over owner-only and shared state whose conflicts are recovered internally (§16.5)
and whose final abort leaves no effect behind (§16.1) —, isActive and afterCommit:;
TransactionFailure, the standardized failure of an abort whose information is not reconstructed
typed (§19.8); and TransactionBoundaryError, signalled by resuming an exception reconstructed at
an abort boundary (§18.3). Standard Smalltalk: every protocol here is ordinary class-side
messages, and nothing desugars (D6).

This package is the skeleton of slice M5.0 (ADR-019 A.7): the classes with their comments and
every primitive registered as failing into its method body, which signals that transactions are
not available yet. The attempts, their rollback and their retry arrive with WS-T1 (T1.1 to
T1.3, M5's round 1), the export and reconstruction of failures with WS-X1.1."
Package { #name : #'Kernel-Transactions', #requires : [ #'Kernel-Exceptions', #'Kernel-Concurrency', #'Kernel-Shared' ] }
