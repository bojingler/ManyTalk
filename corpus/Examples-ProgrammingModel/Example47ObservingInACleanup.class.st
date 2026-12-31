"Example 47 of spec §33.6: a cleanup block that observes a cancelled producer with value, beside the
same cleanup block with awaitOutcome (§9.3, §9.8).

	[ self performWork ]
		ensure: [
			cancelledFuture value.
			self releaseResources ]

value answers a result or signals. For a cancelled producer it signals the cancelled-producer
condition, ProducerCancelled, an ordinary failure: nothing in the block handles it, so it ends the
block, and releaseResources is skipped. awaitOutcome answers the Outcome, with the description of
the cancellation, and the rest of the block runs.

A cancellation of the observer changes nothing about that. Outside a cleanup block an observation
is a cancellation point, and a pending request would be delivered there instead of the condition.
Inside one no request is delivered (§8.4). The example runs both blocks three times: with nothing
requested, with a request made while the cleanup block runs, and as the cleanup of a cancellation
that is under way. The observer that used value ends as a failure each time, and in the third the
failure retains the cancellation. The one that used awaitOutcome ends as it would have ended without
the observation: with its result, or as cancelled. A request that the cleanup block deferred is
delivered at the next cancellation point after it, here an explicit check; an observer that reaches
none completes first (§8.5).

A cleanup block that has more to do after an observation uses awaitOutcome, or handles the failure
itself. See docs/understand/programming-model/47-observing-in-a-cleanup.md."
Class {
	#name : #Example47ObservingInACleanup,
	#superclass : #TestCase,
	#category : 'Examples-ProgrammingModel'
}

{ #category : #observer }
Example47ObservingInACleanup class >> observe: aProducer with: aSelector while: aSituation at: aName log: aLog [
	"The observer. aSelector is #value or #awaitOutcome. aSituation is #quiet, #pending, a request
	arriving in the cleanup block before the observation, or #underWay, the protected block being
	cancelled. aName begins the names of its checkpoints."
	[ aSituation == #underWay ifTrue: [
		Checkpoint reach: (aName , 'Requests') asSymbol.
		Checkpoint await: #example47NeverArrives ] ]
		ensure: [
			aSituation == #pending ifTrue: [
				Checkpoint reach: (aName , 'Requests') asSymbol.
				Checkpoint await: (aName , 'Requested') asSymbol ].
			aSelector == #value
				ifTrue: [
					[ aProducer value ] on: ProducerCancelled do: [ :condition |
						aLog at: 1 put: condition class name.
						condition pass ] ]
				ifFalse: [ aLog at: 1 put: aProducer awaitOutcome cancellationDescription class name ].
			aLog at: 2 put: #released ].
	Processor checkCancellation.
	^ #completed
]

{ #category : #observer }
Example47ObservingInACleanup >> outcomeOf: aProducer with: aSelector while: aSituation log: aLog [
	"Run the observer, request its cancellation where aSituation says, and answer its outcome."
	| name observer |
	name := 'example47' , aSelector , aSituation.
	observer := Task execute: [
		Example47ObservingInACleanup observe: aProducer with: aSelector while: aSituation at: name log: aLog ].
	aSituation == #quiet ifFalse: [
		Checkpoint await: (name , 'Requests') asSymbol.
		observer cancel.
		Checkpoint reach: (name , 'Requested') asSymbol ].
	^ observer observation awaitOutcome
]

{ #category : #examples }
Example47ObservingInACleanup >> testValueEndsTheCleanupAndAwaitOutcomeDoesNot [
	<conforms: 'E-33.6-47'>
	| producer |
	producer := Task execute: [ Checkpoint await: #example47NeverArrives ].
	producer cancel.
	self assert: producer observation awaitOutcome isCancelled.
	#(#quiet #pending #underWay) do: [ :situation |
		| signalled described failure outcome |
		"value: the condition is signalled, the rest of the block is skipped, the observer fails."
		signalled := SharedStorage size: 2 initial: nil.
		failure := (self outcomeOf: producer observation with: #value while: situation log: signalled) failureDescription.
		self assert: { #ProducerCancelled. nil } equals: (ExampleFault cells: signalled).
		self assert: #ProducerCancelled equals: failure className.
		situation == #underWay ifTrue: [ self assert: failure retainsCancellation ].
		"awaitOutcome: the description is answered, the rest of the block runs."
		described := SharedStorage size: 2 initial: nil.
		outcome := self outcomeOf: producer observation with: #awaitOutcome while: situation log: described.
		self assert: { #CancellationDescription. #released } equals: (ExampleFault cells: described).
		situation == #quiet
			ifTrue: [ self assert: #completed equals: outcome result ]
			ifFalse: [ self assert: outcome isCancelled ] ]
]
