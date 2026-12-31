"The loops found, and which one lies within which.
Changed from Havlak/LoopStructureGraph.som of ""Are We Fast Yet"": Copyright 2011 Google Inc. (Apache License 2.0;
LICENSES.md)."
Class {
	#name : #HavlakLoopStructureGraph,
	#superclass : #IdentityObject,
	#instVars : [ #root, #loops, #loopCounter ],
	#category : 'AWFY-Havlak'
}

{ #category : #initialization }
HavlakLoopStructureGraph >> initialize [
	root := HavlakSimpleLoop new initialize: nil reducible: false.
	loops := SomVector new.
	loopCounter := 0.
	root nestingLevel: 0.
	root counter: loopCounter.
	loopCounter := loopCounter + 1.
	loops append: root
]

{ #category : #building }
HavlakLoopStructureGraph >> createNewLoop: bb reducible: isReducible [
	| loop |
	loop := HavlakSimpleLoop new initialize: bb reducible: isReducible.
	loop counter: loopCounter.
	loopCounter := loopCounter + 1.
	loops append: loop.
	^ loop
]

{ #category : #nesting }
HavlakLoopStructureGraph >> calculateNestingLevel [
	loops forEach: [ :loop |
		loop isRoot ifFalse: [ loop parent isNil ifTrue: [ loop parent: root ] ] ].
	self calculateNestingLevelRec: root depth: 0
]

{ #category : #nesting }
HavlakLoopStructureGraph >> calculateNestingLevelRec: loop depth: depth [
	loop depthLevel: depth.
	loop children forEach: [ :child |
		self calculateNestingLevelRec: child depth: depth + 1.
		loop nestingLevel: (loop nestingLevel max: 1 + child nestingLevel) ]
]

{ #category : #accessing }
HavlakLoopStructureGraph >> numLoops [
	^ loops size
]
