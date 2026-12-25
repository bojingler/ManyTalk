"A clean block described and rebuilt (branch TESSERA, ADR-T01 F row H10; the branch's decision
T18; slice tessera-hood-blocks): BlockClosure >> cleanParts takes a clean closure apart
into its home method, its block's index and its captured values, and CompiledMethod >>
cleanBlockAt:copying: makes an equal closure from them — in this process, inside a transaction,
and in another actor that finds the method by its class's name and selector, the values crossing
as a request's arguments (TESSERA §1.2's block request, edition 16 R2's block value). Each
refusal of cleanParts (self, super, an instance variable, a class variable, thisContext, a var
cell of an outer scope, a non-local return) and of cleanBlockAt:copying: (no such block, an
unclean block, not an Array, a wrong count) is a CleanBlockError naming its reason; blocks,
blockCount and isCleanBlockAt: enumerate a method with nested blocks in the documented order.
The primitives are guards in Level 0's speculative attempts, so these tests also run under
--level0 and --level0=broad as well as under both executors (CleanBlockFixture)."
Class {
	#name : #CleanBlockTest,
	#superclass : #TestCase,
	#category : 'Kernel-Tests'
}

{ #category : #fixture }
CleanBlockTest >> standIn [
	^ RemoteStandIn for: RemoteStandInFixture oid: #[0 1 2 3 4 5 6 7 8 9 10 11 12 13 14 15] timeline: 7
]

{ #category : #fixture }
CleanBlockTest >> fourValueBlock [
	"The fixture's clean block over an Integer, a String, a Symbol and a stand-in."
	^ CleanBlockFixture new blockOver: 40 string: 'clean' symbol: #shipped standIn: self standIn
]

{ #category : #fixture }
CleanBlockTest >> assertFourValueResult: anArray [
	"What the four-value block answers for 2. The stand-in is compared by ==: every other
	message to it is forwarded."
	self assert: 4 equals: anArray size.
	self assert: 42 equals: (anArray at: 1).
	self assert: 'clean!' equals: (anArray at: 2).
	self assert: #shipped equals: (anArray at: 3).
	self assert: (anArray at: 4) == self standIn
]

{ #category : #fixture }
CleanBlockTest >> reasonOf: aBlock [
	"The reason of the CleanBlockError aBlock signals, or #none."
	^ [ aBlock value. #none ] on: CleanBlockError do: [ :e | e return: e reason ]
]

{ #category : #tests }
CleanBlockTest >> testCleanPartsAreTheHomeMethodTheIndexAndTheCopiedValues [
	| parts values |
	parts := self fourValueBlock cleanParts.
	self assert: parts isReadOnly.
	self assert: 3 equals: parts size.
	self assert: (parts at: 1) == (CleanBlockFixture >> #blockOver:string:symbol:standIn:).
	self assert: 1 equals: (parts at: 2).
	values := parts at: 3.
	self assert: values isReadOnly.
	self assert: 4 equals: values size.
	self assert: 40 equals: (values at: 1).
	self assert: 'clean' equals: (values at: 2).
	self assert: #shipped equals: (values at: 3).
	self assert: (values at: 4) == self standIn.
	self should: [ values at: 1 put: 0 ] raise: ImmutableError
]

{ #category : #tests }
CleanBlockTest >> testTheCopiedValuesFollowTheManifestsOrder [
	"Assign-once temporaries in slot order; a block that captures nothing has no values."
	| block parts nothing |
	block := CleanBlockFixture new blockOverTemporaries.
	parts := block cleanParts.
	self assert: #(3 12) asArray equals: (parts at: 3) asArray.
	self assert: #(#a #b) asArray equals: block captureManifest immutableBindingNames.
	nothing := CleanBlockFixture new blockOverNothing cleanParts.
	self assert: #() asArray equals: (nothing at: 3) asArray
]

{ #category : #tests }
CleanBlockTest >> testACleanBlockRoundTripsToAnEqualResult [
	| block parts rebuilt |
	block := self fourValueBlock.
	parts := block cleanParts.
	rebuilt := (parts at: 1) cleanBlockAt: (parts at: 2) copying: (parts at: 3).
	self assert: rebuilt isBlock.
	self deny: rebuilt == block.
	self assert: 1 equals: rebuilt numArgs.
	self assertFourValueResult: (rebuilt value: 2).
	self assertFourValueResult: (block value: 2).
	"The rebuilt closure describes itself as the original does."
	self assert: (rebuilt cleanParts at: 1) == (parts at: 1).
	self assert: (rebuilt cleanParts at: 2) equals: (parts at: 2).
	self assert: (rebuilt cleanParts at: 3) asArray size equals: 4.
	self assert: ((rebuilt cleanParts at: 3) at: 2) equals: 'clean'
]

{ #category : #tests }
CleanBlockTest >> testRebuildingTakesOtherValues [
	| rebuilt product |
	rebuilt := (CleanBlockFixture >> #blockOverTemporaries) cleanBlockAt: 1 copying: { 100. 1 }.
	self assert: 99 equals: rebuilt value.
	product := (CleanBlockFixture >> #blockOverNothing) cleanBlockAt: 1 copying: #().
	self assert: 42 equals: (product value: 6 value: 7)
]

{ #category : #tests }
CleanBlockTest >> testNestedBlocksRebuildWithTheirOuterValues [
	"Block 2 sits in block 1 and captures block 1's argument (level 1) and the method's (level
	2): its values come in that order and a rebuilt closure reads each at its level."
	| inner parts rebuilt ownCell |
	inner := ((CleanBlockFixture new nestedBlocks: 100) at: 1) value: 20.
	self assert: 123 equals: (inner value: 3).
	parts := inner cleanParts.
	self assert: 2 equals: (parts at: 2).
	self assert: #(20 100) asArray equals: (parts at: 3) asArray.
	rebuilt := (parts at: 1) cleanBlockAt: 2 copying: #(1 1000).
	self assert: 1004 equals: (rebuilt value: 3).
	"Block 12 keeps its own var cell, which its nested block 13 writes: it is clean."
	ownCell := (CleanBlockFixture >> #nestedBlocks:) cleanBlockAt: 12 copying: #().
	self assert: 3 equals: ownCell value
]

{ #category : #tests }
CleanBlockTest >> testARoundTripInsideATransaction [
	| answer |
	answer := Transaction atomic: [ | parts |
		parts := self fourValueBlock cleanParts.
		((parts at: 1) cleanBlockAt: (parts at: 2) copying: (parts at: 3)) value: 2 ].
	self assertFourValueResult: answer
]

{ #category : #tests }
CleanBlockTest >> testARoundTripThroughAnotherActor [
	"The description's values cross as a request's arguments with the class's name, the selector
	and the index; the actor finds the method and rebuilds the block in its own turn."
	| parts actor answer refused |
	parts := self fourValueBlock cleanParts.
	actor := (Actor spawn: CleanBlockFixture) reference.
	answer := (actor
		request: #runBlockRequest:
		with: {
			(parts at: 1) methodClass name.
			(parts at: 1) selector.
			parts at: 2.
			parts at: 3.
			2 } asReadOnlyCopy) value.
	self assertFourValueResult: (answer at: 1).
	self assert: (answer at: 2).
	refused := (actor
		request: #refuseIndex:of:selector:
		withArguments: { 3. #CleanBlockFixture. #nestedBlocks: }) value.
	self assert: #mutableCell equals: refused
]

{ #category : #tests }
CleanBlockTest >> testAnOwnedCapturedValueDoesNotCrossToAnotherActor [
	"cleanParts answers what the closure holds, an owned collection too; the read-only Arrays
	launder nothing, so the boundary refuses the request that would carry it."
	| owned parts actor |
	owned := OrderedCollection with: 1.
	parts := (CleanBlockFixture new blockOver: 1 string: 'x' symbol: #x standIn: owned) cleanParts.
	self assert: ((parts at: 3) at: 4) == owned.
	actor := (Actor spawn: CleanBlockFixture) reference.
	self
		should: [
			actor
				request: #runBlockRequest:
				with: { #CleanBlockFixture. #blockOver:string:symbol:standIn:. 1. parts at: 3. 2 }
					asReadOnlyCopy ]
		raise: BoundaryViolation
]

{ #category : #tests }
CleanBlockTest >> testEveryRefusalOfCleanPartsNamesItsReason [
	| closures inner |
	closures := CleanBlockFixture new nestedBlocks: 1.
	self assert: #mutableCell equals: (self reasonOf: [ (closures at: 2) cleanParts ]).
	self assert: #receiver equals: (self reasonOf: [ (closures at: 3) cleanParts ]).
	self assert: #receiver equals: (self reasonOf: [ (closures at: 4) cleanParts ]).
	self assert: #classVariable equals: (self reasonOf: [ (closures at: 5) cleanParts ]).
	self assert: #thisContext equals: (self reasonOf: [ (closures at: 6) cleanParts ]).
	self assert: #nonLocalReturn equals: (self reasonOf: [ (closures at: 7) cleanParts ]).
	self assert: #nonLocalReturn equals: (self reasonOf: [ (closures at: 8) cleanParts ]).
	self assert: #receiver equals: (self reasonOf: [ (closures at: 9) cleanParts ]).
	self assert: #none equals: (self reasonOf: [ (closures at: 1) cleanParts ]).
	self assert: #none equals: (self reasonOf: [ (closures at: 10) cleanParts ]).
	inner := (closures at: 8) value: 1.
	self assert: #nonLocalReturn equals: (self reasonOf: [ inner cleanParts ]).
	self deny: (closures at: 3) isClean.
	self assert: (closures at: 1) isClean.
	self assert: #receiver equals: (closures at: 3) cleanRefusal.
	self assert: nil equals: (closures at: 1) cleanRefusal
]

{ #category : #tests }
CleanBlockTest >> testEveryRefusalOfCleanBlockAtCopyingNamesItsReason [
	| method |
	method := CleanBlockFixture >> #nestedBlocks:.
	self assert: #noSuchBlock equals: (self reasonOf: [ method cleanBlockAt: 0 copying: #() ]).
	self assert: #noSuchBlock equals: (self reasonOf: [ method cleanBlockAt: 14 copying: #() ]).
	self assert: #noSuchBlock equals: (self reasonOf: [ method cleanBlockAt: #one copying: #() ]).
	self assert: #mutableCell equals: (self reasonOf: [ method cleanBlockAt: 3 copying: #() ]).
	self assert: #receiver equals: (self reasonOf: [ method cleanBlockAt: 4 copying: #() ]).
	self assert: #classVariable equals: (self reasonOf: [ method cleanBlockAt: 6 copying: #() ]).
	self assert: #thisContext equals: (self reasonOf: [ method cleanBlockAt: 7 copying: #() ]).
	self assert: #nonLocalReturn equals: (self reasonOf: [ method cleanBlockAt: 10 copying: #() ]).
	self assert: #notAnArray equals: (self reasonOf: [ method cleanBlockAt: 1 copying: 5 ]).
	self assert: #valueCount equals: (self reasonOf: [ method cleanBlockAt: 1 copying: #() ]).
	self assert: #valueCount equals: (self reasonOf: [ method cleanBlockAt: 2 copying: #(1) ])
]

{ #category : #tests }
CleanBlockTest >> testBlocksAreCountedDepthFirstInLiteralOrder [
	| method blocks closures |
	method := CleanBlockFixture >> #nestedBlocks:.
	blocks := method blocks.
	self assert: 13 equals: method blockCount.
	self assert: 13 equals: blocks size.
	self
		assert: #(true true false false false false false false false false false true false) asArray
		equals: ((1 to: 13) collect: [ :i | method isCleanBlockAt: i ]) asArray.
	self deny: (method isCleanBlockAt: 0).
	self deny: (method isCleanBlockAt: 14).
	"The top-level closures' blocks sit at 1, 3, 4, ..., 9, 11, 12: block 2 is in block 1, block 10
	in block 9, block 13 in block 12."
	closures := CleanBlockFixture new nestedBlocks: 1.
	#(1 3 4 5 6 7 8 9 11 12) withIndexDo: [ :index :k |
		self assert: (blocks at: index) == (closures at: k) compiledBlock ].
	self assert: (blocks at: 2) == (((closures at: 1) value: 1) compiledBlock).
	self assert: (blocks at: 10) == (((closures at: 8) value: 1) compiledBlock).
	blocks do: [ :each | self assert: each method == method ].
	self assert: 0 equals: (CleanBlockTest >> #standIn) blockCount
]

{ #category : #tests }
CleanBlockTest >> testABlockNestedAsDeepAsTheSourceLikesIsJudged [
	"The walk over the blocks nested in a block keeps its place in the heap, not on the native stack,
	and knows no bound: 300 deep, where it once ended the virtual machine at 256."
	| source parts var block |
	source := (1 to: 300) inject: '1' into: [ :all :each | '[ ' , all , ' ]' ].
	block := Compiler evaluate: source.
	self assert: block cleanRefusal isNil.
	parts := block cleanParts.
	self assert: (parts at: 2) equals: 1.
	self assert: (parts at: 1) blockCount equals: 300.
	block := Compiler evaluate: ((1 to: 300) inject: 'thisContext' into: [ :all :each | '[ ' , all , ' ]' ]).
	self assert: block cleanRefusal equals: #thisContext
]
