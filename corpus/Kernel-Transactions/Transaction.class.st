"I run transactions (spec §16–20; ADR-019, ADR-020). My class side is the whole protocol; I am
never instantiated, and the blocks of atomic: and atomicNested: take no argument, because an
attempt handle would let the application observe retries, which §16.5 keeps internal.

	Transaction atomic: [
		sharedCounter increment.
		sharedCollection add: item ].
	Transaction atomicNested: [ audit record: amount ].
	Transaction isActive.
	Transaction afterCommit: [ Transcript show: 'done' ].

The receiver and the selectors are corpus choices (ADR-019 B.1, H.4, the owner's decision on its
question 2; ADR-020 G.1).

atomic: evaluates its block as one atomic, isolated execution and answers the block's value
(§16.1). Each attempt reads a consistent view (§16.3); a conflict retries the block from its start,
internally — no exception, no cancellation, no callback reaches the application (§16.5) —, and the
writes of a discarded attempt never become visible: a block may run more than once, so an effect
that must happen once belongs after the transaction, or in afterCommit:. The transaction commits
when the block returns and on a non-local return to a home below (§18.4), publishing every write at
once. An exception that no handler inside accepts crosses the abort boundary and aborts the
transaction: the rollback restores every owner-only and shared location it wrote, discards its
allocations, and restores its dynamic bindings, process-local state, allocation domain and process
name; the handlers outside then receive a fresh reconstruction — a typed instance of the original
class, as its escape schema declares, or a TransactionFailure — that cannot be resumed (§18.1–18.3,
§19). Where nobody takes it, its default action runs. If that returns, atomic: does not go on as if nothing
had been lost: it signals TransactionFailure with the exception as its cause (§18.2). A Warning or a
Notification stays inside unless a handler there forwards it with pass or outer.
signal forwards nothing: a handler that sends it to the warning it handles goes on with the value of the
default action, and the transaction can commit (§18.1).

A handler that enters a transaction. A handler completes outside the transactions that it has
entered: return:, retry, retryUsing: and resume: of the exception it handles, sent inside the
block, abandon the transaction, and what the block wrote is gone, with no error that says so
(§18.5). To keep the work, let the transaction complete and choose the recovery after it:

	[ self debit: amount ] on: LedgerBusy do: [ :busy | | receipt |
		receipt := Transaction atomic: [ self queueDebit: amount ].
		busy return: receipt ]

What such an operation carries out must be older than the transaction, a completed value or a
block; for any other object the send signals TransactionBoundaryError, and the block goes on. A block
made inside, such as the argument of retryUsing:, is rebuilt: its variables of the transaction's
block hold what they held at the send, and those from outside what the rollback leaves in them. What
it uses must be able to leave as well. pass and outer of that exception discard the transaction
before any other handler is asked; the handlers that enclose the forwarding one receive a
reconstruction, and neither operation returns. Inside atomicNested: all this holds for the block,
and the enclosing transaction goes on.

A handler inside the transaction that chooses a restart established outside it (invokeRestart:with:)
abandons the transaction in the same way, with the same rule for the arguments. The restart's
description says so before the choice (abandonsTransaction).

A decision made beforehand. atomic:answering: and atomicNested:answering: take an AnswerPlan, which says
for an exception that no handler inside accepts which restart of the block it chooses. The restart runs
inside, the transaction goes on, and nothing is rolled back (§19.12.7). When no entry applies the
exception crosses the boundary as described above, and lapsedOffer of the reconstruction lists the
restarts that could have been chosen; planChoosing: makes of it the plan for another execution.

A cancellation delivered inside rolls the transaction back and goes on outward; a code change by
another process dooms it, so it never runs old code and new together (ADR-019 B.10).

Nesting. Inside a transaction, atomic: evaluates its block in place: nested atomic: blocks are
flattened, the default (§20.1). Their writes are the enclosing attempt's, and an exception
crossing a flattened block keeps its identity and its resumability. atomicNested: is the other
form, a synchronous closed child transaction of the enclosing attempt (§20.14, D24) — a layer of
the attempt, in the same process, with its dynamic bindings, process-local state and handlers:

	Transaction atomic: [
		ledger debit: amount.
		[ Transaction atomicNested: [
			audit record: amount.
			audit validate ] ]
			on: AuditFailure
			do: [ :failure | ledger noteUnaudited: amount ] ].

When its block completes, or leaves by a non-local return, its writes, execution-state changes
and allocations merge into the enclosing attempt — still tentative, published only by the outer
commit. An exception that no handler inside the block accepts discards the block's whole
contribution (§20.4) and is reconstructed in the enclosing attempt, whose handlers may recover and
commit (§20.8): they meet the state from before the block, never its partial writes, and resuming
the reconstruction signals TransactionBoundaryError (§18.3). A cancellation discards the
block's writes and goes on outward; an invalidated read retries the whole outer transaction.
Outside a transaction atomicNested: behaves as atomic: in every respect.

Structured operations inside a transaction (§20.1–20.10; ADR-020 H). parallelCollect:,
parallelDo:, parallelReduceFixed:initial: and parallelReduce:initial:, with or without one under:
plan, are transaction-compatible: every callback invocation — every combining invocation of a
reduction — is a closed child transaction of its own, a member of a family whose outcomes the
transaction establishes in logical order, enumeration order or the tree's left-to-right postorder
(§20.2, §12.5). An established success merges into the transaction, an established failure or
cancellation discards the member's whole contribution, its allocations included (§20.3–20.4,
§4.22.9); the operation's failure is delivered as its non-resumable aggregate inside the
transaction, where a handler may recover and commit what the successful members did (§20.8), and
a failure that escapes aborts it all. A member may run a collection of its own, the parent of a
nested family (§4.22.11's recursive pattern runs unchanged), and may run atomicNested:. A plan's
borrows and allocation leases — the members' default allocation leases too — become
transaction-local grants, accepted at the admission and returned at each member's establishment,
which exclude other executions of the transaction with OwnershipError and coordinate external ones
(§4.16.5–4.16.7, ADR-020 I); transaction order is no authority (§20.13). Temporary footprints
inside a transaction are made only over the transaction's own allocation leases (ADR-020 H.5). What
stays refused, with TransactionEffectError: parallelCollectTransfer: (§11.9.6: region construction,
escrow and handoff are no closed-child merge), task scopes (§10.6) and the explicit return of a
lease, whichever it is (§4.16.1): return an ordinary one before the transaction or after it, a
member's returns at its establishment. Later members run ahead of
their predecessors' establishment as candidates (M6b, ADR-020 J.2–J.3; up to manytalk
--speculation-window positions, 16 by default, 0 running them one after another as M6a did):
a candidate does not see what its unestablished predecessors wrote, is validated against their
outcomes at its turn and runs again as the head when they contradict what it read, admits an
operation of its own and touches what an earlier member's grant excludes only at its turn, and
never cancels a sibling before its own outcome is established — so the outcomes are those of the
members run one after another in logical order. Either way a later member's failure is
established only after every earlier member's outcome: transaction-compatible collections give no
bounded failure-response latency (§20.12.3; Collection's class comment). The programming-model
examples 4, 15 and 26 show the rollback of an inserted node, of a recursive construction and the
counterexample of §20.13, and examples 24 and 25 a later member's failure detected at once but
established and answered after an earlier member's outcome, and the set of established failures
varying with the schedule while their order does not (§20.12; Examples-ProgrammingModel).

Effects (§16.6; ADR-019 H). Inside a transaction every primitive whose effect has no transactional
variant is refused before effect with TransactionEffectError — its receiver and arguments
untouched, an already finished future's value included: independent creation (futures, tasks,
actor spawns and sends), waits on other executions and claims, cancellation and priority of other
activities, lifecycle observations of other executions and grants, I/O, clocks and entropy, region
creation and registrations, shared-storage creation, transfer publication, an explicit return of
an ordinary lease, and code modification (Smalltalk at:put:, method installation, class and
value-class declaration, Compiler evaluate:). The gate is per primitive, so a safe callable or
perform: reaches no forbidden effect either, and code outside transactions pays nothing for it.
Diagnostics (RuntimeDiagnostics, Checkpoint, ScheduleScript, RuntimeFaultInjection) run and are
not rolled back. afterCommit: aBlock is the one deferred effect: it registers aBlock to run after
the outer commit, in registration order, and evaluates it at once outside a transaction (§30.3; a
retry or an abort drops the registration); the Transcript writes through it inside a transaction,
so its output appears at the commit and never after an abort. isActive answers whether the active
process runs inside a transaction.

Shared state (ADR-019 D, J). SharedStorage cells, a shared region's objects and region 0's var
slots — a var class variable, a class-side var slot, a slot of an object the boot process
allocated — follow the shared-memory protocol inside a transaction: a read sees the transaction's
own writes first and one consistent view of everything else, a write waits in the attempt until
the commit, and an abort publishes nothing. The holder of an ordinary exclusive borrow of a
storage writes its cells in place, undone by an abort; constants (sealed class variables and
globals, ADR-014) are read as they are. The kernel's own compound updates run as transactions
(slice WS-C6.1): every SharedDictionary update, so several writers share one dictionary, and an
AtomicSharedQueue's sides of many producers or consumers; the programming-model examples 16 to 19
show what crosses an abort boundary.

Condition waits (§16.9) are an optional capability that is not provided: atomicWaiting:, the entry of
a transaction that waits until what it has read has changed, signals CapabilityUnavailable before
effect, its block not evaluated.

What is built. M5 (ADR-019 R): atomic: over owner-only state (WS-T1.1), TL2 and the internal
retry (WS-T1.2), the effect gate, the boundary's rule for exceptions, afterCommit: and code
changes dooming attempts (WS-T1.3), the failure export and reconstruction (WS-X1.1, WS-X1.2),
transactional region 0 (WS-T2.2) and shared regions (WS-A9.4). M6a (ADR-020 S, round 1):
atomicNested:'s layers (WS-T3.1), the transaction-compatible collections and reductions (WS-F4.1),
failure across child boundaries (WS-X2.1), plans' grants inside transactions (WS-A10.2); WS-C7.1
rewrote this comment. M6b (round 2): members run ahead as candidates, promoted or re-executed at
their turn (WS-T4.2, WS-F4.2), and the examples 24 and 25 run them (WS-C7.2)."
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

{ #category : #running }
Transaction class >> atomic: aBlock answering: anAnswerPlan [
	"atomic:, aBlock governed by anAnswerPlan (spec §19.12.6-19.12.7; ADR-041 E). An exception for which
	aBlock has no handler is offered to the plan at the transaction's boundary. If an entry applies, its
	restart runs at the signal point, inside the transaction, which goes on; nothing is discarded, and
	no handler outside is asked. Otherwise the exception leaves as it does without a plan. Each attempt
	begins with every entry unused.

		Transaction
			atomic: [ orders do: [ :each |
				[ self book: each ] withRestart: #skip offering: #() do: [ rejected add: each ] ] ]
			answering: (AnswerPlan on: BookingError choose: #skip with: #() times: 3)

	Inside a transaction aBlock runs in place (§18.1) and has no boundary: the plan is asked when an
	exception leaves aBlock, before the handlers of the enclosing transaction. InvalidArgument, before
	anything has begun, for anything but a block of no argument and an AnswerPlan."
	^ self atomic: (self governed: aBlock by: anAnswerPlan)
]

{ #category : #private }
Transaction class >> governed: aBlock by: anAnswerPlan [
	"A block that evaluates aBlock governed by anAnswerPlan. Every evaluation counts anew."
	((aBlock isKindOf: BlockClosure) and: [ aBlock numArgs = 0 ])
		ifFalse: [ ^ InvalidArgument signal: 'a transaction takes a block of no argument' ].
	AnswerPlan checked: anAnswerPlan.
	^ [ aBlock privateGovernedBy: anAnswerPlan ]
]

{ #category : #private }
Transaction class >> privateAtomic: aBlock [
	"The atomicRun primitive (ADR-019 B.1-B.7, L): reserves the receiving domain's
	TransactionFailure (ResourceExhausted before any effect when it cannot), begins an attempt
	above a boundary frame and activates aBlock in the attempt's mode; commits when the block
	returns or a non-local return leaves it, aborts an exception's crossing, the completion of a
	handler below (§18.5) and a cancellation; inside a transaction it evaluates
	aBlock in place (flattened nesting). Fails for anything but a block of no argument, and in a
	runtime without the transaction hooks."
	<primitive: #atomicRun>
	((aBlock isKindOf: BlockClosure) and: [ aBlock numArgs = 0 ])
		ifFalse: [ ^ InvalidArgument signal: 'Transaction atomic: takes a block of no argument' ].
	^ self error: 'Transaction atomic: is not available in this runtime (primitive #atomicRun without the transaction hooks, ADR-019 A.6)'
]

{ #category : #running }
Transaction class >> atomicNested: aBlock [
	"Evaluate aBlock, a block of no argument, as a closed child of the enclosing transaction and
	answer its value (spec §20.14; ADR-020 G). The block runs in this process, with its dynamic
	bindings, process-local state and handlers, and sees the enclosing transaction's writes.
	When it returns, or leaves by a non-local return, its writes and allocations merge into the
	enclosing transaction: still tentative, published only by the outer commit and discarded by an
	outer abort. A handler's return:, retry or resume: that leaves the block discards them (§18.5), and
	the enclosing transaction goes on. An exception that no
	handler inside the block accepts discards them — every owned, lexical and shared write the
	block made, its allocations, its afterCommit: registrations, its quota charges, its dynamic and
	process-local state and its allocation domain — and reaches the enclosing transaction's
	handlers as a fresh reconstruction of its class (or a TransactionFailure), signalled at this
	send: they may recover and commit, and resuming it signals TransactionBoundaryError (§18.3).
	A Warning or Notification that no handler inside forwards with pass or outer stays inside, as at
	atomic:'s boundary.
	A cancellation discards the block's writes and goes on outward. A conflict retries the whole
	enclosing transaction. Outside a transaction, as atomic: in every respect.

		Transaction atomic: [
			ledger debit: amount.
			[ Transaction atomicNested: [ audit record: amount. audit validate ] ]
				on: AuditFailure
				do: [ :failure | ledger noteUnaudited: amount ] ].

	Unlike a nested atomic:, which runs in place (§18.1), the handler here meets the state
	before the block, never its partial writes."
	^ self privateAtomicNested: aBlock
]

{ #category : #running }
Transaction class >> atomicNested: aBlock answering: anAnswerPlan [
	"atomicNested:, aBlock governed by anAnswerPlan at the boundary of the closed child, as
	atomic:answering: describes it. An entry that applies keeps the child's writes; otherwise they are
	discarded and the exception reaches the enclosing transaction."
	^ self atomicNested: (self governed: aBlock by: anAnswerPlan)
]

{ #category : #running }
Transaction class >> atomicWaiting: aBlock [
	"The entry of a waiting transaction, which may wait until what it has read has changed (§16.9.2).
	Condition waits are an optional capability that ManyTalk does not provide, so I refuse before
	effect, inside a transaction as outside one: aBlock is not evaluated (§16.9.1). To wait for a
	change of state, use a future, a task or an actor outside a transaction (§16.6)."
	^ CapabilityUnavailable signal: 'condition waits are not provided: atomicWaiting: evaluates nothing'
]

{ #category : #private }
Transaction class >> privateAtomicNested: aBlock [
	"The atomicNestedRun primitive (ADR-020 G, B.2, F.5, O; slice WS-T3.1): inside a transaction
	it reserves the layer's TransactionFailure (ResourceExhausted before any effect when it
	cannot), opens a layer of the attempt — a fresh label, the marks of its logs, its entry
	checkpoint — above a nested abort boundary frame, arrives at #nestedEntered and activates
	aBlock; the frame merges the layer (#nestedMerged) when the block returns or a non-local return
	leaves it, discards it (#nestedRolledBack) on a crossing exception, whose reconstruction it
	signals at this send, and on the completion of a handler below or a cancellation, which go on
	outward. Outside a transaction it is atomicRun's entry
	(§20.14; F-34.3-223). Fails for anything but a block of no argument, and in a runtime without
	the transaction hooks."
	<primitive: #atomicNestedRun>
	((aBlock isKindOf: BlockClosure) and: [ aBlock numArgs = 0 ])
		ifFalse: [ ^ InvalidArgument signal: 'Transaction atomicNested: takes a block of no argument' ].
	^ self error: 'Transaction atomicNested: is not available in this runtime (primitive #atomicNestedRun without the transaction hooks, ADR-019 A.6)'
]

{ #category : #testing }
Transaction class >> isActive [
	"Whether the active process runs inside a transaction (ADR-019 B.1): false outside one, in
	the afterCommit: blocks, which run after the commit, and in a runtime without the
	transaction primitives, where no transaction can run."
	<primitive: #transactionIsActive>
	^ false
]

{ #category : #testing }
Transaction class >> restrictsEffects [
	"Whether the running code may only do what a transaction may do, so that a forbidden operation
	signals TransactionEffectError: inside a transaction, and in the initialization rule of a
	write-once binding wherever it is evaluated (§4.9.5)."
	<primitive: #effectsRestricted>
	^ self isActive
]

{ #category : #effects }
Transaction class >> afterCommit: aBlock [
	"Run aBlock, a block of no argument, after the outer transaction commits, in registration
	order and in the committing process, before atomic: answers; outside a transaction, evaluate
	it at once, so that library code needs no test (ADR-019 H.4; §30.3) — in the initialization rule
	of a write-once binding too, free of the rule's restriction (§4.9.5). A retry or an abort
	drops the registration, so aBlock runs once, for the attempt that committed, and never for
	an aborted transaction. Answers nil: a deferred effect has no answer inside the transaction.
	Inside a transaction the primitive registers aBlock; outside one it fails into this body,
	which evaluates it."
	<primitive: #afterCommit>
	((aBlock isKindOf: BlockClosure) and: [ aBlock numArgs = 0 ])
		ifFalse: [ ^ InvalidArgument signal: 'Transaction afterCommit: takes a block of no argument' ].
	aBlock value.
	^ nil
]
