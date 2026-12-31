"Example 53 of spec §33.6: an owner that observes the result of one child, cancels the scope, joins
and continues with that result, beside an owner whose own cancellation is accepted while it joins
(§10.5, §8.9).

	TaskScope run: [ :scope |
		| first result |
		first := scope fork: [ self quoteFrom: near ].
		scope fork: [ self quoteFrom: far ].
		result := first value.
		scope cancel.
		scope join.
		result ]

A cancellation that an owner directs at its own scope ends at that scope. The unfinished child is
cancelled and its cleanup runs, the join waits for that and returns, and the owner goes on with the
result it took before. No cancellation is delivered to it, there or later.

The second owner does not cancel its scope. It waits in the join for the far quote when its own
cancellation arrives. The child is cancelled in the same way and settles first. But the join does
not return, because the cancellation is the owner's: its cleanup blocks run and it ends as cancelled.
The result it held is gone with it.

The far child waits at a checkpoint that nothing reaches, so it settles in neither case unless it is
cancelled.

Where the first result of any child will do, the owner sends keepSettled before the first fork and
asks for nextSettled: testTheFirstResultOfAnyChild, where the child that was forked last is first. See docs/understand/programming-model/53-owner-cancels-its-scope.md."
Class {
	#name : #Example53OwnerCancelsItsScope,
	#superclass : #TestCase,
	#category : 'Examples-ProgrammingModel'
}

{ #category : #owner }
Example53OwnerCancelsItsScope class >> quoteCancellingTheRest: aBoolean log: aLog [
	"Answer the near quote, once the far child has begun and has settled."
	Processor activeProcess name: 'owner53'.
	^ TaskScope run: [ :scope |
		| near far result |
		near := scope fork: [ 42 ].
		far := scope fork: [
			[ Checkpoint reach: #example53FarBegan.
			  Checkpoint await: #example53FarNeverAnswers ]
				ensure: [ aLog at: 1 put: #farCleanedUp ] ].
		result := near value.
		Checkpoint await: #example53FarBegan.
		aBoolean ifTrue: [ scope cancel ].
		[ scope join.
		  aLog at: 2 put: #joinReturned.
		  aLog at: 3 put: far outcome isCancelled ]
			ensure: [ aLog at: 4 put: #ownerCleanedUp ].
		Processor checkCancellation.
		result ]
]

{ #category : #examples }
Example53OwnerCancelsItsScope >> testTheOwnersCancelIsContainedAndItsOwnCancellationIsNot [
	<conforms: 'E-33.6-53'>
	| contained ended script var outcome |
	"The owner cancels its scope: the join returns and the owner continues with the result."
	contained := SharedStorage size: 4 initial: nil.
	self assert: 42 equals: (Example53OwnerCancelsItsScope quoteCancellingTheRest: true log: contained).
	self assert: { #farCleanedUp. #joinReturned. true. #ownerCleanedUp } equals: (ExampleFault cells: contained).
	"The owner itself is cancelled while it joins: it ends."
	ended := SharedStorage size: 4 initial: nil.
	script := ScheduleScript named: #example53OwnerCancelledInTheJoin.
	script checkpoint: #scopeJoinParked for: 'owner53' occurrence: 1.
	script checkpoint: #example53Cancel.
	script order: #scopeJoinParked before: #example53Cancel.
	self runSchedule: script during: [
		| owner |
		owner := Task execute: [ Example53OwnerCancelsItsScope quoteCancellingTheRest: false log: ended ].
		Checkpoint reach: #example53Cancel.
		owner cancel.
		outcome := owner observation awaitOutcome ].
	self assert: outcome isCancelled.
	self assert: { #farCleanedUp. nil. nil. #ownerCleanedUp } equals: (ExampleFault cells: ended)
]

{ #category : #owner }
Example53OwnerCancelsItsScope class >> firstQuoteLogging: aLog [
	"Answer the first quote, whichever child has it: here the second one, since the first is never told to
	answer."
	^ TaskScope run: [ :scope |
		| result |
		scope keepSettled.
		scope fork: [
			[ Checkpoint reach: #example53SlowBegan.
			  Checkpoint await: #example53SlowNeverAnswers ]
				ensure: [ aLog at: 1 put: #slowCleanedUp ] ].
		scope fork: [ Checkpoint await: #example53SlowBegan. 42 ].
		result := scope nextSettled value.
		scope cancel.
		scope join.
		result ]
]

{ #category : #examples }
Example53OwnerCancelsItsScope >> testTheFirstResultOfAnyChild [
	"§10.3, §10.5: the owner does not choose the child that it waits for."
	| log |
	log := SharedStorage size: 1 initial: nil.
	self assert: 42 equals: (Example53OwnerCancelsItsScope firstQuoteLogging: log).
	self assert: #slowCleanedUp equals: (log at: 1)
]
