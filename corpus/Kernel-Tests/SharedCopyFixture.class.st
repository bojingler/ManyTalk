"Fixture of SharedCopyTest (slice WS-K72; D178): an OrderedCollection whose postCopy reaches the
checkpoint #copyShallowDone before its array is copied — between the two reads a copy of a shared
collection makes, the receiver's slots and then its array's —, so that a script can hold a copier
there while another execution commits. Unconstrained, the checkpoint is a no-op under the parallel
executor and a seeded decision point under the reference one (Checkpoint's class comment)."
Class {
	#name : #SharedCopyFixture,
	#superclass : #OrderedCollection,
	#category : 'Kernel-Tests'
}

{ #category : #copying }
SharedCopyFixture >> postCopy [
	"Reach #copyShallowDone, then copy the array as every OrderedCollection does."
	Checkpoint reach: #copyShallowDone.
	super postCopy
]
