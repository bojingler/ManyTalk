"BoundaryRules against mt_compiler::boundaries's tests and manytalk lint's fixture (slice A13;
§6.8.2–6.8.7; ADR-021 B.1, B.4; slice WS-B6.2). The Rust tests' cases over their hand-declared
table (future, futureUnder: and execute: independent; parallelCollect:, parallelCollect:under: and
forkAll: structured) and their Account context (balance and rate, every capitalised name a global):
self reached through instance variables, a nested use of self, values bound before the block, var
cells with and without a literal plan, a structured operation with and without a plan, an argument
position and a brace array of blocks, a block in a variable and a silenced method, a doit's cells,
the table read from pragmas and the receiver kinds. Then the lint's own fixture
(crates/manytalk/tests/convert.rs, BOUNDARIES and SAVINGS: spawn: declared at position 1,
independent, on an owned receiver): the same two warnings with the same texts, at the same places
— the lint prints Savings.class.st:6:16 and 13:16, the file lines of the methods' lines 2 and 4
(the methods start at lines 5 and 10), column 16 in both —, and none for the bound and the
silenced method."
Class {
	#name : #BoundaryRulesTest,
	#superclass : #TestCase,
	#category : 'Kernel-Compiler-Tests'
}

{ #category : #helpers }
BoundaryRulesTest >> table [
	"boundaries.rs's table()."
	| table |
	table := Dictionary new.
	BoundaryRules declare: #future position: 0 kind: #independent in: table.
	BoundaryRules declare: #futureUnder: position: 0 kind: #independent in: table.
	BoundaryRules declare: #execute: position: 1 kind: #independent in: table.
	BoundaryRules declare: #parallelCollect: position: 1 kind: #structured in: table.
	BoundaryRules declare: #parallelCollect:under: position: 1 kind: #structured in: table.
	BoundaryRules declare: #forkAll: position: 1 kind: #structured in: table.
	^ table
]

{ #category : #helpers }
BoundaryRulesTest >> warningsOf: aString in: aClassName instanceVariables: anArray table: aDictionary receiver: aKind [
	"The warnings of a method compiled for a synthetic class context (every capitalised name a
	global), as boundaries.rs's warnings() computes them."
	| node context model |
	node := Parser parseMethod: aString.
	context := ScopeAnalyser named: aClassName instanceVariables: anArray classVariables: #() meta: false.
	context bePermissive.
	model := (CodeGenerator context: context policy: #immutable) compileMethod: node.
	^ BoundaryRules warningsOf: node model: model table: aDictionary receiverKind: aKind className: aClassName instanceVariables: anArray
]

{ #category : #helpers }
BoundaryRulesTest >> warnings: aString receiver: aKind [
	^ self warningsOf: aString in: #Account instanceVariables: #(#balance #rate) table: self table receiver: aKind
]

{ #category : #tests }
BoundaryRulesTest >> testSelfReachedThroughInstanceVariablesIsReportedForAFuture [
	| found |
	found := self warnings: 'projection ^ [ balance * rate ] future' receiver: #owned.
	self assert: found size equals: 1.
	self assert: found first check equals: #selfReference.
	self assert: found first names equals: #(#balance #rate) asArray.
	self assert: found first selector equals: #future.
	self assert: (found first message includesSubstring: 'captures self (through balance and rate)').
	self assert: (found first message includesSubstring: 'an Account owned by a process or an actor cannot cross').
	self assert: (found first message includesSubstring: 'make Account an actor').
	self assert: ((found first textIn: 'projection ^ [ balance * rate ] future') copyFrom: 1 to: 6) equals: '1:14: '
]

{ #category : #tests }
BoundaryRulesTest >> testANestedUseOfSelfIsReportedAndAValueReceiverIsNot [
	| source |
	source := 'run ^ [ #(1 2) collect: [ :x | self scale: x ] ] future'.
	self assert: (self warnings: source receiver: #owned) size equals: 1.
	self assert: (self warnings: source receiver: #shareable) isEmpty.
	self assert: (self warnings: source receiver: #unknown) isEmpty
]

{ #category : #tests }
BoundaryRulesTest >> testValuesBoundBeforeTheBlockAreNotReported [
	self assert: (self warnings: 'projection | b r | b := balance. r := rate. ^ [ b * r ] future' receiver: #owned) isEmpty
]

{ #category : #tests }
BoundaryRulesTest >> testAVarCellIsReportedUnlessALiteralPlanNamesIt [
	| found |
	found := self warnings: 'count | var n | n := 1. ^ [ n + 1 ] future' receiver: #owned.
	self assert: found size equals: 1.
	self assert: found first check equals: #mutableCells.
	self assert: found first names equals: #(#n) asArray.
	self assert: (found first message includesSubstring: 'under: plan (#(n))').
	self assert: (self warnings: 'count | var n | n := 1. ^ [ n + 1 ] futureUnder: #(n)' receiver: #owned) isEmpty.
	self assert: (self warnings: 'count: p | var n | n := 1. ^ [ n + 1 ] futureUnder: p' receiver: #owned) isEmpty
]

{ #category : #tests }
BoundaryRulesTest >> testAStructuredOperationReportsSelfOnlyWithoutAPlan [
	| found |
	found := self warnings: 'all ^ #(1 2) parallelCollect: [ :x | x * rate ]' receiver: #owned.
	self assert: found size equals: 1.
	self assert: (found first message includesSubstring: 'lend the receiver''s state').
	self assert: (self warnings: 'all: p ^ #(1 2) parallelCollect: [ :x | x * rate ] under: p' receiver: #owned) isEmpty
]

{ #category : #tests }
BoundaryRulesTest >> testAnArgumentPositionAndABraceArrayOfBlocksAreChecked [
	self assert: (self warnings: 'go ^ Task execute: [ self go ]' receiver: #owned) size equals: 1.
	self assert: (self warnings: 'go: s ^ s forkAll: { [ 1 ]. [ self go ]. [ rate ] }' receiver: #owned) size equals: 2
]

{ #category : #tests }
BoundaryRulesTest >> testABlockInAVariableAndASilencedMethodAreNotChecked [
	self assert: (self warnings: 'go | b | b := [ self go ]. ^ b future' receiver: #owned) isEmpty.
	self assert: (self warnings: 'go <expectsBoundaryRejection> ^ [ self go ] future' receiver: #owned) isEmpty.
	self assert: (BoundaryRules warningsOf: (Parser parseMethod: 'go ^ [ self go ] future') model: nil table: Dictionary new receiverKind: #owned className: #Account instanceVariables: #()) isEmpty
]

{ #category : #tests }
BoundaryRulesTest >> testADoitReportsItsVarCells [
	| node context model found |
	node := Parser parseDoIt: '| var t | t := 1. [ t ] future'.
	context := ScopeAnalyser named: #UndefinedObject instanceVariables: #() classVariables: #() meta: false.
	context bePermissive.
	model := (CodeGenerator context: context policy: #immutable) compileDoIt: node.
	found := BoundaryRules warningsOf: node model: model table: self table receiverKind: #shareable className: #UndefinedObject instanceVariables: #().
	self assert: found size equals: 1.
	self assert: found first check equals: #mutableCells.
	self assert: found first names equals: #(#t) asArray
]

{ #category : #tests }
BoundaryRulesTest >> testPragmasDeclareTheTableAndChainsClassifyTheReceiver [
	"The table read from a method's <boundaryBlock:kind:> and from the whole image
	(live::boundary_table); the receiver kinds of an identity class, its class side, a value class,
	a class and a root."
	| var table |
	table := BoundaryRules tableFromPragmas: BlockClosure >> #future into: Dictionary new.
	self assert: (table at: #future) equals: #(0 #independent) asArray.
	table := BoundaryRules tableFromPragmas: Object >> #printString into: Dictionary new.
	self assert: table isEmpty.
	table := BoundaryRules tableFromImage.
	self assert: (table at: #future) equals: #(0 #independent) asArray.
	self assert: (table at: #futureUnder:) equals: #(0 #independent) asArray.
	self assert: ((table at: #parallelCollect:) at: 2) equals: #structured.
	self assert: (BoundaryRules receiverKindOf: CodeGeneratorFixture) equals: #owned.
	self assert: (BoundaryRules receiverKindOf: CodeGeneratorFixture class) equals: #shareable.
	self assert: (BoundaryRules receiverKindOf: BoundaryWarning) equals: #shareable.
	self assert: (BoundaryRules receiverKindOf: Class) equals: #shareable.
	self assert: (BoundaryRules receiverKindOf: Object) equals: #unknown
]

{ #category : #tests }
BoundaryRulesTest >> testTheTableFromImageIsTheWalkOverEverySortedClass [
	"Slice WS-C9.1: tableFromImage visits only the classes that declare a boundary operation, in
	Smalltalk allClasses' order. Its table is the one the walk over every class of allClasses builds,
	each class's methods and then its metaclass's, a later declaration replacing an earlier one: the
	same selectors with the same declarations, and the same shareable form, whose pairs follow the
	order the declarations were made in (the fixpoint's callbacks capture it, ADR-021 B.5)."
	| expected table |
	expected := Dictionary new.
	Smalltalk allClasses do: [ :class |
		class methodDictionary do: [ :method | BoundaryRules tableFromPragmas: method into: expected ].
		class class methodDictionary do: [ :method | BoundaryRules tableFromPragmas: method into: expected ] ].
	table := BoundaryRules tableFromImage.
	self deny: expected isEmpty.
	self assert: table size equals: expected size.
	expected keysAndValuesDo: [ :selector :spec |
		self assert: (table at: selector ifAbsent: [ nil ]) equals: spec ].
	self assert: (BoundaryRules shareableTable: table) equals: (BoundaryRules shareableTable: expected)
]

{ #category : #tests }
BoundaryRulesTest >> testTheTextsOfAMethodsWarningsAreEachWarningsText [
	"BoundaryWarning textsOf:in: (slice WS-K78) counts the positions of a method's warnings in one
	pass: the texts are each warning's textIn:, in the warnings' order, whatever the order of their
	positions."
	| source found texts |
	source := 'several' , (String with: Character lf) , '	| a b |' , (String with: Character cr) , '	a := [ balance ] future.' , (String withAll: { Character cr. Character lf }) , '	b := [ rate ] future.' , (String with: Character lf) , '	^ [ balance + rate ] future'.
	found := self warnings: source receiver: #owned.
	self assert: found size equals: 3.
	texts := BoundaryWarning textsOf: found in: source.
	self assert: texts equals: (found collect: [ :each | each textIn: source ]) asArray.
	self assert: (texts collect: [ :each | each copyFrom: 1 to: 5 ]) equals: #('3:7: ' '4:7: ' '5:4: ') asArray.
	self assert: (BoundaryWarning textsOf: found reversed in: source) equals: texts reversed.
	self assert: (BoundaryWarning textsOf: #() in: source) equals: #() asArray
]

{ #category : #tests }
BoundaryRulesTest >> testTheLintFixtureWarnsAsManytalkLintDoes [
	"manytalk lint's fixture: Savings (balance), an owned receiver, spawn: independent at
	position 1. The texts are the lint's, its file positions 6:16 and 13:16 the methods' 2:16 and
	4:16."
	| table naive counted bound rejected |
	table := BoundaryRules declare: #spawn: position: 1 kind: #independent in: Dictionary new.
	naive := 'naive
	^ self spawn: [ balance * 2 ]'.
	counted := 'counted
	| var count |
	count := 1.
	^ self spawn: [ count + 1 ]'.
	bound := 'bound
	| amount |
	amount := balance.
	^ self spawn: [ amount * 2 ]'.
	rejected := 'rejected
	<expectsBoundaryRejection>
	^ self spawn: [ balance ]'.
	self
		assert: ((self warningsOf: naive in: #Savings instanceVariables: #(#balance) table: table receiver: #owned) collect: [ :each | each textIn: naive ])
		equals: #('2:16: the block of #spawn: captures self (through balance); a Savings owned by a process or an actor cannot cross the boundary (BoundaryViolation at run time): bind the values the block needs to temporaries before it, or make Savings an actor and send it requests (inside a turn, capture Actor current rather than self)') asArray.
	self
		assert: ((self warningsOf: counted in: #Savings instanceVariables: #(#balance) table: table receiver: #owned) collect: [ :each | each textIn: counted ])
		equals: #('4:16: the block of #spawn: captures the var cell count without a snapshot (InvalidCapture at run time): name it in the operation''s under: plan (#(count)), or bind the value to a temporary before the block') asArray.
	self assert: (self warningsOf: bound in: #Savings instanceVariables: #(#balance) table: table receiver: #owned) isEmpty.
	self assert: (self warningsOf: rejected in: #Savings instanceVariables: #(#balance) table: table receiver: #owned) isEmpty
]
