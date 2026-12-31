"Builds the graph that Havlak measures with, and has its loops found.
Changed from Havlak/LoopTesterApp.som of ""Are We Fast Yet"": Copyright 2011 Google Inc. (Apache License 2.0;
LICENSES.md)."
Class {
	#name : #HavlakLoopTesterApp,
	#superclass : #IdentityObject,
	#instVars : [ #cfg, #lsg ],
	#category : 'AWFY-Havlak'
}

{ #category : #initialization }
HavlakLoopTesterApp >> initialize [
	cfg := HavlakControlFlowGraph new.
	lsg := HavlakLoopStructureGraph new.
	cfg createNode: 1
]

{ #category : #building }
HavlakLoopTesterApp >> buildDiamond: start [
	HavlakBasicBlockEdge new initialize: cfg from: start to: start + 1.
	HavlakBasicBlockEdge new initialize: cfg from: start to: start + 2.
	HavlakBasicBlockEdge new initialize: cfg from: start + 1 to: start + 3.
	HavlakBasicBlockEdge new initialize: cfg from: start + 2 to: start + 3.
	^ start + 3
]

{ #category : #building }
HavlakLoopTesterApp >> buildConnect: start end: end [
	HavlakBasicBlockEdge new initialize: cfg from: start to: end
]

{ #category : #building }
HavlakLoopTesterApp >> buildStraight: start n: n [
	0 to: n - 1 do: [ :i | self buildConnect: start + i end: start + i + 1 ].
	^ start + n
]

{ #category : #building }
HavlakLoopTesterApp >> buildBaseLoop: from [
	| header diamond1 d11 diamond2 footer |
	header := self buildStraight: from n: 1.
	diamond1 := self buildDiamond: header.
	d11 := self buildStraight: diamond1 n: 1.
	diamond2 := self buildDiamond: d11.
	footer := self buildStraight: diamond2 n: 1.
	self buildConnect: diamond2 end: d11.
	self buildConnect: diamond1 end: header.
	self buildConnect: footer end: from.
	^ self buildStraight: footer n: 1
]

{ #category : #running }
HavlakLoopTesterApp >> main: numDummyLoops loop: findLoopIterations p: parLoops p: pparLoops p: ppparLoops [
	"Answer the number of loops found in one structure by numDummyLoops searches and one more, and the number of
	blocks. The findLoopIterations searches after them each have a structure of their own."
	self constructSimpleCFG.
	self addDummyLoops: numDummyLoops.
	self constructCFG: parLoops p: pparLoops p: ppparLoops.
	self findLoops: lsg.
	findLoopIterations timesRepeat: [ self findLoops: HavlakLoopStructureGraph new ].
	lsg calculateNestingLevel.
	^ Array with: lsg numLoops with: cfg numNodes
]

{ #category : #building }
HavlakLoopTesterApp >> constructCFG: parLoops p: pparLoops p: ppparLoops [
	| var n |
	n := 3.
	parLoops timesRepeat: [
		cfg createNode: n + 1.
		self buildConnect: 2 end: n + 1.
		n := n + 1.
		pparLoops timesRepeat: [
			| top bottom |
			top := n.
			n := self buildStraight: n n: 1.
			ppparLoops timesRepeat: [ n := self buildBaseLoop: n ].
			bottom := self buildStraight: n n: 1.
			self buildConnect: n end: top.
			n := bottom ].
		self buildConnect: n end: 1 ]
]

{ #category : #building }
HavlakLoopTesterApp >> constructSimpleCFG [
	cfg createNode: 1.
	self buildBaseLoop: 1.
	cfg createNode: 2.
	HavlakBasicBlockEdge new initialize: cfg from: 1 to: 3
]

{ #category : #running }
HavlakLoopTesterApp >> addDummyLoops: numDummyLoops [
	numDummyLoops timesRepeat: [ self findLoops: lsg ]
]

{ #category : #running }
HavlakLoopTesterApp >> findLoops: loopStructure [
	(HavlakLoopFinder new initialize: cfg lsg: loopStructure) findLoops
]
