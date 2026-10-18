"Fixture of ExportProjectionTest (ADR-016 §3): a node of a parse tree, an identity object with a
label, an OrderedCollection of children and a back-reference to its parent. Its projection
describes all three, so the parent of a described child is a reference back to an object on the
current path: the encoder cuts it with #cycle instead of describing it again."
Class {
	#name : #ProjectionNodeFixture,
	#superclass : #IdentityObject,
	#instVars : [ 'label', 'children', 'parent' ],
	#exportProjection : { #fields : { #label : #immutableText, #children : #projection, #parent : #projection } },
	#category : 'Kernel-Tests'
}

{ #category : #'instance creation' }
ProjectionNodeFixture class >> label: aString [
	^ self new setLabel: aString
]

{ #category : #'instance creation' }
ProjectionNodeFixture class >> chainOf: anInteger [
	"A chain of anInteger nodes, each the only child of the one before; answers the root."
	| root var node |
	root := self label: 'n1'.
	node := root.
	2 to: anInteger do: [ :index | node := node add: (self label: 'n', index printString) ].
	^ root
]

{ #category : #initialization }
ProjectionNodeFixture >> setLabel: aString [
	label := aString.
	children := OrderedCollection new
]

{ #category : #building }
ProjectionNodeFixture >> add: aNode [
	"Add aNode as the last child and answer it."
	children add: aNode.
	aNode parent: self.
	^ aNode
]

{ #category : #accessing }
ProjectionNodeFixture >> parent: aNode [
	parent := aNode
]

{ #category : #accessing }
ProjectionNodeFixture >> label [
	^ label
]

{ #category : #accessing }
ProjectionNodeFixture >> children [
	^ children
]

{ #category : #accessing }
ProjectionNodeFixture >> parent [
	^ parent
]
