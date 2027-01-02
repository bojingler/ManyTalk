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
inside a transaction) follows with transactions in M5.

The forms legs (slice WS-B7.1; ADR-021 F.1, spec §4.9.1, §6.3, §6.4; the fixtures
ClassSideFormsFixture and ClassSideFormsFixtureChild, declared with the shortcut): a local class
variable is a constant binding holding a ProcessLocal, so every process reads and stores a value
of its own through the plain name and a store inside a transaction is tentative (§17.3); a dynamic
class variable holds a DynamicBinding, read through the plain name, bound for an extent with
value:during: and never stored into (a compile error naming the form, from a method, a doit and
classVarNamed:put: alike); a local class-side instance variable has a facility per class side of
the hierarchy; the generated class-side initializeDeclaredBindings binds the facilities before
the class-side initialize runs, and reflection respects the forms (classVarNamed: answers the
process's value). The once legs (slice WS-C8.1's WriteOnce; ADR-019 K.1) — the rule evaluated
once in the first reading process and never again, ImmutableError on a second store from a
method, another process and reflection, the first store published with a transaction and none by
an aborted one, the rule run inside the attempt that first reads — use a once binding each
(Default, Chosen, Pending, Inside), because a once binding binds for the whole session: each leg
holds whatever its seed and its order among the legs."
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
	self should: [ ClassSideStateFixture instVarAt: 1 put: nil ] raise: ProtectedObjectError.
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

{ #category : #'tests - forms' }
ClassSideStateTest >> testDeclaredBindingsAreBoundBeforeInitialize [
	"ADR-021 F.1: the generated class-side initializeDeclaredBindings runs in the boot phase before
	the class-side initialize, so initialize found a Dictionary behind Cache; the generated method
	is installed with its source text and category, on the declaring class and on the subclass that
	binds its own class-side instance variable; the bindings are sealed constants."
	| source |
	self assert: ClassSideFormsFixture seen equals: #Dictionary.
	self assert: (ClassSideFormsFixture class includesSelector: #initializeDeclaredBindings).
	self assert: (ClassSideFormsFixtureChild class includesSelector: #initializeDeclaredBindings).
	source := (ClassSideFormsFixture class >> #initializeDeclaredBindings) sourceCode.
	self assert: (source includesSubstring: 'Cache := ProcessLocal fresh: [ Dictionary new ] asSafeCallable').
	self assert: (source includesSubstring: 'Count := ProcessLocal default: nil').
	self assert: (source includesSubstring: 'Current := DynamicBinding default: nil').
	self assert: (source includesSubstring: 'tally := ProcessLocal fresh: [ 0 ] asSafeCallable').
	self assert: (ClassSideFormsFixture class >> #initializeDeclaredBindings) category equals: #'class initialization'.
	self assert: ((ClassSideFormsFixtureChild class >> #initializeDeclaredBindings) sourceCode includesSubstring: 'tally := ProcessLocal fresh: [ 0 ] asSafeCallable').
	self deny: ((ClassSideFormsFixtureChild class >> #initializeDeclaredBindings) sourceCode includesSubstring: 'Cache').
	self assert: (RuntimeDiagnostics isSealed: ClassSideFormsFixture).
	self assert: (RuntimeDiagnostics isSealed: ClassSideFormsFixtureChild)
]

{ #category : #'tests - forms' }
ClassSideStateTest >> testARuleInADeclarationNamesTheValues [
	"§4.9.3, §4.9.4, §6.4: in a rule that a declaration holds, the name of a class variable means what it means in a method. A rule's own
	store wins over its result, a read of the own binding is a nested one, and another binding is read by its value."
	| answers |
	answers := [ :selector | [ DeclaredRuleFixture perform: selector ] on: RecursiveInitialization do: [ :e | e return: #recursive ] ].
	#(#(#limit 10) #(#itself #recursive) #(#first 6) #(#ofCurrent 3) #(#share 4) #(#own 4) #(#ownItself #recursive) #(#extent 8)) do: [ :each |
		self assert: (each at: 2) equals: (answers value: (each at: 1)).
		"Again: a binding keeps what it has, and a failed rule is asked anew."
		self assert: (each at: 2) equals: (answers value: (each at: 1)) ]
]

{ #category : #'tests - forms' }
ClassSideStateTest >> testLocalClassVariableIsProcessLocal [
	"ADR-021 F.1, §6.4: Cache is local with the rule [ Dictionary new ]: every process reads a
	Dictionary of its own through the plain name, created on its first access; a store through the
	plain name (cache:) replaces this process's Dictionary only; Count, local without a rule, is nil
	in every process until it stores."
	| mine |
	ClassSideFormsFixture cacheAt: #k put: 1.
	self assert: (ClassSideFormsFixture cacheAt: #k) equals: 1.
	self assert: (ClassSideFormsFixture new cacheAt: #k) equals: 1.
	self assert: [ ClassSideFormsFixture cacheAt: #k ] future value isNil.
	self assert: [ ClassSideFormsFixture cacheAt: #k put: 2. ClassSideFormsFixture cacheAt: #k ] future value equals: 2.
	self assert: (ClassSideFormsFixture cacheAt: #k) equals: 1.
	mine := ClassSideFormsFixture cache.
	self assert: (mine isKindOf: Dictionary).
	ClassSideFormsFixture cache: Dictionary new.
	self deny: ClassSideFormsFixture cache == mine.
	self assert: (ClassSideFormsFixture cacheAt: #k) isNil.
	self assert: ClassSideFormsFixture count isNil.
	ClassSideFormsFixture count: 5.
	self assert: ClassSideFormsFixture count equals: 5.
	self assert: [ ClassSideFormsFixture count ] future value isNil.
	self assert: [ ClassSideFormsFixture count: 6. ClassSideFormsFixture count ] future value equals: 6.
	self assert: ClassSideFormsFixture count equals: 5.
	ClassSideFormsFixture count: nil
]

{ #category : #'tests - forms' }
ClassSideStateTest >> testLocalClassVariableStoreIsTentativeInsideATransaction [
	"ADR-021 F.1, ADR-019 K.1's companion for local bindings (§17.3): a store through the plain
	name inside a transaction is the process-local store value:, tentative — replaced by the entry
	value at the rollback, kept by the commit."
	ClassSideFormsFixture count: 1.
	[ Transaction atomic: [ ClassSideFormsFixture count: 2. 1 / 0 ] ] on: ZeroDivide do: [ :e | e return: nil ].
	self assert: ClassSideFormsFixture count equals: 1.
	Transaction atomic: [
		ClassSideFormsFixture count: 3.
		self assert: ClassSideFormsFixture count equals: 3 ].
	self assert: ClassSideFormsFixture count equals: 3.
	ClassSideFormsFixture cacheAt: #t put: 1.
	[ Transaction atomic: [ ClassSideFormsFixture cache: Dictionary new. 1 / 0 ] ] on: ZeroDivide do: [ :e | e return: nil ].
	self assert: (ClassSideFormsFixture cacheAt: #t) equals: 1.
	ClassSideFormsFixture count: nil
]

{ #category : #'tests - forms' }
ClassSideStateTest >> testDynamicClassVariableBindsAnExtent [
	"ADR-021 F.1, §6.3: Current is dynamic: nil outside an extent, the bound value inside
	current:during: in this process — and in a child created inside the extent, which inherits
	the binding (ADR-018 E.9) —, restored on every exit; the store Current := x is refused at
	compile time, from a method body, a doit and classVarNamed:put:, the error naming the form."
	| refusal |
	self assert: ClassSideFormsFixture current isNil.
	self assert: (ClassSideFormsFixture current: 3 during: [
		self assert: ClassSideFormsFixture current equals: 3.
		self assert: ClassSideFormsFixture new current equals: 3.
		self assert: [ ClassSideFormsFixture current ] future value equals: 3.
		ClassSideFormsFixture current: 4 during: [ self assert: ClassSideFormsFixture current equals: 4 ].
		ClassSideFormsFixture current ]) equals: 3.
	self assert: ClassSideFormsFixture current isNil.
	self should: [ ClassSideFormsFixture current: 5 during: [ 1 / 0 ] ] raise: ZeroDivide.
	self assert: ClassSideFormsFixture current isNil.
	refusal := [ Compiler evaluate: 'Current := 1' for: ClassSideFormsFixture. nil ]
		on: CompilationError
		do: [ :e | e return: e messageText ].
	self assert: (refusal includesSubstring: 'dynamic binding').
	self assert: (refusal includesSubstring: 'Current value: x during: [ ... ]').
	self should: [ ClassSideFormsFixture classVarNamed: 'Current' put: 1 ] raise: CompilationError.
	self assert: ClassSideFormsFixture current isNil
]

{ #category : #'tests - forms' }
ClassSideStateTest >> testDynamicClassVariableInsideATransaction [
	"ADR-021 F.1, §17.3: an extent bound inside a transaction holds for the transaction's body and
	is unwound with it — on the commit's exit as on an abort's."
	self assert: (Transaction atomic: [ ClassSideFormsFixture current: 4 during: [ ClassSideFormsFixture current ] ]) equals: 4.
	self assert: ClassSideFormsFixture current isNil.
	[ Transaction atomic: [ ClassSideFormsFixture current: 5 during: [ 1 / 0 ] ] ] on: ZeroDivide do: [ :e | e return: nil ].
	self assert: ClassSideFormsFixture current isNil.
	ClassSideFormsFixture current: 6 during: [
		self assert: (Transaction atomic: [ ClassSideFormsFixture current ]) equals: 6 ]
]

{ #category : #'tests - forms' }
ClassSideStateTest >> testLocalClassSideInstanceVariableIsAFacilityOfEveryClass [
	"ADR-021 F.1: tally is a local class-side instance variable, so the declaring class and its
	subclass each hold a ProcessLocal of their own — bound by each class's generated
	initializeDeclaredBindings — and every process reads 0 from the rule on its first access."
	self assert: ClassSideFormsFixture tally equals: 0.
	self assert: ClassSideFormsFixtureChild tally equals: 0.
	ClassSideFormsFixture tally: 7.
	self assert: ClassSideFormsFixture tally equals: 7.
	self assert: ClassSideFormsFixtureChild tally equals: 0.
	ClassSideFormsFixtureChild tally: 8.
	self assert: ClassSideFormsFixture tally equals: 7.
	self assert: ClassSideFormsFixtureChild tally equals: 8.
	self assert: [ ClassSideFormsFixture tally -> ClassSideFormsFixtureChild tally ] future value equals: 0 -> 0.
	ClassSideFormsFixture tally: 0.
	ClassSideFormsFixtureChild tally: 0
]

{ #category : #'tests - forms' }
ClassSideStateTest >> testReflectionRespectsTheForms [
	"ADR-021 F.1 (§28.1, §4.9): classVarNamed: on a local answers the process's value and
	classVarNamed:put: stores it — both compiled in the class's scope, where the plain name is the
	shortcut —, so reflection meets exactly what an assignment meets; the constant Seen stays
	sealed."
	| mine |
	mine := Dictionary new.
	mine at: #k put: 1.
	self assert: (ClassSideFormsFixture classVarNamed: 'Cache' put: mine) == mine.
	self assert: (ClassSideFormsFixture classVarNamed: 'Cache') == mine.
	self assert: ClassSideFormsFixture cache == mine.
	self assert: [ (ClassSideFormsFixture classVarNamed: 'Cache') size ] future value equals: 0.
	self assert: (ClassSideFormsFixture classVarNamed: 'Current') isNil.
	ClassSideFormsFixture current: 9 during: [
		self assert: (ClassSideFormsFixture classVarNamed: 'Current') equals: 9 ].
	self should: [ ClassSideFormsFixture classVarNamed: 'Seen' put: #other ] raise: ImmutableError.
	self assert: (ClassSideFormsFixture classVarNamed: 'Seen') equals: #Dictionary
]

{ #category : #'tests - forms' }
ClassSideStateTest >> testOnceClassVariableEvaluatesItsRuleOnceInTheReadingProcess [
	"ADR-021 F.1, ADR-019 K.1: a once binding's rule runs once, in the first reading process — a
	future named onceReader, the session's first reader of Default whatever the seed —; every later
	reader, in any process, answers the published value and the rule never runs again. A once
	binding binds for the whole session, so this leg is the only one that reads Default."
	| first |
	first := [ Processor activeProcess name: 'onceReader'. ClassSideFormsFixture default ] future value.
	self assert: 'onceReader' equals: first.
	self assert: first equals: ClassSideFormsFixture default.
	self assert: first equals: ([ Processor activeProcess name: 'laterReader'. ClassSideFormsFixture default ] future value).
	self assert: first equals: (Transaction atomic: [ ClassSideFormsFixture default ]).
	self assert: 1 equals: ClassSideFormsFixture defaultRuns.
	self assert: first equals: (ClassSideFormsFixture classVarNamed: 'Default')
]

{ #category : #'tests - forms' }
ClassSideStateTest >> testOnceClassVariableRefusesASecondStore [
	"ADR-021 F.1, ADR-019 K.1: the first store through the plain name wins — the session's first
	run of this leg makes it —; a second store fails with ImmutableError before effect and leaves
	the value, from a method, another process and reflection alike, and the rule never runs."
	[ ClassSideFormsFixture chosen: #stored ] on: ImmutableError do: [ :e | e return: nil ].
	self assert: #stored equals: ClassSideFormsFixture chosen.
	self should: [ ClassSideFormsFixture chosen: #second ] raise: ImmutableError.
	self assert: #ImmutableError equals: ([ [ ClassSideFormsFixture chosen: #third. #stored ] on: ImmutableError do: [ :e | e return: #ImmutableError ] ] future value).
	self should: [ ClassSideFormsFixture classVarNamed: 'Chosen' put: #fourth ] raise: ImmutableError.
	self assert: #stored equals: ClassSideFormsFixture chosen.
	self assert: #stored equals: ([ ClassSideFormsFixture chosen ] future value)
]

{ #category : #'tests - forms' }
ClassSideStateTest >> testOnceClassVariableInsideATransaction [
	"ADR-021 F.1, ADR-019 K.1: a first store inside a transaction publishes with the transaction —
	an aborted one publishes nothing, so a later committed store still wins in the session's first
	run, and Pending answers it everywhere; and a read while unbound inside an attempt evaluates
	the rule inside the attempt — Inside's rule answers Transaction isActive, true."
	[ Transaction atomic: [ ClassSideFormsFixture pending: #aborted. Error signal: 'abort' ] ]
		on: Error do: [ :e | e return: nil ].
	[ Transaction atomic: [ ClassSideFormsFixture pending: #committed ] ]
		on: ImmutableError do: [ :e | e return: nil ].
	self assert: #committed equals: ClassSideFormsFixture pending.
	self assert: #committed equals: ([ ClassSideFormsFixture pending ] future value).
	self should: [ Transaction atomic: [ ClassSideFormsFixture pending: #again ] ] raise: ImmutableError.
	self assert: (Transaction atomic: [ ClassSideFormsFixture inside ]).
	self assert: ClassSideFormsFixture inside.
	self assert: ([ ClassSideFormsFixture inside ] future value)
]
