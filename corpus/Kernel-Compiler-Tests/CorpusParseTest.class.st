"The two whole-corpus checks of ADR-021 K for slice WS-B6.1: every method of every class in the
image whose sourceCode is not nil parses (Parser parseMethod:) and satisfies the ManyTalk policy
(PolicyRules check:) — the Rust compiler accepted every one of them, so the in-image front end must
—, and the Tonel header ToolSession definitionOf: renders for every class (the header the browser
shows) reads back through ClassDefinitionReader into a ClassDefinition equal to what the class
answers reflectively (the headers leg of B.4): since slice WS-B6.3 the names, the class-side forms
(Class >> classSideDeclarations, the header rendering each declaration's form and rule), the kind,
the fields, the equality key, the constraints, the domain, the escape schema, the export
projection and the category.

The parse runs in class groups rather than one test: Smalltalk allClasses, sorted by name, is cut
into groupCount contiguous shares (classGroup:), one test per share, so that every test stays well
within the parallel executor's time limit and passes under MANYTALK_GC_STRESS in a debug build, where
a collection follows every seventeenth allocation (a whole-corpus parse allocates about a million
objects; the brief's single test could not finish in its 120 s there). testGroupsPartitionEveryClass
checks that the shares cover every class exactly once, so adding a package or a class never escapes
the parse. A failure names every method that did not parse with its error."
Class {
	#name : #CorpusParseTest,
	#superclass : #TestCase,
	#category : 'Kernel-Compiler-Tests'
}

{ #category : #constants }
CorpusParseTest class >> groupCount [
	"The number of class groups the whole-corpus parse is cut into."
	^ 16
]

{ #category : #helpers }
CorpusParseTest >> classGroup: anIndex [
	"The anIndex-th share of the image's classes sorted by name (1-based), an Array."
	| classes count first last |
	classes := Smalltalk allClasses.
	count := self class groupCount.
	first := (classes size * (anIndex - 1) // count) + 1.
	last := classes size * anIndex // count.
	^ last < first ifTrue: [ #() ] ifFalse: [ classes copyFrom: first to: last ]
]

{ #category : #helpers }
CorpusParseTest >> parseMethodsOf: aBehavior into: failures [
	"Parse and check every method of aBehavior with a source; answer how many there were."
	| var count |
	count := 0.
	aBehavior methodDictionary keysAndValuesDo: [ :selector :method |
		method sourceCode ifNotNil: [ :source |
			count := count + 1.
			[ PolicyRules check: (Parser parseMethod: source) ] on: CompileError do: [ :error |
				failures add: aBehavior printString , '>>' , selector asString , ': ' , error messageText.
				error return: nil ] ] ].
	^ count
]

{ #category : #helpers }
CorpusParseTest >> parseGroup: anIndex [
	"Parse every method of the classes of one share, instance and class side."
	| failures var methods |
	failures := OrderedCollection new.
	methods := 0.
	(self classGroup: anIndex) do: [ :class |
		methods := methods + (self parseMethodsOf: class into: failures).
		methods := methods + (self parseMethodsOf: class class into: failures) ].
	self assert: methods > 0 description: 'group ' , anIndex printString , ' holds no method'.
	self assert: failures isEmpty description: failures size printString , ' methods did not parse: ' , (self summaryOf: failures)
]

{ #category : #helpers }
CorpusParseTest >> summaryOf: failures [
	| shown |
	shown := failures size > 5 ifTrue: [ failures copyFrom: 1 to: 5 ] ifFalse: [ failures ].
	^ [ :builder | shown do: [ :each | builder nextPutAll: each ] separatedBy: [ builder nextPutAll: '; ' ]. builder contents ] value: StringBuilder new
]

{ #category : #tests }
CorpusParseTest >> testGroupsPartitionEveryClass [
	| seen classes |
	classes := Smalltalk allClasses.
	seen := IdentitySet new.
	1 to: self class groupCount do: [ :index |
		(self classGroup: index) do: [ :class |
			self deny: (seen includes: class) description: class name , ' is in two groups'.
			seen add: class ] ].
	self assert: seen size equals: classes size.
	self assert: (classes allSatisfy: [ :each | seen includes: each ])
]

{ #category : #tests }
CorpusParseTest >> testParsesClassGroup1 [
	self parseGroup: 1
]

{ #category : #tests }
CorpusParseTest >> testParsesClassGroup2 [
	self parseGroup: 2
]

{ #category : #tests }
CorpusParseTest >> testParsesClassGroup3 [
	self parseGroup: 3
]

{ #category : #tests }
CorpusParseTest >> testParsesClassGroup4 [
	self parseGroup: 4
]

{ #category : #tests }
CorpusParseTest >> testParsesClassGroup5 [
	self parseGroup: 5
]

{ #category : #tests }
CorpusParseTest >> testParsesClassGroup6 [
	self parseGroup: 6
]

{ #category : #tests }
CorpusParseTest >> testParsesClassGroup7 [
	self parseGroup: 7
]

{ #category : #tests }
CorpusParseTest >> testParsesClassGroup8 [
	self parseGroup: 8
]

{ #category : #tests }
CorpusParseTest >> testParsesClassGroup9 [
	self parseGroup: 9
]

{ #category : #tests }
CorpusParseTest >> testParsesClassGroup10 [
	self parseGroup: 10
]

{ #category : #tests }
CorpusParseTest >> testParsesClassGroup11 [
	self parseGroup: 11
]

{ #category : #tests }
CorpusParseTest >> testParsesClassGroup12 [
	self parseGroup: 12
]

{ #category : #tests }
CorpusParseTest >> testParsesClassGroup13 [
	self parseGroup: 13
]

{ #category : #tests }
CorpusParseTest >> testParsesClassGroup14 [
	self parseGroup: 14
]

{ #category : #tests }
CorpusParseTest >> testParsesClassGroup15 [
	self parseGroup: 15
]

{ #category : #tests }
CorpusParseTest >> testParsesClassGroup16 [
	self parseGroup: 16
]

{ #category : #tests }
CorpusParseTest >> testEveryClassHeaderReadsBack [
	"The headers leg of ADR-021 B.4 (slices WS-B6.1 and WS-B6.3): ToolSession definitionOf:'s
	header reads into a ClassDefinition that equals what the class answers reflectively — the
	names, the class-side forms (the declarations record), the kind, the fields, the equality key,
	the constraints, the domain, the escape schema, the export projection and the category —, so
	that saving an unchanged header is no change (C.5)."
	| session failures |
	session := ToolSession on: nil.
	failures := OrderedCollection new.
	Smalltalk allClasses do: [ :class |
		[ self checkHeaderOf: class renderedBy: session ] on: Error, TestFailure do: [ :error |
			failures add: class name asString , ': ' , error messageText.
			error return: nil ] ].
	self assert: failures isEmpty description: failures size printString , ' headers did not read back: ' , (self summaryOf: failures)
]

{ #category : #helpers }
CorpusParseTest >> checkHeaderOf: aClass renderedBy: aToolSession [
	| definition expectedKind |
	definition := ClassDefinitionReader read: (aToolSession definitionOf: aClass).
	self assert: definition name == aClass name asSymbol description: 'name'.
	self assert: definition superclassName = (aClass superclass isNil ifTrue: [ nil ] ifFalse: [ aClass superclass name asSymbol ]) description: 'superclass'.
	expectedKind := aClass isValueClass
		ifTrue: [ aClass valueDescriptor isNil ifTrue: [ #abstract ] ifFalse: [ #value ] ]
		ifFalse: [ #identity ].
	self assert: definition kind == expectedKind description: 'kind'.
	"The header carries the category as a String; behaviorCategory answers the Symbol."
	self assert: definition category = (aClass category isNil ifTrue: [ nil ] ifFalse: [ aClass category asString ]) description: 'category'.
	expectedKind == #identity
		ifTrue: [ self assert: definition instanceVariables = (aClass instanceVariableNames collect: [ :each | each asSymbol ]) description: 'instance variables' ]
		ifFalse: [
			self assert: definition instanceVariables isEmpty description: 'no instVars on a value class'.
			"A header shows the fields its class declares; without #equalityKey the key is every
			representation field, the inherited ones first (§1.7.1)."
			self assert: definition fields = (aClass instanceVariableNames collect: [ :each | each asSymbol ]) asArray description: 'fields'.
			expectedKind == #value ifTrue: [
				self assert: (definition equalityKey ifNil: [ (aClass allInstanceVariableNames collect: [ :each | each asSymbol ]) asArray ]) = (aClass valueDescriptor equalityKeyNames collect: [ :each | each asSymbol ]) asArray description: 'equality key' ] ].
	self assert: definition classVariableNames = (aClass classVariableNames collect: [ :each | each asSymbol ]) description: 'class variables'.
	self assert: definition classInstanceVariableNames = (aClass class instanceVariableNames collect: [ :each | each asSymbol ]) description: 'class-side instance variables'.
	self assert: definition classSideForms = aClass classSideDeclarations description: 'class-side forms'.
	self assert: definition domain = (self domainOf: aClass) description: 'domain'.
	self assert: (self constraintsOf: definition) = (self constraintsOfClass: aClass) description: 'constraints'.
	self assert: (self schemaOf: definition) = (self schemaOfClass: aClass) description: 'escape schema'.
	self assert: (self projectionOf: definition) = (self projectionOfClass: aClass) description: 'export projection'
]

{ #category : #helpers }
CorpusParseTest >> domainOf: aClass [
	"The privileged domain Symbol of a value class (§1.8), nil for every other class."
	| descriptor |
	aClass isValueClass ifFalse: [ ^ nil ].
	descriptor := aClass valueDescriptor.
	^ (descriptor notNil and: [ descriptor domain isSymbol ]) ifTrue: [ descriptor domain ] ifFalse: [ nil ]
]

{ #category : #helpers }
CorpusParseTest >> constraintsOf: aDefinition [
	"The constraints as { field. constraint } pairs in field order."
	^ (aDefinition constraints collect: [ :each | Array with: each key asSymbol with: each value asSymbol ]) asArray
]

{ #category : #helpers }
CorpusParseTest >> constraintsOfClass: aClass [
	"The constraints the class records for the fields it declares — in its value descriptor, or an
	abstract value class without one (Behavior fieldConstraintsOf:) —, as { field. constraint } pairs;
	an inherited field's stands in its superclass's header."
	| constraints own pairs |
	constraints := Behavior fieldConstraintsOf: aClass.
	constraints isNil ifTrue: [ ^ Array new: 0 ].
	own := aClass instanceVariableNames collect: [ :each | each asSymbol ].
	pairs := OrderedCollection new.
	aClass allInstanceVariableNames with: constraints do: [ :field :constraint |
		(constraint isNil not and: [ own includes: field asSymbol ]) ifTrue: [ pairs add: (Array with: field asSymbol with: constraint asSymbol) ] ].
	^ pairs asArray
]

{ #category : #helpers }
CorpusParseTest >> schemaOf: aDefinition [
	"The escape schema a header declares, as { tag. delivery. fields. omissions. causal limit.
	resumption kind. summary } with { name. kind }, { name. default } and { name. alternative } pairs,
	or nil."
	| schema |
	schema := aDefinition escapeSchema.
	schema isNil ifTrue: [ ^ nil ].
	^ {
		schema tag asSymbol.
		schema delivery isNil ifTrue: [ nil ] ifFalse: [ schema delivery asSymbol ].
		(schema fields collect: [ :each | Array with: each key asSymbol with: each value asSymbol ]) asArray.
		(schema omitting collect: [ :each | Array with: each key asSymbol with: each value ]) asArray.
		schema causalLimit.
		schema resumption isNil ifTrue: [ nil ] ifFalse: [ schema resumption asSymbol ].
		(schema summary collect: [ :each | Array with: each key asSymbol with: each value asSymbol ]) asArray }
]

{ #category : #helpers }
CorpusParseTest >> schemaOfClass: aClass [
	"The escape schema the class established (ExceptionEscapeSchema for:), in schemaOf:'s shape."
	| schema |
	schema := ExceptionEscapeSchema for: aClass.
	schema isNil ifTrue: [ ^ nil ].
	^ {
		schema tagName asSymbol.
		schema delivery isNil ifTrue: [ nil ] ifFalse: [ schema delivery asSymbol ].
		(schema fields collect: [ :each | Array with: (each at: 1) asSymbol with: (each at: 2) asSymbol ]) asArray.
		(schema omissions collect: [ :each | Array with: (each at: 1) asSymbol with: (each at: 2) ]) asArray.
		schema causalLimit.
		schema resumption.
		(schema summary collect: [ :each | Array with: (each at: 1) with: (each at: 2) ]) asArray }
]

{ #category : #helpers }
CorpusParseTest >> projectionOf: aDefinition [
	"The export projection a header declares as { fields. limits }: { name. kind } pairs in order,
	and the limits as { name. value } pairs sorted by name (the runtime keeps them in its own
	order), or nil."
	| projection |
	projection := aDefinition exportProjection.
	projection isNil ifTrue: [ ^ nil ].
	^ Array
		with: (projection fields collect: [ :each | Array with: each key asSymbol with: each value asSymbol ]) asArray
		with: (self sortedPairs: (projection limits collect: [ :each | Array with: each key asSymbol with: each value ]))
]

{ #category : #helpers }
CorpusParseTest >> projectionOfClass: aClass [
	"The export projection the class established with its definition (ExportProjection for:; a
	kernel collection's built-in one is no declaration), in projectionOf:'s shape."
	| projection |
	projection := ExportProjection for: aClass.
	(projection isNil or: [ projection kernel notNil ]) ifTrue: [ ^ nil ].
	^ Array
		with: (projection fields collect: [ :each | Array with: (each at: 1) asSymbol with: (each at: 2) asSymbol ]) asArray
		with: (self sortedPairs: (projection limits collect: [ :each | Array with: each key asSymbol with: each value ]))
]

{ #category : #helpers }
CorpusParseTest >> sortedPairs: pairs [
	^ pairs asArray sorted: [ :a :b | (a at: 1) asString <= (b at: 1) asString ]
]
