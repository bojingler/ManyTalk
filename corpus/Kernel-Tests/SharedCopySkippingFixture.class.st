"Fixture of SharedCopyTest (slice WS-K72; D178): an OrderedCollection whose postCopy does not send
super's, so that its copy keeps the original's array — a subclass's mistake, which a shared one's
deep copy must not compound by writing into the original's array: the snapshot's array, not the
caller's, is copied before it is visited (OrderedCollection >> deepCopySnapshotIn:)."
Class {
	#name : #SharedCopySkippingFixture,
	#superclass : #OrderedCollection,
	#category : 'Kernel-Tests'
}

{ #category : #copying }
SharedCopySkippingFixture >> postCopy [
	"Keep the original's array: super's postCopy is not sent."
	^ self
]
