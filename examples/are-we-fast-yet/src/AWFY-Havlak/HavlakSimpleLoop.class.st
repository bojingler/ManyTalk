"A loop: the block where it begins, the blocks in it, the loop around it and the loops within.
Changed from Havlak/SimpleLoop.som of ""Are We Fast Yet"": Copyright 2011 Google Inc. (Apache License 2.0;
LICENSES.md)."
Class {
	#name : #HavlakSimpleLoop,
	#superclass : #IdentityObject,
	#instVars : [ #counter, #depthLevel, #parent, #isRoot, #nestingLevel, #header, #isReducible, #basicBlocks, #children ],
	#category : 'AWFY-Havlak'
}

{ #category : #initialization }
HavlakSimpleLoop >> initialize: aBasicBlock reducible: aBoolean [
	counter := 0.
	depthLevel := 0.
	isRoot := false.
	nestingLevel := 0.
	header := aBasicBlock.
	isReducible := aBoolean.
	basicBlocks := SomIdentitySet new.
	children := SomIdentitySet new.
	aBasicBlock notNil ifTrue: [ basicBlocks add: aBasicBlock ]
]

{ #category : #accessing }
HavlakSimpleLoop >> counter [
	^ counter
]

{ #category : #accessing }
HavlakSimpleLoop >> counter: aNumber [
	counter := aNumber
]

{ #category : #accessing }
HavlakSimpleLoop >> depthLevel [
	^ depthLevel
]

{ #category : #accessing }
HavlakSimpleLoop >> depthLevel: aNumber [
	depthLevel := aNumber
]

{ #category : #accessing }
HavlakSimpleLoop >> children [
	^ children
]

{ #category : #building }
HavlakSimpleLoop >> addNode: aBasicBlock [
	basicBlocks add: aBasicBlock
]

{ #category : #building }
HavlakSimpleLoop >> addChildLoop: aLoop [
	children add: aLoop
]

{ #category : #accessing }
HavlakSimpleLoop >> parent [
	^ parent
]

{ #category : #accessing }
HavlakSimpleLoop >> parent: aLoop [
	parent := aLoop.
	parent addChildLoop: self
]

{ #category : #testing }
HavlakSimpleLoop >> isRoot [
	^ isRoot
]

{ #category : #testing }
HavlakSimpleLoop >> setIsRoot [
	isRoot := true
]

{ #category : #accessing }
HavlakSimpleLoop >> nestingLevel [
	^ nestingLevel
]

{ #category : #accessing }
HavlakSimpleLoop >> nestingLevel: level [
	nestingLevel := level.
	level = 0 ifTrue: [ self setIsRoot ]
]
