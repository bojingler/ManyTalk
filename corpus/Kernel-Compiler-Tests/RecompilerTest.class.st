"Recompiler, the per-package bootstrap fixpoint (ADR-021 B.4; D2; slice WS-B6.2): every method of
Kernel-Objects recompiled in the image equals the method manytalk build installed — the report ends
in `fixpoint: N methods, M blocks, 0 differences` with no other line —; a planted difference (an
installed method compared with the model of another source: other bytecodes, another literal, a
source that does not compile) is reported in B.4's form, `Class>>selector: <what>: image <x>,
recompiled <y>` followed by both disassemblies and counted in the summary; the comparison helper
answers nil for equal methods and the first difference in B.4's order otherwise; a package no class
belongs to compares nothing. Slice WS-B6.3 adds the parallel compile of B.5: the class-side forms'
fixtures of Kernel-Tests reach the fixpoint through one parallelCollect: (the generated
initializeDeclaredBindings included), the callbacks answer values in input order, and the whole
corpus is walked package by package in load order. Slice WS-B8.1 adds the capture-plan literals of
ADR-022 J row 3: compared field by field, a plan of the same names in another order is reported as
a literal difference. The whole corpus's report itself is
crates/manytalk/tests/fixpoint.rs's ignored test and the release gate's step 2 (ADR-021 J.1): a
minute serially is too long for a test of the suite."
Class {
	#name : #RecompilerTest,
	#superclass : #TestCase,
	#category : 'Kernel-Compiler-Tests'
}

{ #category : #helpers }
RecompilerTest >> linesOf: aString [
	"The lines of aString, split at LF, empty ones kept, the final terminator dropped."
	| lines var start |
	lines := OrderedCollection new.
	start := 1.
	1 to: aString size do: [ :index |
		(aString at: index) = Character lf ifTrue: [
			lines add: (aString copyFrom: start to: index - 1).
			start := index + 1 ] ].
	start <= aString size ifTrue: [ lines add: (aString copyFrom: start to: aString size) ].
	^ lines asArray
]

{ #category : #helpers }
RecompilerTest >> plant: aSource for: aSelector [
	"The report of the fixture's installed method compared with the model of aSource."
	| recompiler |
	recompiler := Recompiler forPackage: #'Kernel-Compiler-Tests'.
	recompiler recompile: CodeGeneratorFixture >> aSelector in: CodeGeneratorFixture source: aSource.
	^ recompiler
]

{ #category : #tests }
RecompilerTest >> testKernelObjectsReachesTheFixpoint [
	"Every method of Kernel-Objects (instance and class sides) recompiled in the image equals the
	installed one: the report is its summary alone."
	| report lines summary |
	report := Recompiler fixpointReportFor: 'Kernel-Objects'.
	lines := self linesOf: report.
	self assert: lines size = 1 description: report.
	summary := lines first.
	self assert: (summary copyFrom: 1 to: 10) equals: 'fixpoint: '.
	self assert: (summary copyFrom: summary size - 13 to: summary size) equals: ' 0 differences'.
	self deny: (summary includesSubstring: 'fixpoint: 0 methods').
	self assert: ((Recompiler classesOf: 'Kernel-Objects') includes: Object)
]

{ #category : #tests }
RecompilerTest >> testAPlantedDifferenceIsReportedInB4Form [
	"x ^ x installed, x ^ y recompiled: the bytecodes differ (receiver variable 0, then 1); the line
	names the class, the selector and what differs, both disassemblies follow, the summary counts it."
	| recompiler lines installed |
	installed := CodeGeneratorFixture >> #x.
	recompiler := self plant: 'x ^ y' for: #x.
	self assert: recompiler methods equals: 1.
	self assert: recompiler differences equals: 1.
	lines := self linesOf: recompiler reportText.
	self assert: lines first equals: 'CodeGeneratorFixture>>x: bytecodes: image #[0 0 64], recompiled #[0 1 64]'.
	self assert: (lines at: 2) equals: 'method CodeGeneratorFixture>>x'.
	self assert: (recompiler reportText includesSubstring: installed disassembly).
	self assert: (recompiler reportText includesSubstring: (MethodCompiler modelFor: 'x ^ y' in: CodeGeneratorFixture) printString).
	self assert: lines last equals: 'fixpoint: 1 methods, 0 blocks, 1 differences'
]

{ #category : #tests }
RecompilerTest >> testPlantedLiteralsBlocksAndErrorsAreReported [
	"A literal entry by entry, a temporary's name, a block, a source that does not compile."
	| var lines |
	lines := self linesOf: (self plant: 'cascade Transcript show: ''z''; cr; show: ''b''. ^ self' for: #cascade) reportText.
	self assert: lines first equals: 'CodeGeneratorFixture>>cascade: literal 1: image ''a'', recompiled ''z'''.
	lines := self linesOf: (self plant: 'counter | var m | m := 0. ^ [ m := m + 1 ]' for: #counter) reportText.
	self assert: lines first equals: 'CodeGeneratorFixture>>counter: temp 0 name: image #n, recompiled #m'.
	lines := self linesOf: (self plant: 'adder ^ [ :a :b | | sum | sum := a + b. sum ]' for: #adder) reportText.
	self assert: (lines first indexOfSubstring: 'CodeGeneratorFixture>>adder: literal 0 block ') equals: 1.
	lines := self linesOf: (self plant: 'x ^ ' for: #x) reportText.
	self assert: lines first equals: 'CodeGeneratorFixture>>x: compile error: image compiled, recompiled 1:5: expression expected, found end of input'.
	self assert: lines last equals: 'fixpoint: 1 methods, 0 blocks, 1 differences'
]

{ #category : #tests }
RecompilerTest >> testPlantedPlanLiteralsAreReported [
	"ADR-022 J row 3 (slice WS-B8.1): a capture-plan literal is compared field by field — the
	fixture's own sources reach the fixpoint with theirs, the same names in another order are
	another literal, reported with both plans printed, and the standard form, a send, is other
	code."
	| var recompiler lines |
	#(#plans:with: #pairPlan) do: [ :selector |
		recompiler := self plant: (CodeGeneratorFixture >> selector) sourceCode for: selector.
		self assert: recompiler differences = 0 description: recompiler reportText ].
	lines := self linesOf: (self plant: 'pairPlan | var total var count | total := 1. count := 2. ^ [ total + count ] futureUnder: #(count total)' for: #pairPlan) reportText.
	self assert: lines first equals: 'CodeGeneratorFixture>>pairPlan: literal 3: image CapturePlan(#total #count), recompiled CapturePlan(#count #total)'.
	self assert: lines last equals: 'fixpoint: 1 methods, 1 blocks, 1 differences'.
	recompiler := self plant: 'pairPlan | var total var count | total := 1. count := 2. ^ [ total + count ] futureUnder: (CapturePlan snapshotting: #(total count))' for: #pairPlan.
	self assert: recompiler differences equals: 1
]

{ #category : #tests }
RecompilerTest >> testTheComparisonOfOneMethod [
	"Recompiler compare:with: answers nil for an equal model, else the first difference."
	| installed |
	installed := CodeGeneratorFixture >> #sign.
	self assert: (Recompiler compare: installed with: (MethodCompiler modelFor: installed sourceCode in: CodeGeneratorFixture)) isNil.
	self
		assert: (Recompiler compare: installed with: (MethodCompiler modelFor: 'sign: a ^ 0' in: CodeGeneratorFixture))
		equals: 'numArgs: image 0, recompiled 1'.
	self
		assert: (Recompiler compare: installed with: (MethodCompiler modelFor: 'sign | var a | a := 1. ^ a' in: CodeGeneratorFixture))
		equals: 'numTemps: image 0, recompiled 1'
]

{ #category : #tests }
RecompilerTest >> testTheFormsFixturesReachTheFixpoint [
	"ADR-021 F.1 (slice WS-B6.3): Kernel-Tests' class-side forms fixtures — ClassSideFormsFixture
	and ClassSideFormsFixtureChild, both sides, each generated initializeDeclaredBindings included —
	recompiled under the package's policy by the callbacks of one parallelCollect: equal the
	installed methods: the report over them is its summary alone."
	| recompiler lines expected |
	recompiler := Recompiler forPackage: #'Kernel-Tests'.
	recompiler recompileClasses: { ClassSideFormsFixture. ClassSideFormsFixtureChild } policy: recompiler policy.
	lines := self linesOf: recompiler reportText.
	self assert: lines size = 1 description: recompiler reportText.
	self assert: recompiler differences equals: 0.
	expected := { ClassSideFormsFixture. ClassSideFormsFixture class. ClassSideFormsFixtureChild. ClassSideFormsFixtureChild class }
		inject: 0 into: [ :sum :each | sum + (each methodDictionary values count: [ :method | method sourceCode notNil ]) ].
	self assert: recompiler methods equals: expected.
	self assert: lines first equals: 'fixpoint: ' , expected printString , ' methods, ' , recompiler blocks printString , ' blocks, 0 differences'.
	self assert: (ClassSideFormsFixture class includesSelector: #initializeDeclaredBindings).
	self assert: (ClassSideFormsFixtureChild class includesSelector: #initializeDeclaredBindings)
]

{ #category : #tests }
RecompilerTest >> testTheCallbacksAnswerValues [
	"B.5 (slice WS-B6.3): a callback of the parallel compile answers values — { the MethodModel. the
	boundary warnings' texts } as a read-only Array, or the in-image compiler's error text — and
	compiledAll:policy:table: answers them in input order through one parallelCollect:."
	| table answers answer |
	table := BoundaryRules shareableTable: BoundaryRules tableFromImage.
	self assert: table isReadOnly.
	self assert: (table allSatisfy: [ :each | each isReadOnly and: [ (each at: 2) isReadOnly ] ]).
	answers := Recompiler compiledAll: {
			{ CodeGeneratorFixture. #x. 'x ^ x' } asReadOnlyCopy.
			{ CodeGeneratorFixture. #x. 'x ^ ' } asReadOnlyCopy.
			{ CodeGeneratorFixture. #projection. 'projection ^ [ self yourself ] future' } asReadOnlyCopy }
		policy: #immutable
		table: table.
	self assert: answers size equals: 3.
	answer := answers first.
	self assert: answer isReadOnly.
	self assert: (answer at: 1) selector equals: #x.
	self assert: (answer at: 1) bytecodes equals: (CodeGeneratorFixture >> #x) bytecodes.
	self assert: (answer at: 2) isEmpty.
	self assert: (answers at: 2) equals: '1:5: expression expected, found end of input'.
	self assert: ((answers at: 3) at: 2) size equals: 1.
	self assert: (((answers at: 3) at: 2) first includesSubstring: 'the block of #future captures self')
]

{ #category : #tests }
RecompilerTest >> testTheImageIsRecompiledPackageByPackage [
	"The whole corpus's scope (B.4; slice WS-B6.3): every class of the image in exactly one group,
	the groups of the packages Smalltalk packages records first, in its load order, then any other
	package, and the classes of no package — defined at run time, as other tests of the suite
	define some — last; each group's classes all of its package and in name order."
	| groups names recorded seen |
	groups := Recompiler packageGroupsOfImage.
	names := groups collect: [ :each | each first ].
	recorded := ((Smalltalk packages collect: [ :each | each name ]) select: [ :name | names includes: name ]) asArray.
	self assert: (names copyFrom: 1 to: recorded size) asArray equals: recorded.
	(names copyFrom: recorded size + 1 to: names size) doWithIndex: [ :name :index |
		self deny: (recorded includes: name).
		name isNil ifTrue: [ self assert: index equals: names size - recorded size ] ].
	self assert: (names includes: #'Kernel-Objects').
	self assert: names first equals: Smalltalk packages first name.
	seen := IdentitySet new.
	groups do: [ :group |
		(group at: 2) do: [ :class |
			self deny: (seen includes: class).
			seen add: class.
			self assert: class package equals: group first ].
		self assert: (group at: 2) equals: (Recompiler sortedByName: (group at: 2)) ].
	self assert: seen size equals: Smalltalk allClasses size
]

{ #category : #tests }
RecompilerTest >> testThePackageGroupsAreAllClassesGroupedByPackage [
	"Slice WS-C9.1: packageGroupsOfImage and classesOf: take the classes in Object
	withAllSubclasses' order and sort each group by name. Their answers are the ones Smalltalk
	allClasses' order gave: the groups computed here over allClasses, as the method computed them
	before, equal the method's, every package's classes among them. classesOf: is sampled: it
	answers the same for the first and the last recorded package and for Kernel-Compiler. One code
	path serves every package and each answer walks every class of the image, so three answers
	stand for the rest at a fraction of the cost (the whole groups above cover every package)."
	| all byPackage unpackaged expected unrecorded groups |
	all := Smalltalk allClasses.
	byPackage := Dictionary new.
	unpackaged := OrderedCollection new.
	all do: [ :each |
		each package isNil
			ifTrue: [ unpackaged add: each ]
			ifFalse: [ (byPackage at: each package ifAbsentPut: [ OrderedCollection new ]) add: each ] ].
	expected := OrderedCollection new.
	Smalltalk packages do: [ :record |
		(byPackage includesKey: record name) ifTrue: [
			expected add: (Array with: record name with: (Recompiler sortedByName: (byPackage removeKey: record name))) ] ].
	unrecorded := byPackage keys asArray sorted: [ :a :b | a asString <= b asString ].
	unrecorded do: [ :name | expected add: (Array with: name with: (Recompiler sortedByName: (byPackage at: name))) ].
	unpackaged isEmpty ifFalse: [ expected add: (Array with: nil with: (Recompiler sortedByName: unpackaged)) ].
	groups := Recompiler packageGroupsOfImage.
	self assert: groups equals: expected asArray.
	(Array with: Smalltalk packages first name with: Smalltalk packages last name with: #'Kernel-Compiler') do: [ :name |
		self
			assert: (Recompiler classesOf: name)
			equals: (Recompiler sortedByName: (all select: [ :each | each package == name asSymbol ])) ]
]

{ #category : #tests }
RecompilerTest >> testAPackageNoClassBelongsToComparesNothing [
	| report |
	report := Recompiler fixpointReportFor: 'No-Such-Package'.
	self assert: (self linesOf: report) equals: #('no class of the image belongs to the package No-Such-Package' 'fixpoint: 0 methods, 0 blocks, 0 differences') asArray.
	self assert: (Recompiler classesOf: 'No-Such-Package') isEmpty
]
