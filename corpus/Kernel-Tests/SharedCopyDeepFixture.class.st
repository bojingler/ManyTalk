"Fixture of SharedCopyTest (slice WS-K72; D178): an OrderedCollection whose class defines a
deepCopyInto: of its own, as an application class may — super's, then a mark on the copy —, so
that a shared one's deep copy runs that method over its snapshot, taken in one transaction, rather
than over the shared original, whose slots and array another execution may change between two
reads (IdentityObject >> deepCopyOfSnapshot)."
Class {
	#name : #SharedCopyDeepFixture,
	#superclass : #OrderedCollection,
	#instVars : [ 'deepCopied' ],
	#category : 'Kernel-Tests'
}

{ #category : #copying }
SharedCopyDeepFixture >> deepCopyInto: copies [
	"Super's deep copy, then marked as one."
	| copy |
	copy := super deepCopyInto: copies.
	copy noteDeepCopied.
	^ copy
]

{ #category : #private }
SharedCopyDeepFixture >> noteDeepCopied [
	deepCopied := true
]

{ #category : #testing }
SharedCopyDeepFixture >> isDeepCopied [
	"Whether I was made by deepCopyInto:."
	^ deepCopied == true
]
