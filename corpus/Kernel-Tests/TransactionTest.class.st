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
resume the frame after what it did; and round 1's staged limitation, refused before effect with
TransactionEffectError: region-0 writes (var class variables, class-side var slots; WS-T2.2),
whose reads stay plain. Slice WS-T1.2 adds SharedStorage cells through TL2 (writes buffered for
the commit, which publishes them together; none published by an abort, none visible to another
process before the commit; ADR-019 D.3-D.5) and the internal retry (B.6): retries forced by
scripts — a commit that fails its validation after the test wrote a cell the attempt read, a
read that cannot be made consistent —, the discarded attempt's frames dropped without their
ensure: and ifCurtailed: blocks, cancellation delivered at the retry point, and a conflict met
by a cleanup of a cancelled attempt, which keeps the cancellation. The retry's backoff and the
age a retried attempt keeps are runtime state no Smalltalk protocol shows before
RuntimeDiagnostics attempts (WS-T1.3): mt-interp's executor tests check them
(crates/mt-interp/tests/transactions.rs). Code changes dooming attempts, the effect gate,
isActive, afterCommit: and the boundary's treatment of a Warning or Notification (WS-T1.3) are
not built yet; their tests here skip, naming the slice. Assertions run after the transaction,
not inside it: a failed assertion is a TestFailure, which in round 1 ends its search at the
boundary."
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
	self assert: #(#one nil 3) equals: array.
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
	self assert: #(#a #b) equals: array.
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
	self assert: #(#outer #inner #after) equals: trace asArray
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
TransactionTest >> testAHandlersReturnBelowTheBoundaryCommits [
	"ADR-019 B.5: a transaction entered in a handler block commits when the exception it handles
	returns from the handler below the boundary."
	| var cell answer |
	cell := 0.
	answer := [ 1 / 0 ] on: ZeroDivide do: [ :e |
		Transaction atomic: [ cell := cell + 1. e return: #returned ] ].
	self assert: #returned equals: answer.
	self assert: 1 equals: cell
]

{ #category : #tests }
TransactionTest >> testAHandlersRetryBelowTheBoundaryCommits [
	"ADR-019 B.5: retry of an exception whose handler lies below the boundary is a transfer out of
	the transaction: it commits, then the protected block runs again."
	| var runs var cell answer |
	runs := 0.
	cell := 0.
	answer := [ runs := runs + 1. runs = 1 ifTrue: [ 1 / 0 ]. #second ]
		on: ZeroDivide do: [ :e | Transaction atomic: [ cell := cell + 10. e retry ] ].
	self assert: #second equals: answer.
	self assert: 2 equals: runs.
	self assert: 10 equals: cell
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
TransactionTest >> testAnErrorEscapingAnInScopeCleanupCrossesInstead [
	"ADR-019 B.7 (§8.7's last paragraph): an Error signalled by an in-scope cleanup while the
	first one unwinds reaches the boundary and crosses as the transaction's failure."
	| var cell received |
	cell := 0.
	received := [ Transaction atomic: [
			[ cell := 1. 1 / 0 ] ensure: [ Error signal: 'from the cleanup' ] ] ]
		on: Error do: [ :e | e ].
	self assert: Error equals: received class.
	self assert: 'from the cleanup' equals: received messageText.
	self assert: 0 equals: cell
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
TransactionTest >> testProcessLocalStateNameAndBindingsAreRestored [
	"§17.3, ADR-019 C.4 (F-34.3-014's checkpoint): what the attempt stores into process-local
	state, binds dynamically or names the process is replaced by the entry checkpoint at the
	rollback; a commit keeps the current values."
	| local binding name |
	local := ProcessLocal default: #entry.
	binding := DynamicBinding default: #unbound.
	name := Processor activeProcess name.
	self abort: [
		local value: #tentative.
		binding privateBind: #bound.
		Processor activeProcess name: 'renamed inside' ].
	self assert: #entry equals: local value.
	self deny: binding isBound.
	self assert: name equals: Processor activeProcess name.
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
	any lease): the lender finds the slot at its entry value once the fork's minimal VmFault is
	delivered."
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
	self assert: failure isMinimal.
	self assert: #vmFault equals: failure reason.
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
TransactionTest >> testRegionZeroWritesAreRefusedBeforeEffectInRoundOne [
	"ADR-019 R ('Region 0 until T2.2'): inside a transaction a write to a var class variable or a
	class-side var slot is refused before effect with TransactionEffectError naming WS-T2.2; reads
	stay plain loads. Outside, the same writes work."
	| hits visits var refused |
	hits := ClassSideStateFixture hits.
	visits := ClassSideStateFixture visits.
	refused := [ Transaction atomic: [ ClassSideStateFixture hits: #inside ] ]
		on: TransactionEffectError do: [ :e | e messageText ].
	self assert: (refused includesSubstring: 'WS-T2.2').
	self assert: hits equals: ClassSideStateFixture hits.
	refused := [ Transaction atomic: [ ClassSideStateFixture visits: #inside ] ]
		on: TransactionEffectError do: [ :e | e messageText ].
	self assert: (refused includesSubstring: 'WS-T2.2').
	self assert: visits equals: ClassSideStateFixture visits.
	self assert: hits equals: (Transaction atomic: [ ClassSideStateFixture hits ])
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
	self assert: #(5 6) equals: inside.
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
	self assert: #(0 0) equals: seen.
	self assert: 8 equals: (storage at: 1).
	self assert: 9 equals: (storage at: 2)
]

{ #category : #tests }
TransactionTest >> testAWarningInsideStaysInside [
	"§18.1 as revised (F-34.3-229): a Warning that no handler inside accepts stays inside."
	self skip: 'needs WS-T1.3 (ADR-019 L.1: the boundary''s treatment of Warning and Notification, with the Transcript''s deferral)'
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
	outer ensure: finds the entry state; no further attempt begins."
	| cell report task |
	cell := SharedStorage size: 1 initial: 0.
	report := SharedStorage size: 1 initial: nil.
	task := Task execute: [ | owned |
		owned := Array with: #entry.
		[ Transaction atomic: [
			cell at: 1.
			owned at: 1 put: #tentative.
			[ Checkpoint reach: #spinning.
			  [ true ] whileTrue: [ Processor yield ] ]
				ensure: [ cell at: 1 ] ] ]
			ensure: [ report at: 1 put: (owned at: 1) ] ].
	Checkpoint await: #spinning.
	cell at: 1 put: 1.
	task cancel.
	self assert: task observation awaitOutcome isCancelled.
	self assert: #entry equals: (report at: 1).
	self assert: 1 equals: (self arrivalsAt: #atomicEntered).
	self assert: 0 equals: (self arrivalsAt: #atomicRetrying)
]

{ #category : #tests }
TransactionTest >> testEffectsWithoutATransactionalVariantAreRefused [
	"§16.6, ADR-019 H.1: refused before effect, whatever the state."
	self skip: 'needs WS-T1.3 (ADR-019 H.1: the effect gate)'
]
