"Transaction atomic: over owner-only state (spec §16–18; ADR-019 B, C; slice WS-T1.1 of
ADR-019 R): entry and flattened nesting; the commit of a normal return and of every valid
transfer out of the block — a non-local return, an exception's return: or retry whose handler
lies below; the abort of an Error no handler inside accepts, which the handlers outside receive
as a fresh reconstruction after the rollback; the rollback of owned slots and indexed storage,
of lexical variables declared outside (§17.2, the success and abort legs of its example), of
reflective stores (§17.4, F-34.3-010), of dynamic and process-local state (§17.3); hashes of the
attempt's fresh objects kept by the commit (§2.5, F-34.3-008); the in-scope cleanups that run
tentatively and are rolled back with the rest (§17.5); a cancellation delivered inside, which
rolls back and goes on below; a process that ends fatally inside, rolled back by its settlement
(a borrower's writes undone for the lender, B.7); holds at the boundary's checkpoints, which
resume the frame after what it did. Slice WS-T2.2 lifts round 1's refusal of region-0 writes:
var class variables, class-side var slots and a region-0 object's slots (the
TransactionRegionZero* fixtures) commit together, an abort publishes none, another process sees
none before the commit, and a conflict over them retries the transaction. Slice WS-T1.2 adds SharedStorage cells through TL2 (writes buffered for
the commit, which publishes them together; none published by an abort, none visible to another
process before the commit; ADR-019 D.3-D.5) and the internal retry (B.6): retries forced by
scripts — a commit that fails its validation after the test wrote a cell the attempt read, a
read that cannot be made consistent —, the discarded attempt's frames dropped without their
ensure: and ifCurtailed: blocks, cancellation delivered at the retry point, and a conflict met
by a cleanup of a cancelled attempt, which keeps the cancellation. The retry's backoff and the
age a retried attempt keeps are runtime state no Smalltalk protocol shows: mt-interp's executor
tests check them (crates/mt-interp/tests/transactions.rs).

Slice WS-T1.3 adds the effect gate (ADR-019 H.1-H.3: a primitive of each category without a
transactional variant refused before effect whatever its state, a parallel collection naming its
staging, diagnostics and the process's own state running; another process's name, priority and
termination refused — an explicit lease return is ConformanceLeaseReturnTest's —), the boundary's rule for exceptions (L.1: a Warning or Notification no
handler inside accepts stays inside, signalled for the first time or again, one an inner handler forwards
with outer or pass crosses as a non-resumable reconstruction, a forwarded Notification subclass without a schema
crosses as a TransactionFailure, a failed assertion and a skip cross
as themselves, a hold at
#atomicAbortIntercepted precedes the in-scope unwinding), deferred effects (H.4: afterCommit:
blocks run after the commit in registration order, also before a transfer out completes and
across a hold at #atomicCommitted, none for an abort and one attempt's only across a retry, a
failure among them propagating with the transaction committed; isActive; the Transcript's
deferral), code changes dooming attempts (B.10: a retry at the next send, at the backward jump of
an inlined loop that never sends, after a rebound constant — the fixture
TransactionCodeChangeFixture installs methods and holds the loop's flag) and RuntimeDiagnostics
attempts with the processes' mark (N). Slice WS-T1.4 holds the runtime's trusted stores to
ADR-019 C.11: an exception older than the transaction keeps its signal context across an abort
(the store goes through the attempt's mode), a string builder older than it keeps its contents,
reflective reads run in the attempt's mode, and construction storage older than the attempt is
not completed inside it (a header rewrite no rollback restores). Assertions run after the
transactions, where the state they check is the committed or the restored one (a failed
assertion inside one crosses as itself since WS-T1.3). Slice WS-K71 (ADR-019 D.3 as amended)
adds the read set's one entry per location: a transaction scanning 65 and 100 cells again and
again keeps as many entries as cells in its own RuntimeDiagnostics attempts record, read inside
the attempt."
Class {
	#name : #TransactionTest,
	#superclass : #TestCase,
	#category : 'Kernel-Tests'
}

{ #category : #fixture }
TransactionTest >> abort: aBlock [
	"Run aBlock in a transaction that then signals ZeroDivide, and answer the exception the
	handler outside receives."
	^ [ Transaction atomic: [ aBlock value. 1 / 0 ] ] on: ZeroDivide do: [ :e | e ]
]

{ #category : #fixture }
TransactionTest >> escapeFrom: anArray [
	"A block whose non-local return goes to this method's activation: inside the transaction
	that calls it, an activation of the attempt."
	anArray at: 1 put: [ :x | ^ x ].
	^ #made
]

{ #category : #fixture }
TransactionTest >> returnFromTransactionWith: anObject into: anArray [
	"A non-local return out of a transaction: anArray is written inside, then the home of the
	block, this method's activation, below the boundary, receives anObject."
	Transaction atomic: [ anArray at: 1 put: anObject. ^ anObject ].
	^ #fellThrough
]

{ #category : #tests }
TransactionTest >> testABlockOfNoArgumentIsRequired [
	self should: [ Transaction atomic: [ :x | x ] ] raise: InvalidArgument.
	self should: [ Transaction atomic: 3 ] raise: InvalidArgument
]

{ #category : #tests }
TransactionTest >> testCommitAnswersTheBlockValueAndKeepsOwnedWrites [
	"§16.1, ADR-019 B.5: the block's value answers atomic:, and every owned write stands —
	an Array's slots, an OrderedCollection grown inside, a var cell declared outside."
	| var count array list answer |
	count := 0.
	array := Array new: 3.
	list := OrderedCollection new.
	answer := Transaction atomic: [
		count := count + 1.
		array at: 1 put: #one; at: 3 put: 3.
		1 to: 20 do: [ :i | list add: i ].
		#done ].
	self assert: #done equals: answer.
	self assert: 1 equals: count.
	self assert: #(#one nil 3) asArray equals: array.
	self assert: 20 equals: list size.
	self assert: 210 equals: (list inject: 0 into: [ :a :b | a + b ])
]

{ #category : #tests }
TransactionTest >> testAnAbortRestoresOwnedStateAndReconstructsTheError [
	"F-34.3-002's mechanism (§16.2, §18.2; ADR-019 C.2, L, through the interim export): an outer
	var cell, an owned Array and an OrderedCollection are written inside, then an Error crosses.
	The handler outside receives a reconstruction — a fresh instance of the class with the
	message, not the signalled object — and reads everything at its entry value."
	| var cell array list var seen received |
	cell := 0.
	array := Array with: #a with: #b.
	list := OrderedCollection with: 1.
	received := [
		Transaction atomic: [
			cell := 42.
			array at: 1 put: #changed.
			list add: 2; add: 3.
			seen := Error new messageText: 'inside'.
			seen signal ] ] on: Error do: [ :e | e ].
	self assert: Error equals: received class.
	self assert: 'inside' equals: received messageText.
	self deny: received == seen.
	self assert: 0 equals: cell.
	self assert: #(#a #b) asArray equals: array.
	self assert: 1 equals: list size.
	self assert: (list includes: 1)
]

{ #category : #tests }
TransactionTest >> testRetryStartsFromZeroSuccessLeavesOneFinalAbortLeavesZero [
	"§17.2's example (R-17.2-01), its success and final-abort legs (the retry leg, scripted, is
	ConformanceRollbackTest >> testEveryForcedRetryRestartsFromZero): assignments inside a
	transaction are transactional even for a variable declared outside."
	| var attempts |
	attempts := 0.
	Transaction atomic: [ attempts := attempts + 1 ].
	self assert: 1 equals: attempts.
	attempts := 0.
	self abort: [ attempts := attempts + 1 ].
	self assert: 0 equals: attempts
]

{ #category : #tests }
TransactionTest >> testFlattenedNestingKeepsTheInnerWritesAnOuterHandlerHandles [
	"§18.1, ADR-019 B.2: a nested atomic: is evaluated in place — no boundary of its own — so an
	exception escaping it keeps its identity, an in-scope handler of the outer block handles it,
	and the inner block's earlier writes commit with the outer transaction."
	| var trace var signalled var handled |
	trace := OrderedCollection new.
	Transaction atomic: [
		trace add: #outer.
		handled := [ Transaction atomic: [
				trace add: #inner.
				signalled := ZeroDivide new.
				signalled signal ] ] on: ZeroDivide do: [ :e | e ].
		trace add: #after ].
	self assert: handled == signalled.
	self assert: #(#outer #inner #after) asArray equals: trace asArray
]

{ #category : #tests }
TransactionTest >> testFlattenedNestingAbortsAsOneTransaction [
	"ADR-019 B.2: an Error escaping the inner block that nobody inside handles aborts the outer
	transaction, the inner block's writes with it."
	| var trace |
	trace := OrderedCollection new.
	self abort: [ trace add: #outer. Transaction atomic: [ trace add: #inner ] ].
	self assert: trace isEmpty
]

{ #category : #tests }
TransactionTest >> testANonLocalReturnOutOfTheTransactionCommits [
	"§18.4, ADR-019 B.5: a valid non-local return to a home below the boundary commits before the
	transfer becomes visible."
	| written |
	written := Array new: 1.
	self assert: #out equals: (self returnFromTransactionWith: #out into: written).
	self assert: #out equals: (written at: 1)
]

{ #category : #tests }
TransactionTest >> testAReturnToAnActivationOfTheAttemptStaysInside [
	"A non-local return whose home is an activation of the attempt is an ordinary transfer inside
	it (§5.4): the transaction goes on and commits. A block whose home returned — here inside the
	committed transaction — cannot return through it afterwards (CannotReturn, §5.4)."
	| holder answer |
	holder := Array new: 1.
	answer := Transaction atomic: [ (#(1 2 3) includes: 2) -> (self escapeFrom: holder) ].
	self assert: (true -> #made) equals: answer.
	self should: [ (holder at: 1) value: 3 ] raise: CannotReturn
]

{ #category : #tests }
TransactionTest >> testAnExceptionHandledInsideDoesNotAbort [
	"§18.1: a handler within the transaction handles an exception with ordinary semantics, and
	handling does not abort the transaction."
	| var cell answer |
	cell := 0.
	answer := Transaction atomic: [
		cell := 1.
		[ 1 / 0 ] on: ZeroDivide do: [ :e | cell := cell + 1. #handled ] ].
	self assert: #handled equals: answer.
	self assert: 2 equals: cell
]

{ #category : #tests }
TransactionTest >> testInScopeCleanupsRunTentativelyAndOuterOnesSeeTheRestoredState [
	"§17.5, ADR-019 B.7, L.2: ordinary in-scope unwinding runs first — the ensure: block inside the
	transaction runs, tentatively — then the rollback removes its writes too; an ensure: block
	outside runs only after the receiving domain's state is established."
	| var cell var inner var outer |
	cell := 0.
	inner := 0.
	outer := nil.
	[ [ Transaction atomic: [ [ cell := 1. 1 / 0 ] ensure: [ inner := inner + 1 ] ] ]
		ensure: [ outer := cell -> inner ] ] on: ZeroDivide do: [ :e | nil ].
	self assert: 0 equals: cell.
	self assert: 0 equals: inner.
	self assert: (0 -> 0) equals: outer
]

{ #category : #tests }
TransactionTest >> testRefusalsSayWhereTheOperationBelongs [
	"§16.6: what could not be undone belongs after the transaction. What only answers something changes
	nothing, and its answer is often wanted inside: a generator's seed, a future's value and its state
	belong before the transaction as well. The rule of a write-once binding refuses the same (§4.9.5).
	The text names the message that the program sent, not one that the kernel sends for it."
	| future texts text |
	future := [ 3 ] future.
	texts := Transaction atomic: [
		{ [ [ 3 ] future ]. [ Smalltalk at: #TransactionTestNoGlobal put: 1 ]. [ Random new ]. [ SharedDictionary new: 4 ]. [ future perform: #value ]. [ future state ] } collect: [ :each |
			[ each value. 'done' ] on: TransactionEffectError do: [ :e | e return: e messageText ] ] ].
	self assert: (texts at: 1) equals: '#future inside a transaction: it could not be undone, so nothing was done; do it after the transaction, with its answer'.
	self assert: ((texts at: 2) beginsWith: '#at:put: inside a transaction: it could not be undone').
	#('#new' '#new:' '#value' '#state') with: (texts allButFirst: 2) do: [ :selector :each |
		self assert: each equals: selector , ' is not available inside a transaction, so nothing was done; do it before and use its answer inside, or do it afterwards' ].
	text := [ (WriteOnce rule: [ future value ]) value ] on: TransactionEffectError do: [ :e | e return: e messageText ].
	self assert: text equals: '#value is not available inside the initialization rule of a write-once binding, so nothing was done; such a rule may do only what a transaction may'.
	self assert: 3 equals: future value
]

{ #category : #tests }
TransactionTest >> testReflectiveStoresAreRolledBack [
	"F-34.3-010 (§17.4; ADR-019 C.3, C.5): instVarAt:put: on an owned object, tempAt:put: on the
	method's context and thisContext stored into an outer cell, in an aborted transaction: all
	restored. (A return through an activation the abort discarded is mt-interp's executor test:
	no reference into the discarded chunks survives in the image.)"
	| var marker var stored context list |
	marker := 10.
	stored := nil.
	context := thisContext.
	list := OrderedCollection new.
	self abort: [
		list instVarAt: 1 put: #changed.
		context tempAt: 1 put: 99.
		stored := thisContext ].
	self assert: 10 equals: marker.
	self assert: stored isNil.
	self deny: #changed == (list instVarAt: 1).
	self assert: list isEmpty
]

{ #category : #tests }
TransactionTest >> testProcessLocalStateAndBindingsAreRestoredAndTheNameStays [
	"§17.3, ADR-019 C.4 (F-34.3-014's checkpoint): what the attempt stores into process-local
	state or binds dynamically is replaced by the entry checkpoint at the rollback; a commit keeps
	the current values. The name of the process is a label and stays (§4.9; restored up to 0.11)."
	| local binding |
	local := ProcessLocal default: #entry.
	binding := DynamicBinding default: #unbound.
	self abort: [
		local value: #tentative.
		binding privateBind: #bound.
		Processor activeProcess name: 'renamed inside' ].
	self assert: #entry equals: local value.
	self deny: binding isBound.
	self assert: 'renamed inside' equals: Processor activeProcess name.
	Transaction atomic: [ local value: #committed ].
	self assert: #committed equals: local value
]

{ #category : #tests }
TransactionTest >> testHashesObservedInsideAreTheOnesKeptAfterTheCommit [
	"F-34.3-008 (§2.5; ADR-019 C.7): an IdentitySet filled inside the transaction with its fresh
	objects still answers includes: for each after the commit and a collection, so a placement
	computed from the hashes observed before publication stays valid; a pre-attempt object's hash
	survives an abort; two transactions' fresh objects are distinct."
	| var fresh set kept before first second |
	set := Transaction atomic: [ | s |
		fresh := (1 to: 50) collect: [ :i | Array new: 1 ].
		s := IdentitySet new.
		fresh do: [ :each | s add: each ].
		s ].
	self assert: (fresh allSatisfy: [ :each | set includes: each ]).
	RuntimeDiagnostics collectGarbage.
	self assert: (fresh allSatisfy: [ :each | set includes: each ]).
	kept := Array new: 1.
	before := kept identityHash.
	self abort: [ kept identityHash. kept at: 1 put: #inside ].
	self assert: before equals: kept identityHash.
	self assert: (kept at: 1) isNil.
	first := Transaction atomic: [ Array new: 1 ].
	second := Transaction atomic: [ Array new: 1 ].
	self deny: first == second
]

{ #category : #tests }
TransactionTest >> testAnAttemptsAllocationsAreCommittedOrDiscardedWithIt [
	"ADR-019 C.6, B.5: what the transaction allocates is committed with it — reachable and intact
	across collections afterwards —; an aborted transaction's allocations are referenced by
	nothing older (the undo log restored every older slot that held one)."
	| committed holder |
	committed := Transaction atomic: [ (1 to: 100) collect: [ :i | Array with: i ] ].
	RuntimeDiagnostics collectGarbage.
	self assert: (committed allSatisfy: [ :each | (each at: 1) isInteger ]).
	self assert: 5050 equals: (committed inject: 0 into: [ :a :each | a + (each at: 1) ]).
	holder := Array new: 1.
	self abort: [ holder at: 1 put: ((1 to: 100) collect: [ :i | Array with: i ]) ].
	RuntimeDiagnostics collectGarbage.
	self assert: (holder at: 1) isNil
]

{ #category : #tests }
TransactionTest >> testCancellationInsideRollsBackAndGoesOnBelow [
	"ADR-019 B.7 (§17.5, §8.3): a cancellation delivered inside the transaction unwinds its
	in-scope cleanups tentatively, reaches the boundary, which rolls back, and goes on below,
	where the outer ensure: block meets the restored state; the task ends cancelled."
	| report task outcome |
	report := SharedStorage size: 2 initial: 0.
	task := Task execute: [ | owned |
		owned := Array with: 0.
		[ report at: 1 put: 1.
		  Transaction atomic: [
			owned at: 1 put: 5.
			[ [ true ] whileTrue: [ Processor yield ] ] ensure: [ owned at: 1 put: 6 ] ] ]
			ensure: [ report at: 2 put: (owned at: 1) + 10 ] ].
	[ (report at: 1) = 0 ] whileTrue: [ Processor yield ].
	task cancel.
	outcome := task awaitOutcome.
	self assert: outcome isCancelled.
	self assert: 10 equals: (report at: 2)
]

{ #category : #tests }
TransactionTest >> testAFatalEndInsideRollsBackBeforeItsOutcomeIsPublished [
	"ADR-019 B.7: a process that ends fatally inside a transaction is rolled back by its
	settlement before its outcome is published. A fork borrowing an Array exclusively writes it
	inside a transaction and then ends fatally (an allocation the heap can never satisfy, outside
	any lease): the lender finds the slot at its entry value once the fork's failure, a
	ResourceExhausted (D199), is delivered."
	| region data cells failure |
	region := OwnedRegion create.
	data := region allocateDuring: [ Array new: 1 ].
	cells := region registerRangeOf: data from: 1 length: 1.
	failure := [ TaskScope run: [ :scope |
			scope
				fork: [ Transaction atomic: [ data at: 1 put: #tentative. Array new: (1 bitShift: 41) ] ]
				under: (BorrowRequest exclusive: cells).
			scope join.
			nil ] ] on: ScopeFailure do: [ :e | e return: e failures first ].
	self assert: #ResourceExhausted equals: failure tag.
	self assert: (data at: 1) isNil
]

{ #category : #tests }
TransactionTest >> testHoldsAtTheBoundaryResumeAfterWhatItDid [
	"ADR-019 P: the boundary arrives at #atomicEntered after the entry, #atomicBeforeCommit before
	the commit and #atomicCommitted after it; a hold at each parks with nothing locked and resumes
	the frame — the body runs once, the transaction commits once and answers its value."
	| script count var answer |
	script := ScheduleScript named: #atomicHolds.
	script checkpoint: #atomicEntered for: 'holder'.
	script checkpoint: #atomicBeforeCommit for: 'holder'.
	script checkpoint: #atomicCommitted for: 'holder'.
	script sequence: #(releaseEntered atomicEntered releaseBeforeCommit atomicBeforeCommit releaseCommitted atomicCommitted).
	count := SharedStorage size: 1 initial: 0.
	self runSchedule: script during: [ | holder |
		holder := [ | owned |
			Processor activeProcess name: 'holder'.
			owned := Array with: 0.
			Transaction atomic: [ owned at: 1 put: (owned at: 1) + 1. #body ].
			owned at: 1 ] future.
		Checkpoint reach: #releaseEntered.
		Checkpoint reach: #releaseBeforeCommit.
		Checkpoint reach: #releaseCommitted.
		answer := holder value ].
	self assert: 1 equals: answer
]

{ #category : #tests }
TransactionTest >> testAHoldAtTheRolledBackCheckpointPrecedesTheOuterHandler [
	"ADR-019 P, L.4: #atomicRolledBack is arrived at after the rollback and before the
	reconstruction is signalled: a hold there parks the aborting process, whose handler outside
	has not run; released, it pops the boundary and the handler meets the restored state."
	| script report var holder |
	script := ScheduleScript named: #rolledBack.
	script checkpoint: #atomicRolledBack for: 'aborter'.
	script sequence: #(releaseRolledBack atomicRolledBack).
	report := SharedStorage size: 1 initial: 0.
	self runSchedule: script during: [
		holder := [ | owned |
			Processor activeProcess name: 'aborter'.
			owned := Array with: 0.
			[ Transaction atomic: [ owned at: 1 put: 7. 1 / 0 ] ]
				on: ZeroDivide do: [ :e | report at: 1 put: (owned at: 1) + 100 ].
			owned at: 1 ] future.
		[ self isWaitingAtACheckpoint: 'aborter' ] whileFalse: [ Processor yield ].
		self assert: 0 equals: (report at: 1).
		Checkpoint reach: #releaseRolledBack.
		self assert: 0 equals: holder value ].
	self assert: 100 equals: (report at: 1)
]

{ #category : #fixture }
TransactionTest >> isWaitingAtACheckpoint: aName [
	"Whether the process named aName waits at a checkpoint (RuntimeDiagnostics processes, §31)."
	^ RuntimeDiagnostics processes anySatisfy: [ :each |
		(each at: 2) = aName and: [ (each at: 4) == #waiting and: [ (each at: 5) == #checkpoint ] ] ]
]

{ #category : #tests }
TransactionTest >> testRegionZeroWritesCommitTogetherAndAnAbortPublishesNone [
	"ADR-019 D.3–D.5, D.7 (WS-T2.2; §3.4.1, §4.9.1: mutable global and class-side bindings are
	shared storage with conflict detection and validation): inside a transaction a write to a
	var class variable, to a class-side var slot and to a region-0 object's slot is buffered for
	the commit — a read inside answers the attempt's own write — and the commit publishes all of
	them; an aborted transaction publishes none, and the outside handler meets them as they were."
	| hits visits slots inside received |
	hits := ClassSideStateFixture hits.
	visits := ClassSideStateFixture visits.
	slots := TransactionRegionZeroMixed slots.
	TransactionRegionZeroMixed reset.
	inside := Transaction atomic: [
		ClassSideStateFixture hits: 5.
		ClassSideStateFixture visits: ClassSideStateFixture hits + 1.
		slots at: 1 put: ClassSideStateFixture visits + 1.
		Array
			with: ClassSideStateFixture hits
			with: ClassSideStateFixture visits
			with: (slots at: 1) ].
	self assert: #(5 6 7) asArray equals: inside.
	self assert: 5 equals: ClassSideStateFixture hits.
	self assert: 6 equals: ClassSideStateFixture visits.
	self assert: 7 equals: (slots at: 1).
	received := [ Transaction atomic: [
			ClassSideStateFixture hits: 50.
			ClassSideStateFixture visits: 60.
			slots at: 1 put: 70.
			Error signal: ClassSideStateFixture hits printString , ' ' ,
				ClassSideStateFixture visits printString , ' ' , (slots at: 1) printString ] ]
		on: Error do: [ :e | e messageText ].
	self assert: '50 60 70' equals: received.
	self assert: 5 equals: ClassSideStateFixture hits.
	self assert: 6 equals: ClassSideStateFixture visits.
	self assert: 7 equals: (slots at: 1).
	ClassSideStateFixture hits: hits.
	ClassSideStateFixture visits: visits.
	TransactionRegionZeroMixed reset
]

{ #category : #tests }
TransactionTest >> testAnotherProcessSeesNoRegionZeroWriteBeforeTheCommit [
	"ADR-019 D.4–D.5, D.7 (WS-T2.2; §3.4, §16.1): an attempt's writes to region 0 — a var class
	variable, a class-side var slot, a region-0 object's slot — wait in its redo buffer, so while
	it is held at #atomicBeforeCommit another process reads them as they were; the commit then
	publishes all three."
	| script var seen var holder |
	TransactionRegionZeroBindings reset.
	TransactionRegionZeroClassSide reset.
	TransactionRegionZeroMixed reset.
	script := ScheduleScript named: #uncommittedRegionZeroWrites.
	script checkpoint: #atomicBeforeCommit for: 'writer' occurrence: 1.
	script checkpoint: #looked.
	script order: #looked before: #atomicBeforeCommit.
	self runSchedule: script during: [
		holder := [
			Processor activeProcess name: 'writer'.
			Transaction atomic: [
				TransactionRegionZeroBindings at: 1 put: 8.
				TransactionRegionZeroClassSide at: 1 put: 9.
				TransactionRegionZeroMixed slots at: 1 put: 10 ].
			#done ] future.
		Checkpoint await: #atomicBeforeCommit.
		seen := Array
			with: (TransactionRegionZeroBindings at: 1)
			with: (TransactionRegionZeroClassSide at: 1)
			with: (TransactionRegionZeroMixed slots at: 1).
		Checkpoint reach: #looked.
		self assert: #done equals: holder value ].
	self assert: #(0 0 0) asArray equals: seen.
	self assert: 8 equals: (TransactionRegionZeroBindings at: 1).
	self assert: 9 equals: (TransactionRegionZeroClassSide at: 1).
	self assert: 10 equals: (TransactionRegionZeroMixed slots at: 1).
	TransactionRegionZeroBindings reset.
	TransactionRegionZeroClassSide reset.
	TransactionRegionZeroMixed reset
]

{ #category : #tests }
TransactionTest >> testARegionZeroConflictRetriesTheTransaction [
	"§16.5, ADR-019 B.6, D.5, D.7 (WS-T2.2): a transaction that read a var class variable and a
	class-side var slot fails its commit's validation when another process writes them while it
	is held at #atomicBeforeCommit, and retries from its start against the new values: the
	binding's own orec and the slot's stripe carry the conflict as a SharedStorage cell's orec
	does. No exception reaches the process; only the runtime's checkpoints show the retry."
	| script var answer var holder |
	TransactionRegionZeroBindings reset.
	TransactionRegionZeroClassSide reset.
	script := ScheduleScript named: #regionZeroConflictRetries.
	script checkpoint: #atomicBeforeCommit for: 'incrementer' occurrence: 1.
	script checkpoint: #conflictWritten.
	script order: #conflictWritten before: #atomicBeforeCommit.
	self runSchedule: script during: [
		holder := [
			Processor activeProcess name: 'incrementer'.
			[ Transaction atomic: [
				Checkpoint reach: #incrementing.
				TransactionRegionZeroBindings at: 1 put: (TransactionRegionZeroBindings at: 1) + 1.
				TransactionRegionZeroClassSide at: 1 put: (TransactionRegionZeroClassSide at: 1) + 1.
				(TransactionRegionZeroBindings at: 1) + (TransactionRegionZeroClassSide at: 1) ] ]
				on: Error do: [ :e | e return: #exception ] ] future.
		Checkpoint await: #atomicBeforeCommit.
		TransactionRegionZeroBindings at: 1 put: 10.
		TransactionRegionZeroClassSide at: 1 put: 20.
		Checkpoint reach: #conflictWritten.
		answer := holder value ].
	self assert: 32 equals: answer.
	self assert: 11 equals: (TransactionRegionZeroBindings at: 1).
	self assert: 21 equals: (TransactionRegionZeroClassSide at: 1).
	self assert: 2 equals: (self arrivalsAt: #incrementing).
	self assert: 1 equals: (self arrivalsAt: #atomicRetrying).
	TransactionRegionZeroBindings reset.
	TransactionRegionZeroClassSide reset
]

{ #category : #tests }
TransactionTest >> testSharedCellWritesCommitTogetherAndAnAbortPublishesNone [
	"ADR-019 D.3–D.5 (WS-T1.2): inside a transaction at:put: on a SharedReference is buffered for
	the commit — a read inside answers the attempt's own write — and the commit publishes every
	write; an aborted transaction publishes none, and the outside handler meets the cells as they
	were. A write through a read-only reference fails before effect inside as outside, crossing
	as an OwnershipError."
	| storage inside received |
	storage := SharedStorage size: 2 initial: 0.
	inside := Transaction atomic: [
		storage at: 1 put: 5.
		storage at: 2 put: (storage at: 1) + 1.
		Array with: (storage at: 1) with: (storage at: 2) ].
	self assert: #(5 6) asArray equals: inside.
	self assert: 5 equals: (storage at: 1).
	self assert: 6 equals: (storage at: 2).
	received := [ Transaction atomic: [
			storage at: 1 put: 50.
			storage at: 2 put: 60.
			Error signal: (storage at: 1) printString , ' ' , (storage at: 2) printString ] ]
		on: Error do: [ :e | e messageText ].
	self assert: '50 60' equals: received.
	self assert: 5 equals: (storage at: 1).
	self assert: 6 equals: (storage at: 2).
	self should: [ Transaction atomic: [ storage readOnly at: 1 put: 7 ] ] raise: OwnershipError.
	self assert: 5 equals: (storage at: 1)
]

{ #category : #tests }
TransactionTest >> testAnotherProcessSeesNoWriteBeforeTheCommit [
	"ADR-019 D.4–D.5 (WS-T1.2; §3.4, §16.1): an attempt's shared writes wait in its redo buffer, so
	while it is held at #atomicBeforeCommit another process reads the cells as they were; the
	commit then publishes both."
	| storage script var seen var holder |
	storage := SharedStorage size: 2 initial: 0.
	script := ScheduleScript named: #uncommittedWrites.
	script checkpoint: #atomicBeforeCommit for: 'writer' occurrence: 1.
	script checkpoint: #looked.
	script order: #looked before: #atomicBeforeCommit.
	self runSchedule: script during: [
		holder := [
			Processor activeProcess name: 'writer'.
			Transaction atomic: [ storage at: 1 put: 8. storage at: 2 put: 9 ].
			#done ] future.
		Checkpoint await: #atomicBeforeCommit.
		seen := Array with: (storage at: 1) with: (storage at: 2).
		Checkpoint reach: #looked.
		self assert: #done equals: holder value ].
	self assert: #(0 0) asArray equals: seen.
	self assert: 8 equals: (storage at: 1).
	self assert: 9 equals: (storage at: 2)
]

{ #category : #fixture }
TransactionTest >> faultOf: aBlock [
	"Evaluate aBlock and answer #ok, or the class name of the Error it signalled as a Symbol: how
	a refusal inside a transaction is recorded there, handled in scope, without crossing."
	^ [ aBlock value. #ok ] on: Error do: [ :e | e return: e class name asSymbol ]
]

{ #category : #fixture }
TransactionTest >> uniqueToken [
	"A word no earlier run wrote to the Transcript, which keeps the session's recent output."
	^ (Array new: 1) identityHash printString , '-' , self identityHash printString
]

{ #category : #fixture }
TransactionTest >> transcriptCountOf: aToken [
	"How many times the word aToken stands in the Transcript's recent output (writes this process
	sent before are in it: contents is a request the service answers after them). The count runs
	with Level 0's candidacy off (ADR-028, slice WS-L2.1's finding): under --level0=broad its
	walk over a long Transcript issues hundreds of attempts, whose arrivals at the Level 0
	checkpoints flood the session's checkpoint trace (4096 passes, the oldest dropped) and evict
	the test's own passes, which arrivalsAt: then misses."
	^ RuntimeDiagnostics withoutLevelZeroDo: [
		(Transcript contents substrings select: [ :each | each = aToken ]) size ]
]

{ #category : #tests }
TransactionTest >> testAWarningInsideStaysInside [
	"§18.1 as revised (F-34.3-229's mechanism; ADR-019 L.1, H.4): a Warning that no handler
	inside the transaction accepts ends its search at the boundary; its default action runs
	inside, signal answers nil and the transaction commits; the handler outside never runs, and
	the text reaches the Transcript at the commit. One a handler inside handles is handled there.
	In an aborted transaction the deferred text never appears."
	| token aborted var outside answer |
	token := self uniqueToken.
	aborted := self uniqueToken.
	outside := false.
	answer := [ Transaction atomic: [
			| unhandled handled |
			unhandled := Warning signal: 'stays ' , token.
			handled := [ Warning signal: 'handled' ] on: Warning do: [ :w | w resume: #resumed ].
			{ unhandled. handled. Transaction isActive } ] ]
		on: Warning do: [ :w | outside := true. w resume: #outside ].
	self assert: { nil. #resumed. true } equals: answer.
	self deny: outside.
	self assert: 1 equals: (self transcriptCountOf: token).
	[ Transaction atomic: [ Warning signal: 'aborted ' , aborted. 1 / 0 ] ] on: ZeroDivide do: [ :e | nil ].
	self assert: 0 equals: (self transcriptCountOf: aborted)
]

{ #category : #tests }
TransactionTest >> testANotificationInsideStaysInsideAndAForwardedOneCrosses [
	"§18.1 as revised (ADR-019 L.1): a Notification no handler inside accepts answers nil and the
	transaction commits, the handler outside never running; one an inner handler forwards with
	outer or pass crosses, aborting the transaction — an owned write and a var cell back
	at their entry values — and the handler outside receives a fresh Notification with the
	text, which cannot be resumed; unhandled outside, the forwarded one is the cause of a TransactionFailure (§18.2).
	One the inner handler signals again with signal is a new signal inside: it stays."
	| var cell owned outside var stayed answers |
	cell := 0.
	owned := Array with: #entry.
	outside := OrderedCollection new.
	stayed := [ Transaction atomic: [ cell := 1. Notification signal: 'stays' ] ]
		on: Notification do: [ :n | outside add: n messageText. n resume: #outside ].
	self assert: stayed isNil.
	self assert: 1 equals: cell.
	self assert: outside isEmpty.
	answers := { [ :n | n outer ]. [ :n | n pass ] } collect: [ :forward |
		cell := 0.
		[ Transaction atomic: [
				cell := 1.
				owned at: 1 put: #tentative.
				[ Notification signal: 'forwarded' ] on: Notification do: forward ] ]
			on: Notification
			do: [ :n | n return: { n class. n messageText. cell. owned at: 1.
				[ n resume: 5. #resumed ] on: TransactionBoundaryError do: [ :b | b return: #refused ] } ] ].
	answers do: [ :each |
		self assert: { Notification. 'forwarded'. 0. #entry. #refused } equals: each ].
	self assert: 'unhandled' equals: ([ Transaction atomic: [ [ Notification signal: 'unhandled' ] on: Notification do: [ :n | n pass ] ] ]
		on: TransactionFailure
		do: [ :e | e return: e cause messageText ]).
	stayed := [ Transaction atomic: [
			cell := 2.
			[ Notification signal: 'again' ] on: Notification do: [ :n | { n signal. #goesOn } ] ] ]
		on: Notification do: [ :n | n return: #outside ].
	self assert: { nil. #goesOn } equals: stayed.
	self assert: 2 equals: cell
]

{ #category : #tests }
TransactionTest >> testAFailedAssertionInsideIsStillATestFailure [
	"ADR-019 L.1: SUnit's TestFailure is neither a Warning nor a Notification, so a failed
	assertion inside a transaction crosses — through TestFailure's typed schema, as a fresh
	TestFailure with the text —, aborting the transaction: a failed assertion inside atomic: is
	still a test failure. The same for TestSkipped."
	| var cell failure skipped |
	cell := 0.
	failure := [ Transaction atomic: [ cell := 1. self assert: false description: 'inside' ]. #passed ]
		on: TestFailure do: [ :e | e return: e class -> e messageText ].
	self assert: TestFailure -> 'inside' equals: failure.
	self assert: 0 equals: cell.
	skipped := [ Transaction atomic: [ cell := 2. TestSkipped new signal: 'skipped inside' ]. #passed ]
		on: TestSkipped do: [ :e | e return: e class -> e messageText ].
	self assert: TestSkipped -> 'skipped inside' equals: skipped.
	self assert: 0 equals: cell
]

{ #category : #tests }
TransactionTest >> testAForwardedSchemalessNotificationCrossesAsATransactionFailure [
	"ADR-019 L.1, L.6 (§19.11.2, §19.11.7): a Notification subclass without an escape schema of its
	own that an inner handler forwards crosses descriptively, as a TransactionFailure tagged with
	its class name whose origin is #nonError — no handler of the original class receives it, an
	on: Error do: handler does —; unhandled, it ends the process (§18.2). Unforwarded, the subclass stays
	inside as every Notification does."
	| var original failure outcome |
	original := false.
	failure := [ [ Transaction atomic: [
				[ TransactionSchemalessNotificationFixture signal: 'schemaless' ]
					on: TransactionSchemalessNotificationFixture do: [ :n | n pass ] ] ]
			on: TransactionSchemalessNotificationFixture do: [ :n | original := true. n return: nil ] ]
		on: Error do: [ :e | e return: e ].
	self deny: original.
	self assert: TransactionFailure equals: failure class.
	self assert: #TransactionSchemalessNotificationFixture equals: failure tag.
	self assert: #nonError equals: failure origin.
	self assert: #descriptive equals: failure reason.
	outcome := [ Transaction atomic: [
		[ TransactionSchemalessNotificationFixture signal: 'unhandled' ]
			on: TransactionSchemalessNotificationFixture do: [ :n | n outer ] ] ] future awaitOutcome.
	self assert: #TransactionFailure equals: outcome failureDescription className.
	self assert: #(nil 7) asArray equals: (Transaction atomic: [ { TransactionSchemalessNotificationFixture signal: 'stays'. 7 } ])
]

{ #category : #fixture }
TransactionTest >> markTraceStart [
	"Pass a checkpoint named fresh for this run — an object ID in the name, never reused (§2.1)
	— and answer its name, from which arrivalsAt:since: counts: a composition that runs tests one
	after another in one image (TestRunner, as WS-P5.1's) clears no trace between them, as
	manytalk test does before every test (slice WS-K12's finding 2; slice WS-D9.2)."
	| marker |
	marker := ('traceStart' , (Array new: 1) objectId printString) asSymbol.
	Checkpoint reach: marker.
	^ marker
]

{ #category : #fixture }
TransactionTest >> arrivalsAt: aSymbol since: aMarker [
	"How many times the checkpoint aSymbol was passed after aMarker, a name markTraceStart
	answered, by any process."
	| trace start |
	trace := RuntimeDiagnostics checkpointTrace.
	start := trace indexOf: aMarker.
	self assert: start > 0 description: 'the trace kept no pass of ' , aMarker printString.
	^ (trace copyFrom: start + 1 to: trace size) count: [ :each | each == aSymbol ]
]

{ #category : #fixture }
TransactionTest >> arrivalsAt: aSymbol [
	"How many times the checkpoint aSymbol was passed since the test began, by any process: an
	arrival is recorded and never rolled back (ADR-019 B.8, P), so it counts what discarded
	attempts did too."
	^ RuntimeDiagnostics checkpointTrace count: [ :each | each == aSymbol ]
]

{ #category : #tests }
TransactionTest >> testAConflictRetriesTheTransaction [
	"§16.5, ADR-019 B.6, D.5 (WS-T1.2): a failed commit retries the attempt from its start,
	internally. A process increments a shared counter inside a transaction and is held at
	#atomicBeforeCommit; the test writes the counter meanwhile; released, the commit fails its
	validation, the attempt is rolled back — its owned write undone — and the block runs again
	from its start against the new value and commits. No exception reaches the process, inside
	the transaction or around it: only the runtime's checkpoints show the retry."
	| counter script var answer var holder |
	counter := SharedStorage size: 1 initial: 0.
	script := ScheduleScript named: #conflictRetries.
	script checkpoint: #atomicBeforeCommit for: 'incrementer' occurrence: 1.
	script checkpoint: #conflictWritten.
	script order: #conflictWritten before: #atomicBeforeCommit.
	script checkpoint: #atomicEntered for: 'incrementer' occurrence: 2.
	self runSchedule: script during: [
		holder := [ | owned |
			Processor activeProcess name: 'incrementer'.
			owned := Array with: 0.
			[ Transaction atomic: [
				owned at: 1 put: (owned at: 1) + 1.
				Checkpoint reach: #incrementing.
				counter at: 1 put: (counter at: 1) + 1.
				owned at: 1 ] ]
				on: Error do: [ :e | e return: #exception ] ] future.
		Checkpoint await: #atomicBeforeCommit.
		counter at: 1 put: 10.
		Checkpoint reach: #conflictWritten.
		answer := holder value ].
	self assert: 1 equals: answer.
	self assert: 11 equals: (counter at: 1).
	self assert: 2 equals: (self arrivalsAt: #incrementing).
	self assert: 1 equals: (self arrivalsAt: #atomicRetrying)
]

{ #category : #tests }
TransactionTest >> testARetryRunsNoCleanupOfTheDiscardedAttempt [
	"§16.5 ('It is not an application exception and does not itself run application ensure:
	blocks'), ADR-019 B.6 step 1, D.3 (WS-T1.2): an attempt reads a shared cell inside an
	ensure: and an ifCurtailed: block and is held there; the test writes the cell; released, the
	attempt reads it again, its read version cannot be extended and it retries at once — its
	frames dropped without either cleanup —; the second attempt completes both blocks normally,
	so ensure: runs once and ifCurtailed: never."
	| cell script var holder |
	cell := SharedStorage size: 1 initial: 0.
	script := ScheduleScript named: #retryDropsFrames.
	script checkpoint: #protectedRead for: 'retrier' occurrence: 1.
	script checkpoint: #cellWritten.
	script order: #cellWritten before: #protectedRead.
	self runSchedule: script during: [
		holder := [
			Processor activeProcess name: 'retrier'.
			Transaction atomic: [
				[ [ cell at: 1.
				    Checkpoint reach: #protectedRead.
				    cell at: 1 ]
					ensure: [ Checkpoint reach: #ensureRan ] ]
					ifCurtailed: [ Checkpoint reach: #curtailedRan ] ].
			#done ] future.
		Checkpoint await: #protectedRead.
		cell at: 1 put: 1.
		Checkpoint reach: #cellWritten.
		self assert: #done equals: holder value ].
	self assert: 2 equals: (self arrivalsAt: #protectedRead).
	self assert: 1 equals: (self arrivalsAt: #atomicRetrying).
	self assert: 1 equals: (self arrivalsAt: #ensureRan).
	self assert: 0 equals: (self arrivalsAt: #curtailedRan)
]

{ #category : #tests }
TransactionTest >> testCancellationAtTheRetryPointEndsTheTransaction [
	"ADR-019 B.6 step 3, P (WS-T1.2; §16.5, §8.7): the retry point is a cancellation point. A task's
	attempt writes owned state, reads a shared cell and is held; the test writes the cell, so the
	attempt's next read retries it, and the script holds it at #atomicRetrying, where the test
	cancels the task: the request is delivered there, at the entry state — the outer ensure:
	block, which runs below the boundary, finds the owned slot restored —, no further attempt
	begins and the task ends cancelled."
	| cell report script var task |
	cell := SharedStorage size: 1 initial: 0.
	report := SharedStorage size: 1 initial: nil.
	script := ScheduleScript named: #cancelAtRetryPoint.
	script checkpoint: #readOnce for: 'cancelled' occurrence: 1.
	script checkpoint: #cellWritten.
	script order: #cellWritten before: #readOnce.
	script checkpoint: #atomicRetrying for: 'cancelled' occurrence: 1.
	script checkpoint: #cancelRequested.
	script order: #cancelRequested before: #atomicRetrying.
	self runSchedule: script during: [
		task := Task execute: [ | owned |
			Processor activeProcess name: 'cancelled'.
			owned := Array with: #entry.
			[ Transaction atomic: [
				owned at: 1 put: #tentative.
				cell at: 1.
				Checkpoint reach: #readOnce.
				cell at: 1 ] ]
				ensure: [ report at: 1 put: (owned at: 1) ] ].
		Checkpoint await: #readOnce.
		cell at: 1 put: 1.
		Checkpoint reach: #cellWritten.
		Checkpoint await: #atomicRetrying.
		task cancel.
		Checkpoint reach: #cancelRequested.
		self assert: task observation awaitOutcome isCancelled ].
	self assert: #entry equals: (report at: 1).
	self assert: 1 equals: (self arrivalsAt: #atomicEntered).
	self assert: 1 equals: (self arrivalsAt: #readOnce)
]

{ #category : #tests }
TransactionTest >> testAConflictInACleanupOfACancelledAttemptKeepsTheCancellation [
	"§17.3 ('Retry does not erase independently delivered cancellation'), §16.7.2, ADR-019 B.6,
	B.7 (WS-T1.2): a cancellation delivered inside an attempt unwinds its in-scope cleanups; one
	of them reads a shared cell the test wrote after the attempt read it, so the read cannot be
	made consistent. The conflict does not retry the attempt, which would erase the delivered
	request: the attempt is rolled back and the cancellation goes on below the boundary, where the
	outer ensure: finds the entry state; no further attempt begins. The cleanup's checkpoint is
	named fresh per run, an object ID in the name: an arrival is kept for the session (ADR-011
	A.1), so a second run in one image would find a fixed name arrived (ADR-028 O.4 item 2); its
	arrivals are counted from the test's own start for the same reason (markTraceStart; slice
	WS-K12's finding 2)."
	| cell report task spinning start |
	start := self markTraceStart.
	cell := SharedStorage size: 1 initial: 0.
	spinning := ('spinning' , (Array new: 1) objectId printString) asSymbol.
	report := SharedStorage size: 1 initial: nil.
	task := Task execute: [ | owned |
		owned := Array with: #entry.
		[ Transaction atomic: [
			cell at: 1.
			owned at: 1 put: #tentative.
			[ Checkpoint reach: spinning.
			  [ true ] whileTrue: [ Processor yield ] ]
				ensure: [ cell at: 1 ] ] ]
			ensure: [ report at: 1 put: (owned at: 1) ] ].
	Checkpoint await: spinning.
	cell at: 1 put: 1.
	task cancel.
	self assert: task observation awaitOutcome isCancelled.
	self assert: #entry equals: (report at: 1).
	self assert: 1 equals: (self arrivalsAt: #atomicEntered since: start).
	self assert: 0 equals: (self arrivalsAt: #atomicRetrying since: start)
]

{ #category : #tests }
TransactionTest >> testAConflictInACleanupAfterANormalEndLeavesNoMask [
	<conforms: 'F-34.3-688'>
	"§8.4: the request is delivered once the attempt has been discarded, here before a new one begins.
	ADR-003's notes of slice WS-EN, §17.3: the cleanup of an ensure: whose receiver completed runs
	with the cancellation masked, inside an attempt as outside. A request recorded there stays
	pending; the test then writes the cell the attempt has read, the cleanup's next read retries the
	attempt, its frames dropped, and with them the mask: the retry point, a cancellation point,
	delivers the request. No further attempt begins and the outer ensure: runs its cleanup."
	| cell report task spinning start |
	start := self markTraceStart.
	cell := SharedStorage size: 1 initial: 0.
	report := SharedStorage size: 2 initial: nil.
	spinning := ('spinning' , (Array new: 1) objectId printString) asSymbol.
	task := Task execute: [
		[ Transaction atomic: [
			[ cell at: 1 ] ensure: [
				Checkpoint reach: spinning.
				[ (cell at: 1) = 0 ] whileTrue: [ Processor yield ].
				report at: 2 put: #cleanupEnded ] ] ]
			ensure: [ report at: 1 put: #outerRan ] ].
	Checkpoint await: spinning.
	task cancel.
	cell at: 1 put: 1.
	self assert: task observation awaitOutcome isCancelled.
	self assert: #outerRan equals: (report at: 1).
	self assert: (report at: 2) isNil.
	self assert: 1 equals: (self arrivalsAt: #atomicEntered since: start).
	self assert: 1 equals: (self arrivalsAt: #atomicRetrying since: start)
]

{ #category : #tests }
TransactionTest >> testACleanupAroundTheTransactionDefersTheCancellationBeyondTheRetry [
	<conforms: 'F-34.3-688'>
	"§8.4: the same request, but the whole transaction runs in a cleanup block. The discard of the
	attempt ends the attempt's own cleanup block and not the one around the transaction, so the
	request stays deferred: the new attempt commits, the enclosing cleanup block runs to its end, and
	the cancellation is delivered after it."
	| cell report task spinning start |
	start := self markTraceStart.
	cell := SharedStorage size: 1 initial: 0.
	report := SharedStorage size: 3 initial: nil.
	spinning := ('spinning' , (Array new: 1) objectId printString) asSymbol.
	task := Task execute: [
		[ #done ] ensure: [
			Transaction atomic: [
				[ cell at: 1 ] ensure: [
					Checkpoint reach: spinning.
					[ (cell at: 1) = 0 ] whileTrue: [ Processor yield ].
					report at: 1 put: #committed ] ].
			Processor yield.
			report at: 2 put: #cleanupEnded ].
		Processor yield.
		report at: 3 put: #wentOn ].
	Checkpoint await: spinning.
	task cancel.
	cell at: 1 put: 1.
	self assert: task observation awaitOutcome isCancelled.
	self assert: #committed equals: (report at: 1).
	self assert: #cleanupEnded equals: (report at: 2).
	self assert: (report at: 3) isNil.
	self assert: 2 equals: (self arrivalsAt: #atomicEntered since: start).
	self assert: 1 equals: (self arrivalsAt: #atomicRetrying since: start)
]

{ #category : #tests }
TransactionTest >> testEffectsWithoutATransactionalVariantAreRefused [
	"§16.6, §4.11.5, ADR-019 H.1-H.3 (WS-T1.3): inside a transaction the gate refuses, before
	effect and whatever the state, a primitive of every category without a transactional
	variant — a finished future's value and its state, a finished task's cancel, a clock read,
	a sleep, a future's creation, region creation, shared-storage creation, a structural resize,
	code modification and evaluation — with TransactionEffectError; handled inside, the refusals
	let the transaction commit. Diagnostics and the process's own state run. Since stage 6
	(ADR-020 H.1, H.7, R.3; slice WS-F4.1) a parallel collection is transaction-compatible and
	answers its results, while a transfer collection — its empty input included — stays refused,
	naming §11.9.6; so do task scopes, as ConformanceTransactionEffectTest shows (F-34.3-582).
	Afterwards nothing was done: the
	global is unbound, the Array keeps its size, the task is completed, the code-modification
	epoch unchanged."
	| done task array epoch refusals staged |
	done := [ 3 ] future.
	done value.
	task := Task execute: [ 4 ].
	task observation value.
	array := Array new: 2.
	epoch := RuntimeDiagnostics codeModificationEpoch.
	refusals := Transaction atomic: [
		{ self faultOf: [ done value ].
		  self faultOf: [ done state ].
		  self faultOf: [ task cancel ].
		  self faultOf: [ SystemClock monotonicMillis ].
		  self faultOf: [ SystemClock sleepMillis: 1 ].
		  self faultOf: [ [ 5 ] future ].
		  self faultOf: [ OwnedRegion create ].
		  self faultOf: [ SharedStorage size: 1 initial: 0 ].
		  self faultOf: [ array basicResize: 3 ].
		  self faultOf: [ Smalltalk at: #TransactionTestRefused put: 1 ].
		  self faultOf: [ Compiler evaluate: '3 + 4' ].
		  self faultOf: [ RuntimeDiagnostics ledgerCounts size ].
		  self faultOf: [ Processor activeProcess name ].
		  self faultOf: [ Processor yield ] } ].
	self
		assert: #(#TransactionEffectError #TransactionEffectError #TransactionEffectError #TransactionEffectError #TransactionEffectError #TransactionEffectError #TransactionEffectError #TransactionEffectError #TransactionEffectError #TransactionEffectError #TransactionEffectError #ok #ok #ok) asArray
		equals: refusals.
	staged := Transaction atomic: [
		{ [ #(1 2) parallelCollectTransfer: [ :x | x ] ] on: TransactionEffectError do: [ :e | e return: e messageText ].
		  [ #() parallelCollectTransfer: [ :x | x ] ] on: TransactionEffectError do: [ :e | e return: e messageText ].
		  #(1 2) parallelCollect: [ :x | x * 2 ] } ].
	self assert: ((staged at: 1) includesSubstring: 'parallelCollectTransfer:').
	self assert: ((staged at: 2) includesSubstring: 'parallelCollectTransfer:').
	self assert: #(2 4) asArray equals: (staged at: 3) asArray.
	self assert: #absent equals: (Smalltalk at: #TransactionTestRefused ifAbsent: [ #absent ]).
	self assert: 2 equals: array size.
	self assert: task observation isCompleted.
	self assert: 3 equals: done value.
	self assert: epoch equals: RuntimeDiagnostics codeModificationEpoch
]

{ #category : #tests }
TransactionTest >> testAnotherProcessIsNotObservedInsideATransaction [
	"ADR-019 H.1 (open question 10): another process's name, priority and termination are another
	execution's state, so inside a transaction they are refused before effect with
	TransactionEffectError; the active process's own are answered as outside, where another
	process's name is answered and its priority and termination are OwnershipError."
	| other inside |
	other := [ Processor activeProcess name: 'observed'. Processor activeProcess ] future value.
	self assert: 'observed' equals: other name.
	self assert: #OwnershipError equals: (self faultOf: [ other priority ]).
	self assert: #OwnershipError equals: (self faultOf: [ other isTerminated ]).
	inside := Transaction atomic: [
		{ self faultOf: [ other name ].
		  self faultOf: [ other priority ].
		  self faultOf: [ other isTerminated ].
		  Processor activeProcess isTerminated.
		  Processor activeProcess priority = Processor activeProcess priority } ].
	self
		assert: #(#TransactionEffectError #TransactionEffectError #TransactionEffectError false true) asArray
		equals: inside
]

{ #category : #tests }
TransactionTest >> testIsActiveInsideATransactionOnly [
	"ADR-019 B.1: Transaction isActive answers true inside a transaction — a nested atomic:'s
	block included, flattened into it —, false outside and in the afterCommit: blocks, which run
	after the commit."
	| var deferred answer |
	deferred := nil.
	self deny: Transaction isActive.
	answer := Transaction atomic: [
		Transaction afterCommit: [ deferred := Transaction isActive ].
		{ Transaction isActive. Transaction atomic: [ Transaction isActive ] } ].
	self assert: #(true true) asArray equals: answer.
	self assert: false equals: deferred.
	self deny: Transaction isActive
]

{ #category : #tests }
TransactionTest >> testAfterCommitRunsAfterTheCommitInRegistrationOrder [
	"ADR-019 H.4 (§30.3): the blocks registered inside a transaction run after the commit, in
	registration order and in the committing process, before atomic: answers — a nested atomic:'s
	registrations join the outer transaction's —, with the transaction's writes visible to them;
	afterCommit: answers nil inside. A transfer out of the transaction runs them before it
	completes. Outside a transaction a block runs at once; anything but a block of no argument
	is InvalidArgument."
	| var log var registered owned answer |
	log := OrderedCollection new.
	owned := Array with: #entry.
	answer := Transaction atomic: [
		owned at: 1 put: #committed.
		registered := Transaction afterCommit: [ log add: { #first. owned at: 1. Transaction isActive } ].
		Transaction atomic: [ Transaction afterCommit: [ log add: #nested ] ].
		Transaction afterCommit: [ log add: #last ].
		log add: #body.
		#answered ].
	self assert: #answered equals: answer.
	self assert: registered isNil.
	self assert: { #body. { #first. #committed. false }. #nested. #last } equals: log asArray.
	log := OrderedCollection new.
	self assert: #transferred equals: (self commitByReturnWithAfterCommit: log).
	self assert: #(#inside #deferred) asArray equals: log asArray.
	log := OrderedCollection new.
	self assert: nil equals: (Transaction afterCommit: [ log add: #atOnce ]).
	self assert: #(#atOnce) asArray equals: log asArray.
	self should: [ Transaction afterCommit: [ :x | x ] ] raise: InvalidArgument.
	self should: [ Transaction afterCommit: 3 ] raise: InvalidArgument.
	self should: [ Transaction atomic: [ Transaction afterCommit: 3 ] ] raise: InvalidArgument
]

{ #category : #fixture }
TransactionTest >> commitByReturnWithAfterCommit: aLog [
	"A transaction left by a non-local return to this activation, below its boundary, whose
	afterCommit: block runs between the commit and the return (ADR-019 B.5 steps 5-6)."
	Transaction atomic: [
		Transaction afterCommit: [ aLog add: #deferred ].
		aLog add: #inside.
		^ #transferred ].
	^ #fellThrough
]

{ #category : #tests }
TransactionTest >> testAfterCommitIsDroppedByAnAbortAndRunsOnceAcrossARetry [
	"ADR-019 H.4 (§30.3: no repetition): an aborted transaction runs none of its registrations; a
	retried one runs only the committing attempt's, once. The retry is forced by a script: the
	attempt registers, reads a shared cell twice and is held between the reads while the test
	writes the cell, so the second read cannot be made consistent (D.3)."
	| var log cell script var holder |
	log := OrderedCollection new.
	[ Transaction atomic: [ Transaction afterCommit: [ log add: #aborted ]. 1 / 0 ] ]
		on: ZeroDivide do: [ :e | nil ].
	self assert: log isEmpty.
	cell := SharedStorage size: 1 initial: 0.
	script := ScheduleScript named: #afterCommitAcrossRetry.
	script checkpoint: #registered for: 'registrar' occurrence: 1.
	script checkpoint: #cellWritten.
	script order: #cellWritten before: #registered.
	self runSchedule: script during: [
		holder := [ | runs |
			Processor activeProcess name: 'registrar'.
			runs := OrderedCollection new.
			Transaction atomic: [
				Transaction afterCommit: [ runs add: (cell at: 1) ].
				cell at: 1.
				Checkpoint reach: #registered.
				cell at: 1 ].
			runs asArray asReadOnlyCopy ] future.
		Checkpoint await: #registered.
		cell at: 1 put: 7.
		Checkpoint reach: #cellWritten.
		self assert: #(7) asArray equals: holder value ].
	self assert: 1 equals: (self arrivalsAt: #atomicRetrying)
]

{ #category : #tests }
TransactionTest >> testAfterCommitBlocksWaitAcrossAHoldAfterTheCommit [
	"ADR-019 B.5 steps 4-5, P (WS-T1.3): #atomicCommitted is arrived at after the commit and before
	the afterCommit: blocks: held there, the transaction's shared write is published while its
	block has not run; a collection meanwhile moves nothing it needs; released, the block runs
	once and atomic: answers."
	| cell log script var holder var published var early |
	cell := SharedStorage size: 1 initial: 0.
	log := SharedStorage size: 1 initial: 0.
	script := ScheduleScript named: #afterCommitAcrossAHold.
	script checkpoint: #atomicCommitted for: 'committer'.
	script checkpoint: #looked.
	script order: #looked before: #atomicCommitted.
	self runSchedule: script during: [
		holder := [
			Processor activeProcess name: 'committer'.
			Transaction atomic: [
				cell at: 1 put: 7.
				Transaction afterCommit: [ log at: 1 put: (log at: 1) + 1 ].
				#committed ] ] future.
		[ RuntimeDiagnostics processes anySatisfy: [ :each |
			(each at: 2) = 'committer' and: [ (each at: 5) == #checkpoint ] ] ] whileFalse: [ Processor yield ].
		RuntimeDiagnostics collectGarbage.
		published := cell at: 1.
		early := log at: 1.
		Checkpoint reach: #looked.
		self assert: #committed equals: holder value ].
	self assert: 7 equals: published.
	self assert: 0 equals: early.
	self assert: 1 equals: (log at: 1)
]

{ #category : #tests }
TransactionTest >> testAHoldAtTheInterceptionPrecedesTheInScopeUnwinding [
	"ADR-019 L.1, P (WS-T1.3): an exception crossing the boundary arrives at
	#atomicAbortIntercepted when the search meets the boundary, before the in-scope unwinding:
	held there, the attempt is live — RuntimeDiagnostics attempts lists it parked — and its
	ensure: block has not run; released, the cleanup runs, the transaction aborts and the handler
	outside receives the reconstruction. A Warning that stays inside arrives at none."
	| script var holder var cleanups var row |
	script := ScheduleScript named: #interception.
	script checkpoint: #atomicAbortIntercepted for: 'intercepted'.
	script checkpoint: #looked.
	script order: #looked before: #atomicAbortIntercepted.
	self runSchedule: script during: [
		Transaction atomic: [ Warning signal: 'stays' ].
		holder := [
			Processor activeProcess name: 'intercepted'.
			[ Transaction atomic: [ [ 1 / 0 ] ensure: [ Checkpoint reach: #cleanupRan ] ] ]
				on: ZeroDivide do: [ :e | e return: #caught ] ] future.
		[ RuntimeDiagnostics processes anySatisfy: [ :each |
			(each at: 2) = 'intercepted' and: [ (each at: 5) == #checkpoint ] ] ] whileFalse: [ Processor yield ].
		cleanups := self arrivalsAt: #cleanupRan.
		row := self parkedAttemptRowOf: 'intercepted'.
		Checkpoint reach: #looked.
		self assert: #caught equals: holder value ].
	self assert: 0 equals: cleanups.
	self assert: #parked equals: (row at: 4).
	self assert: 1 equals: (self arrivalsAt: #cleanupRan).
	self assert: 1 equals: (self arrivalsAt: #atomicAbortIntercepted)
]

{ #category : #tests }
TransactionTest >> testAnAfterCommitFailurePropagatesWithTheTransactionCommitted [
	"ADR-019 H.4 (§30.3: a failure is an ordinary exception after the commit): an Error signalled
	by an afterCommit: block propagates from the atomic: send to the handlers outside, the
	transaction committed — its writes stand, the failure is the original exception, not a
	reconstruction —, and the blocks registered after it do not run."
	| log var cell var signalled received |
	log := OrderedCollection new.
	cell := 0.
	received := [ Transaction atomic: [
			cell := 1.
			Transaction afterCommit: [ signalled := Error new messageText: 'after'. signalled signal ].
			Transaction afterCommit: [ log add: #notRun ].
			#body ] ] on: Error do: [ :e | e ].
	self assert: received == signalled.
	self assert: 1 equals: cell.
	self assert: log isEmpty
]

{ #category : #tests }
TransactionTest >> testTheTranscriptDefersToTheCommit [
	"ADR-019 H.4 (open question 8): inside a transaction the Transcript's writes — and flush — are
	deferred to the commit: while the transaction is held before its commit another process finds
	nothing of them, after the commit they are there once, although the transaction retried after
	writing (the discarded attempt's registration went with it), and an aborted transaction's
	never appear. The retry is forced as in testAfterCommitIsDroppedByAnAbortAndRunsOnceAcrossARetry."
	| token aborted cell script var seen var holder |
	token := self uniqueToken.
	aborted := self uniqueToken.
	[ Transaction atomic: [ Transcript show: aborted; cr; flush. 1 / 0 ] ] on: ZeroDivide do: [ :e | nil ].
	self assert: 0 equals: (self transcriptCountOf: aborted).
	cell := SharedStorage size: 1 initial: 0.
	script := ScheduleScript named: #transcriptAtTheCommit.
	script checkpoint: #wrote for: 'transcriber' occurrence: 1.
	script checkpoint: #cellWritten.
	script order: #cellWritten before: #wrote.
	script checkpoint: #atomicBeforeCommit for: 'transcriber' occurrence: 1.
	script checkpoint: #looked.
	script order: #looked before: #atomicBeforeCommit.
	self runSchedule: script during: [
		holder := [
			Processor activeProcess name: 'transcriber'.
			Transaction atomic: [
				cell at: 1.
				Transcript show: 'deferred '; show: token; cr; flush.
				Checkpoint reach: #wrote.
				cell at: 1 ].
			#done ] future.
		Checkpoint await: #wrote.
		cell at: 1 put: 1.
		Checkpoint reach: #cellWritten.
		Checkpoint await: #atomicBeforeCommit.
		seen := self transcriptCountOf: token.
		Checkpoint reach: #looked.
		self assert: #done equals: holder value ].
	self assert: 0 equals: seen.
	self assert: 1 equals: (self transcriptCountOf: token).
	self assert: 1 equals: (self arrivalsAt: #atomicRetrying)
]

{ #category : #tests }
TransactionTest >> testACodeChangeRetriesTheTransactionAtItsNextSend [
	"ADR-019 B.10 (§28.3, §16.3): another process replaces a method while a transaction that
	called it is held at a checkpoint; released, the transaction's next send — the checkpoint's
	own re-send, before any lookup — finds the code epoch changed and retries at once, so the
	discarded attempt never runs the new method beside the old one (it never arrives at the note
	of a mixed pair), and the attempt that commits ran the new code throughout. The hold is a
	script's, so that nothing but the code change retries the transaction (a polled shared flag
	would, D.3), and between the release and the note the attempt only sends — the classes it
	sends to kept in temporaries, its methods reading no global —, so that no other comparison
	(a read of a sealed global compares the epoch too) could retry it first."
	| script var holder |
	TransactionCodeChangeFixture install: #answerOld.
	script := ScheduleScript named: #codeChangeAtASend.
	script checkpoint: #probedOnce for: 'prober' occurrence: 1.
	script checkpoint: #codeChanged.
	script order: #codeChanged before: #probedOnce.
	[ self runSchedule: script during: [
		holder := [
			Processor activeProcess name: 'prober'.
			Transaction atomic: [ | fixture checkpoint first second |
				fixture := TransactionCodeChangeFixture.
				checkpoint := Checkpoint.
				first := fixture probe.
				checkpoint reach: #probedOnce.
				second := fixture probe.
				first == second ifFalse: [ checkpoint reach: #mixedPair ].
				first -> second ] ] future.
		Checkpoint await: #probedOnce.
		TransactionCodeChangeFixture install: #answerNew.
		Checkpoint reach: #codeChanged.
		self assert: #new -> #new equals: holder value ] ]
		ensure: [ TransactionCodeChangeFixture restore ].
	self assert: 0 equals: (self arrivalsAt: #mixedPair).
	self assert: 1 equals: (self arrivalsAt: #atomicRetrying)
]

{ #category : #tests }
TransactionTest >> testACodeChangeRetriesAnInlinedLoopAtItsBackwardJump [
	"ADR-019 B.10: a transaction spins in an inlined loop that never sends — a read of a var class
	variable and a backward jump —; another process changes code meanwhile. The loop's backward
	jump compares the code epoch and retries the transaction, whose next attempt arrives at the
	loop again; only then does the test release the loop. Without the comparison the first
	attempt would spin on and never arrive again. (The release may retry the second attempt too
	since WS-T2.2 tracks reads of var class variables, D.3: so at least one retry.)"
	| var holder |
	TransactionCodeChangeFixture released: false.
	[ holder := [ Transaction atomic: [ TransactionCodeChangeFixture spinUntilReleased ] ] future.
	  Checkpoint await: #spinning.
	  TransactionCodeChangeFixture install: #answerNew.
	  self waitForArrivals: 2 at: #spinning.
	  TransactionCodeChangeFixture released: true.
	  self assert: #released equals: holder value ]
		ensure: [
			TransactionCodeChangeFixture released: false.
			TransactionCodeChangeFixture restore ].
	self assert: (self arrivalsAt: #atomicRetrying) >= 1
]

{ #category : #tests }
TransactionTest >> testARedefinedConstantRetriesTheTransaction [
	<conforms: 'F-34.3-247'>
	"ADR-019 B.10 (§4.9.1, §28.3): Smalltalk at:put: rebinds a sealed global — code modification —
	while a transaction that read it is held at a checkpoint: released, the transaction retries
	and commits the new constant, read twice, never the old beside the new. The reader is compiled
	at run time, after the global is bound. (Which comparison retries it — the checkpoint's
	re-send here — the image cannot tell; mt-interp's executor tests pin the one at the read of
	the sealed binding.)"
	| reader script var holder |
	Smalltalk at: #TransactionTestConstant put: 1.
	reader := (Compiler evaluate: '[ Processor activeProcess name: ''constantReader''. Transaction atomic: [ | first | first := TransactionTestConstant. Checkpoint reach: #constantRead. first -> TransactionTestConstant ] ]') asSafeCallable.
	script := ScheduleScript named: #redefinedConstant.
	script checkpoint: #constantRead for: 'constantReader' occurrence: 1.
	script checkpoint: #rebound.
	script order: #rebound before: #constantRead.
	self runSchedule: script during: [
		holder := [ reader value ] future.
		Checkpoint await: #constantRead.
		Smalltalk at: #TransactionTestConstant put: 2.
		Checkpoint reach: #rebound.
		self assert: 2 -> 2 equals: holder value ].
	self assert: 1 equals: (self arrivalsAt: #atomicRetrying)
]

{ #category : #fixture }
TransactionTest >> waitForArrivals: anInteger at: aSymbol [
	"Yield until aSymbol has been passed anInteger times."
	1 to: 2000000 do: [ :i |
		(self arrivalsAt: aSymbol) >= anInteger ifTrue: [ ^ self ].
		Processor yield ].
	self fail: 'the checkpoint was never passed so often'
]

{ #category : #fixture }
TransactionTest >> attemptRowOf: aName [
	"The RuntimeDiagnostics attempts record of the process named aName, or nil."
	^ RuntimeDiagnostics attempts detect: [ :each | (each at: 2) = aName ] ifNone: [ nil ]
]

{ #category : #support }
TransactionTest >> parkedAttemptRowOf: aName [
	"The attempts record of the process named aName from the first look that shows it parked: a
	parked process may be awake for nothing during a look (ADR-011 B.2)."
	| var row |
	[ row := self attemptRowOf: aName.
		row notNil and: [ (row at: 4) == #parked ] ] whileFalse: [ Processor yield ].
	^ row
]

{ #category : #fixture }
TransactionTest >> isWaitingAtTheRetryPoint: aName [
	"Whether the process named aName is held at its retry point (RuntimeDiagnostics attempts)."
	^ (self attemptRowOf: aName)
		ifNil: [ false ]
		ifNotNil: [ :row | (row at: 4) == #retrying and: [ (row at: 5) == #checkpoint ] ]
]

{ #category : #tests }
TransactionTest >> testReReadsKeepOneReadSetEntryPerCell [
	"Slice WS-K71 (ADR-019 D.3 as amended; WS-K70's finding F1): a transaction that scans a
	SharedStorage of 65 or of 100 cells 200 times keeps one read-set entry per cell — the reads
	count of its own RuntimeDiagnostics attempts record, read inside the attempt after the first
	pass and after the last — however the cells fall into the read set's filter ways. Until WS-K71
	cells 1 and 65 shared a way in every storage, and a scan of 100 cells 1 000 times kept 72 028
	entries. The scans run in a process of their own, which names itself for its record and
	answers what it counted as a Symbol, a value that crosses back."
	| counts |
	counts := [
		| reads |
		Processor activeProcess name: 'k71scanner'.
		reads := [ (RuntimeDiagnostics attempts detect: [ :each | (each at: 2) = 'k71scanner' ]) at: 6 ].
		(#(65 100) collect: [ :cells |
			| storage |
			storage := SharedStorage size: cells initial: 1.
			Transaction atomic: [ | var sum first |
				sum := 0.
				1 to: cells do: [ :c | sum := sum + (storage at: c) ].
				first := reads value.
				2 to: 200 do: [ :pass | 1 to: cells do: [ :c | sum := sum + (storage at: c) ] ].
				{ sum. first. reads value } ] ]) printString asSymbol ] future value.
	self
		assert: { { 200 * 65. 65. 65 }. { 200 * 100. 100. 100 } } printString asSymbol
		equals: counts
]

{ #category : #tests }
TransactionTest >> testRuntimeDiagnosticsListsHeldAndRetryingAttempts [
	"ADR-019 N (§31): RuntimeDiagnostics attempts lists the live transactions oldest first, counts
	and pids only — one attempt held at a checkpoint inside its body, parked, with its log sizes,
	and one held at its retry point after a forced retry, retrying with one retry counted and no
	log —, and RuntimeDiagnostics processes marks both processes; once they commit neither is
	listed or marked."
	| cell other script var holder var retrier var rows var limited var marks held retrying |
	cell := SharedStorage size: 1 initial: 0.
	other := SharedStorage size: 1 initial: 0.
	script := ScheduleScript named: #attemptDiagnostics.
	script checkpoint: #heldInside for: 'held'.
	script checkpoint: #readOnce for: 'retrier' occurrence: 1.
	script checkpoint: #cellWritten.
	script order: #cellWritten before: #readOnce.
	script checkpoint: #atomicRetrying for: 'retrier' occurrence: 1.
	script checkpoint: #looked.
	script order: #looked before: #heldInside.
	script order: #looked before: #atomicRetrying.
	self runSchedule: script during: [
		holder := [ | owned |
			Processor activeProcess name: 'held'.
			owned := Array new: 2.
			Transaction atomic: [
				owned at: 1 put: 1; at: 2 put: 2.
				other at: 1 put: (cell at: 1) + 1.
				Checkpoint reach: #heldInside.
				#held ] ] future.
		[ RuntimeDiagnostics processes anySatisfy: [ :each |
			(each at: 2) = 'held' and: [ (each at: 5) == #checkpoint ] ] ] whileFalse: [ Processor yield ].
		retrier := [
			Processor activeProcess name: 'retrier'.
			Transaction atomic: [
				other at: 1.
				Checkpoint reach: #readOnce.
				other at: 1.
				#retried ] ] future.
		Checkpoint await: #readOnce.
		other at: 1 put: 5.
		Checkpoint reach: #cellWritten.
		[ self isWaitingAtTheRetryPoint: 'retrier' ] whileFalse: [ Processor yield ].
		"Each look is repeated until it shows both parked: a parked process may be awake for
		nothing during one (ADR-011 B.2)."
		[ rows := RuntimeDiagnostics attempts.
			(rows count: [ :each | (each at: 5) == #checkpoint ]) = 2 ] whileFalse: [ Processor yield ].
		[ limited := RuntimeDiagnostics attempts: 1.
			limited notEmpty and: [ ((limited at: 1) at: 2) = 'held' ] ] whileFalse: [ Processor yield ].
		[ marks := (RuntimeDiagnostics processes select: [ :each | (each at: 8) == true ])
				collect: [ :each | each at: 2 ].
			(marks includes: 'held') and: [ marks includes: 'retrier' ] ] whileFalse: [ Processor yield ].
		Checkpoint reach: #looked.
		self assert: #held equals: holder value.
		self assert: #retried equals: retrier value ].
	self assert: #('held' 'retrier') asArray equals: (rows collect: [ :each | each at: 2 ]) asArray.
	held := rows at: 1.
	retrying := rows at: 2.
	"Two reads: the cell, and the state of the grants over the storage it wrote (ADR-019)."
	self assert: { #parked. #checkpoint. 0. 2. 1. 2 } equals: { held at: 4. held at: 5. held at: 3. held at: 6. held at: 7. held at: 8 }.
	self assert: { #retrying. #checkpoint. 1. 0. 0. 0 } equals: { retrying at: 4. retrying at: 5. retrying at: 3. retrying at: 6. retrying at: 7. retrying at: 8 }.
	self assert: ((held at: 1) > 0 and: [ (retrying at: 1) > 0 ]).
	self assert: #('held') asArray equals: (limited collect: [ :each | each at: 2 ]) asArray.
	self assert: (marks includes: 'held').
	self assert: (marks includes: 'retrier').
	self assert: (RuntimeDiagnostics attempts noneSatisfy: [ :each | (each at: 2) = 'held' or: [ (each at: 2) = 'retrier' ] ]).
	self should: [ RuntimeDiagnostics attempts: 0 ] raise: InvalidArgument
]

{ #category : #tests }
TransactionTest >> testAnOlderExceptionKeepsItsSignalContextAcrossAnAbort [
	"ADR-019 C.11 (WS-T1.4; §17.4, §19.5): signalling an exception older than the transaction
	records its signal context through the attempt's mode — undo-logged before the store — so an
	abort restores the field: an exception signalled before keeps the context of that signal, one
	never signalled keeps nil, and neither is left on a discarded activation of the attempt. A
	commit keeps the signal context recorded inside."
	| signalled fresh before inside |
	signalled := Error new messageText: 'before'.
	[ signalled signal ] on: Error do: [ :e | e return: nil ].
	before := signalled signalContext.
	fresh := Error new messageText: 'never signalled'.
	inside := [ Transaction atomic: [
		[ signalled signal ] on: Error do: [ :e | e return: nil ].
		[ fresh signal ] on: Error do: [ :e | e return: nil ].
		Error signal: ((signalled signalContext ~~ before and: [ fresh signalContext notNil ])
			ifTrue: [ 'recorded inside' ]
			ifFalse: [ 'not recorded' ]) ] ]
		on: Error do: [ :e | e messageText ].
	self assert: 'recorded inside' equals: inside.
	self assert: before == signalled signalContext.
	self assert: fresh signalContext isNil.
	Transaction atomic: [ [ fresh signal ] on: Error do: [ :e | e return: nil ] ].
	self deny: fresh signalContext isNil
]

{ #category : #tests }
TransactionTest >> testAnOlderStringBuilderKeepsItsContentsAcrossAnAbort [
	"ADR-019 C.2, C.11 (WS-T1.4): the string builder's appends write its buffer in place through
	the attempt's mode — every byte's unit undo-logged first — and its counts through the barrier,
	so an abort restores a builder older than the transaction, buffer and counts alike, while a
	commit keeps what was appended."
	| builder |
	builder := StringBuilder new.
	builder nextPutAll: 'kept'.
	self abort: [ builder nextPutAll: ' and more'; nextPut: $! ].
	self assert: 'kept' equals: builder contents.
	builder nextPutAll: ' then'.
	self assert: 'kept then' equals: builder contents.
	Transaction atomic: [ builder nextPutAll: ' committed' ].
	self assert: 'kept then committed' equals: builder contents
]

{ #category : #tests }
TransactionTest >> testReflectiveReadsInsideSeeTheAttemptsWrites [
	"ADR-019 C.5, C.11 (WS-T1.4): instVarAt: and basicAt: run in the attempt's mode, as the
	bytecode reads do: inside a transaction they answer what the attempt wrote into an object older
	than it, and after an abort what was there before."
	| list array seen |
	list := OrderedCollection new.
	array := Array with: #before.
	seen := [ Transaction atomic: [
		list instVarAt: 1 put: #tentative.
		array basicAt: 1 put: #inside.
		Error signal: ({ list instVarAt: 1. array basicAt: 1 } = #(#tentative #inside) asArray) printString ] ]
		on: Error do: [ :e | e messageText ].
	self assert: 'true' equals: seen.
	self assert: #before equals: (array basicAt: 1).
	self deny: #tentative == (list instVarAt: 1)
]

{ #category : #tests }
TransactionTest >> testConstructionStorageOlderThanTheAttemptIsNotCompletedInside [
	"ADR-019 C.11 (WS-T1.4; §16.1, §1.9.1): completion rewrites the storage's header — COMPLETED,
	the semantic hash, the value tag — which no undo entry restores, so inside a transaction only
	construction storage the attempt allocated completes; older construction storage is refused
	before effect with TransactionEffectError and stays construction storage. A value constructed
	inside completes and is committed with the attempt."
	| storage refused built |
	storage := ReferenceFreeLinkFixture basicNew setPayload: #older next: nil.
	refused := [ Transaction atomic: [ storage complete ] ]
		on: TransactionEffectError do: [ :e | e messageText ].
	self assert: (refused includesSubstring: 'construction storage older').
	self deny: storage isCompleted.
	built := Transaction atomic: [ ReferenceFreeLinkFixture payload: #inside next: nil ].
	self assert: built isCompleted.
	self assert: #inside equals: built payload.
	storage complete.
	self assert: storage isCompleted
]

{ #category : #tests }
TransactionTest >> testRuntimeDiagnosticsCountsTheSessionsRetriesCommitsAndAborts [
	"Slice WS-E11 (ADR-019 N as amended; §31: attempts and retries, conflict metadata):
	RuntimeDiagnostics transactions counts the session's ends of transactions where the boundary
	decides them. A conflict forced as testAConflictRetriesTheTransaction forces it — the commit
	fails its validation — is one retry and one conflict, the transaction retried one commit; a
	cancellation delivered inside the attempt, which arrives at a checkpoint first, one abort by a
	cancellation. Other processes may end transactions meanwhile: the counts grow at least so,
	and their sums hold. The checkpoint tells that the attempt runs, and not RuntimeDiagnostics
	attempts, which leaves out a process a worker runs at that moment: a task that only yields is
	hardly ever listed. Its name is fresh per run, since an arrival is kept for the session
	(ADR-011 A.1)."
	| before counter script var answer var holder spinning task after |
	before := RuntimeDiagnostics transactions.
	counter := SharedStorage size: 1 initial: 0.
	script := ScheduleScript named: #countedConflictRetries.
	script checkpoint: #atomicBeforeCommit for: 'countedIncrementer' occurrence: 1.
	script checkpoint: #countedConflictWritten.
	script order: #countedConflictWritten before: #atomicBeforeCommit.
	self runSchedule: script during: [
		holder := [
			Processor activeProcess name: 'countedIncrementer'.
			Transaction atomic: [ counter at: 1 put: (counter at: 1) + 1 ] ] future.
		Checkpoint await: #atomicBeforeCommit.
		counter at: 1 put: 10.
		Checkpoint reach: #countedConflictWritten.
		answer := holder value ].
	self assert: 11 equals: answer.
	spinning := ('countedSpinning' , (Array new: 1) objectId printString) asSymbol.
	task := Task execute: [
		Transaction atomic: [
			Checkpoint reach: spinning.
			[ true ] whileTrue: [ Processor yield ] ] ].
	Checkpoint await: spinning.
	task cancel.
	self assert: task awaitOutcome isCancelled.
	after := RuntimeDiagnostics transactions.
	self assert: (after at: 1) >= ((before at: 1) + 1).
	self assert: (after at: 2) >= ((before at: 2) + 1).
	self assert: (after at: 3) >= ((before at: 3) + 1).
	self assert: (after at: 7) >= ((before at: 7) + 1).
	self assert: (after at: 2) equals: (after at: 3) + (after at: 4).
	self assert: (after at: 5) equals: (after at: 6) + (after at: 7) + (after at: 8)
]
