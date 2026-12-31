"A node of a CdRedBlackTree: a key and its value, the nodes around it, and its colour, #red or #black.
Ported from CD/Node.som of ""Are We Fast Yet"" (Purdue University, Apple Inc.; BSD; LICENSES.md)."
Class {
	#name : #CdNode,
	#superclass : #IdentityObject,
	#instVars : [ #key, #value, #left, #right, #parent, #color ],
	#category : 'AWFY-CD'
}

{ #category : #initialization }
CdNode >> initialize: aKey value: aValue [
	key := aKey.
	value := aValue.
	color := #red
]

{ #category : #accessing }
CdNode >> key [
	^ key
]

{ #category : #accessing }
CdNode >> value [
	^ value
]

{ #category : #accessing }
CdNode >> value: aValue [
	value := aValue
]

{ #category : #accessing }
CdNode >> left [
	^ left
]

{ #category : #accessing }
CdNode >> left: aNode [
	left := aNode
]

{ #category : #accessing }
CdNode >> right [
	^ right
]

{ #category : #accessing }
CdNode >> right: aNode [
	right := aNode
]

{ #category : #accessing }
CdNode >> parent [
	^ parent
]

{ #category : #accessing }
CdNode >> parent: aNode [
	parent := aNode
]

{ #category : #accessing }
CdNode >> color [
	^ color
]

{ #category : #accessing }
CdNode >> color: aSymbol [
	color := aSymbol
]

{ #category : #accessing }
CdNode >> successor [
	"The node with the next key, or nil."
	| var x var y |
	x := self.
	x right notNil ifTrue: [ ^ CdRedBlackTree treeMinimum: x right ].
	y := x parent.
	[ y notNil and: [ x == y right ] ] whileTrue: [
		x := y.
		y := y parent ].
	^ y
]
