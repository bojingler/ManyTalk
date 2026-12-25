"ScopeAnalyser, the class context of the in-image compiler (mt_compiler::scope's ClassContext and
GlobalScope as mt_boot::live::class_context builds them; ADR-021 B.1; slice WS-B6.2): the instance
side of a class (its instance variables root first, its class variables and its superclasses' with
their declaring classes, the globals of Smalltalk, the special names), the class side (the sixteen
runtime slots of a class object before the class-side instance variables, the instance side's class
variables), class-like receivers, what self is to BoundaryRules, the temporaries policy before and
after WS-B7.1's package records, the synthetic contexts the Rust fixtures need (scope.rs's
class_context_names and global_scopes), and since slice WS-B6.3 the forms of ADR-021 F.1: every
class-side name's form read from its declaring class's declarations record (Class >>
classSideDeclarations) over ClassSideFormsFixture, its child and a var fixture, and the forms of a
synthetic context (addClassVariable:declaredBy:form:, declareSlot:form:, classSideFormOf:)."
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
	self assert: scope instanceVariables equals: #(#x #y) asArray.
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
	self assert: (scope formOfClassVariable: #Registry) equals: #var.
	self assert: (scope formOfClassVariable: #Default) equals: #var.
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
	slots := ScopeAnalyser classObjectSlotNames asArray.
	{ Class. Metaclass. Behavior } do: [ :each |
		| scope |
		scope := ScopeAnalyser for: each.
		self assert: (scope instanceVariables copyFrom: 1 to: 16) equals: slots.
		self assert: scope receiverKind equals: #shareable ].
	self deny: ((ScopeAnalyser for: OrderedCollection) instanceVariables includes: #'<superclass>')
]

{ #category : #tests }
ScopeAnalyserTest >> testReceiverKinds [
	"ReceiverKind::of_chain: an identity object is owned, a value shareable, a root unknown; a
	remote object's resident owned and the stand-ins' protocol shareable (ADR-T01 B.1, D.1)."
	self assert: (ScopeAnalyser for: CodeGeneratorFixture) receiverKind equals: #owned.
	self assert: (ScopeAnalyser for: RemoteObject) receiverKind equals: #owned.
	self assert: (ScopeAnalyser for: RemoteStandIn) receiverKind equals: #shareable.
	self assert: (ScopeAnalyser for: RemoteObject class) receiverKind equals: #shareable.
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
ScopeAnalyserTest >> testTheFormsOfTheClassSideNames [
	"ADR-021 F.1 (slice WS-B6.3): every class-side name's form comes from its declaring class's
	declarations record (Class >> classSideDeclarations), as live::class_context reads it — the
	class variables' forms on both sides, the class-side instance variables declared local, dynamic
	or once on the class side only, a subclass seeing its superclass's (ClassSideFormsFixtureChild
	declares nothing)."
	| scope meta child |
	self
		assert: ClassSideFormsFixture classSideDeclarations
		equals: { #(#Cache #local) asArray. #(#Count #local) asArray. #(#Current #dynamic) asArray. #(#Default #once) asArray. #(#DefaultRuns #var) asArray. #(#Chosen #once) asArray. #(#Pending #once) asArray. #(#Inside #once) asArray. #(#tally #local) asArray }.
	self assert: ClassSideFormsFixtureChild classSideDeclarations equals: #() asArray.
	self assert: TestRunnerFixture classSideDeclarations equals: { #(#Armed #var) asArray }.
	self assert: Object classSideDeclarations isEmpty.
	scope := ScopeAnalyser for: ClassSideFormsFixture.
	self assert: (scope formOfClassVariable: #Cache) equals: #local.
	self assert: (scope formOfClassVariable: #Count) equals: #local.
	self assert: (scope formOfClassVariable: #Current) equals: #dynamic.
	self assert: (scope formOfClassVariable: #Seen) equals: #constant.
	self assert: (scope formOfClassVariable: #Default) equals: #once.
	self assert: (scope formOfClassVariable: #DefaultRuns) equals: #var.
	self assert: (scope classSideFormOf: #Current) equals: #dynamic.
	self assert: (scope classSideFormOf: #tally) isNil.
	self assert: scope slotForms isEmpty.
	meta := ScopeAnalyser for: ClassSideFormsFixture class.
	self assert: (meta formOfClassVariable: #Cache) equals: #local.
	self assert: (meta classSideFormOf: #tally) equals: #local.
	self assert: (meta classSideFormOf: #'<superclass>') equals: #constant.
	self assert: (meta classSideFormOf: #nothing) isNil.
	child := ScopeAnalyser for: ClassSideFormsFixtureChild class.
	self assert: (child formOfClassVariable: #Current) equals: #dynamic.
	self assert: (child classSideFormOf: #tally) equals: #local.
	self assert: ((ScopeAnalyser for: TestRunnerFixture) formOfClassVariable: #Armed) equals: #var.
	self assert: (ScopeAnalyser formOf: #Armed in: #(#(#Armed #var))) equals: #var.
	self assert: (ScopeAnalyser formOf: #Other in: #(#(#Armed #var))) equals: #constant.
	self assert: (ScopeAnalyser formOf: #Odd in: #(#(#Odd #constant))) equals: #constant
]

{ #category : #tests }
ScopeAnalyserTest >> testSyntheticContextsWithForms [
	"scope.rs class_context_names with forms: a class variable's form as declared, a class-side
	instance variable's slot form on the class side only, the class variable first for a name that
	is both, every other name of the class side a constant."
	| scope meta |
	scope := ScopeAnalyser named: #Point instanceVariables: #(#x #y) classVariables: #(#Registry) meta: false.
	self assert: (scope classSideFormOf: #Registry) equals: #constant.
	self assert: (scope classSideFormOf: #x) isNil.
	scope addClassVariable: #Cache declaredBy: #Point form: #local.
	self assert: (scope formOfClassVariable: #Cache) equals: #local.
	self assert: (scope classSideFormOf: #Cache) equals: #local.
	self should: [ scope addClassVariable: #Odd declaredBy: #Point form: #odd ] raise: Error.
	meta := ScopeAnalyser named: #Point instanceVariables: #(#tally #limit) classVariables: #() meta: true.
	self assert: (meta classSideFormOf: #tally) equals: #constant.
	meta declareSlot: #tally form: #dynamic.
	self assert: (meta classSideFormOf: #tally) equals: #dynamic.
	self assert: (meta classSideFormOf: #limit) equals: #constant.
	self assert: (meta classSideFormOf: #other) isNil.
	meta declareSlot: #tally form: #var.
	self assert: (meta classSideFormOf: #tally) equals: #constant.
	meta addClassVariable: #limit declaredBy: #Point form: #once.
	self assert: (meta classSideFormOf: #limit) equals: #once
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
