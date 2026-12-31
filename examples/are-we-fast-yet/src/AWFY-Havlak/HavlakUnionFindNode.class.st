"A block while its loops are looked for. Nodes that belong to one loop have a common ancestor.
Changed from Havlak/UnionFindNode.som of ""Are We Fast Yet"": Copyright 2011 Google Inc. (Apache License 2.0;
LICENSES.md)."
Class {
	#name : #HavlakUnionFindNode,
	#superclass : #IdentityObject,
	#instVars : [ #parent, #bb, #dfsNumber, #loop ],
	#category : 'AWFY-Havlak'
}

{ #category : #initialization }
HavlakUnionFindNode >> initialize [
	dfsNumber := 0
]

{ #category : #initialization }
HavlakUnionFindNode >> initNode: aBasicBlock dfs: aNumber [
	parent := self.
	bb := aBasicBlock.
	dfsNumber := aNumber
]

{ #category : #accessing }
HavlakUnionFindNode >> loop [
	^ loop
]

{ #category : #accessing }
HavlakUnionFindNode >> loop: aLoop [
	loop := aLoop
]

{ #category : #finding }
HavlakUnionFindNode >> findSet [
	"Answer the topmost ancestor, and shorten the way to it."
	| nodeList var node |
	nodeList := SomVector new.
	node := self.
	[ node ~= node parent ] whileTrue: [
		node parent ~= node parent parent ifTrue: [ nodeList append: node ].
		node := node parent ].
	nodeList forEach: [ :each | each union: parent ].
	^ node
]

{ #category : #finding }
HavlakUnionFindNode >> union: aNode [
	parent := aNode
]

{ #category : #accessing }
HavlakUnionFindNode >> parent [
	^ parent
]

{ #category : #accessing }
HavlakUnionFindNode >> bb [
	^ bb
]

{ #category : #accessing }
HavlakUnionFindNode >> dfsNumber [
	^ dfsNumber
]
