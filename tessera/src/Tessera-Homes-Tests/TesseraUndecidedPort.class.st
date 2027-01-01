"The one-replica log's port as a voter's after its whole group started again: what the log holds is there, and nothing of it is known to be committed until an entry of the present leader's own is (Raft; TesseraHome holdsUndecidedWork says so)."
Class {
	#name : #TesseraUndecidedPort,
	#superclass : #TesseraLocalLogPort,
	#instVars : [ 'decided', 'follows', 'refusal', 'wakes', 'dropped' ],
	#category : 'Tessera-Homes-Tests'
}

{ #category : #log }
TesseraUndecidedPort >> decided: anIndex follows: aBoolean [
	decided := anIndex.
	follows := aBoolean
]

{ #category : #log }
TesseraUndecidedPort >> committedIndex [
	^ decided
]

{ #category : #log }
TesseraUndecidedPort >> entriesFrom: anIndex [
	dropped == true ifTrue: [ ^ #compacted ].
	^ ((super entriesFrom: anIndex) select: [ :each | each index <= decided ]) asArray
]

{ #category : #log }
TesseraUndecidedPort >> blocksOf: aHome after: anIndex [
	dropped == true ifTrue: [ ^ #compacted ].
	^ (((super entriesFrom: anIndex + 1) select: [ :each | each home = aHome and: [ each type = #allocationBlock ] ]) collect: [ :each | each payload ]) asArray
]

{ #category : #log }
TesseraUndecidedPort >> holdsEntryOf: aHome after: anIndex except: someTypes [
	^ (super entriesFrom: anIndex + 1) anySatisfy: [ :each | each home = aHome and: [ (someTypes includes: each type) not ] ]
]

{ #category : #log }
TesseraUndecidedPort >> propose: aType home: aHome payload: someBytes term: aTermOrNil whileWaiting: aBlock [
	| position refused |
	refused := refusal.
	refusal := nil.
	refused notNil ifTrue: [ ^ refused new signal: 'as the test has it' ].
	position := super propose: aType home: aHome payload: someBytes term: aTermOrNil whileWaiting: aBlock.
	decided := position first.
	^ position
]

{ #category : #log }
TesseraUndecidedPort >> refuseNext: anErrorClass [
	"The next proposal is refused with an anErrorClass, once: the log has no room, or the leadership is lost."
	refusal := anErrorClass
]

{ #category : #log }
TesseraUndecidedPort >> wakeAfter: aDelay token: aToken [
	"Kept (wakes), for the test to deliver."
	(wakes ifNil: [ wakes := OrderedCollection new ]) add: aToken
]

{ #category : #log }
TesseraUndecidedPort >> wakes [
	^ wakes ifNil: [ #() ] ifNotNil: [ :all | all asArray ]
]

{ #category : #log }
TesseraUndecidedPort >> startOf: aHome [
	^ dropped == true ifTrue: [ nil ] ifFalse: [ super startOf: aHome ]
]

{ #category : #log }
TesseraUndecidedPort >> drop [
	"From now on the log begins after a compacted prefix, and the home's checkpoint cannot be read."
	dropped := true
]

{ #category : #terms }
TesseraUndecidedPort >> leaderTermFor: aTermOrNil [
	^ follows ifTrue: [ #notLeader ] ifFalse: [ super leaderTermFor: aTermOrNil ]
]
