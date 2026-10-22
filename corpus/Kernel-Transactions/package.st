"Transactions (spec §16–19; ADR-019): Transaction, whose class side runs atomic: — an atomic,
isolated block over owner-only and shared state whose conflicts are recovered internally (§16.5)
and whose final abort leaves no effect behind (§16.1) —, isActive and afterCommit:;
TransactionFailure, the standardized failure of an abort whose information is not reconstructed
typed (§19.8); and TransactionBoundaryError, signalled by resuming an exception reconstructed at
an abort boundary (§18.3). Standard Smalltalk: every protocol here is ordinary class-side
messages, and nothing desugars (D6).

Slice M5.0 declared the classes with their comments and registered their primitives failing into
their method bodies (ADR-019 A.7); M5's round 1 built them: the attempts with their rollback, TL2
and the retry (WS-T1.1, WS-T1.2), the effect gate, the boundary's rule for Warning and
Notification, afterCommit: with the Transcript's deferral, isActive and code changes dooming
attempts (WS-T1.3), and the export and reconstruction of failures (WS-X1.1). Round 2's corpus
slice WS-C6.1 adopts them in the kernel — SharedDictionary's updates and snapshots,
AtomicSharedQueue's sides of many (Kernel-Shared, which reaches Transaction by name) — and in the
programming-model examples 16 to 19.

M6 (spec stage 6, closed child transactions; ADR-020): slice M6.0 declared Transaction
atomicNested: — §20.14's synchronous closed child, sent to the class that receives atomic: (the
owner's decision, ADR-020 G.1) — and registered its primitive atomicNestedRun failing into its
method body; slice WS-T3.1 built it (ADR-020 B.2, G): outside a transaction atomic:'s entry,
inside one a layer of the attempt, merged into the enclosing transaction on every valid exit and
discarded on an escaping exception — reconstructed in the enclosing transaction, where
TransactionBoundaryError answers its resumption (F-34.3-222) — or on a cancellation. The
transaction-compatible collections and reductions (WS-F4.1), failure across child boundaries
(WS-X2.1) and plans' grants inside transactions (WS-A10.2) followed; WS-C7.1 rewrote
Transaction's class comment over all of them, with the programming-model examples 4, 15 and 26."
Package { #name : #'Kernel-Transactions', #requires : [ #'Kernel-Exceptions', #'Kernel-Concurrency', #'Kernel-Shared' ] }
