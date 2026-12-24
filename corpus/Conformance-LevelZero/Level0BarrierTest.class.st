"The barriers of restricted Level 0 (spec §22.3–22.6, §25.4, §2.5, §8.3, §13.1; ADR-022 E.1,
F.6, K.3), one test per row of E.1's table: an operation of the continuation that resolves every
live attempt of its process first, in issue order, and only then proceeds. Each of rows 1 to 12 and
15 runs a class-side body in a task named for its role (Level0Case >> run:as:): between its two
notes it issues a pure send whose result it does not observe and then performs the row's
operation. The test asserts that the region's passes show the attempt resolved (#level0Issued
before #level0Resolving, accepted or dropped) and, where the operation passes a checkpoint of its
own, that the resolution came before it — #childAccepted (row 1), the body's own note (row 4),
#atomicEntered (row 6), #sharedWriteBeforeAcceptance (row 10) —, and that the operation's answer is
the reference execution's. Row 13 holds an attempt in flight while its process is cancelled (the
drop, the rewind, the delivery: C.8), row 14 resolves at an actor turn's end (#actorTurnEnded,
the turn running under its actor's name). These are the stage-7 gate's checks beside the matrix
(K.3), no rows. Written by WS-D8.1 as skeletons with their assertions sketched; each skips until
WS-L1.1 has merged (the barriers' enforcement points, E.1), row 13 until WS-L1.2 too (a hold on a
helper's checkpoint), and WS-D8.2 completes them. Since slice WS-K21 row 10's order under
--level0=broad is read after the region's first issue (Level0Case >> passesAfterTheIssueIn:).
Since slice WS-L1a row 9 is also run with a ZeroDivide that its handler resumes, ZeroDivide being
resumable now (ANSI's <ZeroDivide>): a resumable signal is a barrier as any signal (§25.4). It is run
under an answer plan too, whose entry counts once for each signal (§19.12.4; ADR-041 E)."
Class {
	#name : #Level0BarrierTest,
	#superclass : #Level0Case,
	#category : 'Conformance-LevelZero'
}

{ #category : #bodies }
Level0BarrierTest class >> spawningAs: aRole [
	"Row 1, independent spawning (§22.3)."
	| ending sum future |
	ending := self begin: aRole.
	sum := Level0Fixture sumTo: 1000.
	future := [ 2 ] future.
	self end: ending.
	^ sum + future value
]

{ #category : #bodies }
Level0BarrierTest class >> observationAs: aRole [
	"Row 2, a future's observation (§22.4): the future exists before the send."
	| ending future sum answer |
	future := [ 2 ] future.
	ending := self begin: aRole.
	sum := Level0Fixture sumTo: 1000.
	answer := future value.
	self end: ending.
	^ sum + answer
]

{ #category : #bodies }
Level0BarrierTest class >> processControlAs: aRole [
	"Row 3, process control (§22.4): a yield."
	| ending sum |
	ending := self begin: aRole.
	sum := Level0Fixture sumTo: 1000.
	Processor yield.
	self end: ending.
	^ sum
]

{ #category : #bodies }
Level0BarrierTest class >> synchronisationAs: aRole [
	"Row 4, synchronisation (§22.4): a checkpoint, the body's own note #barrier04Sync."
	| ending sum |
	ending := self begin: aRole.
	sum := Level0Fixture sumTo: 1000.
	Checkpoint reach: #barrier04Sync.
	self end: ending.
	^ sum
]

{ #category : #bodies }
Level0BarrierTest class >> authorityAs: aRole [
	"Row 5, an authority operation (§22.4, §4.15.6): a region created."
	| ending sum region |
	ending := self begin: aRole.
	sum := Level0Fixture sumTo: 1000.
	region := OwnedRegion create.
	self end: ending.
	^ region isNil ifTrue: [ 0 ] ifFalse: [ sum ]
]

{ #category : #bodies }
Level0BarrierTest class >> transactionEntryAs: aRole [
	"Row 6, transaction entry (§22.5: outer transaction entry is a hard boundary)."
	| ending sum answer |
	ending := self begin: aRole.
	sum := Level0Fixture sumTo: 1000.
	answer := Transaction atomic: [ 6 ].
	self end: ending.
	^ sum + answer
]

{ #category : #bodies }
Level0BarrierTest class >> irrevocableEffectAs: aRole [
	"Row 7, an irrevocable effect (§22.6, §30.4): the monotonic clock, an External primitive."
	| ending sum millis |
	ending := self begin: aRole.
	sum := Level0Fixture sumTo: 1000.
	millis := SystemClock monotonicMillis.
	self end: ending.
	^ millis >= 0 ifTrue: [ sum ] ifFalse: [ 0 ]
]

{ #category : #bodies }
Level0BarrierTest class >> reflectiveModificationAs: aRole [
	"Row 8, reflective modification (§25.4, §28.1): a reflective store into an ordinary object."
	| ending fixture sum |
	fixture := Level0Fixture datum: 0.
	ending := self begin: aRole.
	sum := Level0Fixture sumTo: 1000.
	fixture instVarAt: 1 put: 8.
	self end: ending.
	^ sum + fixture datum
]

{ #category : #bodies }
Level0BarrierTest class >> signalAs: aRole [
	"Row 9, a signal (§25.4): handled in the issuing frame, after the resolution."
	| ending sum answer |
	ending := self begin: aRole.
	sum := Level0Fixture sumTo: 1000.
	answer := [ ZeroDivide new signal: 'row 9' ] on: ZeroDivide do: [ :e | e return: 9 ].
	self end: ending.
	^ sum + answer
]

{ #category : #bodies }
Level0BarrierTest class >> resumedSignalAs: aRole [
	"Row 9 with a resumable signal (§25.4; slice WS-L1a): a division by zero whose handler resumes
	it with 9, the value of the division."
	| ending sum answer |
	ending := self begin: aRole.
	sum := Level0Fixture sumTo: 1000.
	answer := [ 1 / 0 ] on: ZeroDivide do: [ :e | e resume: 9 ].
	self end: ending.
	^ sum + answer
]

{ #category : #bodies }
Level0BarrierTest class >> quotients: anInteger [
	"What so many candidate sends come to that each divide by zero, under a restart #use."
	^ ((1 to: anInteger) collect: [ :i |
		[ | sum |
			sum := Level0Kernels quotientsTo: 1000 by: 0.
			sum + i ]
				withRestart: #use
				offering: { #sum -> #scalar }
				do: [ :sum | sum ] ]) asReadOnlyCopy
]

{ #category : #bodies }
Level0BarrierTest class >> managedStoreAs: aRole [
	"Row 10, a managed store (C.7's soundness): a shared cell written, the cell made before the
	send (its creation is an authority operation, row 5)."
	| ending cell sum |
	cell := SharedStorage size: 1 initial: 0.
	ending := self begin: aRole.
	sum := Level0Fixture sumTo: 1000.
	cell at: 1 put: 10.
	self end: ending.
	^ sum + (cell at: 1)
]

{ #category : #bodies }
Level0BarrierTest class >> blockCaptureAs: aRole [
	"Row 11, a block's capture of a deferred binding (§25.2): the block of a collect:."
	| ending sum answer |
	ending := self begin: aRole.
	sum := Level0Fixture sumTo: 1000.
	answer := #(1 2) collect: [ :each | each + sum ].
	self end: ending.
	^ answer asReadOnlyCopy
]

{ #category : #bodies }
Level0BarrierTest class >> diagnosticsAs: aRole [
	"Row 12, diagnostics (§21.6, §31): RuntimeDiagnostics processes, in the issuing process."
	| ending sum rows |
	ending := self begin: aRole.
	sum := Level0Fixture sumTo: 1000.
	rows := RuntimeDiagnostics processes.
	self end: ending.
	^ rows isEmpty ifTrue: [ 0 ] ifFalse: [ sum ]
]

{ #category : #bodies }
Level0BarrierTest class >> heldAttemptAs: aRole [
	"Row 13's issuing process: named for its role, it issues a pure send whose result its block
	returns — the block's return observes it and waits on the attempt the script holds — inside an
	ensure: established before the send, which notes #barrier13Unwinds as the cancellation unwinds
	it."
	self named: aRole.
	^ [ Level0Fixture sumTo: 1000 ] ensure: [ Level0Case note: #barrier13Unwinds ]
]

{ #category : #bodies }
Level0BarrierTest class >> idReservationAs: aRole [
	"Row 15, ID reservation (§2.5): an object's numeric ID observed, the object made before the
	send."
	| ending fixture sum id |
	fixture := Level0Fixture datum: 0.
	ending := self begin: aRole.
	sum := Level0Fixture sumTo: 1000.
	id := fixture objectId.
	self end: ending.
	^ id > 0 ifTrue: [ sum ] ifFalse: [ 0 ]
]

{ #category : #running }
Level0BarrierTest >> passesOfBody: aSelector as: aRole answering: anObject [
	"Run the body aSelector as aRole, assert that it answered anObject and that its region issued an
	attempt and resolved it, and answer the region's passes."
	| answer passes |
	self requireLevelZero.
	self forgetPredictions.
	answer := self run: aSelector as: aRole.
	self assert: anObject equals: answer.
	passes := self passesOf: aRole.
	self assertResolvedIn: passes.
	^ passes
]

{ #category : #tests }
Level0BarrierTest >> testSpawningResolvesFirst [
	"E.1 row 1, independent spawning (§22.3; ADR-022 E.1): childCreate resolves the live attempt
	before the child is accepted — #level0Resolving before #childAccepted."
	self
		assert: #level0Resolving
		before: #childAccepted
		in: (self passesOfBody: #spawningAs: as: 'barrier01' answering: 500502)
]

{ #category : #tests }
Level0BarrierTest >> testAFuturesObservationResolvesFirst [
	"E.1 row 2, a future's observation (§22.4)."
	self passesOfBody: #observationAs: as: 'barrier02' answering: 500502
]

{ #category : #tests }
Level0BarrierTest >> testProcessControlResolvesFirst [
	"E.1 row 3, process control (§22.4, §25.4): Processor yield."
	self passesOfBody: #processControlAs: as: 'barrier03' answering: 500500
]

{ #category : #tests }
Level0BarrierTest >> testSynchronisationResolvesFirst [
	"E.1 row 4, synchronisation (§22.4): Checkpoint reach: resolves before it arrives —
	#level0Resolving before the body's note #barrier04Sync."
	self
		assert: #level0Resolving
		before: #barrier04Sync
		in: (self passesOfBody: #synchronisationAs: as: 'barrier04' answering: 500500)
]

{ #category : #tests }
Level0BarrierTest >> testAnAuthorityOperationResolvesFirst [
	"E.1 row 5, ownership and authority operations (§22.4, §4.15.6): a region's creation; the
	quiescence handshake it runs reaches the helpers, which hold no cache to flush."
	self passesOfBody: #authorityAs: as: 'barrier05' answering: 500500
]

{ #category : #tests }
Level0BarrierTest >> testTransactionEntryResolvesFirst [
	"E.1 row 6, transaction entry (§22.5): Transaction atomic: resolves before the attempt begins —
	#level0Resolving before #atomicEntered — and its InAttempt mode issues nothing (C.9)."
	self
		assert: #level0Resolving
		before: #atomicEntered
		in: (self passesOfBody: #transactionEntryAs: as: 'barrier06' answering: 500506)
]

{ #category : #tests }
Level0BarrierTest >> testAnIrrevocableEffectResolvesFirst [
	"E.1 row 7, irrevocable effects (§22.6, §30.4): an External primitive, the monotonic clock."
	self passesOfBody: #irrevocableEffectAs: as: 'barrier07' answering: 500500
]

{ #category : #tests }
Level0BarrierTest >> testReflectiveModificationResolvesFirst [
	"E.1 row 8, reflective control and modification (§25.4, §28.1, §28.3): instVarAt:put:."
	self passesOfBody: #reflectiveModificationAs: as: 'barrier08' answering: 500508
]

{ #category : #tests }
Level0BarrierTest >> testASignalResolvesFirst [
	"E.1 row 9, signals (§25.4): no handler runs while an attempt of the frame lives; the signal
	resolves first and the issuing frame's handler answers 9."
	self passesOfBody: #signalAs: as: 'barrier09' answering: 500509
]

{ #category : #tests }
Level0BarrierTest >> testAResumedSignalResolvesFirst [
	"E.1 row 9 with a resumable signal (§25.4; slice WS-L1a): a ZeroDivide, resumable since the
	slice, resolves the attempt first as any signal does, and its handler's resume: 9 is the
	division's value."
	self passesOfBody: #resumedSignalAs: as: 'barrier09r' answering: 500509
]

{ #category : #tests }
Level0BarrierTest >> testAnAnsweredSignalIsCountedOnce [
	"E.1 row 9 under an answer plan (§19.12.4: 'A plan entry it applies remains provisional with the
	candidate'; §19.12.6). A candidate that signals is dropped and its send executed again, so the entry
	applies at the signal's logical position and once for each: two applications answer two signals, and
	a third one leaves the process."
	| plan before after |
	self requireLevelZero.
	self forgetPredictions.
	plan := AnswerPlan on: ZeroDivide choose: #use with: #(7) times: 2.
	before := RuntimeDiagnostics levelZero.
	self
		assert: #(7 7) asArray
		equals: ([ Level0BarrierTest quotients: 2 ] futureAnswering: plan) value asArray.
	after := RuntimeDiagnostics levelZero.
	self assert: (self delta: #attempts from: before to: after) >= 1.
	self
		assert: #ZeroDivide
		equals: ([ Level0BarrierTest quotients: 3 ] futureAnswering: plan) awaitOutcome
			failureDescription className
]

{ #category : #tests }
Level0BarrierTest >> testAManagedStoreResolvesFirst [
	"E.1 row 10, managed stores (C.7's soundness): a shared cell's write resolves before its
	acceptance — #level0Resolving before #sharedWriteBeforeAcceptance. Under --level0=broad
	(ADR-028 C.2, I.1; slice WS-L2.1) the write is no barrier: it is buffered in the chain's
	segment — #sharedWriteBeforeAcceptance before the resolution, looked for after the region's
	first issue, where an abandoned slot from before the region may pass #level0Resolving first
	(Level0Case >> passesAfterTheIssueIn:, ADR-022 C.7, C.8; slice WS-K21) — and published at the
	segment's release after the attempt's acceptance, #level0Accepted before #level0Published."
	| passes |
	passes := self passesOfBody: #managedStoreAs: as: 'barrier10' answering: 500510.
	RuntimeDiagnostics levelZeroMode = #broad
		ifTrue: [
			self
				assert: #sharedWriteBeforeAcceptance
				before: #level0Resolving
				in: (self passesAfterTheIssueIn: passes).
			self assert: #level0Accepted before: #level0Published in: passes ]
		ifFalse: [ self assert: #level0Resolving before: #sharedWriteBeforeAcceptance in: passes ]
]

{ #category : #tests }
Level0BarrierTest >> testABlocksCaptureResolvesFirst [
	"E.1 row 11, a block's capture of a deferred binding (§25.2): the collect:'s block resolves
	the binding before it exists."
	self passesOfBody: #blockCaptureAs: as: 'barrier11' answering: #(500501 500502) asArray
]

{ #category : #tests }
Level0BarrierTest >> testDiagnosticsResolveFirst [
	"E.1 row 12, diagnostics (§21.6, §31): a Diagnostics primitive resolves first in the issuing
	process (a watcher process sees live attempts, N.3)."
	self passesOfBody: #diagnosticsAs: as: 'barrier12' answering: 500500
]

{ #category : #tests }
Level0BarrierTest >> testACancellationDropsTheLiveAttemptsAndRewindsFirst [
	| before script var outcome after |
	"E.1 row 13, cancellation delivery (§8.3; ADR-022 C.8): the task barrier13 waits on an attempt
	held at #level0Completed when the test process cancels it. Accepting the request, the task
	marks the attempt dropped (#level0Dropped), rewinds its frame to the send (#level0Rewound) and
	delivers the cancellation at the send's safepoint, whose unwind runs only the ensure: block
	established before the send (#barrier13Unwinds, ordered after the rewind; the same process
	arrives at all three). The hold is released only after the cancellation (#cancelled13), so the
	attempt never publishes; the task's outcome is cancelled and the counters count a drop by
	cancellation. The test cancels once the attempt is held (Checkpoint await: #level0Completed)
	and the task waits on it: under the parallel executor the task may wait while a helper still
	runs the attempt, which a cancellation then stops before it completes (C.8) — slice WS-L1.2's
	adjustment of the skeleton."
	self requireLevelZero.
	self forgetPredictions.
	before := RuntimeDiagnostics levelZero.
	script := ScheduleScript named: #cancellationDropsAndRewinds.
	script checkpoint: #level0Completed for: 'barrier13' occurrence: 1.
	script checkpoint: #cancelled13.
	script order: #cancelled13 before: #level0Completed.
	script checkpoint: #level0Dropped for: 'barrier13' occurrence: 1.
	script checkpoint: #level0Rewound for: 'barrier13' occurrence: 1.
	script checkpoint: #barrier13Unwinds.
	script order: #level0Dropped before: #level0Rewound.
	script order: #level0Rewound before: #barrier13Unwinds.
	self runSchedule: script during: [
		| task |
		task := Task execute: [ Level0BarrierTest heldAttemptAs: 'barrier13' ].
		Checkpoint await: #level0Completed.
		self waitUntil: [ self isProcessNamed: 'barrier13' waitingOn: #level0 ].
		task cancel.
		Checkpoint reach: #cancelled13.
		outcome := task awaitOutcome ].
	after := RuntimeDiagnostics levelZero.
	self assert: outcome isCancelled.
	self assert: 1 equals: (self arrivalsAt: #barrier13Unwinds).
	self assert: (self delta: #droppedByCancellation from: before to: after) >= 1.
	self assert: (self delta: #rewinds from: before to: after) >= 1
]

{ #category : #tests }
Level0BarrierTest >> testATurnsEndResolvesItsAttemptsFirst [
	| control script var answer |
	"E.1 row 14, turn end (§13.1, §14.1; ADR-022 H.4): an actor's turn — running under its actor's
	name, barrier14 — issues a pure send and answers without observing its result; the turn's end
	resolves the attempt first (#level0Resolving before the turn's #actorTurnEnded, ordered so, the
	same process arriving at both: a turn ending with its attempt live would hold for ever). An
	earlier request lets the init turn end before the script is installed."
	self requireLevelZero.
	self forgetPredictions.
	control := Actor spawn: Level0Fixture with: (ActorSpec named: 'barrier14').
	(control reference request: #yourself) value.
	script := ScheduleScript named: #turnEndResolvesFirst.
	script checkpoint: #level0Resolving for: 'barrier14' occurrence: 1.
	script checkpoint: #actorTurnEnded for: 'barrier14' occurrence: 1.
	script order: #level0Resolving before: #actorTurnEnded.
	[ self runSchedule: script during: [
		answer := (control reference request: #sum: with: 1000) value ] ]
		ensure: [ control close ].
	self assert: nil equals: answer
]

{ #category : #tests }
Level0BarrierTest >> testAnIdReservationResolvesFirst [
	"E.1 row 15, ID reservation (§2.5): objectId resolves first in the continuation — a reservation
	a prefix made would be repeated by a rewind, and §2.5 forbids abandoned reservations — and is a
	guard inside an attempt."
	self passesOfBody: #idReservationAs: as: 'barrier15' answering: 500500
]
