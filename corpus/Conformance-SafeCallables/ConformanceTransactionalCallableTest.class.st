"The safe-callable rows of stage 5 (spec §6.9.10, §16.6, §19.4–19.5; ADR-019 C.8, H.1, L.3, Q.1):
a shareable callable reaching no effect a transaction forbids (F-34.3-154), a callable built in
a retried or an aborted attempt discarded with it (F-34.3-155, the retry scripted: order
callableAcrossRetry) and a failure carrying a callable of the aborted attempt delivered
descriptively, while one built before survives (F-34.3-156). The scripted task's body is a
class-side method; it reports through a SharedStorage log written after its transaction and
through checkpoint arrivals, which no rollback removes. Written by WS-D5 in round 1:
F-34.3-154 runs since WS-T1.3 (the effect gate); F-34.3-155's abort leg runs since WS-T1.1 and
its retry since WS-T1.2 (with WS-T2.1's TL2), whose attempt writes back the cell it read so that
its commit validates the read (ADR-019 D.5), and F-34.3-156 since WS-X1.1."
Class {
	#name : #ConformanceTransactionalCallableTest,
	#superclass : #TestCase,
	#category : 'Conformance-SafeCallables'
}

{ #category : #faults }
ConformanceTransactionalCallableTest class >> faultOf: aBlock [
	"Evaluate aBlock and answer #ok, or the class name of the Error it signalled as a Symbol."
	^ [ aBlock value. #ok ]
		on: Error
		do: [ :e | e return: e class name asSymbol ]
]

{ #category : #tasks }
ConformanceTransactionalCallableTest class >> buildCallableReading: aCell log: aLog [
	"F-34.3-155's task (role attempt155): an attempt reads aCell and writes it back — a
	read-modify-write, so that its commit validates the read: a read-only attempt commits at its
	read version without validation, serialized before a later commit, and would not retry
	(ADR-019 D.5) —, builds a safe callable whose template holds the value read, notes what the
	callable answers and keeps it in an outer cell; after the transaction the task logs what the
	kept callable answers."
	| var kept |
	Processor activeProcess name: 'attempt155'.
	Transaction atomic: [
		| seen callable |
		seen := aCell at: 1.
		aCell at: 1 put: seen.
		callable := [ seen ] asSafeCallable.
		Checkpoint reach: ('snapshot155Of' , callable value printString) asSymbol.
		kept := callable ].
	aLog at: 1 put: kept value.
	^ #committed
]

{ #category : #notes }
ConformanceTransactionalCallableTest >> notesBeginningWith: aString [
	"The passed checkpoint names that begin with aString, in pass order."
	^ (RuntimeDiagnostics checkpointTrace select: [ :each | each beginsWith: aString ]) asArray
]

{ #category : #tests }
ConformanceTransactionalCallableTest >> testAShareableCallableReachesNoForbiddenEffect [
	<conforms: 'F-34.3-154'>
	| clock spawner shared inside |
	"§34.3 'callable shareability not bypassing transaction-effect restrictions' (§6.9.10: 'An
	operation forbidden in a transaction remains forbidden when reached through a safe callable';
	§6.9.8, §16.6; ADR-019 C.8, H.1): a safe callable whose body reads the clock is shareable —
	stored in shared storage, a future invokes it — and works outside a transaction; invoked
	inside Transaction atomic:, the clock read in its body signals TransactionEffectError before
	effect, as the same read does without the callable, because the gate is per primitive. A
	callable that spawns a task is refused the same way, and both work again afterwards."
	clock := [ SystemClock monotonicMillis ] asSafeCallable.
	spawner := [ (Task execute: [ 3 ]) observation value ] asSafeCallable.
	shared := SharedStorage size: 2 initial: nil.
	shared at: 1 put: clock.
	shared at: 2 put: spawner.
	self assert: (clock value isKindOf: Integer).
	self assert: ([ (shared at: 1) value ] future value isKindOf: Integer).
	self assert: 3 equals: spawner value.
	inside := Transaction atomic: [
		{ ConformanceTransactionalCallableTest faultOf: [ clock value ].
		  ConformanceTransactionalCallableTest faultOf: [ spawner value ].
		  ConformanceTransactionalCallableTest faultOf: [ SystemClock monotonicMillis ] } ].
	self
		assert: { #TransactionEffectError. #TransactionEffectError. #TransactionEffectError }
		equals: inside.
	self assert: (clock value isKindOf: Integer).
	self assert: 3 equals: spawner value
]

{ #category : #tests }
ConformanceTransactionalCallableTest >> testACallableBuiltInARetriedAttemptIsDiscarded [
	<conforms: 'F-34.3-155'>
	<conforms: 'F-34.3-627'>
	| cell log script var task |
	"§34.3 'transactional construction being discarded on retry or abort', order callableAcrossRetry
	(§6.9.10: 'snapshot reads participate in the transaction's valid view; the newly created handle
	is a tentative identity allocation; retry discards the handle and its template'; ADR-019 C.8):
	a task's attempt reads a shared cell (1) and writes it back, builds a safe callable whose
	template holds the value read and keeps it in an outer cell; held at #atomicBeforeCommit (its
	first arrival),
	the test commits a transaction writing 2 into the cell; the attempt's commit fails validation
	and it retries — the script's declared second #atomicEntered —: the second attempt reads 2
	and builds a new callable, which the transaction commits. The first callable answered 1
	inside its attempt and is gone; the committed one answers 2."
	cell := SharedStorage size: 1 initial: 1.
	log := SharedStorage size: 1 initial: nil.
	script := ScheduleScript named: #callableAcrossRetry.
	script checkpoint: #atomicBeforeCommit for: 'attempt155' occurrence: 1.
	script checkpoint: #conflictCommitted155.
	script order: #conflictCommitted155 before: #atomicBeforeCommit.
	script checkpoint: #atomicEntered for: 'attempt155' occurrence: 2.
	self runSchedule: script during: [
		task := Task execute: [ ConformanceTransactionalCallableTest buildCallableReading: cell log: log ].
		Checkpoint await: #atomicBeforeCommit.
		Transaction atomic: [ cell at: 1 put: 2 ].
		Checkpoint reach: #conflictCommitted155.
		self assert: #committed equals: task observation value ].
	self assert: { #snapshot155Of1. #snapshot155Of2 } equals: (self notesBeginningWith: 'snapshot155Of').
	self assert: 2 equals: (log at: 1)
]

{ #category : #tests }
ConformanceTransactionalCallableTest >> testACallableBuiltInAnAbortedAttemptIsDiscarded [
	<conforms: 'F-34.3-155'>
	| var kept seen |
	"§34.3 'transactional construction being discarded on retry or abort', the abort leg (§6.9.10;
	ADR-019 C.8, C.3): a safe callable built inside a transaction that then aborts, and kept in an
	outer cell, is discarded with the attempt — after the abort the cell is nil again and no
	handle remains —, though the attempt itself invoked it: its answer is the abort's message."
	kept := nil.
	seen := [ Transaction atomic: [
			| callable |
			callable := [ 41 + 1 ] asSafeCallable.
			kept := callable.
			Error signal: callable value printString ] ]
		on: Error
		do: [ :e | e return: e messageText ].
	self assert: '42' equals: seen.
	self assert: kept isNil
]

{ #category : #tests }
ConformanceTransactionalCallableTest >> testAFailureCarryingACallableOfTheAbortedAttemptIsDescriptive [
	<conforms: 'F-34.3-156'>
	| failure before caught |
	"§34.3 'failure export rejecting a callable handle allocated in the aborted scope' (§6.9.10:
	'an aborted handle cannot survive through failure export merely because its template would
	otherwise be shareable'; §19.5; ADR-019 L.3, C.8): a ConformanceCallableFailure carrying, as
	its #survivingReference payload, a safe callable built inside the attempt crosses as a
	descriptive TransactionFailure tagged with its class — the handle leaves with the attempt,
	shareable template or not —; one carrying a callable built before the transaction is
	reconstructed typed with that same callable, which still answers (§6.9.10: 'A safe callable
	created before transaction entry may be preserved across an abort')."
	failure := [ Transaction atomic: [
			(ConformanceCallableFailure new setCallable: [ 3 ] asSafeCallable; yourself) signal ] ]
		on: TransactionFailure
		do: [ :e | e return: e ].
	self assert: failure isDescriptive.
	self assert: #ConformanceCallableFailure equals: failure tag.
	before := [ 4 ] asSafeCallable.
	caught := [ Transaction atomic: [
			(ConformanceCallableFailure new setCallable: before; yourself) signal ] ]
		on: ConformanceCallableFailure
		do: [ :e | e return: e ].
	self assert: ConformanceCallableFailure equals: caught class.
	self assert: caught callable == before.
	self assert: 4 equals: caught callable value
]

{ #category : #tests }
ConformanceTransactionalCallableTest >> testASharedEnvironmentLivesAndDiesWithItsTemplate [
	<conforms: 'F-34.3-155'>
	| base var kept var seen committed before |
	"Slice WS-K91 (ADR-011 D.1's amendment; §6.9.10, ADR-019 C.11): a callable over immutable
	bindings gets its one shared environment as it is built, in the same allocation as its
	template — inside an attempt in the attempt's chunks. Built in an attempt that commits, it is
	kept with the callable and answers after the commit and a collection; built in one that
	aborts after invoking it, it leaves with the handle; built before, it is invoked inside
	attempts that abort and commit and answers after them. (testACallableBuiltInARetriedAttemptIsDiscarded's
	callable, over the binding seen, is one too: the retried attempt's leaves with its attempt,
	the committed one's answers 2.)"
	base := 40.
	committed := Transaction atomic: [ | two | two := 2. [ :x | x + base + two ] asSafeCallable ].
	RuntimeDiagnostics collectGarbage.
	self assert: 43 equals: (committed value: 1).
	kept := nil.
	seen := [ Transaction atomic: [
			| three callable |
			three := 3.
			callable := [ :x | x + base + three ] asSafeCallable.
			kept := callable.
			Error signal: (callable value: 1) printString ] ]
		on: Error
		do: [ :e | e return: e messageText ].
	self assert: '44' equals: seen.
	self assert: kept isNil.
	before := [ :x | x + base ] asSafeCallable.
	seen := [ Transaction atomic: [ Error signal: (before value: 5) printString ] ]
		on: Error
		do: [ :e | e return: e messageText ].
	self assert: '45' equals: seen.
	self assert: 46 equals: (Transaction atomic: [ before value: 6 ]).
	RuntimeDiagnostics collectGarbage.
	self assert: 47 equals: (before value: 7).
	self assert: 43 equals: (committed value: 1)
]
