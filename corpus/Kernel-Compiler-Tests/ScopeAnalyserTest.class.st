"ScopeAnalyser, the class context of the in-image compiler (mt_compiler::scope's ClassContext and
GlobalScope as mt_boot::live::class_context builds them; ADR-021 B.1; slice WS-B6.2): the instance
side of a class (its instance variables root first, its class variables and its superclasses' with
their declaring classes, the globals of Smalltalk, the special names), the class side (the sixteen
runtime slots of a class object before the class-side instance variables, the instance side's class
variables), class-like receivers, what self is to BoundaryRules, the temporaries policy before and
after WS-B7.1's package records, and the synthetic contexts the Rust fixtures need
(scope.rs's class_context_names and global_scopes)."
Class {
	#name : #ScopeAnalyserTest,
	#superclass : #TestCase,
	#category : 'Kernel-Compiler-Tests'
}

{ #category : #tests }
ScopeAnalyserTest >> testInstanceSide [
	| scope registry default |
	scope := ScopeAnalyser for: CodeGeneratorFixture.
	self assert: scope behavior == CodeGeneratorFixture.
	self assert: scope className equals: #CodeGeneratorFixture.
	self assert: scope methodClassName equals: #CodeGeneratorFixture.
	self deny: scope isMeta.
	self assert: scope instanceVariables equals: #(#x #y).
	self assert: scope instanceVariableCount equals: 2.
	self assert: (scope indexOfInstanceVariable: #x) equals: 0.
	self assert: (scope indexOfInstanceVariable: #y) equals: 1.
	self assert: (scope indexOfInstanceVariable: #z) isNil.
	registry := scope classVariableNamed: #Registry.
	self assert: registry isClassVariable.
	self assert: registry className equals: #CodeGeneratorFixture.
	default := scope classVariableNamed: #Default.
	self assert: default className equals: #CodeGeneratorFixtureBase.
	self assert: (scope classVariables indexOf: registry) < (scope classVariables indexOf: default).
	self assert: (scope classVariableNamed: #Missing) isNil.
	self assert: (scope formOfClassVariable: #Registry) equals: #constant.
	self assert: (scope formOfClassVariable: #Missing) isNil.
	self assert: (scope isGlobal: #Smalltalk).
	self assert: (scope isGlobal: #CodeGeneratorFixture).
	self deny: (scope isGlobal: #NoSuchGlobalAnywhere).
	#(#self #super #thisContext #nil #true #false) do: [ :each | self assert: (scope isSpecialName: each) ].
	self deny: (scope isSpecialName: #x).
	self assert: scope receiverKind equals: #owned.
	self assert: scope temporariesPolicy equals: #immutable.
	self assert: (scope primitiveEffectOf: #basicAt) equals: #managedReadWrite.
	self assert: (scope primitiveEffectOf: #noSuchPrimitive) isNil
]

{ #category : #tests }
ScopeAnalyserTest >> testInstanceVariablesAreLaidOutRootFirst [
	"A subclass's variables come after its superclasses' (Behavior >> allInstanceVariableNames)."
	| scope |
	scope := ScopeAnalyser for: OrderedCollection.
	self assert: scope instanceVariables equals: (OrderedCollection allInstanceVariableNames asArray collect: [ :each | each asSymbol ]).
	scope instanceVariables doWithIndex: [ :name :index |
		self assert: (scope indexOfInstanceVariable: name) equals: index - 1 ]
]

{ #category : #tests }
ScopeAnalyserTest >> testClassSide [
	"A metaclass is the class side: the sixteen runtime slots of a class object, then the
	class-side instance variables; the instance side's class variables; self shareable. The
	installed class-side method count reads instanceCount as receiver variable 16."
	| scope slots |
	scope := ScopeAnalyser for: CodeGeneratorFixture class.
	slots := ScopeAnalyser classObjectSlotNames.
	self assert: scope isMeta.
	self assert: scope className equals: #CodeGeneratorFixture.
	self assert: scope methodClassName equals: #'CodeGeneratorFixture class'.
	self assert: scope instanceVariables equals: slots , #(#instanceCount).
	self assert: (scope indexOfInstanceVariable: #instanceCount) equals: 16.
	self assert: ((CodeGeneratorFixture class >> #count) bytecodes copyFrom: 1 to: 2) equals: #[0 16].
	self assert: (scope classVariableNamed: #Registry) className equals: #CodeGeneratorFixture.
	self assert: scope receiverKind equals: #shareable
]

{ #category : #tests }
ScopeAnalyserTest >> testClassObjectSlotNames [
	"mt_boot::CLASS_OBJECT_SLOT_NAMES: sixteen names no source can spell."
	| slots |
	slots := ScopeAnalyser classObjectSlotNames.
	self assert: slots size equals: 16.
	self assert: slots first equals: #'<superclass>'.
	self assert: (slots at: 2) equals: #'<methodDictionary>'.
	self assert: slots last equals: #'<exportProjection>'.
	self assert: slots asSet size equals: 16.
	slots do: [ :each |
		self assert: each first equals: $<.
		self deny: (Scanner isReservedWord: each) ]
]

{ #category : #tests }
ScopeAnalyserTest >> testClassLikeReceivers [
	"The instance side of Class, Metaclass and Behavior is laid out as a class object: the sixteen
	runtime slots come first; self is shareable."
	| slots |
	slots := ScopeAnalyser classObjectSlotNames.
	{ Class. Metaclass. Behavior } do: [ :each |
		| scope |
		scope := ScopeAnalyser for: each.
		self assert: (scope instanceVariables copyFrom: 1 to: 16) equals: slots.
		self assert: scope receiverKind equals: #shareable ].
	self deny: ((ScopeAnalyser for: OrderedCollection) instanceVariables includes: #'<superclass>')
]

{ #category : #tests }
ScopeAnalyserTest >> testReceiverKinds [
	"ReceiverKind::of_chain: an identity object is owned, a value shareable, a root unknown."
	self assert: (ScopeAnalyser for: CodeGeneratorFixture) receiverKind equals: #owned.
	self assert: (ScopeAnalyser for: BoundaryWarning) receiverKind equals: #shareable.
	self assert: (ScopeAnalyser for: Object) receiverKind equals: #unknown.
	self assert: (ScopeAnalyser for: Object class) receiverKind equals: #shareable.
	self assert: (BoundaryRules receiverKindOf: CodeGeneratorFixture) equals: #owned
]

{ #category : #tests }
ScopeAnalyserTest >> testTemporariesPolicy [
	"The policy of the package's record in Smalltalk packages (WS-B7.1), as the Rust path reads it:
	#immutable for every corpus package (none is #classic), for a class of no package and for a
	package the image has no record of."
	(Smalltalk packages collect: [ :each | each name ]) do: [ :name |
		self assert: (ScopeAnalyser temporariesPolicyOfPackage: name) equals: (Smalltalk packageNamed: name) temporaries ].
	self assert: (ScopeAnalyser temporariesPolicyOfPackage: nil) equals: #immutable.
	self assert: (ScopeAnalyser temporariesPolicyOfPackage: #'Kernel-Objects') equals: #immutable.
	self assert: (ScopeAnalyser temporariesPolicyOfPackage: #'No-Such-Package') equals: #immutable.
	self assert: (ScopeAnalyser temporariesPolicyOf: Object) equals: #immutable.
	self assert: (ScopeAnalyser temporariesPolicyOf: CodeGeneratorFixture class) equals: #immutable
]

{ #category : #tests }
ScopeAnalyserTest >> testSyntheticContexts [
	"scope.rs class_context_names and global_scopes: a context no Behavior backs, its globals given
	or permissive (every capitalised name), its primitives declared."
	| scope meta |
	scope := ScopeAnalyser named: #Point instanceVariables: #(#x #y) classVariables: #(#Registry) meta: false.
	self assert: scope behavior isNil.
	self assert: scope methodClassName equals: #Point.
	self assert: (scope classVariableNamed: #Registry) className equals: #Point.
	scope addClassVariable: #Default declaredBy: #ValueObject.
	self assert: (scope classVariableNamed: #Default) className equals: #ValueObject.
	self assert: scope classVariables first name equals: #Registry.
	self assert: (scope isGlobal: #Smalltalk).
	scope globals: #(#Array #Smalltalk #Transcript).
	self assert: (scope isGlobal: #Array).
	self assert: (scope isGlobal: #Transcript).
	self deny: (scope isGlobal: #Foo).
	self deny: (scope isGlobal: #Object).
	scope declarePrimitive: #basicAt effect: #managedReadWrite.
	self assert: (scope primitiveEffectOf: #basicAt) equals: #managedReadWrite.
	self assert: (scope primitiveEffectOf: #other) isNil.
	scope bePermissive.
	self assert: (scope isGlobal: #Anything).
	self deny: (scope isGlobal: #anything).
	self assert: scope receiverKind equals: #unknown.
	scope receiverKind: #owned.
	self assert: scope receiverKind equals: #owned.
	self assert: scope temporariesPolicy equals: #immutable.
	meta := ScopeAnalyser named: #Point instanceVariables: #() classVariables: #() meta: true.
	self assert: meta methodClassName equals: #'Point class'.
	self assert: meta instanceVariables isEmpty.
	self should: [ (ScopeAnalyser for: Object) declarePrimitive: #x effect: #pure ] raise: Error
]
