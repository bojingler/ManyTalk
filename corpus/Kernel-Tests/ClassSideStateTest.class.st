"ADR-014 (spec §4.9, §28.3): class-side state is sealed after its class's initialisation — the
boot phase for the corpus, the definition for a class defined at run time — and global bindings
are sealed when bound. An ordinary store (an assignment compiled in the class's scope, here a
doit, since no method of the fixtures assigns a constant) or a reflective one
(classVarNamed:put:) into a sealed class variable or class-side instance variable fails before
effect with ImmutableError and leaves the value; a var class variable stays a shared cell whose
stores are boundary validated (ADR-011 E.3); Smalltalk at:put: rebinds a sealed global as code
modification, which advances the code-modification epoch (RuntimeDiagnostics
codeModificationEpoch) and leaves the binding sealed. The fixtures are ClassSideStateFixture and
ClassSideStateFixtureChild. The transaction leg (at:put: refused with TransactionEffectError
inside a transaction) follows with transactions in M5."
Class {
	#name : #ClassSideStateTest,
	#superclass : #TestCase,
	#category : 'Kernel-Tests'
}

{ #category : #tests }
ClassSideStateTest >> testBootPhaseSealedTheClassSides [
	"§4.9, ADR-014 §1: Smalltalk bootstrapSeal sealed the class side of every class, so the
	constants of the corpus refuse stores — ConformanceDynamicContext's Current is one — while
	TestRunnerFixture's Armed is declared var and stays a cell."
	| context |
	self assert: (Smalltalk allClasses allSatisfy: [ :each | RuntimeDiagnostics isSealed: each ]).
	context := Smalltalk at: #ConformanceDynamicContext.
	self should: [ context classVarNamed: 'Current' put: nil ] raise: ImmutableError.
	self should: [ Compiler evaluate: 'Current := nil' for: context ] raise: ImmutableError.
	self assert: (context classVarNamed: 'Current') == context current.
	self deny: context current isNil.
	self deny: (TestRunnerFixture classVarNamed: 'Armed')
]

{ #category : #tests }
ClassSideStateTest >> testStoreIntoASealedClassVariableFails [
	"§4.9, ADR-014 §1: Limit is a constant after the boot phase. An assignment compiled in the
	scope of the class, of an instance or of a subclass meets the read-only binding and fails
	before effect; reads are plain loads."
	self should: [ Compiler evaluate: 'Limit := 11' for: ClassSideStateFixture ] raise: ImmutableError.
	self should: [ Compiler evaluate: 'Limit := 12' for: ClassSideStateFixture new ] raise: ImmutableError.
	self should: [ Compiler evaluate: 'Limit := 13' for: ClassSideStateFixtureChild ] raise: ImmutableError.
	self assert: ClassSideStateFixture limit equals: 10.
	self assert: ClassSideStateFixture new limit equals: 10.
	self assert: ClassSideStateFixtureChild limit equals: 10
]

{ #category : #tests }
ClassSideStateTest >> testStoreIntoASealedClassSideInstanceVariableFails [
	"§4.9, ADR-014 §1: origin is a constant of every class side of the hierarchy. The class-side
	store path refuses it before the boundary validation, for the declaring class (bound to #boot
	by its initialize) and for the subclass's own slot (nil, sealed with its class side)."
	self should: [ Compiler evaluate: 'origin := #other' for: ClassSideStateFixture ] raise: ImmutableError.
	self should: [ Compiler evaluate: 'origin := #child' for: ClassSideStateFixtureChild ] raise: ImmutableError.
	self should: [ Compiler evaluate: 'origin := OrderedCollection new' for: ClassSideStateFixture ] raise: ImmutableError.
	self assert: ClassSideStateFixture origin equals: #boot.
	self assert: ClassSideStateFixtureChild origin isNil
]

{ #category : #tests }
ClassSideStateTest >> testVarClassVariableAcceptsShareableValuesAndRefusesOwnedOnes [
	"ADR-014 §2, ADR-011 E.3: Hits is declared var, so it stays a shared cell after sealing. It
	accepts values — the class and its subclass see one binding — and refuses a process-owned
	object or a block with BoundaryViolation, leaving the value."
	| before |
	before := ClassSideStateFixture hits.
	[ ClassSideStateFixture hits: before + 1.
	  self assert: ClassSideStateFixture hits equals: before + 1.
	  ClassSideStateFixture hits: 'shared text'.
	  self assert: ClassSideStateFixtureChild hits equals: 'shared text'.
	  self should: [ ClassSideStateFixture hits: OrderedCollection new ] raise: BoundaryViolation.
	  self should: [ ClassSideStateFixture hits: [ 1 ] ] raise: BoundaryViolation.
	  self assert: ClassSideStateFixture hits equals: 'shared text' ]
		ensure: [ ClassSideStateFixture hits: before ]
]

{ #category : #tests }
ClassSideStateTest >> testVarClassSideInstanceVariableIsACellOfEveryClass [
	"ADR-014 §2: visits is declared var by ClassSideStateFixture, so every class side of the
	hierarchy keeps a writable slot of its own after sealing, still boundary validated (ADR-011
	E.3)."
	| before |
	before := ClassSideStateFixture visits.
	[ ClassSideStateFixture visits: before + 1.
	  ClassSideStateFixtureChild visits: 7.
	  self assert: ClassSideStateFixture visits equals: before + 1.
	  self assert: ClassSideStateFixtureChild visits equals: 7.
	  self assert: (Compiler evaluate: 'visits := 8' for: ClassSideStateFixtureChild) equals: 8.
	  self should: [ ClassSideStateFixtureChild visits: OrderedCollection new ] raise: BoundaryViolation.
	  self assert: ClassSideStateFixtureChild visits equals: 8 ]
		ensure: [
			ClassSideStateFixture visits: before.
			ClassSideStateFixtureChild visits: nil ]
]

{ #category : #tests }
ClassSideStateTest >> testReflectiveStoresAreRefusedToo [
	"§4.9 (reflection does not bypass these protections), ADR-014 §1: classVarNamed:put: is
	compiled as an assignment in the class's scope and meets the same barrier — ImmutableError
	for a sealed binding, the boundary validation for a var one — and the runtime-protected class
	object refuses instVarAt:put: altogether (§28.2)."
	| before |
	self should: [ ClassSideStateFixture classVarNamed: 'Limit' put: 99 ] raise: ImmutableError.
	self should: [ ClassSideStateFixtureChild classVarNamed: #Limit put: 99 ] raise: ImmutableError.
	self assert: (ClassSideStateFixture classVarNamed: 'Limit') equals: 10.
	self should: [ ClassSideStateFixture classVarNamed: 'Missing' put: 1 ] raise: KeyNotFound.
	self should: [ ClassSideStateFixture instVarAt: 1 put: nil ] raise: OwnershipError.
	before := ClassSideStateFixture hits.
	[ self assert: (ClassSideStateFixtureChild classVarNamed: 'Hits' put: 42) equals: 42.
	  self assert: ClassSideStateFixture hits equals: 42.
	  self should: [ ClassSideStateFixture classVarNamed: 'Hits' put: OrderedCollection new ] raise: BoundaryViolation.
	  self assert: ClassSideStateFixture hits equals: 42 ]
		ensure: [ ClassSideStateFixture hits: before ]
]

{ #category : #tests }
ClassSideStateTest >> testAtPutRebindsASealedGlobalAsCodeModification [
	"§28.3, ADR-014 §3: a global created by at:put: is sealed when bound, so an assignment to it
	fails with ImmutableError and leaves the value. at:put: rebinds it as code modification: the
	code-modification epoch advances and the binding stays sealed. A value that may not be shared
	is refused before any effect, the epoch included (ADR-011 E.3)."
	| epoch after |
	Smalltalk at: #ClassSideStateScratch put: 1.
	self assert: (RuntimeDiagnostics isSealed: #ClassSideStateScratch).
	self should: [ Compiler evaluate: 'ClassSideStateScratch := 2' ] raise: ImmutableError.
	self assert: (Smalltalk at: #ClassSideStateScratch) equals: 1.
	epoch := RuntimeDiagnostics codeModificationEpoch.
	Smalltalk at: #ClassSideStateScratch put: 3.
	after := RuntimeDiagnostics codeModificationEpoch.
	self assert: after > epoch.
	self assert: (Smalltalk at: #ClassSideStateScratch) equals: 3.
	self assert: (Compiler evaluate: 'ClassSideStateScratch') equals: 3.
	self assert: (RuntimeDiagnostics isSealed: #ClassSideStateScratch).
	self should: [ Smalltalk at: #ClassSideStateScratch put: OrderedCollection new ] raise: BoundaryViolation.
	self assert: RuntimeDiagnostics codeModificationEpoch equals: after.
	self assert: (Smalltalk at: #ClassSideStateScratch) equals: 3
]

{ #category : #tests }
ClassSideStateTest >> testDirectStoreIntoASealedGlobalsBindingFails [
	"ADR-014 §3: the #globals bindings of the package manifests and the class names were sealed
	by the boot phase; an assignment to one fails with ImmutableError and leaves the binding."
	| transcript |
	transcript := Smalltalk at: #Transcript.
	#(#Transcript #Processor #Smalltalk #ClassSideStateFixture) do: [ :name |
		self assert: (RuntimeDiagnostics isSealed: name) ].
	self should: [ Compiler evaluate: 'Transcript := nil' ] raise: ImmutableError.
	self should: [ Compiler evaluate: 'ClassSideStateFixture := nil' ] raise: ImmutableError.
	self assert: (Smalltalk at: #Transcript) == transcript.
	self assert: (Smalltalk at: #ClassSideStateFixture) == ClassSideStateFixture
]

{ #category : #tests }
ClassSideStateTest >> testRunTimeValueClassIsSealedByItsDefinition [
	"ADR-014 §1: a class defined at run time is sealed when its definition completes; its name
	stays unbound until code modification binds it."
	| class |
	class := ValueClass named: #ClassSideStateValue fields: #(#a #b).
	self assert: (RuntimeDiagnostics isSealed: class).
	self deny: (Smalltalk includesKey: #ClassSideStateValue)
]

{ #category : #tests }
ClassSideStateTest >> testOnlyTheBootPhaseSeals [
	"ADR-014 §1: sealing is privileged — the boot process runs it, an ordinary process cannot —
	and the diagnostic names what it inspects."
	self should: [ ClassSideStateFixture privateSealClassSide ] raise: Error.
	self should: [ Smalltalk privateSealGlobals ] raise: Error.
	self should: [ RuntimeDiagnostics isSealed: #ClassSideStateNoSuchGlobal ] raise: KeyNotFound.
	self should: [ RuntimeDiagnostics isSealed: 3 ] raise: InvalidArgument
]
