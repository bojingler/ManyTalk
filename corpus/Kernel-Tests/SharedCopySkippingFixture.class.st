"Fixture of SharedCopyTest (slices WS-K72 and WS-K75; D178, D180): an OrderedCollection whose
postCopy does not send super's, so that its copy keeps the original's array — a subclass's mistake,
which deepCopy does not compound: it runs no postCopy and copies the array as a referent, so the
original's array is never written."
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
