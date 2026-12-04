"I carry a send inside a transaction to an object of another home — a stand-in's forwarded message (TesseraRouter forward:arguments:to:) or one to a stored reference in a field of the home (TesseraStoredReference doesNotUnderstand:, isDeeplyImmutable) — to the turn that runs it (TESSERA §1.1.4, §1.2 rule 7; TM5's slice 5b4): timeline and oid name the object, timeline nil for a stored reference, which is resolved in the turn's own timeline; selector is the send's. send:arguments:timeline:oid: signals me and goes on with what I am resumed with: { #send. a receiver }, to which it sends the message, outside the handler, so that a send the receiver makes in turn reaches the handler again, or { #answer. a value }, the send's result. A request's evaluation handles me inside its transaction (TesseraHome stagedRead:in:): the staged copy of a member of the attempt's declared closure, or the resident of the turn's own home the object is, receives the send; the flag test is answered from what staging found (§1.1.3), and so is publishDeeplyImmutable; any other send rejects the turn — Rejected(CrossHomeTransaction) for a declared mutable object, Rejected(UndeclaredRead) for anything else, a deeply immutable object declared for testing alone among them. A strict query does not handle me yet (its declarations are a later slice of TM5), nor does anything outside a home: my defaultAction signals TesseraUndeclaredRead, the error a send inside a transaction to another home's object met before staging, which a query answers as a failure."
Class {
	#name : #TesseraStagedRead,
	#superclass : #Notification,
	#instVars : [ 'timeline', 'oid', 'selector' ],
	#category : 'Tessera-Homes'
}

{ #category : #handling }
TesseraStagedRead >> defaultAction [
	"Nobody runs a turn here: an undeclared read, as a send inside a transaction to another home's object was before staging (§1.1.4); a stored reference's timeline is Phase 0's one timeline."
	^ (TesseraUndeclaredRead timeline: (timeline ifNil: [ 1 ]) oid: oid) signal: 'a send inside a turn to an object of another home, which its request did not declare (TESSERA §1.1.4)'
]

{ #category : #accessing }
TesseraStagedRead >> oid [
	^ oid
]

{ #category : #accessing }
TesseraStagedRead >> timeline [
	^ timeline
]

{ #category : #'instance creation' }
TesseraStagedRead class >> timeline: aTimeline oid: anOid selector: aSelector [
	"A send of aSelector to the object of OID anOid in aTimeline, or in the turn's own timeline where aTimeline is nil."
	^ self new setTimeline: aTimeline oid: anOid selector: aSelector
]

{ #category : #accessing }
TesseraStagedRead >> selector [
	^ selector
]

{ #category : #initialization }
TesseraStagedRead >> setTimeline: aTimeline oid: anOid selector: aSelector [
	timeline := aTimeline.
	oid := anOid.
	selector := aSelector
]

{ #category : #sending }
TesseraStagedRead class >> send: aSelector arguments: anArray to: aReceiver timeline: aTimeline oid: anOid [
	"Send aSelector with anArray, inside a transaction, to aReceiver, a stand-in or a stored reference naming the object of OID anOid in aTimeline: the running turn answers the receiver the message goes to, its result, or aReceiver unchanged (TesseraHome stagedRead:in:)."
	| outcome |
	outcome := (self timeline: aTimeline oid: anOid selector: aSelector) signal.
	outcome first = #unchanged ifTrue: [ ^ aReceiver ].
	outcome first = #answer ifTrue: [ ^ outcome last ].
	^ outcome last perform: aSelector withArguments: anArray
]
