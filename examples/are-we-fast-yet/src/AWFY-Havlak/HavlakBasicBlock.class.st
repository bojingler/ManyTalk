"A piece of a program without a jump into it or out of it, with the blocks before and after it.
Changed from Havlak/BasicBlock.som of ""Are We Fast Yet"": Copyright 2011 Google Inc. (Apache License 2.0;
LICENSES.md)."
Class {
	#name : #HavlakBasicBlock,
	#superclass : #IdentityObject,
	#instVars : [ #inEdges, #outEdges, #name ],
	#category : 'AWFY-Havlak'
}

{ #category : #initialization }
HavlakBasicBlock >> initialize: aName [
	inEdges := SomVector new: 2.
	outEdges := SomVector new: 2.
	name := aName
]

{ #category : #accessing }
HavlakBasicBlock >> inEdges [
	^ inEdges
]

{ #category : #accessing }
HavlakBasicBlock >> outEdges [
	^ outEdges
]

{ #category : #accessing }
HavlakBasicBlock >> numPred [
	^ inEdges size
]

{ #category : #building }
HavlakBasicBlock >> addOutEdge: to [
	outEdges append: to
]

{ #category : #building }
HavlakBasicBlock >> addInEdge: from [
	inEdges append: from
]

{ #category : #comparing }
HavlakBasicBlock >> customHash [
	"My place in a SomDictionary."
	^ name
]
