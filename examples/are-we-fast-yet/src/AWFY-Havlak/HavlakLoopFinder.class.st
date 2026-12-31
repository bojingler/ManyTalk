"Finds the loops of a control flow graph, and enters them in a loop structure graph. The blocks are numbered in the
order in which a walk into the depth meets them; a way back to a block that such a walk is still in is a loop.
type tells of each block whether a loop begins there, and of which kind: #BBNonHeader, #BBReducible, #BBSelf,
#BBIrreducible or #BBDead.
Changed from Havlak/HavlakLoopFinder.som of ""Are We Fast Yet"": Copyright 2011 Google Inc. (Apache License 2.0;
LICENSES.md)."
Class {
	#name : #HavlakLoopFinder,
	#superclass : #IdentityObject,
	#instVars : [ #cfg, #lsg, #nonBackPreds, #backPreds, #number, #maxSize, #header, #type, #last, #nodes ],
	#category : 'AWFY-Havlak'
}

{ #category : #initialization }
HavlakLoopFinder >> initialize: aControlFlowGraph lsg: aLoopStructureGraph [
	cfg := aControlFlowGraph.
	lsg := aLoopStructureGraph.
	nonBackPreds := SomVector new.
	backPreds := SomVector new.
	number := SomIdentityDictionary new.
	maxSize := 0
]

{ #category : #constants }
HavlakLoopFinder >> unvisited [
	^ 2147483647
]

{ #category : #constants }
HavlakLoopFinder >> maxNonBackPreds [
	^ 32 * 1024
]

{ #category : #private }
HavlakLoopFinder >> isAncestor: w v: v [
	^ w <= v and: [ v <= (last at: w) ]
]

{ #category : #private }
HavlakLoopFinder >> doDFS: currentNode current: current [
	| var lastId outerBlocks |
	(nodes at: current) initNode: currentNode dfs: current.
	number at: currentNode put: current.
	lastId := current.
	outerBlocks := currentNode outEdges.
	1 to: outerBlocks size do: [ :i |
		| target |
		target := outerBlocks at: i.
		(number at: target) = self unvisited ifTrue: [
			lastId := self doDFS: target current: lastId + 1 ] ].
	last at: current put: lastId.
	^ lastId
]

{ #category : #private }
HavlakLoopFinder >> initAllNodes [
	cfg basicBlocks forEach: [ :bb | number at: bb put: self unvisited ].
	self doDFS: cfg startBasicBlock current: 1
]

{ #category : #private }
HavlakLoopFinder >> identifyEdges: size [
	1 to: size do: [ :w |
		| nodeW |
		header at: w put: 1.
		type at: w put: #BBNonHeader.
		nodeW := (nodes at: w) bb.
		nodeW isNil
			ifTrue: [ type at: w put: #BBDead ]
			ifFalse: [ self processEdges: nodeW w: w ] ]
]

{ #category : #private }
HavlakLoopFinder >> processEdges: nodeW w: w [
	nodeW numPred > 0 ifTrue: [
		nodeW inEdges forEach: [ :nodeV |
			| v |
			v := number at: nodeV.
			v ~= self unvisited ifTrue: [
				(self isAncestor: w v: v)
					ifTrue: [ (backPreds at: w) append: v ]
					ifFalse: [ (nonBackPreds at: w) add: v ] ] ] ]
]

{ #category : #finding }
HavlakLoopFinder >> findLoops [
	| size |
	cfg startBasicBlock isNil ifTrue: [ ^ self ].
	size := cfg numNodes.
	nonBackPreds removeAll.
	backPreds removeAll.
	number removeAll.
	size > maxSize ifTrue: [
		header := Array new: size.
		type := Array new: size.
		last := Array new: size.
		nodes := Array new: size.
		maxSize := size ].
	1 to: size do: [ :i |
		nonBackPreds append: SomSet new.
		backPreds append: SomVector new.
		nodes at: i put: HavlakUnionFindNode new ].
	self initAllNodes.
	self identifyEdges: size.
	header at: 1 put: 1.
	size to: 1 by: -1 do: [ :w |
		| nodePool nodeW |
		nodePool := SomVector new.
		nodeW := (nodes at: w) bb.
		nodeW notNil ifTrue: [
			| workList |
			self stepD: w nodePool: nodePool.
			workList := SomVector new.
			nodePool forEach: [ :node | workList append: node ].
			nodePool size ~= 0 ifTrue: [ type at: w put: #BBReducible ].
			[ workList isEmpty ] whileFalse: [
				| x nonBackSize |
				x := workList removeFirst.
				nonBackSize := (nonBackPreds at: x dfsNumber) size.
				nonBackSize > self maxNonBackPreds ifTrue: [ ^ self ].
				self stepEProcessNonBackPreds: w nodePool: nodePool workList: workList x: x ].
			(nodePool size > 0 or: [ (type at: w) = #BBSelf ]) ifTrue: [
				| loop |
				loop := lsg createNewLoop: nodeW reducible: (type at: w) ~= #BBIrreducible.
				self setLoopAttribute: w nodePool: nodePool loop: loop ] ] ]
]

{ #category : #private }
HavlakLoopFinder >> stepD: w nodePool: nodePool [
	(backPreds at: w) forEach: [ :v |
		v ~= w
			ifTrue: [ nodePool append: (nodes at: v) findSet ]
			ifFalse: [ type at: w put: #BBSelf ] ]
]

{ #category : #private }
HavlakLoopFinder >> stepEProcessNonBackPreds: w nodePool: nodePool workList: workList x: x [
	(nonBackPreds at: x dfsNumber) forEach: [ :each |
		| y ydash |
		y := nodes at: each.
		ydash := y findSet.
		(self isAncestor: w v: ydash dfsNumber) not
			ifTrue: [
				type at: w put: #BBIrreducible.
				(nonBackPreds at: w) add: ydash dfsNumber ]
			ifFalse: [
				ydash dfsNumber ~= w ifTrue: [
					(nodePool hasSome: [ :node | node == ydash ]) ifFalse: [
						workList append: ydash.
						nodePool append: ydash ] ] ] ]
]

{ #category : #private }
HavlakLoopFinder >> setLoopAttribute: w nodePool: nodePool loop: loop [
	(nodes at: w) loop: loop.
	nodePool forEach: [ :node |
		header at: node dfsNumber put: w.
		node union: (nodes at: w).
		node loop notNil
			ifTrue: [ node loop parent: loop ]
			ifFalse: [ loop addNode: node bb ] ]
]
