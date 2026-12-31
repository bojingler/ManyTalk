"The blocks of a program and the ways between them. A block's name is its place in the map.
Changed from Havlak/ControlFlowGraph.som of ""Are We Fast Yet"": Copyright 2011 Google Inc. (Apache License 2.0;
LICENSES.md)."
Class {
	#name : #HavlakControlFlowGraph,
	#superclass : #IdentityObject,
	#instVars : [ #basicBlockMap, #startNode, #edgeList ],
	#category : 'AWFY-Havlak'
}

{ #category : #initialization }
HavlakControlFlowGraph >> initialize [
	basicBlockMap := SomVector new.
	edgeList := SomVector new
]

{ #category : #building }
HavlakControlFlowGraph >> createNode: name [
	"Answer the block of that name, a new one if there is none."
	| var node |
	(basicBlockMap at: name) notNil
		ifTrue: [ node := basicBlockMap at: name ]
		ifFalse: [
			node := HavlakBasicBlock new initialize: name.
			basicBlockMap at: name put: node ].
	self numNodes = 1 ifTrue: [ startNode := node ].
	^ node
]

{ #category : #building }
HavlakControlFlowGraph >> addEdge: edge [
	edgeList append: edge
]

{ #category : #accessing }
HavlakControlFlowGraph >> numNodes [
	^ basicBlockMap size
]

{ #category : #accessing }
HavlakControlFlowGraph >> startBasicBlock [
	^ startNode
]

{ #category : #accessing }
HavlakControlFlowGraph >> basicBlocks [
	^ basicBlockMap
]
