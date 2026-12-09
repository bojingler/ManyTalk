"Fixture of SharedCopyTest (slices WS-K72 and WS-K75; D178, D180): a node whose postCopy copies its
child and points the child's copy back at the copy, its parent — a back-pointer copy keeps right;
deepCopy runs no postCopy, and the child's copied parent slot finds the parent's deep copy in the
walk's map."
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
