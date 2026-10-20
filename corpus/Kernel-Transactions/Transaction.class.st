"I run transactions (spec §16–18; ADR-019 B, H.4). My class side is the whole protocol; I am never
instantiated, and the block of atomic: takes no argument, because an attempt handle would let the
application observe retries, which §16.5 keeps internal.

	Transaction atomic: [
		sharedCounter increment.
		sharedCollection add: item ].
	Transaction isActive.
	Transaction afterCommit: [ Transcript show: 'done' ].

atomic: evaluates its block as one atomic, isolated execution and answers the block's value
(§16.1). Each attempt reads a consistent view (§16.3); a conflict retries the block from its
start, internally — no exception, no cancellation, no callback reaches the application (§16.5) —,
and the writes of a discarded attempt never become visible. The transaction commits when the
block returns and on every valid transfer out of it — a non-local return to a home below, the
return:, retry, retryUsing: or resume: of an exception whose handler lies below (§18.4). An
exception that no handler inside the transaction accepts crosses its abort boundary, aborting
the transaction: the rollback restores every owner-only and shared location it wrote, and the
handlers outside receive a fresh reconstruction — a typed instance of the original class, or a
TransactionFailure — that cannot be resumed (§18.1–18.3); a Warning or a Notification stays
inside unless a handler there forwards it with pass, outer or signal (§18.1 as revised on
2026-10-20). Inside an attempt, atomic: evaluates its block in place (flattened nesting, §18.1).
Every effect without a transactional variant is refused before effect with
TransactionEffectError (§16.6): independent creation, waits on other executions, actors, I/O,
code modification; afterCommit: is the one deferred effect, which the Transcript uses.

isActive answers whether the active process runs inside a transaction; afterCommit: aBlock
registers aBlock to run after the outer commit, in registration order, and evaluates it at once
outside a transaction (§30.3; a retry or an abort drops the registration). The receiver, isActive
and afterCommit: are corpus choices (ADR-019 B.1, H.4; the owner's decision on its question 2).

What is built (ADR-019 R, round 1). Slice WS-T1.1: atomic: over owner-only state — the attempt
and its boundary, an eager undo log of every owned slot, indexed, byte and word the attempt
writes that it did not allocate itself, of lexical variables declared outside it and of
reflective stores (instVarAt:put:, basicAt:put:, Context >> tempAt:put:), the dynamic bindings,
process-local state, allocation domain and process name restored by an abort, the attempt's
allocations committed or discarded with it; the commit on a normal return and on every valid
transfer out of the block; flattened nesting; a cancellation delivered inside it, which rolls it
back and goes on below; a process ending fatally inside it, rolled back by its settlement. An
Error that no handler inside accepts crosses the boundary and reaches the handlers outside as a
fresh instance of its class with its messageText, which cannot be resumed (interim: WS-X1.1 builds
the typed reconstruction and the TransactionFailure of §19).

Slice WS-T1.2: SharedStorage cells inside a transaction follow the shared-memory protocol
(ADR-019 D.3-D.5). A read sees the transaction's own writes first and one consistent view of
everything else — a value written after that view cannot be accepted beside older ones without
revalidating them —; a write waits in the attempt until the commit, which publishes every write
at once, so no other process sees a part of it and an abort publishes nothing; the holder of an
exclusive borrow of a storage writes its cells in place, undone by an abort. The retry is
internal and invisible (§16.5): when a read cannot be made consistent, or a commit finds that
something it read has changed, the attempt is discarded — none of its ensure: or ifCurtailed:
blocks runs, its owned and lexical writes are undone, its allocations dropped — and the block
runs again from its start, after a short backoff, until it commits; no exception, no
cancellation and no callback tells the application. A cancellation requested meanwhile is not
erased: the retry point delivers it, at the state of entry, and no further attempt starts. No
code observes an inconsistent view on the way, so a block need not guard against one, but a
block may run more than once: effects outside the transaction belong after it, or through
afterCommit:.

Staged limitation of round 1, refused before effect with TransactionEffectError: a write inside
a transaction to a var class variable, a class-side var slot or a region-0 object (until
WS-T2.2); reads of those are plain, untracked reads, so a transaction may see two of them as of
different moments. WS-T1.3 adds what is not built yet: the effect gate, which refuses every
effect without a transactional variant before effect; the boundary's rule for Warning and
Notification (any exception but an Error ends its search at the boundary until then and runs its
default action inside the transaction); isActive and afterCommit: with the Transcript's deferral,
which fail into their bodies until then and signal so; and code changes dooming the attempts
that run (a code-epoch comparison at every send and at the commit), which then retry under the
new code."
Class {
	#name : #Transaction,
	#superclass : #IdentityObject,
	#category : 'Kernel-Transactions'
}

{ #category : #'instance creation' }
Transaction class >> new [
	"Transactions are run with atomic:, never instantiated."
	^ self shouldNotImplement
]

{ #category : #running }
Transaction class >> atomic: aBlock [
	"Evaluate aBlock, a block of no argument, as one atomic, isolated transaction and answer its
	value (§16.1); inside a transaction, evaluate it in place (§18.1)."
	^ self privateAtomic: aBlock
]

{ #category : #private }
Transaction class >> privateAtomic: aBlock [
	"The atomicRun primitive (ADR-019 B.1-B.7, L): reserves the receiving domain's
	TransactionFailure (ResourceExhausted before any effect when it cannot), begins an attempt
	above a boundary frame and activates aBlock in the attempt's mode; commits on every valid
	exit, aborts an exception's crossing and a cancellation; inside a transaction it evaluates
	aBlock in place (flattened nesting). Fails for anything but a block of no argument, and in a
	runtime without the transaction hooks."
	<primitive: #atomicRun>
	((aBlock isKindOf: BlockClosure) and: [ aBlock numArgs = 0 ])
		ifFalse: [ ^ InvalidArgument signal: 'Transaction atomic: takes a block of no argument' ].
	^ self error: 'Transaction atomic: is not available in this runtime (primitive #atomicRun without the transaction hooks, ADR-019 A.6)'
]

{ #category : #testing }
Transaction class >> isActive [
	"Whether the active process runs inside a transaction (ADR-019 B.1)."
	<primitive: #transactionIsActive>
	^ self error: 'Transaction isActive is not available yet (primitive #transactionIsActive, ADR-019 B.1; WS-T1.3)'
]

{ #category : #effects }
Transaction class >> afterCommit: aBlock [
	"Run aBlock, a block of no argument, after the outer transaction commits, in registration
	order and in the committing process; outside a transaction, evaluate it at once (ADR-019
	H.4; §30.3). A retry or an abort drops the registration."
	<primitive: #afterCommit>
	^ self error: 'Transaction afterCommit: is not available yet (primitive #afterCommit, ADR-019 H.4; WS-T1.3)'
]
