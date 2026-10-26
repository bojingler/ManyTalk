"The runtime legs of class definition at run time (ADR-021 C.3, C.5, C.8; spec §28.3, §1.7.1,
§1.8, §4.9.1; slice WS-A11.1): Behavior primDefine: defines a class of any kind from a whole
ClassDefinition — an identity class, a value class and an abstract value class —, its class-side
initialize stores into unsealed bindings, privateSealDefined seals them, primBind publishes the
subclasses links and the name last, and only then Smalltalk allClasses lists the class. Object as
the superclass (§1's two roots, F.7: the second leg of R-1-01 lives in ObjectBranchesTest) and a
privileged-domain superclass (§1.8) are refused before effect; a local and a dynamic binding of a
run-time class are served by facilities classDefine built into region 0 from the declarations'
rules (C.8, the owner's decision D37 question 16), which the class's generated
initializeDeclaredBindings — the boot's text character for character (F.1, slice WS-B7.1), on a
subclass for the inherited local class-side instance variable too — would have bound; a once
binding is a WriteOnce as WriteOnce rule: builds it (slice WS-C8.1); a rule is a literal or a
block (a block becomes the safe callable asSafeCallable makes, the class as self), and an
expression, a non-local return and a once rule with an argument are refused; a hand-written initialize
that stores a fresh identity object is refused with BoundaryViolation (ADR-011 E.3 unchanged); an
abandoned definition leaves no listed class; every primitive is refused inside a transaction
before effect; primRemoveKey: leaves compiled code's binding intact (§28.6.6); primUpdate:
changes the comment, the category and the package and adds class variables in place, a local one
with the generated method regenerated (C.4); a new version rebinds the name (C.5); concurrent
binds of one class link it once. Every run defines fresh names (an identity hash in them), so a
soak defines new classes at every seed; the corpus legs through PackageManager are WS-C8.2's."
Class {
	#name : #ClassDefinitionTest,
	#superclass : #TestCase,
	#category : 'Kernel-Tests'
}

{ #category : #support }
ClassDefinitionTest >> freshName: aString [
	"A class name no run has used: the prefix with the identity hash of a fresh object."
	^ (aString , (Array new: 1) identityHash printString , 'x') asSymbol
]

{ #category : #support }
ClassDefinitionTest >> defineIdentityClassNamed: aSymbol [
	"An identity class with two instance variables, a constant, a var cell and a local binding,
	defined, not sealed, not bound."
	^ Behavior primDefine: {
		#name -> aSymbol.
		#superclass -> #IdentityObject.
		#instVars -> #(#alpha #beta).
		#classVars -> { #Limit. 'var Hits'. { #Cache. #local. '7' } }.
		#category -> #'Kernel-Tests'.
		#package -> #'Kernel-Tests'.
		#comment -> 'a class defined at run time' }
]

{ #category : #support }
ClassDefinitionTest >> compile: aString in: aBehavior [
	^ Compiler compile: aString in: aBehavior classified: #'defined at run time'
]

{ #category : #tests }
ClassDefinitionTest >> testAnIdentityClassIsDefinedInitialisedSealedAndBoundLast [
	"C.3's sequence: the class answered unbound and unsealed, stores into its bindings, the seal,
	the publication last; visible to Smalltalk allClasses only then. Smalltalk allClasses is
	walked once on each side of the publication: a walk allocates for every class of the image,
	which a GC-stress run of a debug build pays for at every 17th allocation."
	| name class instance unbound bound |
	name := self freshName: 'A11Identity'.
	class := self defineIdentityClassNamed: name.
	self assert: class isClass.
	self assert: name equals: class name.
	self assert: class superclass == IdentityObject.
	self assert: #(#alpha #beta) equals: (class instanceVariableNames collect: [ :each | each asSymbol ]) asArray.
	self assert: 'a class defined at run time' equals: class comment.
	self assert: #'Kernel-Tests' equals: class package.
	self assert: (RuntimeDiagnostics classTableIncludes: class).
	self deny: (RuntimeDiagnostics isSealed: class).
	self deny: (Smalltalk includesKey: name).
	self deny: (IdentityObject subclasses includes: class).
	unbound := Smalltalk allClasses.
	self deny: (unbound includes: class).
	"The class-side initialize's stores: a compiled store in the class's scope reaches the
	unsealed binding."
	class classVarNamed: 'Limit' put: 10.
	self assert: 10 equals: (class classVarNamed: 'Limit').
	class privateSealDefined.
	self assert: (RuntimeDiagnostics isSealed: class).
	self should: [ class classVarNamed: 'Limit' put: 11 ] raise: ImmutableError.
	self assert: 10 equals: (class classVarNamed: 'Limit').
	class classVarNamed: 'Hits' put: 1.
	self assert: 1 equals: (class classVarNamed: 'Hits').
	class primBind.
	self assert: (Smalltalk at: name) == class.
	self assert: (RuntimeDiagnostics isSealed: name).
	self assert: (IdentityObject subclasses includes: class).
	self assert: (IdentityObject class subclasses includes: class class).
	bound := Smalltalk allClasses.
	self assert: (bound includes: class).
	self assert: unbound size + 1 equals: bound size.
	"Instances and methods, as of any class."
	instance := class new.
	self assert: instance class == class.
	class addSelector: #alpha: withMethod: (self compile: 'alpha: anObject alpha := anObject' in: class).
	class addSelector: #alpha withMethod: (self compile: 'alpha ^ alpha' in: class).
	instance alpha: 3.
	self assert: 3 equals: instance alpha.
	self assert: 3 equals: (instance instVarAt: 1)
]

{ #category : #tests }
ClassDefinitionTest >> testAValueClassIsDefinedWithAFreshDescriptor [
	"C.3's value branch: a value superclass, fields, an equality key, the ValueDescriptor
	established with a fresh nominal domain by valueClassDeclare's validator and completer, the
	class side sealed by privateSealDefined and the name bound by primBind."
	| name class p q |
	name := self freshName: 'A11Value'.
	class := Behavior primDefine: {
		#name -> name.
		#superclass -> #ValueObject.
		#kind -> #value.
		#fields -> #(#x #y).
		#equalityKey -> #(#x) }.
	self assert: class isValueClass.
	self deny: class isAbstract.
	self deny: (Smalltalk allClasses includes: class).
	class privateSealDefined.
	class primBind.
	self assert: (Smalltalk at: name) == class.
	self assert: (ValueObject subclasses includes: class).
	p := class fromFields: #(1 2).
	q := class fromFields: #(1 3).
	self assert: p isValue.
	self assert: p = q.
	self assert: p hash equals: q hash.
	self deny: p = (class fromFields: #(2 2)).
	self assert: 2 equals: (p instVarAt: 2).
	self assert: (RuntimeDiagnostics isReferenceFree: p).
	self should: [ class addSelector: #= withMethod: (self compile: '= other ^ true' in: class) ] raise: ProtectedSemanticsError
]

{ #category : #tests }
ClassDefinitionTest >> testAnAbstractValueClassIsDefinedAndSubclassed [
	"C.3's abstract branch: a value superclass and no fields; it is abstract, and a concrete
	value class is defined under it."
	| abstractName name abstract concrete |
	abstractName := self freshName: 'A11Abstract'.
	name := self freshName: 'A11Concrete'.
	abstract := Behavior primDefine: { #name -> abstractName. #superclass -> #ValueObject. #kind -> #abstract }.
	self assert: abstract isValueClass.
	self assert: abstract isAbstract.
	self should: [ abstract basicNew ] raise: Error.
	abstract privateSealDefined.
	abstract primBind.
	concrete := Behavior primDefine: { #name -> name. #superclass -> abstract. #kind -> #value. #fields -> #(#v) }.
	concrete privateSealDefined.
	concrete primBind.
	self assert: concrete superclass == abstract.
	self assert: (abstract subclasses includes: concrete).
	self assert: 5 equals: ((concrete fromFields: #(5)) instVarAt: 1).
	self should: [ Behavior primDefine: { #name -> (self freshName: 'A11Fields'). #superclass -> #ValueObject. #kind -> #abstract. #fields -> #(#z) } ] raise: InvalidDeclaration
]

{ #category : #tests }
ClassDefinitionTest >> testAPrivilegedDomainSuperclassIsRefusedBeforeEffect [
	"§1.8: a class of a privileged equality domain is never subclassed at run time; §1: Object
	itself is refused (the second leg of R-1-01 in ObjectBranchesTest) — nothing changes."
	| name before |
	name := self freshName: 'A11Privileged'.
	before := Smalltalk allClasses size.
	self should: [ Behavior primDefine: { #name -> name. #superclass -> #SmallInteger. #kind -> #value. #fields -> #() } ] raise: InvalidDeclaration.
	self should: [ Behavior primDefine: { #name -> name. #superclass -> #Object. #instVars -> #() } ] raise: InvalidDeclaration.
	self should: [ Behavior primDefine: { #name -> name. #superclass -> #IdentityObject. #domain -> #numeric } ] raise: InvalidDeclaration.
	self should: [ Behavior primDefine: { #name -> name. #superclass -> #IdentityObject. #kind -> #value } ] raise: InvalidDeclaration.
	self should: [ Behavior primDefine: { #name -> name. #superclass -> #ValueObject } ] raise: InvalidDeclaration.
	self should: [ Behavior primDefine: { #name -> name. #superclass -> #IdentityObject. #instVars -> #(#alpha #alpha) } ] raise: InvalidDeclaration.
	self should: [ Behavior primDefine: { #name -> name. #superclass -> #IdentityObject. #unknownKey -> 3 } ] raise: InvalidDeclaration.
	self should: [ Behavior primDefine: { #name -> #Transcript. #superclass -> #IdentityObject } ] raise: InvalidDeclaration.
	self deny: (Smalltalk includesKey: name).
	self assert: before equals: Smalltalk allClasses size
]

{ #category : #tests }
ClassDefinitionTest >> testLocalAndDynamicBindingsAreServedByFacilitiesInRegionZero [
	"C.8 (D37, question 16, alternative a'): classDefine builds the facilities the generated
	initializeDeclaredBindings would bind — a ProcessLocal and a DynamicBinding — into the
	image-shared region from the declarations' rules and stores them into the fresh bindings and
	slots, so a run-time class's local and dynamic bindings work where its class-side initialize
	could not allocate them (ADR-011 E.3); the plain names reach them through the shortcut (F.1)."
	| name class cache current |
	name := self freshName: 'A11Forms'.
	class := Behavior primDefine: {
		#name -> name.
		#superclass -> #IdentityObject.
		#classVars -> { { #Cache. #local. '7' }. 'dynamic Current := #none' }.
		#classInstVars -> #('local perSide := [ self name ]') }.
	cache := (class classVariableBindingAt: #Cache) at: 2.
	self assert: (cache isKindOf: ProcessLocal).
	self assert: #default equals: cache rule.
	self assert: 7 equals: cache value.
	self assert: 7 equals: (class classVarNamed: 'Cache').
	self assert: #image equals: ((RuntimeDiagnostics ownerOf: cache) at: 1).
	class classVarNamed: 'Cache' put: 8.
	self assert: 8 equals: cache value.
	self assert: 7 equals: [ class classVarNamed: 'Cache' ] future value.
	current := (class classVariableBindingAt: #Current) at: 2.
	self assert: (current isKindOf: DynamicBinding).
	self assert: #none equals: (class classVarNamed: 'Current').
	self assert: #bound equals: (current value: #bound during: [ class classVarNamed: 'Current' ]).
	self assert: #none equals: current value.
	self assert: #image equals: ((RuntimeDiagnostics ownerOf: current) at: 1).
	self assert: name equals: (Compiler evaluate: 'perSide' for: class).
	Compiler evaluate: 'perSide := #mine' for: class.
	self assert: #mine equals: (Compiler evaluate: 'perSide' for: class).
	self assert: name equals: [ Compiler evaluate: 'perSide' for: class ] future value.
	class privateSealDefined.
	self should: [ (class classVariableBindingAt: #Cache) at: 2 put: nil ] raise: Error.
	self assert: cache == ((class classVariableBindingAt: #Cache) at: 2)
]

{ #category : #tests }
ClassDefinitionTest >> testTheGeneratedMethodIsTheBootsCharacterForCharacter [
	"F.1, C.8 (a'): a class defined at run time with the class-side declarations of
	ClassSideFormsFixture — its local, dynamic and once bindings — gets the
	initializeDeclaredBindings the boot generated for the fixture, character for character, filed
	under class initialization and never run (its facilities are in place); a class defined under the fixture gets ClassSideFormsFixtureChild's method and a
	facility of its own for the inherited local class-side instance variable tally; a class
	without a local, dynamic or once binding gets no method."
	| class cache sub plain |
	class := Behavior primDefine: {
		#name -> (self freshName: 'A11Generated').
		#superclass -> #IdentityObject.
		#classVars -> #('local Cache := [ Dictionary new ]' 'local Count' 'dynamic Current := nil' 'Seen'
			'once Default := [ self defaultRule ]' 'var DefaultRuns' 'once Chosen := [ #fromRule ]'
			'once Pending := [ #fromRule ]' 'once Inside := [ Transaction isActive ]').
		#classInstVars -> #('local tally := [ 0 ]') }.
	self assert: (class class includesSelector: #initializeDeclaredBindings).
	self
		assert: (class class >> #initializeDeclaredBindings) sourceCode
		equals: (ClassSideFormsFixture class >> #initializeDeclaredBindings) sourceCode.
	self assert: #'class initialization' equals: (class class >> #initializeDeclaredBindings) category.
	cache := (class classVariableBindingAt: #Cache) at: 2.
	self assert: #fresh equals: cache rule.
	self assert: ((Compiler evaluate: 'Cache' for: class) isKindOf: Dictionary).
	cache value at: #k put: 1.
	self assert: 1 equals: ((Compiler evaluate: 'Cache' for: class) at: #k).
	self assert: [ cache value at: #k ifAbsent: [ nil ] ] future value isNil.
	self assert: (Compiler evaluate: 'Count' for: class) isNil.
	self assert: 0 equals: (Compiler evaluate: 'tally' for: class).
	sub := Behavior primDefine: { #name -> (self freshName: 'A11GeneratedChild'). #superclass -> ClassSideFormsFixture }.
	self
		assert: (sub class >> #initializeDeclaredBindings) sourceCode
		equals: (ClassSideFormsFixtureChild class >> #initializeDeclaredBindings) sourceCode.
	self assert: 0 equals: (Compiler evaluate: 'tally' for: sub).
	Compiler evaluate: 'tally := 5' for: sub.
	self assert: 5 equals: (Compiler evaluate: 'tally' for: sub).
	self assert: 0 equals: ClassSideFormsFixture tally.
	self assert: 0 equals: [ Compiler evaluate: 'tally' for: sub ] future value.
	plain := Behavior primDefine: { #name -> (self freshName: 'A11Plain'). #superclass -> #IdentityObject. #classVars -> #('var Hits' 'Limit') }.
	self deny: (plain class includesSelector: #initializeDeclaredBindings)
]

{ #category : #tests }
ClassDefinitionTest >> testRulesAreLiteralsOrBlocks [
	"C.8 (a'): a run-time class's facilities are built when it is defined, before any of its code
	can run, so its rules are literals or blocks — a block becomes the safe callable asSafeCallable
	makes with the class as self, evaluated in each process on its first access —; an expression
	rule, a block with a non-local return, a once rule that takes an argument, a rule that is not
	source text and the Tonel reader's refusals (a rule without a form, on var, a block on dynamic,
	a once rule that is not a block) are InvalidDeclaration before effect."
	| name class |
	name := self freshName: 'A11Rules'.
	class := Behavior primDefine: {
		#name -> name.
		#superclass -> #IdentityObject.
		#classVars -> #('local Label := [ self name ]' 'local Items := #(1 #two ''three'')' 'dynamic Flag := true') }.
	self assert: name equals: (Compiler evaluate: 'Label' for: class).
	self assert: name equals: [ Compiler evaluate: 'Label' for: class ] future value.
	self assert: #(1 #two 'three') equals: (Compiler evaluate: 'Items' for: class).
	self assert: (Compiler evaluate: 'Flag' for: class).
	#( 'local Out := (Transcript)' 'local Early := [ ^ 1 ]' 'once Early := [ :x | x ]' 'once Default := 3'
	   'dynamic Current := [ nil ]' 'Limit := 3' 'var Hits := 0' 'local Out := Transcript' ) do: [ :declaration |
		| refused |
		refused := self freshName: 'A11Refused'.
		self should: [ Behavior primDefine: { #name -> refused. #superclass -> #IdentityObject. #classVars -> { declaration } } ] raise: InvalidDeclaration.
		self deny: (Smalltalk includesKey: refused) ].
	self should: [ Behavior primDefine: { #name -> (self freshName: 'A11Refused'). #superclass -> #IdentityObject. #classVars -> { { #Table. #local. 3 } } } ] raise: InvalidDeclaration
]

{ #category : #tests }
ClassDefinitionTest >> testOnceBindingsAreServedByWriteOnceInRegionZero [
	"F.1, C.8 (a'): a once binding of a run-time class is a WriteOnce classDefine built into the
	image-shared region, exactly what WriteOnce rule: builds at boot — its cell a one-cell
	SharedStorage holding WriteOnce's unbound marker, its rule the block's safe callable with the
	class as self —: the rule runs once, in the first reading process, and binds the cell for
	every process; a first store wins and a later one is ImmutableError (ADR-019 K.1)."
	| name class chosen |
	name := self freshName: 'A11Once'.
	class := Behavior primDefine: {
		#name -> name.
		#superclass -> #IdentityObject.
		#classVars -> #('once Chosen := [ self name ]' 'once Pending := [ #fromRule ]') }.
	chosen := (class classVariableBindingAt: #Chosen) at: 2.
	self assert: (chosen isKindOf: WriteOnce).
	self assert: #image equals: ((RuntimeDiagnostics ownerOf: chosen) at: 1).
	self deny: chosen isBound.
	self assert: name equals: [ Compiler evaluate: 'Chosen' for: class ] future value.
	self assert: chosen isBound.
	self assert: name equals: (Compiler evaluate: 'Chosen' for: class).
	self should: [ Compiler evaluate: 'Chosen := #other' for: class ] raise: ImmutableError.
	self assert: name equals: (Compiler evaluate: 'Chosen' for: class).
	Compiler evaluate: 'Pending := #stored' for: class.
	self assert: #stored equals: [ Compiler evaluate: 'Pending' for: class ] future value.
	self assert: ((class class >> #initializeDeclaredBindings) sourceCode includesSubstring: 'Chosen := WriteOnce rule: [ self name ] asSafeCallable')
]

{ #category : #tests }
ClassDefinitionTest >> testAHandWrittenInitializeStoringAFreshIdentityObjectIsRefused [
	"ADR-011 E.3 unchanged (C.8): a class-side initialize of a run-time class runs in the
	definer's process and allocates there, so storing a fresh identity object into a class
	variable fails with BoundaryViolation, leaving the binding as it was; shareable data passes."
	| name class |
	name := self freshName: 'A11Initialize'.
	class := Behavior primDefine: { #name -> name. #superclass -> #IdentityObject. #classVars -> #(#Table #Label) }.
	class class addSelector: #initialize withMethod: (self compile: 'initialize Label := #ready. Table := OrderedCollection new' in: class class).
	self should: [ class initialize ] raise: BoundaryViolation.
	self assert: #ready equals: (class classVarNamed: 'Label').
	self assert: (class classVarNamed: 'Table') isNil.
	self should: [ class classVarNamed: 'Table' put: Array new ] raise: BoundaryViolation.
	class classVarNamed: 'Table' put: (SharedStorage size: 1 initial: 0).
	self deny: (class classVarNamed: 'Table') isNil
]

{ #category : #tests }
ClassDefinitionTest >> testAnAbandonedDefinitionLeavesNoListedClass [
	"C.3: a definition the manager abandons (its initialize failed) leaves an unbound, unlinked
	class in the class table — never listed, its name free."
	| name class |
	name := self freshName: 'A11Abandoned'.
	class := self defineIdentityClassNamed: name.
	self assert: (RuntimeDiagnostics classTableIncludes: class).
	self deny: (Smalltalk includesKey: name).
	self deny: (Smalltalk allClasses includes: class).
	self deny: (IdentityObject subclasses includes: class).
	self deny: (Smalltalk allClasses anySatisfy: [ :each | each name == name ]).
	self assert: (Smalltalk classNamed: name) isNil
]

{ #category : #tests }
ClassDefinitionTest >> testEverythingIsRefusedInsideATransaction [
	"§28.3: code modification is forbidden inside a transaction — every primitive is refused by
	the effect gate before any effect."
	| name class before |
	name := self freshName: 'A11Transaction'.
	class := self defineIdentityClassNamed: name.
	before := RuntimeDiagnostics codeModificationEpoch.
	self should: [ Transaction atomic: [ Behavior primDefine: { #name -> (self freshName: 'A11Inside'). #superclass -> #IdentityObject } ] ] raise: TransactionEffectError.
	self should: [ Transaction atomic: [ class privateSealDefined ] ] raise: TransactionEffectError.
	self should: [ Transaction atomic: [ class primBind ] ] raise: TransactionEffectError.
	self should: [ Transaction atomic: [ class primUpdate: { #comment -> 'inside' } ] ] raise: TransactionEffectError.
	self should: [ Transaction atomic: [ Smalltalk primRemoveKey: #Transcript ] ] raise: TransactionEffectError.
	self deny: (RuntimeDiagnostics isSealed: class).
	self deny: (Smalltalk includesKey: name).
	self assert: (Smalltalk includesKey: #Transcript).
	self assert: 'a class defined at run time' equals: class comment.
	self assert: before equals: RuntimeDiagnostics codeModificationEpoch
]

{ #category : #tests }
ClassDefinitionTest >> testRemovingAGlobalLeavesCompiledCodesBindingIntact [
	"C.3, C.6, §28.6.6: primRemoveKey: removes the table's entry under at:put:'s publication
	protocol with the epoch advanced; the binding object a compiled method holds as a literal
	keeps its value, so the method still answers it."
	| name class global binding before |
	name := self freshName: 'A11Holder'.
	global := self freshName: 'A11Global'.
	class := self defineIdentityClassNamed: name.
	class privateSealDefined.
	class primBind.
	Smalltalk at: global put: 42.
	binding := Smalltalk bindingAt: global.
	self assert: binding == (Smalltalk bindingAt: global).
	self assert: 42 equals: (binding at: 2).
	class addSelector: #readGlobal withMethod: (self compile: 'readGlobal ^ ' , global in: class).
	self assert: 42 equals: class new readGlobal.
	before := RuntimeDiagnostics codeModificationEpoch.
	self assert: 42 equals: (Smalltalk primRemoveKey: global).
	self assert: before < RuntimeDiagnostics codeModificationEpoch.
	self deny: (Smalltalk includesKey: global).
	self should: [ Smalltalk at: global ] raise: KeyNotFound.
	self should: [ Smalltalk bindingAt: global ] raise: KeyNotFound.
	self should: [ Smalltalk primRemoveKey: global ] raise: KeyNotFound.
	self assert: 42 equals: class new readGlobal.
	self assert: 42 equals: (binding at: 2).
	"The name is free again: a fresh binding, not the old one."
	Smalltalk at: global put: 43.
	self deny: binding == (Smalltalk bindingAt: global).
	self assert: 42 equals: class new readGlobal.
	Smalltalk primRemoveKey: global
]

{ #category : #tests }
ClassDefinitionTest >> testClassVariableBindingsAreAnsweredByTheirDeclaringClass [
	"B.2, C.3: the binding object of a class variable the class or a superclass declares — the
	literal a compiled method holds — through classVariableBindingAt:; KeyNotFound otherwise."
	| name class sub binding |
	name := self freshName: 'A11Bindings'.
	class := self defineIdentityClassNamed: name.
	class classVarNamed: 'Limit' put: 5.
	binding := class classVariableBindingAt: #Limit.
	self assert: #Limit equals: (binding at: 1).
	self assert: 5 equals: (binding at: 2).
	class privateSealDefined.
	class primBind.
	sub := Behavior primDefine: { #name -> (self freshName: 'A11Sub'). #superclass -> class }.
	self assert: binding == (sub classVariableBindingAt: #Limit).
	self should: [ class classVariableBindingAt: #Missing ] raise: KeyNotFound.
	self should: [ Smalltalk bindingAt: (self freshName: 'A11Unbound') ] raise: KeyNotFound.
	self assert: ((Smalltalk bindingAt: #Transcript) at: 2) == Transcript
]

{ #category : #tests }
ClassDefinitionTest >> testClassUpdateChangesTheHeaderInPlaceAndAddsClassVariables [
	"C.3, C.4: the ordinary header changes applied in place — comment, category, package, added
	class variables with their forms and initial values (the optional re-initialisation), an added
	local one served by a region-0 facility with the class's generated initializeDeclaredBindings
	regenerated (F.1, C.8) — under the world stop with the epoch advanced; a class-side instance
	variable, a visible name and an unknown key are refused before effect."
	| name class before plain |
	name := self freshName: 'A11Update'.
	class := self defineIdentityClassNamed: name.
	class privateSealDefined.
	class primBind.
	before := RuntimeDiagnostics codeModificationEpoch.
	class primUpdate: {
		#comment -> 'updated'.
		#category -> #'Kernel-Tests-Updated'.
		#package -> #'Kernel-Tests-Updated'.
		#classVars -> { { #Added. nil. 5 }. 'var Counter'. { #Local2. #local. '1' } } }.
	self assert: before < RuntimeDiagnostics codeModificationEpoch.
	self assert: 'updated' equals: class comment.
	self assert: #'Kernel-Tests-Updated' equals: class category.
	self assert: #'Kernel-Tests-Updated' equals: class package.
	self assert: 5 equals: (class classVarNamed: 'Added').
	self should: [ class classVarNamed: 'Added' put: 6 ] raise: ImmutableError.
	class classVarNamed: 'Counter' put: 1.
	self assert: 1 equals: (class classVarNamed: 'Counter').
	self assert: (((class classVariableBindingAt: #Local2) at: 2) isKindOf: ProcessLocal).
	self assert: 1 equals: (class classVarNamed: 'Local2').
	self assert: ((class class >> #initializeDeclaredBindings) sourceCode includesSubstring: 'Cache := ProcessLocal default: 7.').
	self assert: ((class class >> #initializeDeclaredBindings) sourceCode endsWith: 'Local2 := ProcessLocal default: 1').
	self assert: (class classVariableNames anySatisfy: [ :each | each asSymbol == #Added ]).
	self assert: (RuntimeDiagnostics isSealed: class).
	class addSelector: #added withMethod: (self compile: 'added ^ Added' in: class).
	self assert: 5 equals: class new added.
	self should: [ class primUpdate: { #classVars -> #(#Added) } ] raise: InvalidDeclaration.
	self should: [ class primUpdate: { #classVars -> #(#Limit) } ] raise: InvalidDeclaration.
	self should: [ class primUpdate: { #classVars -> #(#Twice #Twice) } ] raise: InvalidDeclaration.
	self should: [ class primUpdate: { #classVars -> #('once Later') } ] raise: InvalidDeclaration.
	self deny: (class classVariableNames anySatisfy: [ :each | each asSymbol == #Twice ]).
	self should: [ class primUpdate: { #classInstVars -> #(#extra) } ] raise: InvalidDeclaration.
	self should: [ class primUpdate: { #instVars -> #(#gamma) } ] raise: InvalidDeclaration.
	self should: [ class primUpdate: { #classVars -> { { #Owned. nil. OrderedCollection new } } } ] raise: BoundaryViolation.
	self should: [ class primUpdate: { #classVars -> #('local Later := (Transcript)') } ] raise: InvalidDeclaration.
	self assert: 'updated' equals: class comment.
	"A class without a generated method gets one with its first local, dynamic or once class variable."
	plain := Behavior primDefine: { #name -> (self freshName: 'A11UpdatePlain'). #superclass -> #IdentityObject. #classVars -> #(#Limit) }.
	self deny: (plain class includesSelector: #initializeDeclaredBindings).
	plain primUpdate: { #classVars -> #('dynamic Mode := #off') }.
	self assert: (plain class includesSelector: #initializeDeclaredBindings).
	self assert: ((plain class >> #initializeDeclaredBindings) sourceCode endsWith: 'Mode := DynamicBinding default: #off').
	self assert: #off equals: (plain classVarNamed: 'Mode')
]

{ #category : #tests }
ClassDefinitionTest >> testBindingRequiresASealedClassSideAndHappensOnce [
	"C.3: primBind refuses an unsealed class side (ADR-014 §1: every published class side is
	sealed) and a class already linked; privateSealDefined refuses a published class."
	| name class |
	name := self freshName: 'A11BindOnce'.
	class := self defineIdentityClassNamed: name.
	self should: [ class primBind ] raise: Error.
	self deny: (Smalltalk includesKey: name).
	class privateSealDefined.
	class privateSealDefined.
	class primBind.
	self should: [ class primBind ] raise: Error.
	self should: [ class privateSealDefined ] raise: Error.
	self should: [ IdentityObject privateSealDefined ] raise: Error.
	self assert: 1 equals: (IdentityObject subclasses occurrencesOf: class)
]

{ #category : #tests }
ClassDefinitionTest >> testANewVersionRebindsTheNameAndRetiresTheOldClass [
	"C.5 at the primitive level: a second class under the same name is defined while the name is
	bound to the first (classDefine admits a name bound to a class), and primBind rebinds the
	name; the old class stays linked, reachable through its instances and unbound (§28.6.6)."
	| name first second instance |
	name := self freshName: 'A11Version'.
	first := Behavior primDefine: { #name -> name. #superclass -> #IdentityObject. #instVars -> #(#a) }.
	first privateSealDefined.
	first primBind.
	instance := first new.
	second := Behavior primDefine: { #name -> name. #superclass -> #IdentityObject. #instVars -> #(#a #b) }.
	self assert: (Smalltalk at: name) == first.
	second privateSealDefined.
	second primBind.
	self assert: (Smalltalk at: name) == second.
	self assert: instance class == first.
	self assert: name equals: first name.
	self assert: (IdentityObject subclasses includes: first).
	self assert: (IdentityObject subclasses includes: second).
	self assert: 2 equals: (second instanceVariableNames) size.
	self assert: 1 equals: (first instanceVariableNames) size
]

{ #category : #tests }
ClassDefinitionTest >> testConcurrentBindsLinkAClassOnce [
	"C.3: primBind is one publication under the world stop and re-checks under it what it
	prepared outside — so of four processes binding the same class at once exactly one binds it,
	the others are refused, and the class is linked into its superclass's subclasses once."
	| name class futures outcomes |
	name := self freshName: 'A11Race'.
	class := self defineIdentityClassNamed: name.
	class privateSealDefined.
	futures := (1 to: 4) collect: [ :k |
		[ [ class primBind. #bound ] on: Error do: [ :e | e return: #refused ] ] future ].
	outcomes := futures collect: [ :each | each value ].
	self assert: 1 equals: (outcomes occurrencesOf: #bound).
	self assert: 3 equals: (outcomes occurrencesOf: #refused).
	self assert: 1 equals: (IdentityObject subclasses occurrencesOf: class).
	self assert: 1 equals: (IdentityObject class subclasses occurrencesOf: class class).
	self assert: (Smalltalk at: name) == class
]
