"I generate the code that CodeGenerator generates, and record for each instruction which expression of the source it belongs to (spec §28.1: the source
position of an activation). Nothing of this is kept in a CompiledMethod. Who asks for a position has the method compiled by me again (SourcePositions).

node is the expression that is being generated, and blocks has the block of each open scope, nil for the method's. What a block or a method needs beside
its expressions, its return for example, belongs to none: the expression before it stands for it.

marks holds the instructions of the scope that is being generated, each as { its pc. the start and the end of its node }, the scopes around it below, and
tables those of each finished block, by its start in the source, and methodTable those of the method. merged, mergedTables and mergedInMethod hold in the
same way the blocks that are merged into a scope, in the order in which they begin, each as { its start. its end. its variables with their slots }."
Class {
	#name : #PositionedGenerator,
	#superclass : #CodeGenerator,
	#instVars : [ 'node', 'blocks', 'marks', 'tables', 'methodTable', 'merged', 'mergedTables', 'mergedInMethod' ],
	#category : 'Kernel-Compiler'
}

{ #category : #initialization }
PositionedGenerator >> setContext: aScopeAnalyser policy: aSymbol [
	super setContext: aScopeAnalyser policy: aSymbol.
	marks := OrderedCollection new.
	blocks := OrderedCollection new.
	tables := Dictionary new.
	merged := OrderedCollection new.
	mergedTables := Dictionary new
]

{ #category : #accessing }
PositionedGenerator >> methodTable [
	^ methodTable
]

{ #category : #accessing }
PositionedGenerator >> tableOfBlockAt: anOffset [
	^ tables at: anOffset
]

{ #category : #accessing }
PositionedGenerator >> mergedInMethod [
	^ mergedInMethod
]

{ #category : #accessing }
PositionedGenerator >> mergedInBlockAt: anOffset [
	^ mergedTables at: anOffset
]

{ #category : #private }
PositionedGenerator >> at: aNode do: aBlock [
	"The value of aBlock, which generates aNode: what it emits belongs there, but for what its parts emit."
	| outer answer |
	outer := node.
	node := aNode.
	answer := aBlock value.
	node := outer.
	^ answer
]

{ #category : #expressions }
PositionedGenerator >> expression: aNode [
	^ self at: aNode do: [ super expression: aNode ]
]

{ #category : #statements }
PositionedGenerator >> effect: aNode [
	^ self at: aNode do: [ super effect: aNode ]
]

{ #category : #statements }
PositionedGenerator >> bindFacility: aNode [
	^ self at: aNode do: [ super bindFacility: aNode ]
]

{ #category : #closures }
PositionedGenerator >> closure: aBlockNode [
	^ self at: aBlockNode do: [ super closure: aBlockNode ]
]

{ #category : #scopes }
PositionedGenerator >> pushScope: aBoolean [
	marks addLast: OrderedCollection new.
	merged addLast: OrderedCollection new.
	blocks addLast: node.
	^ super pushScope: aBoolean
]

{ #category : #scopes }
PositionedGenerator >> popScope [
	| ended endedMerged block |
	ended := marks removeLast.
	endedMerged := merged removeLast.
	block := blocks removeLast.
	block isNil
		ifTrue: [
			methodTable := ended.
			mergedInMethod := endedMerged ]
		ifFalse: [
			tables at: block start put: ended.
			mergedTables at: block start put: endedMerged ].
	^ super popScope
]

{ #category : #'inlined blocks' }
PositionedGenerator >> beginInlined: aBlockNode paramKind: aKind [
	| frame variables |
	frame := super beginInlined: aBlockNode paramKind: aKind.
	variables := Dictionary new.
	(aBlockNode arguments , aBlockNode temporaries) do: [ :each | variables at: each name asSymbol put: (self scope lookup: each name) ].
	merged last addLast: { aBlockNode start. aBlockNode end. variables }.
	^ frame
]

{ #category : #emitting }
PositionedGenerator >> emitSend: aSelector arity: anArity super: aBoolean at: aNode [
	"A message of a cascade has a node of its own."
	^ self at: aNode do: [ super emitSend: aSelector arity: anArity super: aBoolean at: aNode ]
]

{ #category : #emitting }
PositionedGenerator >> emit: aMnemonic a: anA b: aB [
	node == blocks last ifFalse: [ marks last addLast: { self pc. node start. node end } ].
	^ super emit: aMnemonic a: anA b: aB
]
