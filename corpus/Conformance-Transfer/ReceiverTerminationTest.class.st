"What the end of a receiving process means for the producers of its unclaimed transfer results (spec
§4.20.2, §4.20.4; Companion §1.5; ADR-041 K): the endpoints are abandoned, and the cancellation of
every producer that is still at work is requested, as an explicit abandon requests it. That holds
however the process ends — it returns, fails or is cancelled —, and whatever the producer does — it
is parked, yields, computes, or joins a child of its own. The producer of a claimed result is not
asked for anything.

The scripted orders of one endpoint are ConformanceTransferTest's: a producer whose cleanup block runs
after the termination (F-34.3-031), one inside its publication and one that has published
(F-34.3-011). The receiver that an actor's turn creates, and requests in transfer mode whose sender
has ended, are ActorMailboxTest's.

The receiving process is a Task or a future, so that it can end inside a test. What runs in a child
stands on the class side, since a test case crosses no boundary, and reports through SharedStorage
cells. The outcomes of the producers are read from their observations."
Class {
	#name : #ReceiverTerminationTest,
	#superclass : #TestCase,
	#category : 'Conformance-Transfer'
}

{ #category : #producers }
ReceiverTerminationTest class >> produce: aKind started: aStorage at: anIndex [
	"A producer that reports its start and then never ends by itself: #parked at a checkpoint nobody
	reaches, #yielding, #computing without a yield, or #joining a child that is parked so."
	aStorage at: anIndex put: #started.
	aKind == #parked ifTrue: [ Checkpoint await: #neverArrivesInReceiverTerminationTest ].
	aKind == #yielding ifTrue: [ [ true ] whileTrue: [ Processor yield ] ].
	aKind == #computing ifTrue: [
		| var n |
		n := 0.
		[ true ] whileTrue: [ n := n + 1 \\ 1000 ] ].
	aKind == #joining ifTrue: [
		TaskScope run: [ :scope |
			scope fork: [ Checkpoint await: #neverArrivesInReceiverTerminationTest ].
			scope join ] ].
	^ TransferResult build: [ Array new: 1 ]
]

{ #category : #producers }
ReceiverTerminationTest class >> startProducers: kinds into: aStorage started: started [
	"What a receiving process does first: for each of kinds a receiver of its own, noted in the odd
	cells of aStorage, and its producer, whose observation goes into the even ones. Answers once all
	of them are at work."
	1 to: kinds size do: [ :i |
		| receiver kind |
		kind := kinds at: i.
		receiver := TransferReceiver new.
		aStorage at: 2 * i - 1 put: receiver.
		aStorage at: 2 * i put: (Task
			execute: [ ReceiverTerminationTest produce: kind started: started at: i ]
			transferTo: receiver) observation ].
	1 to: kinds size do: [ :i |
		[ (started at: i) == #started ] whileFalse: [ Processor yield ] ]
]

{ #category : #support }
ReceiverTerminationTest >> assertAbandonedAndCancelled: aStorage count: anInteger [
	"Every receiver of aStorage is abandoned, and every producer ends cancelled."
	1 to: anInteger do: [ :i |
		self assert: #abandoned equals: (aStorage at: 2 * i - 1) state.
		self assert: (aStorage at: 2 * i) awaitOutcome isCancelled ]
]

{ #category : #tests }
ReceiverTerminationTest >> testAProducerIsCancelledWhateverItDoes [
	"§4.20.4 'It has the effects of explicit abandonment': the request reaches a producer that is
	parked, one that yields, one that computes without a yield and one that joins a child, whose
	child it cancels in turn (§8.6)."
	| kinds cells started recipient |
	kinds := #(#parked #yielding #computing #joining).
	cells := SharedStorage size: 8 initial: nil.
	started := SharedStorage size: 4 initial: nil.
	recipient := [
		ReceiverTerminationTest startProducers: kinds into: cells started: started.
		#returned ] future.
	self assert: #returned equals: recipient value.
	self assertAbandonedAndCancelled: cells count: 4
]

{ #category : #tests }
ReceiverTerminationTest >> testAProducerIsCancelledHoweverItsReceivingProcessEnds [
	"§4.20.4 'Termination of the designated receiving process': by a failure and by a cancellation as
	by a return, which the other tests have."
	| kinds cells started failing cancelled |
	kinds := #(#parked #yielding).
	cells := SharedStorage size: 4 initial: nil.
	started := SharedStorage size: 2 initial: nil.
	failing := [
		ReceiverTerminationTest startProducers: kinds into: cells started: started.
		Error signal: 'the receiving process fails' ] future.
	self assert: failing awaitOutcome isFailed.
	self assertAbandonedAndCancelled: cells count: 2.
	1 to: 2 do: [ :i | started at: i put: nil ].
	cancelled := Task execute: [
		ReceiverTerminationTest startProducers: kinds into: cells started: started.
		started at: 1 put: #all.
		Checkpoint await: #neverArrivesInReceiverTerminationTest ].
	[ (started at: 1) == #all ] whileFalse: [ Processor yield ].
	cancelled cancel.
	self assert: cancelled awaitOutcome isCancelled.
	self assertAbandonedAndCancelled: cells count: 2
]

{ #category : #tests }
ReceiverTerminationTest >> testEveryProducerOfAReceivingProcessIsCancelled [
	"§4.20.4 'every unclaimed endpoint assigned to that domain': forty producers, more than the
	runtime looks at in one step (ADR-011 C.4: sixteen)."
	| cells started recipient |
	cells := SharedStorage size: 80 initial: nil.
	started := SharedStorage size: 40 initial: nil.
	recipient := [
		| kinds |
		kinds := ((1 to: 40) collect: [ :i | i odd ifTrue: [ #parked ] ifFalse: [ #yielding ] ]) asArray.
		ReceiverTerminationTest startProducers: kinds into: cells started: started.
		#returned ] future.
	self assert: #returned equals: recipient value.
	self assertAbandonedAndCancelled: cells count: 40
]

{ #category : #tests }
ReceiverTerminationTest >> testAReceiverWithoutAProducerIsAbandoned [
	"§4.20.4: an endpoint no producer was bound to ends with its process like the others; there is
	nobody to ask."
	| receiver |
	receiver := [ TransferReceiver new ] future value.
	self assert: #abandoned equals: receiver state
]

{ #category : #tests }
ReceiverTerminationTest >> testAClaimedResultsProducerIsNotAsked [
	"§4.20.4 names the unclaimed endpoints: the producer of a claimed result is held after its
	publication while its receiving process ends, and no request is recorded against it."
	| script cells var recipient |
	script := ScheduleScript named: #claimedBeforeTheReceiversTermination.
	script checkpoint: #escrowPublished for: #producer.
	script checkpoint: #terminationSeen.
	script order: #terminationSeen before: #escrowPublished.
	cells := SharedStorage size: 3 initial: nil.
	self runSchedule: script during: [
		recipient := [
			| receiver task |
			receiver := TransferReceiver new.
			cells at: 1 put: receiver.
			task := Task
				execute: [ Processor activeProcess name: 'producer'. TransferResult build: [ Array with: #built ] ]
				transferTo: receiver.
			cells at: 2 put: task observation.
			cells at: 3 put: task cancellation.
			receiver claim at: 1 ] future.
		self assert: #built equals: recipient value.
		self assert: #claimed equals: (cells at: 1) state.
		self assert: (cells at: 2) isPending.
		self deny: (cells at: 3) isRequested.
		Checkpoint reach: #terminationSeen.
		self assert: (cells at: 2) awaitOutcome isSucceeded ]
]
