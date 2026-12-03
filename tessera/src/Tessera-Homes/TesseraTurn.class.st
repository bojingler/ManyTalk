"I am what one evaluation of a home keeps beside the objects it changes, home-private and made afresh for each request or query, inside the transaction the turn abandons: the outbox instructions it enqueued (TesseraEnqueue), in order; the temporaries it froze (TESSERA §1.1.3: publishDeeplyImmutable, deeplyImmutableCopy), in order, each with a snapshot of its children as they were when it was frozen, which the commit compares; and the first immutability violation it met, the REJ the commit records whether or not the application caught the signal. My workKey is the key of the turn's work bound (a fresh IdentityObject, which the home never hands out; Transaction stepLimit:key:during:, hood item H3, T47): with it the home pauses the bound while it does a primitive's work for the turn and charges the primitive's extra work by edition 16's R5.5 column (TesseraHome answerTo:in:)."
Class {
	#name : #TesseraTurn,
	#superclass : #IdentityObject,
	#instVars : [ 'instructions', 'frozen', 'snapshots', 'violation', 'workKey' ],
	#category : 'Tessera-Homes'
}

{ #category : #'instance creation' }
TesseraTurn class >> new [
	^ self basicNew setUp
]

{ #category : #instructions }
TesseraTurn >> addInstruction: anInstruction [
	"Answer the instruction's ordinal, from 1."
	instructions add: anInstruction.
	^ instructions size
]

{ #category : #freezing }
TesseraTurn >> freeze: anObject snapshot: anArray [
	(snapshots includesKey: anObject) ifTrue: [ ^ anObject ].
	frozen add: anObject.
	snapshots at: anObject put: anArray.
	^ anObject
]

{ #category : #freezing }
TesseraTurn >> frozen [
	"The frozen temporaries, in the order frozen."
	^ frozen asArray
]

{ #category : #instructions }
TesseraTurn >> instructions [
	^ instructions asArray
]

{ #category : #freezing }
TesseraTurn >> isFrozen: anObject [
	^ snapshots includesKey: anObject
]

{ #category : #initialization }
TesseraTurn >> setUp [
	instructions := OrderedCollection new.
	frozen := OrderedCollection new.
	snapshots := IdentityDictionary new.
	violation := nil.
	workKey := IdentityObject new
]

{ #category : #freezing }
TesseraTurn >> snapshotOf: anObject [
	^ snapshots at: anObject
]

{ #category : #violations }
TesseraTurn >> violation [
	"The REJ of the first immutability violation, or nil."
	^ violation
]

{ #category : #violations }
TesseraTurn >> violation: aRejection [
	violation ifNil: [ violation := aRejection ].
	^ violation
]

{ #category : #'work bound' }
TesseraTurn >> workKey [
	"The key of the turn's work bound (Transaction stepLimit:key:during:): a fresh object only the home holds."
	^ workKey
]

{ #category : #freezing }
TesseraTurn >> frozenCount [
	"How many temporaries I froze so far."
	^ frozen size
]
