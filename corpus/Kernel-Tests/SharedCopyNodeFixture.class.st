"Fixture of SharedCopyTest (slice WS-K72; D178): a node whose postCopy copies its child and points
the child's copy back at the copy, its parent — a back-pointer, from an object a postCopy made, to
the snapshot a shared node's deep copy starts from (IdentityObject >> deepCopyOfSnapshot)."
Class {
	#name : #SharedCopyNodeFixture,
	#superclass : #IdentityObject,
	#instVars : [ 'parent', 'child' ],
	#category : 'Kernel-Tests'
}

{ #category : #accessing }
SharedCopyNodeFixture >> parent [
	^ parent
]

{ #category : #accessing }
SharedCopyNodeFixture >> parent: aNode [
	parent := aNode
]

{ #category : #accessing }
SharedCopyNodeFixture >> child [
	^ child
]

{ #category : #accessing }
SharedCopyNodeFixture >> child: aNode [
	child := aNode
]

{ #category : #copying }
SharedCopyNodeFixture >> postCopy [
	"Copy my child, if I have one, and make my copy its parent."
	child isNil ifFalse: [
		child := child copy.
		child parent: self ]
]
