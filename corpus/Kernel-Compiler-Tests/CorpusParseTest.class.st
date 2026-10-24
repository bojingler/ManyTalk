"The two whole-corpus checks of ADR-021 K for slice WS-B6.1: every method of every class in the
image whose sourceCode is not nil parses (Parser parseMethod:) and satisfies the ManyTalk policy
(PolicyRules check:) — the Rust compiler accepted every one of them, so the in-image front end must
—, and the Tonel header ToolSession definitionOf: renders for every class (the header the browser
shows) reads back through ClassDefinitionReader into a ClassDefinition whose names, kind and
category match what the class answers reflectively (the headers leg of B.4).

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
	"The headers leg of ADR-021 B.4: ToolSession definitionOf:'s header reads into a
	ClassDefinition that matches the class — names, kind, category, variables and fields."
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
			expectedKind == #value ifTrue: [
				self assert: definition fields = (aClass valueDescriptor fieldNames collect: [ :each | each asSymbol ]) description: 'fields'.
				self assert: definition equalityKey = (aClass valueDescriptor equalityKeyNames collect: [ :each | each asSymbol ]) description: 'equality key' ] ].
	self assert: definition classVariableNames = (aClass classVariableNames collect: [ :each | each asSymbol ]) description: 'class variables'.
	self assert: definition classInstanceVariableNames = (aClass class instanceVariableNames collect: [ :each | each asSymbol ]) description: 'class-side instance variables'
]
