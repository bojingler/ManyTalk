"Context >> tempNames (spec §28.1; ADR-011 D.1): the names of the bindings an activation
imported from its lexical environment — nothing for a method activation, the capture manifest's
bindings for a block activation, nested blocks included — and the child-side leg: inside an
independent child, thisContext tempNames names the bindings the plan established and nothing
else (the conformance leg is ConformanceClosuresTest >> testReflectionInsideTheChildSeesImportedBindingsOnly,
F-34.3-041). Also the manifest's name accessors the method rests on."
Class {
	#name : #ContextReflectionTest,
	#superclass : #TestCase,
	#category : 'Kernel-Tests'
}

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
