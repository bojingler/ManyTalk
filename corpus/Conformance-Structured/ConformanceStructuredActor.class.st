"Fixture of ConformanceScopeTest (spec §15.7, §10.7, §4.20.4; ADR-018 H): an actor behaviour
whose turn lends storage the actor owns to a scope child and waits for a transfer that is still
pending, so that closing the actor meets both at once. It logs into a SharedStorage given as the
spawn arguments (cell 1 the count), through ConformanceStructuredCase's class-side helpers, one
writer at a time."
Class {
	#name : #ConformanceStructuredActor,
	#superclass : #IdentityObject,
	#instVars : [ 'log' ],
	#category : 'Conformance-Structured'
}

{ #category : #'instance creation' }
ConformanceStructuredActor class >> newActorBehaviour: aLog [
	"The init turn: the behaviour logs into aLog."
	^ self new setLog: aLog
]

{ #category : #initialization }
ConformanceStructuredActor >> setLog: aLog [
	log := aLog
]

{ #category : #turns }
ConformanceStructuredActor >> lendUntilClosed: aFlag releasing: aRelease [
	"The turn creates a region the actor owns and an Array in it, and starts a transfer to itself
	whose producer runs until it is cancelled, so it stays pending; the producer's cleanup block
	then waits for aRelease. It lends the Array's range exclusively
	to a child, which writes into it, sets aFlag and runs until it is cancelled; the child's
	cleanup logs what it reads from the borrowed slot. The turn parks in the join. Closing the
	actor requests the turn's cancellation (§15.7): the join propagates it to the child, which
	unwinds and settles, returning the borrow, before the turn ends; the turn's pending transfer is
	abandoned and its producer cancelled when its process terminates (§4.20.4). Nothing after the
	join runs."
	| theLog region data range receiver producing |
	theLog := log.
	region := OwnedRegion create.
	data := region allocateDuring: [ Array new: 1 ].
	range := region registerRangeOf: data from: 1 length: 1.
	receiver := TransferReceiver new.
	producing := SharedStorage size: 1 initial: 0.
	[ [ producing at: 1 put: 1.
	    ConformanceStructuredCase spinUntilCancelled ]
		ensure: [ ConformanceStructuredCase waitForFlag: aRelease ].
	  TransferResult build: [ Array with: #late ] ] futureTransferTo: receiver.
	ConformanceStructuredCase waitForFlag: producing.
	ConformanceStructuredCase logEntry: #lending in: theLog.
	TaskScope run: [ :scope |
		scope
			fork: [
				[ data at: 1 put: #borrowed.
				  aFlag at: 1 put: 1.
				  ConformanceStructuredCase spinUntilCancelled ]
					ensure: [ ConformanceStructuredCase logEntry: (data at: 1) in: theLog ] ]
			under: (BorrowRequest exclusive: range).
		scope join ].
	ConformanceStructuredCase logEntry: #afterTheJoin in: theLog
]
