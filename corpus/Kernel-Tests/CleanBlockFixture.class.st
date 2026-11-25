"Fixture of CleanBlockTest (branch TESSERA, ADR-T01 F row H10; the TESSERA session's decision
T18; slice tessera-hood-blocks): methods whose blocks are clean or not, for every reason, and an
actor behaviour that rebuilds a clean block from its class, selector, index and captured values
and evaluates it in its own turn, the way a TESSERA home runs a block request (TESSERA §1.2). The
instance variable count and the class variable Limit are what the refused blocks refer to."
Class {
	#name : #CleanBlockFixture,
	#superclass : #IdentityObject,
	#instVars : [ 'count' ],
	#classVars : [ 'Limit' ],
	#category : 'Kernel-Tests'
}

{ #category : #'instance creation' }
CleanBlockFixture class >> newActorBehaviour: arguments [
	"The init turn of the rebuilding actor."
	^ self new
]

{ #category : #blocks }
CleanBlockFixture >> blockOver: anInteger string: aString symbol: aSymbol standIn: aStandIn [
	"The method's one block, clean, of one argument over four captured values — the method's
	arguments, immutable bindings in slot order."
	^ [ :x | { anInteger + x. aString , '!'. aSymbol. aStandIn } ]
]

{ #category : #blocks }
CleanBlockFixture >> blockOverTemporaries [
	"A clean block of no argument over two assign-once temporaries (ADR-012), a before b."
	| a b |
	a := 3.
	b := a * 4.
	^ [ a - b ]
]

{ #category : #blocks }
CleanBlockFixture >> blockOverNothing [
	"A clean block of two arguments that captures nothing."
	^ [ :x :y | x * y ]
]

{ #category : #blocks }
CleanBlockFixture >> nestedBlocks: anInteger [
	"Thirteen blocks, in the order of their indices: the closures of the top-level ones in an
	Array. Block 2 is nested in block 1, block 10 in block 9 and block 13 in block 12; the ifTrue:
	block of block 8 is inlined and none. Clean: 1 (anInteger), 2 (x, then anInteger), 12 (its
	own var cell). Refused: 3 #mutableCell, 4 #receiver (self), 5 #receiver (an instance
	variable), 6 #classVariable, 7 #thisContext, 8 #nonLocalReturn, 9 and 10 #nonLocalReturn (the
	^ of the nested block), 11 #receiver (super), 13 #mutableCell (block 12's cell)."
	| var total |
	total := 0.
	^ {
		[ :x | [ :y | x + y + anInteger ] ].
		[ total := total + 1 ].
		[ self ].
		[ count ].
		[ Limit ].
		[ thisContext ].
		[ :x | x > 0 ifTrue: [ ^ x ]. x ].
		[ :x | [ ^ x ] ].
		[ super printString ].
		[ | var cell | cell := 0. #(1 2) do: [ :e | cell := cell + e ]. cell ] }
]

{ #category : #turns }
CleanBlockFixture >> runBlockRequest: anArray [
	"A block request's turn, anArray { className. selector. blockIndex. copiedValues. argument }:
	the method found here by its class's name and its selector, its clean block at blockIndex
	rebuilt over copiedValues in this actor's process and evaluated with argument; answers the
	block's value (an Array of it as a read-only copy, which may cross the reply) and whether the
	rebuilt closure describes itself with the same method and index."
	| method closure parts value |
	method := (Smalltalk at: (anArray at: 1)) >> (anArray at: 2).
	closure := method cleanBlockAt: (anArray at: 3) copying: (anArray at: 4).
	parts := closure cleanParts.
	value := closure value: (anArray at: 5).
	^ {
		(value isKindOf: Array) ifTrue: [ value asReadOnlyCopy ] ifFalse: [ value ].
		(parts at: 1) == method and: [ (parts at: 2) = (anArray at: 3) ] } asReadOnlyCopy
]

{ #category : #turns }
CleanBlockFixture >> refuseIndex: anInteger of: aClassName selector: aSelector [
	"A turn that rebuilds what no clean block is: answers the refusal's reason."
	^ [ ((Smalltalk at: aClassName) >> aSelector) cleanBlockAt: anInteger copying: #().
		#rebuilt ]
		on: CleanBlockError do: [ :e | e return: e reason ]
]
