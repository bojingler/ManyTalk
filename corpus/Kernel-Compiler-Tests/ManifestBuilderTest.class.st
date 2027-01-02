"ManifestBuilder against mt-compiler's tests/semantics.rs (§6.8.3, §6.8.8, §6.9.6; ADR-012;
ADR-021 B.1; slice WS-B6.2): the capture manifests of the blocks the CodeGenerator compiles for the
semantics suite's Point context — dependencies classified as immutable bindings and mutable cells
and propagated from nested blocks with their scope levels, the self reference from the receiver, an
instance variable or super and not from thisContext, a class variable or a global, nothing captured
from an unused outer variable, the home descriptor —, the non-local-return flags of blocks and
manifests, the temporaries' slot kinds and popBindTemporary, and the entries' order, which is the
heap manifest's (CaptureManifest::entries: by level, then index, self last)."
Class {
	#name : #ManifestBuilderTest,
	#superclass : #TestCase,
	#category : 'Kernel-Compiler-Tests'
}

{ #category : #helpers }
ManifestBuilderTest >> compile: aString [
	"semantics.rs's compile: the Point context, #immutable, verified."
	| context |
	context := ScopeAnalyser named: #Point instanceVariables: #(#x #y) classVariables: #(#Registry) meta: false.
	context bePermissive.
	^ (CodeGenerator context: context policy: #immutable) compileMethod: (Parser parseMethod: aString)
]

{ #category : #helpers }
ManifestBuilderTest >> blocksOf: aModel [
	^ (aModel literals select: [ :each | each isKindOf: BlockModel ]) asArray
]

{ #category : #helpers }
ManifestBuilderTest >> mnemonicsOf: aByteArray [
	| mnemonics |
	mnemonics := OrderedCollection new.
	Bytecodes instructionsOf: aByteArray do: [ :pc :decoded | mnemonics add: (Array with: (decoded at: 1) with: (decoded at: 2)) ].
	^ mnemonics asArray
]

{ #category : #helpers }
ManifestBuilderTest >> entry: aName kind: aKind level: aLevel index: anIndex [
	^ ManifestModel entryNamed: aName kind: aKind level: aLevel index: anIndex
]

{ #category : #tests }
ManifestBuilderTest >> testManifestsClassifyDependenciesAndPropagateFromNestedBlocks [
	"semantics.rs manifests_classify_dependencies_and_propagate_from_nested_blocks."
	| outer inner var model |
	model := self compile: 'foo: arg | var tmp | ^ [ :x | [ tmp := arg + x. self ] ]'.
	outer := (self blocksOf: model) first.
	self assert: outer homeDepth equals: 1.
	self assert: outer manifest entries equals: {
		self entry: #arg kind: #immutableBinding level: 1 index: 0.
		self entry: #tmp kind: #mutableCell level: 1 index: 1.
		ManifestModel selfEntry }.
	inner := (self blocksOf: outer) first.
	self assert: inner homeDepth equals: 2.
	self assert: inner manifest entries equals: {
		self entry: #x kind: #immutableBinding level: 1 index: 0.
		self entry: #arg kind: #immutableBinding level: 2 index: 0.
		self entry: #tmp kind: #mutableCell level: 2 index: 1.
		ManifestModel selfEntry }.
	self assert: inner manifest homeClassName equals: #Point.
	self assert: inner manifest homeSelector equals: #foo:.
	self assert: inner manifest homeDepth equals: 2.
	self deny: inner manifest hasNonLocalReturn.
	self assert: inner manifest immutableBindings equals: { #(#x 1 0) asArray. #(#arg 2 0) asArray }.
	self assert: inner manifest mutableCells equals: { #(#tmp 2 1) asArray }.
	self assert: inner manifest referencesSelf.
	"A block that uses nothing from outside has an empty manifest; an unused outer variable is not
	captured (§6.8.3)."
	model := self compile: 'foo: arg | tmp | tmp := arg. ^ [ 1 ]'.
	self assert: (self blocksOf: model) first manifest entries isEmpty
]

{ #category : #tests }
ManifestBuilderTest >> testSelfReferenceComesFromReceiverInstanceVariablesAndSuper [
	"semantics.rs self_reference_comes_from_receiver_instance_variables_and_super."
	#('foo ^ [ self ]' 'foo ^ [ x ]' 'foo ^ [ x := 1 ]' 'foo ^ [ super bar ]') do: [ :source |
		self assert: (self blocksOf: (self compile: source)) first manifest entries equals: { ManifestModel selfEntry } ].
	#('foo ^ [ thisContext ]' 'foo ^ [ Registry ]' 'foo ^ [ Transcript ]') do: [ :source |
		self assert: (self blocksOf: (self compile: source)) first manifest entries isEmpty ]
]

{ #category : #tests }
ManifestBuilderTest >> testNonLocalReturnFlags [
	"semantics.rs non_local_return_flags (§6.9.6): a ^ lexically inside a block flags it, its
	manifest's home descriptor and every enclosing block; a ^ in an inlined block inside a closure
	is the closure's non-local return; at method level it is a method return."
	| outer withReturn withoutReturn closure var model |
	model := self compile: 'foo ^ [ :a | a ifTrue: [ [ ^ a ] ] ifFalse: [ [ a ] ] ]'.
	outer := (self blocksOf: model) first.
	self assert: outer hasNonLocalReturn.
	self assert: outer manifest hasNonLocalReturn.
	withReturn := (self blocksOf: outer) at: 1.
	withoutReturn := (self blocksOf: outer) at: 2.
	self assert: withReturn hasNonLocalReturn.
	self deny: withoutReturn hasNonLocalReturn.
	self deny: withoutReturn manifest hasNonLocalReturn.
	closure := (self blocksOf: (self compile: 'foo ^ [ true ifTrue: [ ^ 1 ]. 2 ]')) first.
	self assert: closure hasNonLocalReturn.
	self assert: ((self mnemonicsOf: closure bytecodes) anySatisfy: [ :each | each first == #returnNonLocal ]).
	model := self compile: 'foo true ifTrue: [ ^ 1 ]. ^ 2'.
	self assert: (self blocksOf: model) isEmpty.
	self deny: ((self mnemonicsOf: model bytecodes) anySatisfy: [ :each | each first == #returnNonLocal ])
]

{ #category : #tests }
ManifestBuilderTest >> testTemporarySlotKinds [
	"semantics.rs temporary_slot_kinds (ADR-012): the inlined parameters are bindings in the
	method's frame, a var temporary a cell; a block's own assign-once temporary a binding; bindings
	are written by popBindTemporary, never stored."
	| model closure code |
	model := self compile: 'foo: a | var t | 1 to: 2 do: [ :i | t := i ]. a ifNotNil: [ :b | t := b ]. ^ [ :c | | u | u := c ]'.
	self assert: (model temps collect: [ :each | Array with: each name with: each kind ])
		equals: { #(#a #argument) asArray. #(#t #temporary) asArray. #(#i #binding) asArray. #(#b #binding) asArray }.
	self assert: model numArgs equals: 1.
	self assert: model numTemps equals: 4.
	closure := (self blocksOf: model) first.
	self assert: closure numArgs equals: 1.
	self assert: closure numTemps equals: 2.
	self assert: closure temps first kind equals: #argument.
	self assert: (closure temps at: 2) kind equals: #binding.
	code := self mnemonicsOf: model bytecodes.
	self assert: (code includes: { #popBindTemporary. 2 }).
	self assert: (code includes: { #popBindTemporary. 3 }).
	self deny: (code anySatisfy: [ :each |
		(#(#storeTemporary #popStoreTemporary) includes: each first) and: [ #(2 3) includes: (each at: 2) ] ])
]

{ #category : #tests }
ManifestBuilderTest >> testEntriesAreSortedAsTheHeapManifest [
	"By level, then index, then kind (immutable binding, mutable cell), self last."
	| entries |
	entries := ManifestBuilder
		entriesNamed: #(#self #b #a #c #d)
		kinds: #(#self #mutableCell #immutableBinding #immutableBinding #mutableCell)
		levels: #(0 2 1 2 1)
		indices: #(0 0 3 1 0).
	self assert: entries equals: {
		self entry: #d kind: #mutableCell level: 1 index: 0.
		self entry: #a kind: #immutableBinding level: 1 index: 3.
		self entry: #b kind: #mutableCell level: 2 index: 0.
		self entry: #c kind: #immutableBinding level: 2 index: 1.
		ManifestModel selfEntry }.
	self assert: (ManifestBuilder kindRank: #immutableBinding) < (ManifestBuilder kindRank: #mutableCell).
	self assert: (ManifestBuilder kindRank: #mutableCell) < (ManifestBuilder kindRank: #self).
	self assert: (ManifestBuilder sortEntries: #()) isEmpty
]
