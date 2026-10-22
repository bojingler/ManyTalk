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

Slice WS-T1.3: the effect gate (ADR-019 H.1-H.3). Inside a transaction every primitive whose
effect has no transactional variant is refused before effect with TransactionEffectError — its
receiver and arguments untouched, whatever it would have done, an already finished future's
value included (§16.6, §4.11.5): independent creation (futures, tasks, actor spawns and sends),
waits on other executions and claims, cancellation and priority of other activities, lifecycle
observations of other executions and grants (a future's or an actor's state, another process's
name, priority or termination), I/O, clocks and entropy, region creation and registrations,
shared-storage creation, transfer publication, and code modification (Smalltalk at:put:, method
installation, class and value-class declaration, Compiler evaluate:); the parallel collections and
reductions name their staging (closed child transactions, stage 6). The gate is per primitive,
so a safe callable or perform: reaches no forbidden effect either; ordinary code outside
transactions pays nothing for it. Diagnostics (RuntimeDiagnostics, Checkpoint, ScheduleScript,
RuntimeFaultInjection) run and are not rolled back. The boundary's rule for exceptions (§18.1 as
revised, ADR-019 L.1): a Warning or Notification that no handler inside the transaction accepts
does not cross — its default action runs at the signal point inside, signal answers its value
(nil) and the transaction goes on —; a handler inside forwards the exception it handles with
pass, outer or signal, and the forwarded exception crosses, aborting the transaction; every
other exception crosses, a failed SUnit assertion as itself. outer and pass of an exception
whose handler lies below the transaction (a transaction entered in a handler block) are refused
inside it with TransactionEffectError. afterCommit: is the one deferred effect (H.4), and the
Transcript writes through it inside a transaction, so its output — a Warning's text included —
appears at the commit and never after an abort or for a discarded attempt. A code change by
another process while a transaction runs dooms it (B.10): its next send, backward jump of an
inlined loop, read of a sealed global or class-side slot, its commit or its failure export
retries it at once, under the new code, so it never runs old code and new together.

The kernel's own compound updates (ADR-019 H.3; slice WS-C6.1, round 2): every SharedDictionary
update is one transaction, so several writers share one dictionary and its count stays exact,
and its enumerations read one snapshot; an AtomicSharedQueue (SharedQueue new:producers:consumers:)
runs the operations of a side of many producers or consumers as transactions. The programming-model
examples 16 to 19 show what crosses an abort boundary: a domain exception reconstructed typed with
its payload, an omitted working object, a value payload refused for the discarded identity it
embeds, a descriptive delivery under a domain tag (Examples-ProgrammingModel).

Region 0 is transactional (slice WS-T2.2; ADR-019 D.1, D.7; §3.4.1, §4.9.1): a var class
variable, a class-side var slot and a slot of an object the boot process allocated — a #globals
instance's, an Array a class-side initialize bound — are shared storage like a SharedStorage's
cells. Inside a transaction they are read in its one consistent view and written at its commit,
together with its other writes, and an abort publishes none of them; outside, every read and
write of one is a single event that never sees a commit in part. Constants (sealed class
variables and globals, ADR-014) are read as they are. Round 1 refused writes of these locations
inside a transaction; that refusal is gone.

Closed child transactions (spec §20; ADR-020; milestone M6). atomicNested: aBlock is a synchronous
closed child of the enclosing transaction (§20.14, D24; the receiver is decided, ADR-020 G.1):

	Transaction atomic: [
		ledger debit: amount.
		[ Transaction atomicNested: [
			audit record: amount.
			audit validate ] ]
			on: AuditFailure
			do: [ :failure | ledger noteUnaudited: amount ] ].

Its writes merge into the enclosing attempt when its block completes, and nothing of them is
published before the outer commit; an exception that no handler inside the block accepts discards
them and reaches the enclosing attempt's handlers as a fresh reconstruction, which they may
recover from — resuming it signals TransactionBoundaryError (§18.3); a cancellation goes on
outward. Outside a transaction it behaves as atomic: in every respect. Slice M6.0 (ADR-020 A.7)
declared it: outside a transaction it answers atomic:'s value, inside one it refuses with
TransactionEffectError until slice WS-T3.1 builds the layer; WS-C7 rewrites this comment once it
has. The parallel collections and reductions inside a transaction (§20.1) arrive with WS-F4.1,
until then refused as staged."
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

{ #category : #running }
Transaction class >> atomicNested: aBlock [
	"Evaluate aBlock, a block of no argument, as a closed child of the enclosing transaction and
	answer its value (spec §20.14; ADR-020 G). The block runs in this process, with its dynamic
	bindings, process-local state and handlers, and sees the enclosing transaction's writes.
	When it returns, or leaves by a non-local return or a handler's return:, retry or resume:
	below, its writes and allocations merge into the enclosing transaction: still tentative,
	published only by the outer commit and discarded by an outer abort. An exception that no
	handler inside the block accepts discards them — every owned, lexical and shared write the
	block made, its allocations, its afterCommit: registrations, its quota charges, its dynamic and
	process-local state and its allocation domain — and reaches the enclosing transaction's
	handlers as a fresh reconstruction of its class (or a TransactionFailure), signalled at this
	send: they may recover and commit, and resuming it signals TransactionBoundaryError (§18.3).
	A Warning or Notification no handler inside forwards stays inside, as at atomic:'s boundary.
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

{ #category : #private }
Transaction class >> privateAtomicNested: aBlock [
	"The atomicNestedRun primitive (ADR-020 G, B.2, F.5, O; slice WS-T3.1): inside a transaction
	it reserves the layer's TransactionFailure (ResourceExhausted before any effect when it
	cannot), opens a layer of the attempt — a fresh label, the marks of its logs, its entry
	checkpoint — above a nested abort boundary frame, arrives at #nestedEntered and activates
	aBlock; the frame merges the layer (#nestedMerged) on every valid exit, discards it
	(#nestedRolledBack) on a crossing exception, whose reconstruction it signals at this send, and
	on a cancellation, which goes on outward. Outside a transaction it is atomicRun's entry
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

{ #category : #effects }
Transaction class >> afterCommit: aBlock [
	"Run aBlock, a block of no argument, after the outer transaction commits, in registration
	order and in the committing process, before atomic: answers; outside a transaction, evaluate
	it at once, so that library code needs no test (ADR-019 H.4; §30.3). A retry or an abort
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
