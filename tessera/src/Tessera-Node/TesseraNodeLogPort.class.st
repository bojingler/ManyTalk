"I am a home replica's port to its node's voter when the node is a process of its own (the TESSERA session's TM3 design, slice 3c), an object of the home's actor. A question is put on the node loop's inbox (TesseraNodeLoop) with a reply cell, a SharedQueue the home's turn then waits on, as on a simulated group: propose:home:payload: (answered { index. term } once committed, or #lost, which I signal as TesseraLeadershipLost), leaderTermFor: (the voter's term when it leads, else #notLeader), leaderHint (the node id of the leader the voter last heard of, or nil), committedIndex, entriesFrom: (the committed entries, verified). life is a shared cell the loop sets to 2 when it stops: a question to a loop that is gone is answered at once — TesseraCrash for a proposal, the node being down; #notLeader, nil, 0 and no entries for the others — and a wait for an answer that will never come ends, never spinning on its cell. A node injects no faults: crashPoint: answers #continue (a harness kills the process instead)."
Class {
	#name : #TesseraNodeLogPort,
	#superclass : #IdentityObject,
	#instVars : [ 'node', 'inbox', 'life' ],
	#category : 'Tessera-Node'
}

{ #category : #'instance creation' }
TesseraNodeLogPort class >> node: anId inbox: anInboxReference life: aLifeReference [
	^ self new setNode: anId inbox: anInboxReference life: aLifeReference
]

{ #category : #faults }
TesseraNodeLogPort >> arm: aName [
	"A node injects no faults: nothing to arm."
	^ aName
]

{ #category : #private }
TesseraNodeLogPort >> ask: aSelector with: someArguments otherwise: aValue [
	"Put the question on the loop's inbox with a reply cell and wait for the answer; aValue when the loop is gone, or goes before it answers."
	| cell |
	self isGone ifTrue: [ ^ aValue ].
	cell := SharedQueue new: 1.
	inbox nextPut: { aSelector. someArguments asReadOnlyCopy. cell reference } asReadOnlyCopy.
	[ cell isEmpty ] whileTrue: [
		self isGone ifTrue: [ ^ cell isEmpty ifTrue: [ aValue ] ifFalse: [ cell next ] ].
		Processor yield ].
	^ cell next
]

{ #category : #reading }
TesseraNodeLogPort >> committedIndex [
	^ self ask: #committedIndex with: #() otherwise: 0
]

{ #category : #faults }
TesseraNodeLogPort >> crashPoint: aName [
	"A node injects no faults."
	^ #continue
]

{ #category : #reading }
TesseraNodeLogPort >> entriesFrom: anIndex [
	"The committed entries from anIndex, each verified as the voter read it."
	^ self ask: #entriesFrom with: { anIndex } otherwise: #()
]

{ #category : #private }
TesseraNodeLogPort >> isGone [
	"Whether the node's loop has stopped."
	^ (life at: 1) = 2
]

{ #category : #terms }
TesseraNodeLogPort >> leaderHint [
	"The node id of the leader the voter last heard of in its term, or nil."
	^ self ask: #leaderHint with: #() otherwise: nil
]

{ #category : #terms }
TesseraNodeLogPort >> leaderTermFor: aTermOrNil [
	"The voter's term when it leads, #notLeader otherwise; the home's own term plays no part."
	^ self ask: #leaderTerm with: #() otherwise: #notLeader
]

{ #category : #proposing }
TesseraNodeLogPort >> propose: aType home: aHome payload: someBytes [
	"Propose to the voter and wait: { index. term } once committed; TesseraLeadershipLost when the voter left leadership first, or could not take the entry (#lost); TesseraCrash when the node's loop is gone, which ends the home's turn."
	| answer |
	answer := self ask: #propose with: { aType. aHome. someBytes } otherwise: #crashed.
	answer = #lost ifTrue: [ ^ TesseraLeadershipLost new signal: 'node ' , node printString , ' left leadership before its entry committed' ].
	answer = #crashed ifTrue: [ ^ TesseraCrash new signal: 'node ' , node printString , ' is gone' ].
	^ answer
]

{ #category : #initialization }
TesseraNodeLogPort >> setNode: anId inbox: anInboxReference life: aLifeReference [
	node := anId.
	inbox := SharedQueue on: anInboxReference.
	life := aLifeReference
]
