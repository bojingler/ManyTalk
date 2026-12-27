"Context >> tempNames (spec §28.1; ADR-011 D.1): the names of the bindings an activation
imported from its lexical environment — nothing for a method activation, the capture manifest's
bindings for a block activation, nested blocks included — and the child-side leg: inside an
independent child, thisContext tempNames names the bindings the plan established and nothing
else (the conformance leg is ConformanceClosuresTest >> testReflectionInsideTheChildSeesImportedBindingsOnly,
F-34.3-041). Also the manifest's name accessors the method rests on. And the identification of an
activation, its selector and its text, for a method's and a block's, live and after its exit, in every
kind of process, and by a process that it does not belong to (§28.1)."
Class {
	#name : #ContextReflectionTest,
	#superclass : #TestCase,
	#category : 'Kernel-Tests'
}

{ #category : #fixture }
ContextReflectionTest class >> here [
	^ thisContext
]

{ #category : #fixture }
ContextReflectionTest class >> evaluate: aBlock [
	"A literal block that is sent value itself may be inlined, and has no activation then."
	^ aBlock value
]

{ #category : #fixture }
ContextReflectionTest class >> identityOf: aContext [
	"What identifies an activation, as one text: its selector, and how it prints."
	^ aContext selector asString , ' ' , aContext printString
]

{ #category : #fixture }
ContextReflectionTest class >> lendWhileRunning: slots by: footprint [
	"Store the context of this activation and of a block in it into slots, lend them to a child, and
	answer what the child reads off them while both activations run."
	slots at: 1 put: thisContext.
	^ self evaluate: [
		slots at: 2 put: thisContext.
		TaskScope run: [ :scope |
			(scope
				fork: [ (ContextReflectionTest identityOf: (slots at: 1)) , ', ' , (ContextReflectionTest identityOf: (slots at: 2)) ]
				under: (BorrowRequest readOnly: footprint)) value ] ]
]

{ #category : #fixture }
ContextReflectionTest >> namesSeenBy: aBlock [
	"Evaluate aBlock, a non-inlined block activation, which answers thisContext tempNames."
	^ aBlock value
]

{ #category : #tests }
ContextReflectionTest >> testMethodActivationImportsNothing [
	self assert: #() asArray equals: thisContext tempNames.
	self deny: thisContext isBlockContext
]

{ #category : #tests }
ContextReflectionTest >> testBlockActivationNamesItsImportedBindings [
	| counter unused block names |
	counter := 1.
	unused := 2.
	block := [ counter + 1. thisContext tempNames ].
	names := self namesSeenBy: block.
	self assert: #(counter) asArray equals: names.
	self deny: (names includes: #unused).
	self deny: (names includes: #self).
	self assert: unused = 2
]

{ #category : #tests }
ContextReflectionTest >> testNestedBlockDependenciesAreIncludedOnce [
	| counter other block names |
	counter := 1.
	other := 2.
	block := [ #(1) collect: [ :each | each + counter + other ]. counter + 1. thisContext tempNames ].
	names := self namesSeenBy: block.
	self assert: (names includes: #counter).
	self assert: (names includes: #other).
	self assert: 2 equals: names size
]

{ #category : #tests }
ContextReflectionTest >> testManifestNameAccessors [
	"A var temporary is a mutable cell of the manifest, an assign-once temporary an immutable
	binding (ADR-012 §4); the block's own argument is neither."
	| var counter bound manifest |
	counter := 0.
	bound := 1.
	manifest := [ :x | x + counter + bound ] compiledBlock captureManifest.
	self assert: #(counter) asArray equals: manifest mutableCellNames.
	self assert: #(bound) asArray equals: manifest immutableBindingNames.
	self assert: (manifest includesBinding: #counter).
	self assert: (manifest includesBinding: #bound).
	self deny: (manifest includesBinding: #x).
	self assert: #(bound counter) asArray equals: manifest allBindingNames.
	self assert: 3 equals: (manifest mutableCells first) size
]

{ #category : #tests }
ContextReflectionTest >> testAnActivationIsIdentifiedByItsMethod [
	"A block's activation by the method that the block is written in, however deep, and that once. In the
	text the class is the receiver's, also where the method is inherited."
	| selector text |
	selector := #testAnActivationIsIdentifiedByItsMethod.
	text := 'ContextReflectionTest>>testAnActivationIsIdentifiedByItsMethod'.
	self assert: selector equals: thisContext selector.
	self assert: text equals: thisContext printString.
	self assert: selector equals: (self class evaluate: [ thisContext selector ]).
	self assert: '[] in ' , text equals: (self class evaluate: [ thisContext printString ]).
	self assert: '[] in ' , text equals: (self class evaluate: [ self class evaluate: [ thisContext printString ] ]).
	self assert: '[] in ' , text equals: ([ Error signal: 'e' ] on: Error do: [ :e | e return: thisContext printString ]).
	self
		assert: 'inject:into: [] in OrderedCollection>>inject:into:'
		equals: ((OrderedCollection with: 1) inject: nil into: [ :all :each | self class identityOf: thisContext sender ])
]

{ #category : #tests }
ContextReflectionTest >> testAnActivationIsIdentifiedAfterItsExit [
	| var kept |
	self class evaluate: [ kept := thisContext ].
	self
		assert: 'testAnActivationIsIdentifiedAfterItsExit [] in ContextReflectionTest>>testAnActivationIsIdentifiedAfterItsExit'
		equals: (self class identityOf: kept).
	self namesSeenBy: [ kept := thisContext sender ].
	self assert: 'namesSeenBy: ContextReflectionTest>>namesSeenBy:' equals: (self class identityOf: kept)
]

{ #category : #tests }
ContextReflectionTest >> testTheBodyOfAChildIsIdentifiedByItsMethod [
	"It has no home, and its receiver is nil where the block does not use self: the class in the text is
	that of the method the block is written in."
	| text |
	text := '[] in ContextReflectionTest>>testTheBodyOfAChildIsIdentifiedByItsMethod'.
	self assert: #testTheBodyOfAChildIsIdentifiedByItsMethod equals: [ thisContext selector ] future value.
	self assert: text equals: [ thisContext printString ] future value.
	self assert: text equals: [ ContextReflectionTest evaluate: [ thisContext printString ] ] future value.
	self assert: text equals: (Task execute: [ thisContext printString ]) join.
	self assert: text equals: (TaskScope run: [ :scope | (scope fork: [ thisContext printString ]) value ]).
	self assert: { text. text } equals: ((Array with: 1 with: 2) parallelCollect: [ :x | thisContext printString ]).
	self assert: { text. text } equals: (Transaction atomic: [ (Array with: 1 with: 2) parallelCollect: [ :x | thisContext printString ] ]).
	self assert: text equals: [ thisContext printString ] asSafeCallable value.
	self assert: text equals: (Transaction atomic: [ thisContext printString ])
]

{ #category : #tests }
ContextReflectionTest >> testAnotherProcessIdentifiesAnActivationThatHasEnded [
	"What a settled child left in its storage: the reader learns which activation it was."
	| left text |
	text := 'testAnotherProcessIdentifiesAnActivationThatHasEnded [] in ContextReflectionTest>>testAnotherProcessIdentifiesAnActivationThatHasEnded'.
	left := TaskScope run: [ :scope |
		| child |
		child := scope fork: [ { thisContext. ContextReflectionTest evaluate: [ thisContext ]. ContextReflectionTest here } ].
		scope join.
		child value ].
	self assert: text equals: (self class identityOf: (left at: 1)).
	self assert: text equals: (self class identityOf: (left at: 2)).
	self assert: 'here ContextReflectionTest class>>here' equals: (self class identityOf: (left at: 3))
]

{ #category : #tests }
ContextReflectionTest >> testAnotherProcessIdentifiesAnActivationThatRuns [
	"A borrower meets the lender's activations while they run."
	| region slots |
	region := OwnedRegion create.
	slots := region allocateDuring: [ Array new: 2 ].
	self
		assert: 'lendWhileRunning:by: ContextReflectionTest class>>lendWhileRunning:by:, lendWhileRunning:by: [] in ContextReflectionTest class>>lendWhileRunning:by:'
		equals: (self class lendWhileRunning: slots by: (region registerRangeOf: slots from: 1 length: 2))
]
