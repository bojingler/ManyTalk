"Fixture of SharedCopyTest (slices WS-K72 and WS-K75; D178, D180): an OrderedCollection whose class
defines a deepCopyInto: of its own, as an application class may — super's, then a mark on the copy
—, so that a shared one's deep copy runs that method inside the walk's one transaction, where the
original's slots and array are one moment's state."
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
