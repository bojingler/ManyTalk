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

Not available before ADR-019's round 1: the primitives fail into their method bodies, which
signal so. WS-T1.1 builds the attempts over owner-only state, T1.2 their retry over shared cells,
T1.3 the effect gate, the boundary's interception, isActive and afterCommit:."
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
	exit, retries internally, aborts an exception's crossing."
	<primitive: #atomicRun>
	^ self error: 'Transaction atomic: is not available yet (primitive #atomicRun, ADR-019 B; WS-T1.1)'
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
