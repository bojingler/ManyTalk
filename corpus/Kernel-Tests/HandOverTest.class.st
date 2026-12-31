"The cross-worker visibility tests of ADR-015 §6 (M2 slice 2, ADR-011 A.2): owned data is
written plainly — relaxed single-word stores, no fence — by one process and read after a
synchronizing hand-over, possibly on another worker, and every word and byte is checked.
H1: the process itself is handed over; it parks on a future another worker settles (the wake
goes through the scheduler's queues, from which any worker may take it) and yields (any idle
worker may steal it). H2: a collection
round led by another worker moves an owner's objects while the owner is parked at a safepoint.
H4: a transfer unit built by a producer task is claimed by the recipient. H6 through H1: values
completed by a child arrive whole. Under the reference executor the hand-overs are sequential
and these are plain functional checks; under the parallel executor (manytalk test --parallel,
the 1000-seed soak of docs/maintain/conformance.md) they cross workers. H5 (M3): successive turns of an
actor, fresh processes on any worker, hand its behaviour's words over through the actor's lock
(HandOverActorFixture). H3 (borrows) waits for stage 4. H1 with a transaction's chunks (M5,
ADR-019 B.8): a process inside a transaction is preempted and yields round after round — any
worker may resume it — while another process's transaction aborts beside it; its attempt is
detached whenever its run ends and attached wherever it resumes, so it keeps allocating into its
own chunks and commits them whole. The patterns live on the class side so that spawned blocks
and actor turns reach them without capturing the test case, which is process-owned."
Class {
	#name : #HandOverTest,
	#superclass : #TestCase,
	#category : 'Kernel-Tests'
}

{ #category : #patterns }
HandOverTest class >> fill: anArray round: round [
	"Writes the pattern of round into anArray: SmallIntegers in every slot but the last, and a
	fresh ByteBuffer with a pattern of its own in the last. Answers anArray."
	anArray at: anArray size put: (self filledBytes: 256 round: round).
	1 to: anArray size - 1 do: [ :i | anArray at: i put: i * 7919 + round ].
	^ anArray
]

{ #category : #patterns }
HandOverTest class >> filledBytes: size round: round [
	"A fresh ByteBuffer of size bytes holding the byte pattern of round."
	| bytes |
	bytes := ByteBuffer new: size.
	1 to: size do: [ :i | bytes at: i put: (i * 31 + round) \\ 256 ].
	^ bytes
]

{ #category : #patterns }
HandOverTest class >> filled: size round: round [
	"A fresh Array of size slots holding the pattern of round."
	^ self fill: (Array new: size) round: round
]

{ #category : #patterns }
HandOverTest class >> mismatchesIn: anArray round: round [
	"How many words and bytes of anArray differ from what fill:round: wrote."
	| bytes |
	bytes := anArray at: anArray size.
	^ ((1 to: anArray size - 1) count: [ :i | (anArray at: i) ~= (i * 7919 + round) ])
		+ ((1 to: bytes size) count: [ :i | (bytes at: i) ~= ((i * 31 + round) \\ 256) ])
]

{ #category : #fixture }
HandOverTest >> ownerCheckingUntil: phase [
	"A future that fills an Array of its own, sets the phase cell to 1 and checks the Array until
	the cell becomes 2, answering every mismatch it saw. The method argument is an immutable
	binding, so the block captures the SharedStorage reference by value."
	^ [ | words seen |
		words := HandOverTest filled: 512 round: 17.
		seen := Array with: 0.
		phase at: 1 put: 1.
		[ (phase at: 1) = 1 ] whileTrue: [
			seen at: 1 put: (seen at: 1) + (HandOverTest mismatchesIn: words round: 17) ].
		(seen at: 1) + (HandOverTest mismatchesIn: words round: 17) ] future
]

{ #category : #tests }
HandOverTest >> testActorTurnsHandOverTheBehaviour [
	"H5 (ADR-017 C): an actor's behaviour owns an Array — 511 SmallIntegers and a ByteBuffer —
	that each of forty turns checks against the previous turn's pattern and refills; the turns
	are fresh processes any worker may run, and only the actor's lock at the dequeue and the turn
	end orders them (ADR-015 §2). Every word and byte the turns saw must match."
	| actor |
	actor := (Actor spawn: HandOverActorFixture with: (ActorSpec build: [ :spec | spec arguments: 512 ])) reference.
	1 to: 40 do: [ :i | actor send: #nextRound ].
	self assert: 40 equals: (actor request: #round) value.
	self assert: 0 equals: (actor request: #mismatches) value
]

{ #category : #tests }
HandOverTest >> testAnAttemptKeepsAllocatingIntoItsOwnChunksAcrossWorkers [
	"H1 with chunks (ADR-019 B.8): this process fills twenty Arrays — 63 SmallIntegers and a
	ByteBuffer each — inside a transaction, yielding after each, while a future's transaction
	allocates as much, yielding too, and aborts. Preempted or yielding, either one may be resumed on
	another worker; each allocates into its own attempt's chunks wherever it runs. The aborted
	attempt's chunks are discarded, a collection runs, and every word and byte of the committed
	Arrays is checked."
	| aborter committed |
	aborter := [ [ Transaction atomic: [ | junk |
			junk := OrderedCollection new.
			1 to: 20 do: [ :round |
				junk add: (HandOverTest filled: 64 round: round + 100).
				Processor yield ].
			1 / 0 ] ] on: ZeroDivide do: [ :e | #aborted ] ] future.
	committed := Transaction atomic: [ | kept |
		kept := OrderedCollection new.
		1 to: 20 do: [ :round |
			kept add: (HandOverTest filled: 64 round: round).
			Processor yield ].
		kept ].
	self assert: #aborted equals: aborter value.
	RuntimeDiagnostics collectGarbage.
	self assert: 20 equals: committed size.
	1 to: 20 do: [ :round |
		self assert: (HandOverTest mismatchesIn: (committed at: round) round: round) equals: 0 ]
]

{ #category : #tests }
HandOverTest >> testClaimedUnitArrivesWhole [
	"H4: a producer task builds a transfer unit — 511 SmallIntegers and a ByteBuffer — and
	publishes it into escrow; this process, the recipient, claims it and checks every word and
	byte (§4.18–4.19)."
	1 to: 5 do: [ :round |
		| endpoint producer root |
		endpoint := TransferReceiver new.
		producer := (Task
			execute: [ TransferResult build: [ HandOverTest filled: 512 round: 23 ] ]
			transferTo: endpoint) observation.
		root := endpoint claim.
		self assert: (HandOverTest mismatchesIn: root round: 23) equals: 0.
		self assert: producer awaitOutcome isSucceeded ]
]

{ #category : #tests }
HandOverTest >> testOwnedWordsSurviveCollectionsLedElsewhere [
	"H2: an owner future fills its Array and keeps checking it while this process leads five
	stop-the-world collections; the owner is parked at a safepoint while its objects move, and
	reports every mismatch it saw (§29)."
	| phase owner |
	phase := SharedStorage size: 1 initial: 0.
	owner := self ownerCheckingUntil: phase.
	[ (phase at: 1) = 0 ] whileTrue: [ Processor yield ].
	1 to: 5 do: [ :i | RuntimeDiagnostics collectGarbage ].
	phase at: 1 put: 2.
	self assert: owner value equals: 0
]

{ #category : #tests }
HandOverTest >> testOwnedWordsSurviveMigration [
	"H1: the process writes its own Array and ByteBuffer, parks on a future another worker
	settles, yields, and then checks every word and byte; twenty rounds, a new pattern each."
	| words |
	words := Array new: 512.
	1 to: 20 do: [ :round |
		HandOverTest fill: words round: round.
		self assert: [ 3 + 4 ] future value equals: 7.
		Processor yield.
		self assert: (HandOverTest mismatchesIn: words round: round) equals: 0 ]
]

{ #category : #tests }
HandOverTest >> testPublishedValueArrivesWhole [
	"H6 through H1: values completed by a child — a LargePositiveInteger and a 4096-byte
	ByteArray — arrive whole; their bytes are compared with the observer's own computation (§1.3).
	assert: rather than assert:equals:, whose failure text would print both values every time."
	1 to: 5 do: [ :round |
		self assert: [ 60 factorial ] future value = 60 factorial.
		self assert: [ (HandOverTest filledBytes: 4096 round: 29) asByteArray ] future value
			= (HandOverTest filledBytes: 4096 round: 29) asByteArray ]
]
