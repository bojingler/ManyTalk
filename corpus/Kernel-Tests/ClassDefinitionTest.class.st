"The runtime legs of class definition at run time (ADR-021 C.3, C.5, C.8; spec §28.3, §1.7.1,
§1.8, §4.9.1; slice WS-A11.1): Behavior primDefine: defines a class of any kind from a whole
ClassDefinition — an identity class, a value class and an abstract value class —, its class-side
initialize stores into unsealed bindings, privateSealDefined seals them, primBind publishes the
subclasses links and the name last, and only then Smalltalk allClasses lists the class. Object as
the superclass (§1's roots, F.7: the second leg of R-1-01 lives in ObjectBranchesTest) and a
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
with the generated method regenerated (C.4), whatever the class side's size (slice WS-M1); a new version rebinds the name (C.5); concurrent
binds of one class link it once. Every run defines fresh names (an identity hash in them), so a
soak defines new classes at every seed.

The corpus legs, through PackageManager (ADR-021 C.3-C.5, C.8; spec §28.6.1-28.6.6, §1.10,
§19.11.12; slice WS-C8.2): the classifier's table row by row, each row's property named — the
ordinary rows (comment, category, package with equal policies, a class variable added), new
instance variables, which the objects that exist get too (§28.3, D274), the
descriptor-changing rows (any other change of the instance variables, type, fields, equality key, constraints, kind,
superclass, escape schema, export projection, a class variable removed or its form or rule
changed, a class-side instance variable added, the package with other policies) and the refused
rows (Object as the superclass, a kernel class beyond its comment and category, #domain, a
rename, an unknown package) —, and #noChange for every class's own header as the browser renders
it; an identity, a value, an abstract value and an exception class defined with their methods,
initialised, sealed and bound last; a new version of a value class whose #fields change, the old
class retired with its descriptor, values and hash, and of an exception class with its schema;
value classes that inherit fields, with the default key and with keys that name inherited fields,
and the constraints of an abstract class's fields;
the refusals before effect: a class with subclasses, a header the classifier refuses, a method
that no longer compiles, ADR-011 E.3's store with C.8's text. Each leg defines its classes into
a package of its own, defined at run time."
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
	^ self defineIdentityClassNamed: aSymbol package: #'Kernel-Tests'
]

{ #category : #support }
ClassDefinitionTest >> defineIdentityClassNamed: aSymbol package: aPackageName [
	"The same, of another package: a class of one of the kernel's stays there."
	^ Behavior primDefine: {
		#name -> aSymbol.
		#superclass -> #IdentityObject.
		#instVars -> #(#alpha #beta).
		#classVars -> { #Limit. 'var Hits'. { #Cache. #local. '7' } }.
		#category -> #'Kernel-Tests'.
		#package -> aPackageName.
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
	self assert: #(#alpha #beta) asArray equals: (class instanceVariableNames collect: [ :each | each asSymbol ]) asArray.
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
ClassDefinitionTest >> testARuleOfARunTimeClassNamesTheValues [
	"As ClassSideStateTest >> testARuleInADeclarationNamesTheValues, for a class that is defined while the image runs."
	| class answers |
	class := Behavior primDefine: {
		#name -> (self freshName: 'DeclaredRule').
		#superclass -> #IdentityObject.
		#classVars -> #('once Limit := [ Limit := 10. 20 ]' 'once Itself := [ Itself ]' 'once First := [ Second + 1 ]' 'once Second := [ 5 ]'
			'dynamic Current := 3' 'local Share := [ Current + 1 ]' 'local Own := [ Own := 4. 5 ]') }.
	answers := [ :name | [ Compiler evaluate: name for: class ] on: RecursiveInitialization do: [ :e | e return: #recursive ] ].
	#(#('Limit' 10) #('Itself' #recursive) #('First' 6) #('Share' 4) #('Own' 4)) do: [ :each |
		self assert: (each at: 2) equals: (answers value: (each at: 1)) ]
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
	class := self defineIdentityClassNamed: name package: #'Definition-Tests'.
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
	class primUpdate: { #classVars -> #('once Later') }.
	self assert: ((class class >> #initializeDeclaredBindings) sourceCode endsWith: 'Later := WriteOnce rule: nil').
	self should: [ class classVarNamed: 'Later' ] raise: UnboundBinding.
	self deny: (class classVarIsBound: 'Later').
	class classVarNamed: 'Later' put: #first.
	self assert: (class classVarIsBound: 'Later').
	self assert: #first equals: (class classVarNamed: 'Later').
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
ClassDefinitionTest >> testTheRegeneratedMethodFindsRoomAtEverySizeOfTheClassSide [
	"C.4, section 28.3 (slice WS-M1; ADR-039): the generated method an update adds goes into the
	class side's method dictionary as an installed method does, into larger arrays where the
	dictionary has no room — at each size from no class-side method to twelve, past every load that
	fills 4, 8 and 16 slots —, and every method the class side had is still found and answers."
	0 to: 12 do: [ :count | | class |
		class := Behavior primDefine: {
			#name -> (self freshName: ('M1Update' , count printString) asSymbol).
			#superclass -> #IdentityObject. #classVars -> #(#Limit) }.
		1 to: count do: [ :i |
			class class
				addSelector: ('own' , i printString) asSymbol
				withMethod: (self compile: 'own' , i printString , ' ^ ' , i printString in: class class) ].
		class primUpdate: { #classVars -> #('dynamic Mode := #off') }.
		self assert: count + 1 equals: class class selectors size.
		self assert: (class class includesSelector: #initializeDeclaredBindings).
		1 to: count do: [ :i |
			self assert: i equals: (class perform: ('own' , i printString) asSymbol) ] ]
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

{ #category : #'support - manager' }
ClassDefinitionTest >> scratchPackage [
	"A package defined at run time through PackageManager for one test (ADR-021 C.6), under a fresh
	name, so that every seed of a soak defines its own."
	| name |
	name := self freshName: 'C82Package'.
	PackageManager apply: (PackageDefinition name: name requires: #() comment: 'A scratch package of ClassDefinitionTest.').
	^ name
]

{ #category : #'support - manager' }
ClassDefinitionTest >> header: aName keys: aString [
	"A Tonel class header naming aName with the further keys aString (', #key : value' each)."
	^ 'Class { #name : #' , aName , aString , ' }'
]

{ #category : #'support - manager' }
ClassDefinitionTest >> save: aHeader in: aPackage methods: triples [
	"The ClassSave of a new class with the methods { side. source. category }."
	^ ClassSave package: aPackage definition: aHeader comment: 'defined by ClassDefinitionTest' newVersion: false methods: triples
]

{ #category : #'support - manager' }
ClassDefinitionTest >> version: aHeader in: aPackage methods: triples [
	"The ClassSave of a new version of the class aHeader names."
	^ ClassSave package: aPackage definition: aHeader comment: 'a new version made by ClassDefinitionTest' newVersion: true methods: triples
]

{ #category : #'support - manager' }
ClassDefinitionTest >> define: aHeader in: aPackage [
	"The class aHeader describes, defined through the manager without methods."
	^ Smalltalk at: (PackageManager apply: (self save: aHeader in: aPackage methods: #())) className
]

{ #category : #'support - manager' }
ClassDefinitionTest >> define: aHeader in: aPackage methods: methods [
	^ Smalltalk at: (PackageManager apply: (self save: aHeader in: aPackage methods: methods)) className
]

{ #category : #'support - manager' }
ClassDefinitionTest >> classify: aHeader against: aClass [
	^ PackageManager classify: (ClassDefinitionReader read: aHeader) against: aClass
]

{ #category : #'support - manager' }
ClassDefinitionTest >> refusalOf: aCodeChange [
	^ PackageManager apply: aCodeChange ifRefused: [ :refusal | refusal ]
]

{ #category : #'support - manager' }
ClassDefinitionTest >> assertReachesTheFixpoint: aClass [
	"Every method of aClass and its metaclass equals its source recompiled in the class's own scope
	(ADR-021 B.4's comparison, Recompiler compare:with:): the models PackageManager compiled before
	the class existed — against ScopeAnalyser forDefinition:superclass:meta: — are the ones the
	defined class gives."
	(Array with: aClass with: aClass class) do: [ :behavior |
		behavior selectors do: [ :selector |
			| method |
			method := behavior >> selector.
			self
				assert: (Recompiler compare: method with: (MethodCompiler modelFor: method sourceCode in: behavior)) isNil
				description: behavior name , '>>' , selector , ' differs from its recompilation' ] ]
]

{ #category : #'support - manager' }
ClassDefinitionTest >> assert: aClassification is: aKind deciding: properties [
	"The classification's kind and the properties that decide it, named (ADR-021 C.4)."
	self
		assert: (aKind == aClassification kind and: [ properties asArray = aClassification properties asArray ])
		description: 'expected ' , aKind printString , ' deciding ' , properties printString , ', got ' , aClassification printString , ': ' , aClassification text
]

{ #category : #'support - manager' }
ClassDefinitionTest >> definition: aDefinition category: aCategory instanceVariables: names [
	"aDefinition with another category and other instance variables: a kernel class's header edited."
	^ ClassDefinition
		name: aDefinition name
		superclassName: aDefinition superclassName
		kind: aDefinition kind
		type: aDefinition type
		instanceVariables: names
		classVariables: aDefinition classVariables
		classInstanceVariables: aDefinition classInstanceVariables
		category: aCategory
		comment: aDefinition comment
		fields: aDefinition fields
		equalityKey: aDefinition equalityKey
		constraints: aDefinition constraints
		domain: aDefinition domain
		escapeSchema: aDefinition escapeSchema
		exportProjection: aDefinition exportProjection
		extra: aDefinition extra
]

{ #category : #'support - classifier' }
ClassDefinitionTest class >> ownHeaderGroups [
	"How many tests share the corpus classes' own headers (testOwnHeadersOfGroup1 to 16): one test
	over all of them does not meet the 120 s of a collector-stress run (MANYTALK_GC_STRESS=17, a
	debug build), where a class costs about a second and a half; a sixteenth of the corpus does."
	^ 16
]

{ #category : #'support - classifier' }
ClassDefinitionTest >> corpusClasses [
	"The classes of the corpus, sorted by name: every class bound to its name in a package the image
	was built from (the classes the corpus legs define live in packages of their own)."
	| packages |
	packages := (Smalltalk packages collect: [ :each | each name ]) asArray.
	^ Smalltalk allClasses select: [ :class |
		(packages includes: class package) and: [ (Smalltalk at: class name asSymbol ifAbsent: [ nil ]) == class ] ]
]

{ #category : #'support - classifier' }
ClassDefinitionTest >> corpusClassesOfGroup: anInteger [
	"corpusClasses select: [ :each | (self groupOf: each) = anInteger ], computed without sorting
	every class: Smalltalk allClasses is Object withAllSubclasses sorted by name, and its stable
	sort orders the classes of one group as it orders them among all, so the group is selected from
	Object withAllSubclasses and only its classes are sorted, with allClasses' sort block. Sorting
	every class was most of each own-header test's cost, and under restricted Level 0 an attempt of
	assertOwnHeadersOfGroup: computed that sort and threw it away at its first guard (slice
	WS-C9.1). testTheOwnHeaderGroupsCoverTheCorpus compares four groups with corpusClasses'."
	| packages |
	packages := (Smalltalk packages collect: [ :each | each name ]) asArray.
	^ (Object withAllSubclasses select: [ :class |
		(self groupOf: class) = anInteger and: [
			(packages includes: class package) and: [ (Smalltalk at: class name asSymbol ifAbsent: [ nil ]) == class ] ] ])
		sorted: [ :a :b | a name <= b name ]
]

{ #category : #'support - classifier' }
ClassDefinitionTest >> groupOf: aClass [
	"The group, 1 to ownHeaderGroups, whose test classifies aClass's own header: the sum of its
	name's characters, so a class defined meanwhile moves no other class to another group."
	^ (aClass name asString inject: 0 into: [ :sum :each | sum + each asInteger ]) \\ self class ownHeaderGroups + 1
]

{ #category : #'support - classifier' }
ClassDefinitionTest >> assertOwnHeadersOfGroup: anInteger [
	"ADR-021 C.4 with B.4's headers leg: the header the browser renders for each class of the group
	(ToolSession definitionOf:, its #type read from the instance format), read back by
	ClassDefinitionReader and classified against the class, is #noChange — the classifier compares
	exactly what a header carries."
	| session failures classes |
	session := ToolSession on: nil.
	failures := OrderedCollection new.
	classes := self corpusClassesOfGroup: anInteger.
	self deny: classes isEmpty.
	classes do: [ :class |
		| outcome |
		outcome := [ PackageManager classify: (ClassDefinitionReader read: (session definitionOf: class)) against: class ]
			on: Error
			do: [ :error | error return: error class name , ': ' , error messageText asString ].
		((outcome isKindOf: Classification) and: [ outcome isNoChange ]) ifFalse: [
			failures add: class name , ' ' , outcome printString , ((outcome isKindOf: Classification) ifTrue: [ ': ' , outcome text ] ifFalse: [ '' ]) ] ].
	self assert: failures isEmpty description: failures size printString , ' own headers classified as a change, the first: ' , (failures isEmpty ifTrue: [ '' ] ifFalse: [ failures first ])
]

{ #category : #'tests - classifier' }
ClassDefinitionTest >> testTheOwnHeaderGroupsCoverTheCorpus [
	"The sixteen own-header tests together classify every class of the corpus once — each class's
	group is its own — and among the classes are byte, word and pointer-indexed layouts, immediate
	classes, the forms' fixtures, an exception with a schema, a class with a projection and the
	roots."
	| classes counts |
	classes := self corpusClasses.
	self assert: classes size > 500.
	counts := Array new: self class ownHeaderGroups.
	1 to: counts size do: [ :index | counts at: index put: 0 ].
	classes do: [ :each |
		| group |
		group := self groupOf: each.
		self assert: (group between: 1 and: self class ownHeaderGroups).
		counts at: group put: (counts at: group) + 1 ].
	self assert: classes size equals: (counts inject: 0 into: [ :sum :each | sum + each ]).
	self assert: (counts allSatisfy: [ :each | each > 0 ]).
	"Slice WS-C9.1: an own-header test's classes are corpusClasses' of its group, in order. The
	groups are sampled, four across the sixteen: one code path serves every group, and each answer
	walks every class of the image, so the sixteen would cost the suite a quarter of a second."
	(Array with: 1 with: 6 with: 11 with: self class ownHeaderGroups) do: [ :group |
		self
			assert: (self corpusClassesOfGroup: group)
			equals: (classes select: [ :each | (self groupOf: each) = group ]) ].
	{ String. Float. Array. SmallInteger. Character. ExampleGraphNode. ClassSideFormsFixture. ClassSideFormsFixtureChild. CodeChangeRefused. ProjectionBoundedFixture. Object. ValueObject. PackageManager }
		do: [ :each | self assert: (classes includes: each) description: each name , ' is no class of the corpus' ]
]

{ #category : #'tests - classifier' }
ClassDefinitionTest >> testOwnHeadersOfGroup1 [
	self assertOwnHeadersOfGroup: 1
]

{ #category : #'tests - classifier' }
ClassDefinitionTest >> testOwnHeadersOfGroup2 [
	self assertOwnHeadersOfGroup: 2
]

{ #category : #'tests - classifier' }
ClassDefinitionTest >> testOwnHeadersOfGroup3 [
	self assertOwnHeadersOfGroup: 3
]

{ #category : #'tests - classifier' }
ClassDefinitionTest >> testOwnHeadersOfGroup4 [
	self assertOwnHeadersOfGroup: 4
]

{ #category : #'tests - classifier' }
ClassDefinitionTest >> testOwnHeadersOfGroup5 [
	self assertOwnHeadersOfGroup: 5
]

{ #category : #'tests - classifier' }
ClassDefinitionTest >> testOwnHeadersOfGroup6 [
	self assertOwnHeadersOfGroup: 6
]

{ #category : #'tests - classifier' }
ClassDefinitionTest >> testOwnHeadersOfGroup7 [
	self assertOwnHeadersOfGroup: 7
]

{ #category : #'tests - classifier' }
ClassDefinitionTest >> testOwnHeadersOfGroup8 [
	self assertOwnHeadersOfGroup: 8
]

{ #category : #'tests - classifier' }
ClassDefinitionTest >> testOwnHeadersOfGroup9 [
	self assertOwnHeadersOfGroup: 9
]

{ #category : #'tests - classifier' }
ClassDefinitionTest >> testOwnHeadersOfGroup10 [
	self assertOwnHeadersOfGroup: 10
]

{ #category : #'tests - classifier' }
ClassDefinitionTest >> testOwnHeadersOfGroup11 [
	self assertOwnHeadersOfGroup: 11
]

{ #category : #'tests - classifier' }
ClassDefinitionTest >> testOwnHeadersOfGroup12 [
	self assertOwnHeadersOfGroup: 12
]

{ #category : #'tests - classifier' }
ClassDefinitionTest >> testOwnHeadersOfGroup13 [
	self assertOwnHeadersOfGroup: 13
]

{ #category : #'tests - classifier' }
ClassDefinitionTest >> testOwnHeadersOfGroup14 [
	self assertOwnHeadersOfGroup: 14
]

{ #category : #'tests - classifier' }
ClassDefinitionTest >> testOwnHeadersOfGroup15 [
	self assertOwnHeadersOfGroup: 15
]

{ #category : #'tests - classifier' }
ClassDefinitionTest >> testOwnHeadersOfGroup16 [
	self assertOwnHeadersOfGroup: 16
]

{ #category : #'tests - classifier' }
ClassDefinitionTest >> testTheClassifiersOrdinaryRows [
	"ADR-021 C.4's ordinary rows, each named: the comment, the category, the package when the new
	one's #temporaries and #classVariables policies equal the old one's (every package defined at
	run time is #immutable; policyChangeFrom:to: decides the row), a class variable added with its
	form; an unchanged header is #noChange, local N := nil being local N; a dry run changes
	nothing."
	| package other name keys class epoch |
	package := self scratchPackage.
	other := self scratchPackage.
	name := self freshName: 'C82Ordinary'.
	keys := ', #superclass : #IdentityObject, #instVars : [ ''alpha'' ], #classVars : [ ''Limit'', ''local Spare'' ]'.
	class := self define: (self header: name keys: keys , ', #category : ''C82''') in: package.
	epoch := RuntimeDiagnostics codeModificationEpoch.
	self assert: (self classify: (self header: name keys: keys , ', #category : ''C82''') against: class) is: #noChange deciding: #().
	self assert: (self classify: (self header: name keys: ', #superclass : #IdentityObject, #instVars : [ ''alpha'' ], #classVars : [ ''Limit'', ''local Spare := nil'' ], #category : ''C82''') against: class) is: #noChange deciding: #().
	self assert: (self classify: (self header: name keys: keys , ', #category : ''C82-Other''') against: class) is: #ordinary deciding: #(#category).
	self assert: (self classify: '"a comment of its own" ' , (self header: name keys: keys , ', #category : ''C82''') against: class) is: #ordinary deciding: #(#comment).
	self assert: (self classify: (self header: name keys: keys , ', #category : ''C82'', #package : #' , other) against: class) is: #ordinary deciding: #(#package).
	self assert: (PackageManager classify: (ClassDefinitionReader read: (self header: name keys: keys , ', #category : ''C82''')) package: other against: class) is: #ordinary deciding: #(#package).
	self assert: (self classify: (self header: name keys: ', #superclass : #IdentityObject, #instVars : [ ''alpha'' ], #classVars : [ ''Limit'', ''local Spare'', ''var Hits'', ''dynamic Mode := #off'' ], #category : ''C82''') against: class) is: #ordinary deciding: #(#classVariables).
	self assert: (self classify: (self header: name keys: keys , ', #category : ''C82-Other''') against: class) newVersionPossible.
	self assert: #ordinary equals: (PackageManager
		policyChangeFrom: (Package name: #A requires: #() temporaries: #immutable classVariables: #immutable comment: nil)
		to: (Package name: #B requires: #() temporaries: #immutable classVariables: #immutable comment: nil)).
	self assert: #descriptorChanging equals: (PackageManager
		policyChangeFrom: (Package name: #A requires: #() temporaries: #immutable classVariables: #immutable comment: nil)
		to: (Package name: #B requires: #() temporaries: #classic classVariables: #immutable comment: nil)).
	self assert: #descriptorChanging equals: (PackageManager
		policyChangeFrom: nil
		to: (Package name: #B requires: #() temporaries: #immutable classVariables: #classic comment: nil)).
	self assert: epoch equals: RuntimeDiagnostics codeModificationEpoch
]

{ #category : #'tests - classifier' }
ClassDefinitionTest >> testTheClassifiersDescriptorChangingRows [
	"ADR-021 C.4's descriptor-changing rows, each named: a class variable removed, its form or its rule changed; a class-side instance
	variable added (a departure: the class object's layout cannot grow in place); the superclass;
	the type; the kind; a value class's fields, equality key and constraints; an exception's escape
	schema (§19.11.12); the export projection (ADR-016 §3) — a new version possible for each."
	| package base name rest class plain point pointRest failureName failure failureRest projected |
	package := self scratchPackage.
	base := self define: (self header: (self freshName: 'C82Base') keys: ', #superclass : #IdentityObject') in: package.
	name := self freshName: 'C82Changing'.
	rest := ', #classVars : [ ''Limit'', ''local Cache := [ 3 ]'' ], #classInstVars : [ ''count'' ]'.
	class := self define: (self header: name keys: ', #superclass : #IdentityObject, #instVars : [ ''alpha'', ''beta'' ]' , rest) in: package.
	#( '''local Cache := [ 3 ]''' '''var Limit'', ''local Cache := [ 3 ]''' '''Limit'', ''local Cache := [ 4 ]''' '''Limit'', ''dynamic Cache := 3''' ) do: [ :cvars |
		self assert: (self classify: (self header: name keys: ', #superclass : #IdentityObject, #instVars : [ ''alpha'', ''beta'' ], #classVars : [ ' , cvars , ' ], #classInstVars : [ ''count'' ]') against: class) is: #descriptorChanging deciding: #(#classVariables) ].
	self assert: (self classify: (self header: name keys: ', #superclass : #IdentityObject, #instVars : [ ''alpha'', ''beta'' ], #classVars : [ ''Limit'', ''local Cache := [ 3 ]'' ], #classInstVars : [ ''count'', ''extra'' ]') against: class) is: #descriptorChanging deciding: #(#classInstanceVariables).
	self assert: (self classify: (self header: name keys: ', #superclass : #' , base name , ', #instVars : [ ''alpha'', ''beta'' ]' , rest) against: class) is: #descriptorChanging deciding: #(#superclass).
	self assert: (self classify: (self header: name keys: ', #superclass : #IdentityObject, #instVars : [ ''alpha'', ''beta'' ]' , rest) against: class) newVersionPossible.
	plain := self define: (self header: (self freshName: 'C82Plain') keys: ', #superclass : #IdentityObject') in: package.
	self assert: (self classify: (self header: plain name keys: ', #superclass : #IdentityObject, #type : #variableByte') against: plain) is: #descriptorChanging deciding: #(#type).
	self assert: (self classify: (self header: plain name keys: ', #superclass : #IdentityObject, #type : #variable') against: plain) is: #noChange deciding: #().
	self assert: ((self classify: (self header: plain name keys: ', #superclass : #IdentityObject, #kind : #value, #fields : [ #v ]') against: plain) includes: #kind).
	pointRest := ', #superclass : #ValueObject, #kind : #value'.
	point := self define: (self header: (self freshName: 'C82Point') keys: pointRest , ', #fields : [ #x, #y ]') in: package.
	self assert: (self classify: (self header: point name keys: pointRest , ', #fields : [ #x, #y, #z ], #equalityKey : [ #x, #y ]') against: point) is: #descriptorChanging deciding: #(#fields).
	self assert: (self classify: (self header: point name keys: pointRest , ', #fields : [ #x, #y ], #equalityKey : [ #x ]') against: point) is: #descriptorChanging deciding: #(#equalityKey).
	self assert: (self classify: (self header: point name keys: pointRest , ', #fields : [ #x, #y ], #constraints : { #x : #number }') against: point) is: #descriptorChanging deciding: #(#constraints).
	failureName := self freshName: 'C82Failure'.
	failureRest := ', #superclass : #Error, #instVars : [ ''code'' ], #escapeSchema : { #tag : #' , failureName , ', #delivery : #typed, #fields : { #messageText : #immutableText, #code : '.
	failure := self define: (self header: failureName keys: failureRest , '#completedValue }, #omitting : { #signalContext : nil } }') in: package.
	self assert: (self classify: (self header: failure name keys: failureRest , '#completedValue }, #omitting : { #signalContext : nil } }') against: failure) is: #noChange deciding: #().
	self assert: (self classify: (self header: failure name keys: failureRest , '#immutableText }, #omitting : { #signalContext : nil } }') against: failure) is: #descriptorChanging deciding: #(#escapeSchema).
	projected := self define: (self header: (self freshName: 'C82Projected') keys: ', #superclass : #IdentityObject, #instVars : [ ''label'' ], #exportProjection : { #fields : { #label : #immutableText } }') in: package.
	self assert: (self classify: (self header: projected name keys: ', #superclass : #IdentityObject, #instVars : [ ''label'' ], #exportProjection : { #fields : { #label : #immutableText }, #limits : { #depth : 4 } }') against: projected) is: #descriptorChanging deciding: #(#exportProjection)
]

{ #category : #'tests - classifier' }
ClassDefinitionTest >> testTheClassifiersRefusedRows [
	"ADR-021 C.4's refused rows, each named: Object as the superclass (§1, F.7), a rename, #domain
	(§1.8), a package the image has no record of, and a class of the kernel's packages beyond its
	comment and category — whose category stays an ordinary change, though no new version of it
	is made —; no new version is possible for a refused header, and nothing changes."
	| package name keys class kernel epoch |
	package := self scratchPackage.
	name := self freshName: 'C82Refused'.
	keys := ', #instVars : [ ''alpha'' ]'.
	class := self define: (self header: name keys: ', #superclass : #IdentityObject' , keys) in: package.
	epoch := RuntimeDiagnostics codeModificationEpoch.
	self assert: (self classify: (self header: name keys: ', #superclass : #Object' , keys) against: class) is: #refused deciding: #(#superclass).
	self assert: (self classify: (self header: (self freshName: 'C82Renamed') keys: ', #superclass : #IdentityObject' , keys) against: class) is: #refused deciding: #(#name).
	self assert: (self classify: (self header: name keys: ', #superclass : #ValueObject, #kind : #value, #domain : #numeric, #fields : [ #v ]') against: class) is: #refused deciding: #(#domain).
	self assert: (self classify: (self header: name keys: ', #superclass : #IdentityObject' , keys , ', #package : #NoSuchPackageAnywhere') against: class) is: #refused deciding: #(#package).
	self assert: (self classify: (self header: name keys: ', #superclass : #NoSuchClassAnywhere' , keys) against: class) is: #refused deciding: #(#superclass).
	self deny: (self classify: (self header: name keys: ', #superclass : #Object' , keys) against: class) newVersionPossible.
	kernel := ClassDefinitionReader read: ((ToolSession on: nil) definitionOf: OrderedCollection).
	self assert: (PackageManager classify: kernel against: OrderedCollection) is: #noChange deciding: #().
	self assert: (PackageManager classify: (self definition: kernel category: 'Kernel-Collections-Edited' instanceVariables: kernel instanceVariables) against: OrderedCollection) is: #ordinary deciding: #(#category).
	self deny: (PackageManager classify: (self definition: kernel category: 'Kernel-Collections-Edited' instanceVariables: kernel instanceVariables) against: OrderedCollection) newVersionPossible.
	self assert: (PackageManager classify: (self definition: kernel category: kernel category instanceVariables: (kernel instanceVariables copyWith: #spare)) against: OrderedCollection) is: #refused deciding: #(#instanceVariables).
	self assert: epoch equals: RuntimeDiagnostics codeModificationEpoch
]

{ #category : #'tests - definition' }
ClassDefinitionTest >> testAnIdentityClassIsDefinedThroughTheManager [
	"ADR-021 C.3 through PackageManager: the methods compiled first, primDefine:, the methods
	installed, the class-side initialize binding a constant before the seal, privateSealDefined,
	primBind last; the reply carries D.1's { name, kind, version, epoch }; the class is in its
	run-time package."
	| package name result class instance |
	package := self scratchPackage.
	name := self freshName: 'C82Identity'.
	result := PackageManager apply: (self
		save: (self header: name keys: ', #superclass : #IdentityObject, #instVars : [ ''count'' ], #classVars : [ ''Step'' ], #category : ''C82''')
		in: package
		methods: {
			{ #instance. 'count ^ count'. #accessing }.
			{ #instance. 'bump count := (count ifNil: [ 0 ]) + Step'. #updating }.
			{ #class. 'initialize Step := 2'. #'class initialization' }.
			{ #class. 'step ^ Step'. #accessing } }).
	self assert: #classDefined equals: result kind.
	self assert: name equals: result className.
	self assert: #identity equals: result classKind.
	self assert: 1 equals: result version.
	self assert: result epoch <= RuntimeDiagnostics codeModificationEpoch.
	class := Smalltalk at: name.
	self assert: class superclass == IdentityObject.
	self assert: (IdentityObject subclasses includes: class).
	self assert: package equals: class package.
	self assert: #C82 equals: class category.
	self assert: 'defined by ClassDefinitionTest' equals: class comment.
	self assert: (RuntimeDiagnostics isSealed: class).
	self assert: 2 equals: class step.
	self should: [ class classVarNamed: 'Step' put: 3 ] raise: ImmutableError.
	instance := class new.
	instance bump; bump.
	self assert: 4 equals: instance count.
	self assert: #updating equals: (class >> #bump) category.
	self assert: 'count ^ count' equals: (class >> #count) sourceCode.
	self assert: ((PackageManager classNamesInPackage: package) includes: name).
	self assert: 1 equals: (PackageManager versionOf: class).
	self deny: (PackageManager isRetired: class).
	self assert: (self classify: ((ToolSession on: nil) definitionOf: class) against: class) is: #noChange deciding: #().
	self assertReachesTheFixpoint: class
]

{ #category : #'tests - definition' }
ClassDefinitionTest >> testManyMethodsCompileInParallelBeforeTheDefinition [
	"B.5 in C.3 and C.5: from PackageManager parallelCompileThreshold methods on, a definition's
	methods — and a new version's recompiled ones — are compiled by the callbacks of one plain
	parallelCollect: in the manager's turn before anything is defined, each against the class that
	does not exist yet; the models install into the class primDefine: makes."
	| package name count methods class |
	package := self scratchPackage.
	name := self freshName: 'C82Many'.
	count := PackageManager parallelCompileThreshold + 4.
	methods := (1 to: count) collect: [ :index |
		{ #instance. 'm' , index printString , ' ^ base + ' , index printString. #numbers } ].
	PackageManager apply: (self
		save: (self header: name keys: ', #superclass : #IdentityObject, #instVars : [ ''base'' ]')
		in: package
		methods: (methods copyWith: { #instance. 'base: anInteger base := anInteger'. #accessing })).
	class := Smalltalk at: name.
	self assert: count + 1 equals: class selectors size.
	self assert: 10 + count equals: ((class new base: 10; yourself) perform: ('m' , count printString) asSymbol).
	self assertReachesTheFixpoint: class.
	self assert: #classVersioned equals: (PackageManager apply: (self
		version: (self header: name keys: ', #superclass : #IdentityObject, #instVars : [ ''offset'', ''base'' ]')
		in: package
		methods: #())) kind.
	self assert: 10 + count equals: (((Smalltalk at: name) new base: 10; yourself) perform: ('m' , count printString) asSymbol).
	self assert: 'm1 ^ base + 1' equals: ((Smalltalk at: name) >> #m1) sourceCode.
	self assertReachesTheFixpoint: (Smalltalk at: name)
]

{ #category : #'tests - definition' }
ClassDefinitionTest >> testAValueClassIsDefinedThroughTheManager [
	"C.3's value branch through the manager: fields, an equality key, a factory over basicNew and
	complete, a fresh descriptor; a protected selector among the methods is refused before
	anything is defined (ProtectedSemanticsError, §28.3, §1.7.4)."
	| package name result class p q refused refusedName |
	package := self scratchPackage.
	name := self freshName: 'C82Value'.
	result := PackageManager apply: (self
		save: (self header: name keys: ', #superclass : #ValueObject, #kind : #value, #fields : [ #x, #y ], #equalityKey : [ #x ]')
		in: package
		methods: {
			{ #instance. 'x ^ x'. #accessing }.
			{ #instance. 'setX: anX y: aY x := anX. y := aY'. #private }.
			{ #class. 'x: anX y: aY ^ self basicNew setX: anX y: aY; complete'. #'instance creation' } }).
	self assert: #classDefined equals: result kind.
	self assert: #value equals: result classKind.
	class := Smalltalk at: name.
	self assert: class isValueClass.
	self assert: #(#x #y) asArray equals: (class valueDescriptor fieldNames collect: [ :each | each asSymbol ]) asArray.
	p := class x: 1 y: 2.
	q := class x: 1 y: 3.
	self assert: p isValue.
	self assert: p = q.
	self assert: p hash equals: q hash.
	self assert: 1 equals: p x.
	refusedName := self freshName: 'C82Protected'.
	refused := self refusalOf: (self
		save: (self header: refusedName keys: ', #superclass : #ValueObject, #kind : #value, #fields : [ #x ]')
		in: package
		methods: { { #instance. '= other ^ true'. #comparing } }).
	self assert: #refused equals: refused tag.
	self assert: #ProtectedSemanticsError equals: refused reason.
	self assert: #(#=) asArray equals: refused properties.
	self deny: (Smalltalk includesKey: refusedName)
]

{ #category : #'support - manager' }
ClassDefinitionTest >> valueHeader: aName under: aClass keys: aString [
	"The header of a value class named aName under aClass, with the further keys aString."
	^ self header: aName keys: ', #superclass : #' , aClass name asString , ', #kind : #value' , aString
]

{ #category : #'support - manager' }
ClassDefinitionTest >> defineValueClass: aPrefix under: aClass keys: aString in: aPackage [
	"A value class with a fresh name under aClass, defined through the manager."
	^ self define: (self valueHeader: (self freshName: aPrefix) under: aClass keys: aString) in: aPackage
]

{ #category : #'tests - definition' }
ClassDefinitionTest >> testAValueClassInheritsRepresentationFields [
	"§1.7.1 through the manager: a header without #equalityKey gives the key every representation
	field, the inherited ones first — under a class that adds no field, too —, and an explicit key
	may name inherited fields and leave one out. An inherited field keeps its constraint (§1.9.2)."
	| package top middle low other keyed empty |
	package := self scratchPackage.
	top := self defineValueClass: 'VkTop' under: ValueObject keys: ', #fields : [ #x ], #constraints : { #x : #number }' in: package.
	middle := self defineValueClass: 'VkMiddle' under: top keys: '' in: package.
	low := self defineValueClass: 'VkLow' under: middle keys: ', #fields : [ #y ]' in: package.
	other := self defineValueClass: 'VkOther' under: middle keys: ', #fields : [ #y ], #equalityKey : [ #x ]' in: package.
	keyed := self defineValueClass: 'VkKeyed' under: low keys: ', #fields : [ #z ], #equalityKey : [ #z, #x ]' in: package.
	empty := self defineValueClass: 'VkEmpty' under: top keys: ', #equalityKey : [ ]' in: package.
	self
		assert: { #(#x) asArray. #(#x) asArray. #(#x #y) asArray. #(#x) asArray. #(#z #x) asArray. #() asArray }
		equals: ({ top. middle. low. other. keyed. empty } collect: [ :each | each valueDescriptor equalityKeyNames asArray ]).
	self assert: #(#x #y #z) asArray equals: keyed valueDescriptor fieldNames asArray.
	self deny: (middle fromFields: #(1)) = (middle fromFields: #(2)).
	self deny: (low fromFields: #(1 5)) = (low fromFields: #(2 5)).
	self deny: (low fromFields: #(1 5)) hash = (low fromFields: #(2 5)) hash.
	self assert: (low fromFields: #(1 5)) = (low fromFields: #(1 5)).
	self assert: (other fromFields: #(1 5)) = (other fromFields: #(1 6)).
	self assert: (keyed fromFields: #(1 5 9)) = (keyed fromFields: #(1 6 9)).
	self deny: (keyed fromFields: #(1 5 9)) = (keyed fromFields: #(2 5 9)).
	self should: [ low fromFields: #(#one 5) ] raise: ValueConstructionError.
	self should: [ keyed fromFields: #(#one 5 9) ] raise: ValueConstructionError
]

{ #category : #'tests - definition' }
ClassDefinitionTest >> testTheHeaderOfAValueClassThatInheritsFieldsReadsBack [
	"The header the browser shows (ToolSession definitionOf:) has the fields the class declares, their
	constraints, and a key only where it is not the default of §1.7.1; it reads back as the class it
	shows (ADR-021 C.4). A default written out is the default, and a field added to a class with the
	default key joins the key."
	| package session top middle low other keyed empty text |
	package := self scratchPackage.
	session := ToolSession on: nil.
	top := self defineValueClass: 'VkTop' under: ValueObject keys: ', #fields : [ #x ], #constraints : { #x : #number }' in: package.
	middle := self defineValueClass: 'VkMiddle' under: top keys: '' in: package.
	low := self defineValueClass: 'VkLow' under: middle keys: ', #fields : [ #y ]' in: package.
	other := self defineValueClass: 'VkOther' under: middle keys: ', #fields : [ #y ], #equalityKey : [ #x ]' in: package.
	keyed := self defineValueClass: 'VkKeyed' under: low keys: ', #fields : [ #z ], #equalityKey : [ #z, #x ]' in: package.
	empty := self defineValueClass: 'VkEmpty' under: top keys: ', #equalityKey : [ ]' in: package.
	{
		{ top. true. false. true }.
		{ middle. false. false. false }.
		{ low. true. false. false }.
		{ other. true. true. false }.
		{ keyed. true. true. false }.
		{ empty. false. true. false } } do: [ :each |
			| header |
			header := session definitionOf: (each at: 1).
			self assert: (header includesSubstring: '#fields : ') equals: (each at: 2).
			self assert: (header includesSubstring: '#equalityKey : ') equals: (each at: 3).
			self assert: (header includesSubstring: '#constraints : ') equals: (each at: 4).
			self assert: (self classify: header against: (each at: 1)) is: #noChange deciding: #() ].
	text := session definitionOf: keyed.
	self assert: (text includesSubstring: '#fields : [ #z ]').
	self assert: (text includesSubstring: '#equalityKey : [ #z, #x ]').
	self assert: (self classify: (self valueHeader: low name under: middle keys: ', #fields : [ #y ], #equalityKey : [ #x, #y ]') against: low) is: #noChange deciding: #().
	self assert: (self classify: (self valueHeader: other name under: middle keys: ', #fields : [ #y ]') against: other) is: #descriptorChanging deciding: #(#equalityKey).
	self assert: (self classify: (self valueHeader: other name under: low keys: ', #fields : [ #w ]') against: other) is: #descriptorChanging deciding: #(#superclass #fields #equalityKey).
	self assert: #classVersioned equals: (PackageManager apply: (self version: (self valueHeader: other name under: middle keys: ', #fields : [ #y, #w ]') in: package methods: #())) kind.
	self assert: #(#x #y #w) asArray equals: (Smalltalk at: other name asSymbol) valueDescriptor equalityKeyNames asArray.
	self should: [ (Smalltalk at: other name asSymbol) fromFields: #(#one 5 9) ] raise: ValueConstructionError
]

{ #category : #'tests - definition' }
ClassDefinitionTest >> testAnEqualityKeyEntryThatNamesNoFieldIsRefused [
	"§1.7.1: key entries must identify declared fields. An entry that names neither a field of the
	header nor an inherited one is refused before anything is defined, by the manager for a new
	class and against an existing one, and by the primitive. Under a superclass that no class is
	bound to no field is known, and the superclass alone is what is refused."
	| package top name text refusal var header |
	package := self scratchPackage.
	top := self defineValueClass: 'VkTop' under: ValueObject keys: ', #fields : [ #x ]' in: package.
	name := self freshName: 'VkUnknown'.
	text := '#equalityKey entry #w is not a declared field of ' , name , ', its own or inherited'.
	header := self valueHeader: name under: top keys: ', #fields : [ #y ], #equalityKey : [ #x, #w ]'.
	refusal := self refusalOf: (self save: header in: package methods: #()).
	self assert: { #refused. text. #(#equalityKey) asArray } equals: { refusal tag. refusal text. refusal properties asArray }.
	self deny: (Smalltalk includesKey: name).
	self
		should: [ Behavior primDefine: { #name -> name. #superclass -> top. #kind -> #value. #fields -> #(#y). #equalityKey -> #(#x #w) } ]
		raise: InvalidDeclaration.
	self define: (self valueHeader: name under: top keys: ', #fields : [ #y ]') in: package.
	self assert: (self classify: header against: (Smalltalk at: name)) is: #refused deciding: #(#equalityKey).
	self assert: ((self classify: header against: (Smalltalk at: name)) text includesSubstring: text).
	header := self header: name keys: ', #superclass : #VkNoSuchClass, #kind : #value, #fields : [ #y ], #equalityKey : [ #x ]'.
	self assert: (self classify: header against: (Smalltalk at: name)) is: #refused deciding: #(#superclass).
	self assert: 'no class named #VkNoSuchClass to be the superclass' equals: (self classify: header against: (Smalltalk at: name)) text
]

{ #category : #'tests - definition' }
ClassDefinitionTest >> testAConstraintThatAHeaderCannotGiveIsRefused [
	"§1.9.2: a constraint outside the vocabulary is rejected, by the manager for a new class and
	against an existing one, and by the primitive. The primitive refuses a constraint of an inherited
	field too, as the reader does: the field keeps the one it has."
	| package top name text header refusal defining |
	package := self scratchPackage.
	top := self defineValueClass: 'VkTop' under: ValueObject keys: ', #fields : [ #x ], #constraints : { #x : #number }' in: package.
	name := self freshName: 'VkConstrained'.
	defining := [ :fields :constraints |
		[ Behavior primDefine: { #name -> name. #superclass -> top. #kind -> #value. #fields -> fields. #constraints -> constraints } ]
			on: InvalidDeclaration
			do: [ :error | error return: error messageText ] ].
	text := '#constraints entry #y of ' , name , ' has the unsupported constraint #string (#number, #integer, #text, #value or #identity)'.
	header := self valueHeader: name under: top keys: ', #fields : [ #y ], #constraints : { #y : #string }'.
	refusal := self refusalOf: (self save: header in: package methods: #()).
	self assert: { #refused. text. #(#constraints) asArray } equals: { refusal tag. refusal text. refusal properties asArray }.
	self assert: ((defining value: #(#y) value: { #y -> #string }) includesSubstring: text).
	self assert: ((defining value: #(#y) value: { #x -> #integer }) includesSubstring: '#constraints entry #x is not a declared field').
	self deny: (Smalltalk includesKey: name).
	self define: (self valueHeader: name under: top keys: ', #fields : [ #y ]') in: package.
	self assert: { #number. nil } equals: (Smalltalk at: name) valueDescriptor constraints asArray.
	self assert: (self classify: header against: (Smalltalk at: name)) is: #refused deciding: #(#constraints).
	self assert: text equals: (self classify: header against: (Smalltalk at: name)) text
]

{ #category : #'tests - definition' }
ClassDefinitionTest >> testAnAbstractValueClassWithFieldsComesFromAFileAlone [
	"ADR-021 C.3: a running image defines no abstract value class with fields. A new one is refused,
	and the classifier says of a change that would need one that no new version is possible, and why."
	| package class name header classification var refusal |
	package := self scratchPackage.
	name := self freshName: 'VkAbstract'.
	refusal := self refusalOf: (self save: (self header: name keys: ', #superclass : #ValueObject, #kind : #abstract, #fields : [ #y ]') in: package methods: #()).
	self assert: (refusal text includesSubstring: 'an abstract value class defined at run time declares no fields').
	self deny: (Smalltalk includesKey: name).
	class := self defineValueClass: 'VkConcrete' under: ValueObject keys: ', #fields : [ #y ]' in: package.
	header := self header: class name keys: ', #superclass : #ValueObject, #kind : #abstract, #fields : [ #y ]'.
	classification := self classify: header against: class.
	self assert: classification is: #descriptorChanging deciding: #(#kind #equalityKey).
	self deny: classification newVersionPossible.
	self assert: (classification text includesSubstring: 'a running image defines no abstract value class with fields').
	refusal := self refusalOf: (self version: header in: package methods: #()).
	self assert: #refused equals: refusal tag.
	self assert: (refusal text includesSubstring: 'a running image defines no abstract value class with fields').
	self assert: (Smalltalk at: class name asSymbol) == class.
	self assert: (self classify: (self header: class name keys: ', #superclass : #ValueObject, #kind : #abstract') against: class) newVersionPossible
]

{ #category : #'tests - definition' }
ClassDefinitionTest >> testTheConstraintsOfAnAbstractValueClassAreKept [
	"§1.9.2; ADR-004: an abstract value class has no descriptor, and the image has its fields'
	constraints all the same. ConformanceQuantity, built from its file, constrains unit. Its header
	shows the constraint, so that a new comment is an ordinary change and a header without the
	constraint is not; a class defined under it at run time has the constraint, under a second
	abstract class too."
	| package quantity header without leaf abstractName under |
	package := self scratchPackage.
	quantity := Smalltalk at: #ConformanceQuantity.
	header := (ToolSession on: nil) definitionOf: quantity.
	self assert: (header includesSubstring: '#constraints : { #unit : #value }').
	self assert: (self classify: header against: quantity) is: #noChange deciding: #().
	self assert: (self classify: '"Another comment."' , header against: quantity) is: #ordinary deciding: #(#comment).
	without := header copyReplaceAll: '#constraints : { #unit : #value }' with: '#constraints : { }'.
	self assert: (self classify: without against: quantity) is: #descriptorChanging deciding: #(#constraints).
	leaf := self defineValueClass: 'VkLeaf' under: quantity keys: ', #fields : [ #size ]' in: package.
	self assert: { #value. nil } equals: leaf valueDescriptor constraints asArray.
	self should: [ leaf fromFields: { OrderedCollection new. 1 } ] raise: ValueConstructionError.
	abstractName := self freshName: 'VkMiddle'.
	PackageManager apply: (self save: (self header: abstractName keys: ', #superclass : #ConformanceCount, #kind : #abstract') in: package methods: #()).
	self assert: { #value. #number } equals: (Behavior fieldConstraintsOf: (Smalltalk at: abstractName)) asArray.
	self assert: (Smalltalk at: abstractName) valueDescriptor isNil.
	under := self defineValueClass: 'VkUnder' under: (Smalltalk at: abstractName) keys: ', #fields : [ #size ], #constraints : { #size : #integer }' in: package.
	self assert: { #value. #number. #integer } equals: under valueDescriptor constraints asArray.
	self should: [ under fromFields: { #metre. 'three'. 1 } ] raise: ValueConstructionError
]

{ #category : #'tests - definition' }
ClassDefinitionTest >> testAnAbstractValueClassIsDefinedThroughTheManager [
	"C.3's abstract branch through the manager: a value superclass, no fields, ordinary behaviour
	for its subclasses (§1.7.2), and a concrete value class defined under it."
	| package abstractName name abstract concrete |
	package := self scratchPackage.
	abstractName := self freshName: 'C82Abstract'.
	name := self freshName: 'C82Concrete'.
	self assert: #abstract equals: (PackageManager apply: (self
		save: (self header: abstractName keys: ', #superclass : #ValueObject, #kind : #abstract')
		in: package
		methods: { { #instance. 'describe ^ ''a '' , self class name'. #printing } })) classKind.
	abstract := Smalltalk at: abstractName.
	self assert: abstract isAbstract.
	PackageManager apply: (self save: (self header: name keys: ', #superclass : #' , abstractName , ', #kind : #value, #fields : [ #v ]') in: package methods: #()).
	concrete := Smalltalk at: name.
	self assert: concrete superclass == abstract.
	self assert: (abstract subclasses includes: concrete).
	self assert: 'a ' , name equals: (concrete fromFields: #(5)) describe
]

{ #category : #'tests - definition' }
ClassDefinitionTest >> testAnExceptionClassIsDefinedThroughTheManager [
	"C.3 for an exception class (F-34.3-187's declaration route): its escape schema validated and
	established with the class, signalled and handled as any exception's."
	| package name class caught |
	package := self scratchPackage.
	name := self freshName: 'C82Error'.
	PackageManager apply: (self
		save: (self header: name keys: ', #superclass : #Error, #instVars : [ ''code'' ], #escapeSchema : { #tag : #' , name , ', #delivery : #typed, #fields : { #messageText : #immutableText, #code : #completedValue }, #omitting : { #signalContext : nil } }')
		in: package
		methods: {
			{ #instance. 'code ^ code'. #accessing }.
			{ #instance. 'code: anInteger code := anInteger'. #accessing } }).
	class := Smalltalk at: name.
	self assert: (class inheritsFrom: Error).
	self assert: name equals: (ExceptionEscapeSchema for: class) tagName asSymbol.
	caught := [ class new code: 7; signal: 'boom' ] on: class do: [ :e | e return: e code ].
	self assert: 7 equals: caught
]

{ #category : #'tests - versions' }
ClassDefinitionTest >> testANewVersionOfAValueClassRetainsTheOldClassDescriptorAndValues [
	"C.5, F-34.3-186's layout-change leg: a value class whose #fields change gets a new version — a
	fresh class with a fresh descriptor and nominal domain, its methods recompiled from their
	sources, the name rebound, #classVersioned —, while the old class is retired: unbound, still
	linked, its descriptor, methods and values kept, the values with their class, domain and hash
	(§1.10, §28.6.6); no state migrates."
	| package name old oldDescriptor a b hash result new c |
	package := self scratchPackage.
	name := self freshName: 'C82Money'.
	PackageManager apply: (self
		save: (self header: name keys: ', #superclass : #ValueObject, #kind : #value, #fields : [ #amount ]')
		in: package
		methods: { { #instance. 'amount ^ amount'. #accessing } }).
	old := Smalltalk at: name.
	oldDescriptor := old valueDescriptor.
	a := old fromFields: #(5).
	b := old fromFields: #(5).
	hash := a hash.
	result := PackageManager apply: (self
		version: (self header: name keys: ', #superclass : #ValueObject, #kind : #value, #fields : [ #amount, #currency ]')
		in: package
		methods: #()).
	self assert: #classVersioned equals: result kind.
	self assert: 2 equals: result version.
	self assert: #value equals: result classKind.
	new := Smalltalk at: name.
	self deny: new == old.
	self assert: name equals: new name.
	self deny: new valueDescriptor == oldDescriptor.
	self assert: #(#amount #currency) asArray equals: (new valueDescriptor fieldNames collect: [ :each | each asSymbol ]) asArray.
	self assert: oldDescriptor == old valueDescriptor.
	self assert: #(#amount) asArray equals: (old valueDescriptor fieldNames collect: [ :each | each asSymbol ]) asArray.
	self assert: a class == old.
	self assert: a = b.
	self assert: hash equals: a hash.
	self assert: 5 equals: a amount.
	c := new fromFields: #(5 #chf).
	self assert: 5 equals: c amount.
	self deny: c = a.
	self assert: (old includesSelector: #amount).
	self assert: (PackageManager isRetired: old).
	self deny: (PackageManager isRetired: new).
	self assert: 2 equals: (PackageManager versionOf: new).
	self assert: 1 equals: (PackageManager versionOf: old).
	self assert: (ValueObject subclasses includes: old).
	self assert: (ValueObject subclasses includes: new).
	self assert: ((PackageManager classNamesInPackage: package) includes: name)
]

{ #category : #'tests - versions' }
ClassDefinitionTest >> testANewVersionOfAnExceptionClassRetainsTheOldSchema [
	"C.5 for an exception class (§19.11.12): a changed escape schema is a new version with a schema
	of its own, while the old class keeps its schema and its instances, which still signal."
	| package name schemaKeys old oldSchema new var caught |
	package := self scratchPackage.
	name := self freshName: 'C82Fault'.
	schemaKeys := ', #superclass : #Error, #instVars : [ ''code'' ], #escapeSchema : { #tag : #' , name , ', #delivery : #typed, #fields : { #messageText : #immutableText, #code : '.
	PackageManager apply: (self
		save: (self header: name keys: schemaKeys , '#completedValue }, #omitting : { #signalContext : nil } }')
		in: package
		methods: { { #instance. 'code: anObject code := anObject'. #accessing }. { #instance. 'code ^ code'. #accessing } }).
	old := Smalltalk at: name.
	oldSchema := ExceptionEscapeSchema for: old.
	self assert: #classVersioned equals: (PackageManager apply: (self
		version: (self header: name keys: schemaKeys , '#immutableText }, #omitting : { #signalContext : nil } }')
		in: package
		methods: #())) kind.
	new := Smalltalk at: name.
	self deny: new == old.
	self assert: oldSchema == (ExceptionEscapeSchema for: old).
	self deny: oldSchema == (ExceptionEscapeSchema for: new).
	self assert: #immutableText equals: (((ExceptionEscapeSchema for: new) fields detect: [ :each | (each at: 1) asSymbol == #code ]) at: 2) asSymbol.
	caught := [ old new code: 3; signal: 'old' ] on: old do: [ :e | e return: e code ].
	self assert: 3 equals: caught.
	caught := [ new new code: 'four'; signal: 'new' ] on: new do: [ :e | e return: e code ].
	self assert: 'four' equals: caught
]

{ #category : #'tests - versions' }
ClassDefinitionTest >> testANewVersionOfAClassWithSubclassesIsRefusedNamingThem [
	"C.5, the owner's decision D37 question 12: a new version of a class whose subclasses are bound
	is refused before effect — they would stay under the retired class —, the refusal naming them;
	nothing changes. The same header without newVersion reaches them (§28.3)."
	| package baseName subName base epoch refusal |
	package := self scratchPackage.
	baseName := self freshName: 'C82Parent'.
	subName := self freshName: 'C82Child'.
	base := self define: (self header: baseName keys: ', #superclass : #IdentityObject, #instVars : [ ''alpha'' ]') in: package.
	self define: (self header: subName keys: ', #superclass : #' , baseName) in: package.
	self deny: (self classify: (self header: baseName keys: ', #superclass : #IdentityObject, #instVars : [ ''alpha'', ''beta'' ]') against: base) newVersionPossible.
	self assert: { subName } equals: (self classify: (self header: baseName keys: ', #superclass : #IdentityObject, #instVars : [ ''alpha'', ''beta'' ]') against: base) subclasses asArray.
	epoch := RuntimeDiagnostics codeModificationEpoch.
	refusal := self refusalOf: (self version: (self header: baseName keys: ', #superclass : #IdentityObject, #instVars : [ ''alpha'', ''beta'' ]') in: package methods: #()).
	self assert: #refused equals: refusal tag.
	self assert: { subName } equals: refusal properties asArray.
	self assert: (refusal text includesSubstring: subName).
	self assert: refusal classification isLayoutChanging.
	self deny: refusal classification newVersionPossible.
	self assert: (Smalltalk at: baseName) == base.
	self assert: epoch equals: RuntimeDiagnostics codeModificationEpoch.
	PackageManager apply: (ClassUpdate className: baseName definition: (self header: baseName keys: ', #superclass : #IdentityObject, #instVars : [ ''alpha'', ''beta'' ]') comment: nil).
	self assert: 2 equals: (Smalltalk at: subName) instSize
]

{ #category : #'tests - versions' }
ClassDefinitionTest >> testANewVersionWhoseMethodNoLongerCompilesIsRefusedBeforeEffect [
	"C.5 (1): every method of the old class is recompiled against the new definition first; a method
	naming a removed instance variable fails the whole workflow before effect, every failure
	listed (compileFailed), and the class, its name and the epoch stay as they were. A header
	refused by the classifier (a rename here: no class bears the new name) is refused the same way."
	| package name old epoch refusal |
	package := self scratchPackage.
	name := self freshName: 'C82Pair'.
	PackageManager apply: (self
		save: (self header: name keys: ', #superclass : #IdentityObject, #instVars : [ ''left'', ''right'' ]')
		in: package
		methods: {
			{ #instance. 'sum ^ left + right'. #arithmetic }.
			{ #instance. 'right ^ right'. #accessing }.
			{ #instance. 'left ^ left'. #accessing } }).
	old := Smalltalk at: name.
	epoch := RuntimeDiagnostics codeModificationEpoch.
	refusal := self refusalOf: (self version: (self header: name keys: ', #superclass : #IdentityObject, #instVars : [ ''left'' ]') in: package methods: #()).
	self assert: #compileFailed equals: refusal tag.
	self assert: (refusal text includesSubstring: '2 method(s)').
	self assert: (refusal text includesSubstring: name , '>>sum').
	self assert: (refusal text includesSubstring: name , '>>right').
	self assert: (refusal text includesSubstring: 'right').
	self assert: (Smalltalk at: name) == old.
	self assert: epoch equals: RuntimeDiagnostics codeModificationEpoch.
	self deny: (PackageManager isRetired: old).
	"the save's own method replaces the old one, so the version compiles"
	self assert: #classVersioned equals: (PackageManager apply: (self
		version: (self header: name keys: ', #superclass : #IdentityObject, #instVars : [ ''left'' ]')
		in: package
		methods: { { #instance. 'sum ^ left'. #arithmetic }. { #instance. 'right ^ nil'. #accessing } })) kind.
	self assert: 'sum ^ left' equals: ((Smalltalk at: name) >> #sum) sourceCode
]

{ #category : #'tests - versions' }
ClassDefinitionTest >> testRefusedHeaderChangesLeaveTheClassAsItWas [
	"D.2, C.4: a ClassUpdate whose header the classifier refuses — #domain, a rename, Object as the
	superclass, a kernel class beyond its comment and category — or finds descriptor-changing is
	answered refused with its classification and properties; nothing changes. An ordinary one is
	applied in place."
	| package name keys class epoch kernel var refusal result |
	package := self scratchPackage.
	name := self freshName: 'C82Kept'.
	keys := ', #instVars : [ ''alpha'' ]'.
	class := self define: (self header: name keys: ', #superclass : #IdentityObject' , keys) in: package.
	epoch := RuntimeDiagnostics codeModificationEpoch.
	{ (', #superclass : #Object' , keys) -> #(#superclass).
	  ', #superclass : #ValueObject, #kind : #value, #domain : #numeric, #fields : [ #v ]' -> #(#domain).
	  (', #superclass : #IdentityObject' , keys , ', #package : #NoSuchPackageAnywhere') -> #(#package) } do: [ :each |
		refusal := self refusalOf: (ClassUpdate className: name definition: (self header: name keys: each key) comment: nil).
		self assert: #refused equals: refusal tag.
		self assert: each value asArray equals: refusal properties asArray.
		self assert: refusal classification isRefused ].
	refusal := self refusalOf: (ClassUpdate className: name definition: (self header: (self freshName: 'C82Other') keys: ', #superclass : #IdentityObject' , keys) comment: nil).
	self assert: #(#name) asArray equals: refusal properties asArray.
	refusal := self refusalOf: (ClassUpdate className: name definition: (self header: name keys: ', #superclass : #IdentityObject' , keys , ', #classInstVars : [ ''count'' ]') comment: nil).
	self assert: #refused equals: refusal tag.
	self assert: #(#classInstanceVariables) asArray equals: refusal properties asArray.
	self assert: refusal classification isDescriptorChanging.
	self assert: refusal classification newVersionPossible.
	kernel := (ToolSession on: nil) definitionOf: OrderedCollection.
	refusal := self refusalOf: (ClassUpdate className: #OrderedCollection definition: (kernel copyFrom: 1 to: kernel size - 1) , ', #package : #''Kernel-Objects'' }' comment: nil).
	self assert: #refused equals: refusal tag.
	self assert: #(#package) asArray equals: refusal properties asArray.
	self assert: #'Kernel-Collections' equals: OrderedCollection package.
	self assert: epoch equals: RuntimeDiagnostics codeModificationEpoch.
	self assert: (Smalltalk at: name) == class.
	self assert: #(#alpha) asArray equals: (class instanceVariableNames collect: [ :each | each asSymbol ]) asArray.
	result := PackageManager apply: (ClassUpdate className: name definition: (self header: name keys: ', #superclass : #IdentityObject' , keys , ', #category : ''C82-Kept''') comment: 'kept, its category changed').
	self assert: #classChanged equals: result kind.
	self assert: epoch < result epoch.
	self assert: (Smalltalk at: name) == class.
	self assert: #'C82-Kept' equals: class category.
	self assert: 'kept, its category changed' equals: class comment
]

{ #category : #'tests - definition' }
ClassDefinitionTest >> testADefinitionAbandonedInsideARefusingRegionTellsWhy [
	"§4.12.2: a class-side initialize that fails inside allocateDuring: with a region it sealed
	abandons its definition like any other failure: the refusal of the change carries the failure's
	own text, though the manager's handler runs under that selection, and the manager goes on."
	| package name refusal |
	package := self scratchPackage.
	name := self freshName: 'RgSealed'.
	refusal := self refusalOf: (self
		save: (self header: name keys: ', #superclass : #IdentityObject')
		in: package
		methods: { { #class.
			'initialize | region | region := OwnedRegion create. region allocateDuring: [ TransferUnit define: region. #(1 2) at: 7 ]'.
			#'class initialization' } }).
	self assert: #refused equals: refusal tag.
	self assert: #SubscriptOutOfBounds equals: refusal reason.
	self assert: (refusal text includesSubstring: 'subscript out of bounds: 7').
	self deny: (Smalltalk includesKey: name).
	self assert: #classDefined equals: (PackageManager apply: (self
		save: (self header: name keys: ', #superclass : #IdentityObject')
		in: package
		methods: { { #class. 'table ^ 3'. #accessing } })) kind
]

{ #category : #'tests - definition' }
ClassDefinitionTest >> testAnAbandonedDefinitionAnswersTheRunTimeClassSideText [
	"C.3, C.8 (the owner's decision D37 question 16, a′): a class-side initialize that stores a fresh
	identity object into a class variable is refused by ADR-011 E.3 when it runs, so the definition
	is abandoned — the name stays unbound — and refused with the violation's text and C.8's
	sentence; a definition storing shareable data succeeds."
	| package name refusal |
	package := self scratchPackage.
	name := self freshName: 'C82Owned'.
	refusal := self refusalOf: (self
		save: (self header: name keys: ', #superclass : #IdentityObject, #classVars : [ ''Table'' ]')
		in: package
		methods: { { #class. 'initialize Table := OrderedCollection new'. #'class initialization' } }).
	self assert: #refused equals: refusal tag.
	self assert: #BoundaryViolation equals: refusal reason.
	self assert: (refusal text includesSubstring: 'a class defined at run time may hold only shareable data in its class-side bindings').
	self assert: (refusal text includesSubstring: 'SharedStorage').
	self deny: (Smalltalk includesKey: name).
	self assert: #classDefined equals: (PackageManager apply: (self
		save: (self header: name keys: ', #superclass : #IdentityObject, #classVars : [ ''Table'' ]')
		in: package
		methods: { { #class. 'initialize Table := #(1 2 3)'. #'class initialization' }. { #class. 'table ^ Table'. #accessing } })) kind.
	self assert: #(1 2 3) equals: (Smalltalk at: name) table
]

{ #category : #'support - manager' }
ClassDefinitionTest >> recordsDuring: aBlock [
	"The change records published while aBlock runs, in their order, other tests' of this image among
	them."
	| queue records |
	SystemChangeNotifier flush.
	queue := SharedQueue new: 64.
	SystemChangeNotifier subscribe: queue reference.
	[ aBlock value. SystemChangeNotifier flush ] ensure: [ SystemChangeNotifier unsubscribe: queue reference ].
	records := OrderedCollection new.
	[ queue isEmpty ] whileFalse: [ records add: queue next ].
	^ records
]

{ #category : #'tests - layout' }
ClassDefinitionTest >> testNewInstanceVariablesReachTheObjectsThatExist [
	"§28.3, D274: one save adds an instance variable, a class variable and the comment and brings methods
	of both sides, one of them new. The class and the objects that exist, one of a class below it
	among them, have all of it from one advance of the epoch on: the variable holds nil, the other
	contents stay, the class keeps its version. The records: one for the class, which names the
	properties, and one for each method, which advance nothing. The selector index stays exact
	without a walk."
	| package name below class objects epoch builds var result var records methods |
	package := self scratchPackage.
	name := self freshName: 'LyAccount'.
	PackageManager apply: (self
		save: (self header: name keys: ', #superclass : #IdentityObject, #instVars : [ ''owner'' ]')
		in: package
		methods: {
			{ #instance. 'owner ^ owner'. #accessing }.
			{ #instance. 'owner: anObject owner := anObject'. #accessing }.
			{ #instance. 'text ^ owner printString'. #printing } }).
	class := Smalltalk at: name.
	below := self define: (self header: (self freshName: 'LySavings') keys: ', #superclass : #' , name) in: package.
	objects := { class new owner: 1; yourself. class new owner: 2; yourself. below new owner: 3; yourself }.
	PackageManager implementorsOf: #text.
	epoch := RuntimeDiagnostics codeModificationEpoch.
	builds := PackageManager selectorIndexBuilds.
	records := self recordsDuring: [
		result := PackageManager apply: (ClassUpdate
			className: name
			definition: (self header: name keys: ', #superclass : #IdentityObject, #instVars : [ ''owner'', ''currency'' ], #classVars : [ ''local Rate := [ 7 ]'' ]')
			comment: 'an account with a currency'
			methods: {
				{ #instance. 'currency ^ currency'. #accessing }.
				{ #instance. 'currency: aSymbol currency := aSymbol'. #accessing }.
				{ #instance. 'text ^ owner printString , currency printString'. #printing }.
				{ #class. 'rate ^ Rate'. #constants } }) ].
	self assert: { #classChanged. 1. #(#currency) asArray. 3 } equals: { result kind. result version. result variables asArray. result objects }.
	self assert: result warnings isEmpty.
	self assert: class == (Smalltalk at: name).
	self assert: epoch + 1 equals: RuntimeDiagnostics codeModificationEpoch.
	self assert: 'an account with a currency' equals: class comment.
	self assert: 7 equals: (class perform: #rate).
	self assert: #(1 2 3) asArray equals: (objects collect: [ :each | each perform: #owner ]).
	self assert: (objects allSatisfy: [ :each | (each perform: #currency) isNil ]).
	(objects at: 3) perform: #currency: with: #chf.
	self assert: '3#chf' equals: (objects at: 3) text.
	self assert: #(#owner #currency) asArray equals: (class instanceVariableNames collect: [ :each | each asSymbol ]) asArray.
	self assert: 2 equals: below instSize.
	self assertReachesTheFixpoint: class.
	self assert: { { name. #instance } } equals: ((PackageManager implementorsOf: #currency:) select: [ :each | (each at: 1) == name ]) asArray.
	self assert: builds equals: PackageManager selectorIndexBuilds.
	records := records select: [ :each | each className == name ].
	"One record, which names the methods that came along and the lists that they entered and left."
	self assert: #(#classChanged) asArray equals: (records collect: [ :each | each kind ]) asArray.
	self assert: #(#instanceVariables #classVariables #comment) asArray equals: records first properties asArray.
	self assert: 1 equals: records first advances.
	methods := records first methodsAlong collect: [ :each | each ].
	self assert: { { name. #instance. #currency. false }. { name. #instance. #currency:. false }. { name. #instance. #text. false }. { name. #class. #rate. false } } equals: (methods collect: [ :each | each asArray ]) asArray.
	self assert: ({ CodeAspect implementorsOf: #currency:. CodeAspect sendersOf: #printString. CodeAspect protocolsOf: name side: #class } allSatisfy: [ :each | records first lists includes: each ]).
	self assert: (self classify: ((ToolSession on: nil) definitionOf: class) against: class) is: #noChange deciding: #()
]

{ #category : #'tests - layout' }
ClassDefinitionTest >> testVariablesGoAndMoveAndGetOtherNames [
	"§28.3, D274: a header that takes a variable away, puts one before another and calls one something
	else reaches every object, those of a class below with variables of its own among them. Nobody guesses
	whether a variable that goes is one that comes: the refusal says what to send. The methods that use
	what goes come along, those of the class below too, or nothing happens and the refusal names them. The
	ones whose variable is only called something else get the new name into their sources by themselves."
	| package name below class lower object under update epoch var refusal var result var records |
	package := self scratchPackage.
	name := self freshName: 'LyMoves'.
	below := self freshName: 'LyMovesBelow'.
	class := self define: (self header: name keys: ', #superclass : #IdentityObject, #instVars : [ ''owner'', ''amount'', ''limit'' ]') in: package methods: {
		{ #instance. 'owner ^ owner'. nil }.
		{ #instance. 'amount ^ amount'. nil }.
		{ #instance. 'limited ^ [ :x | x min: limit ]'. nil } }.
	lower := self define: (self header: below keys: ', #superclass : #' , name , ', #instVars : [ ''rate'' ]') in: package methods: {
		{ #instance. 'interest ^ amount * rate'. nil } }.
	object := class new instVarNamed: #owner put: 'Ada'; instVarNamed: #amount put: 5; instVarNamed: #limit put: 9; yourself.
	under := lower new instVarNamed: #owner put: 'Bob'; instVarNamed: #amount put: 6; instVarNamed: #limit put: 8; instVarNamed: #rate put: 7; yourself.
	update := [ :methods :renamed |
		ClassUpdate
			className: name
			definition: (self header: name keys: ', #superclass : #IdentityObject, #instVars : [ ''currency'', ''balance'', ''owner'' ]')
			comment: nil
			methods: methods
			renamed: renamed ].
	epoch := RuntimeDiagnostics codeModificationEpoch.
	refusal := self refusalOf: (update value: #() value: nil).
	self assert: #refused equals: refusal tag.
	self assert: (refusal text includesSubstring: 'loses `amount` and `limit` and gets `currency` and `balance`') description: refusal text.
	self assert: (refusal text includesSubstring: '"renamed": {"amount": "currency"} (a ClassUpdate: renamed: { #amount -> #currency })') description: refusal text.
	self assert: { #refused. false. true } equals: { refusal classification kind. refusal classification newVersionPossible. refusal classification changes isOpen }.
	#( (#owing #balance) (#amount #total) ) do: [ :pair |
		self assert: #refused equals: (self refusalOf: (update value: #() value: { pair })) tag ].
	self assert: #refused equals: (self refusalOf: (update value: #() value: { #amount -> #balance. #limit -> #balance })) tag.
	refusal := self refusalOf: (update value: #() value: { #amount -> #balance }).
	self assert: #compileFailed equals: refusal tag.
	self assert: '1 method uses `limit`, which goes: ' , name , '>>limited. Send each of them corrected in the same save (methods: { class, side, source, category }), or save it without the variable before, or remove it' equals: refusal text.
	refusal := self refusalOf: (update value: #() value: #()).
	self assert: (refusal text beginsWith: '3 methods use `amount` and `limit`, which go: ' , name , '>>amount, ' , name , '>>limited, ' , below , '>>interest') description: refusal text.
	self assert: epoch equals: RuntimeDiagnostics codeModificationEpoch.
	self assert: { 'Ada'. 5. 9 } equals: ((1 to: 3) collect: [ :index | object instVarAt: index ]) asArray.
	"One method comes along, the others get the name: a class below may bring its methods too, a stranger not."
	#( (#OrderedCollection 'is not below') (#NoSuchClassAnywhere 'is no class') ) do: [ :pair |
		refusal := self refusalOf: (update value: { { #instance. 'limited ^ nil'. nil }. { #instance. 'more ^ 1'. nil. pair first } } value: { #amount -> #balance }).
		self assert: { #refused. #(#methods) asArray } equals: { refusal tag. refusal properties asArray }.
		self assert: (refusal text beginsWith: pair first , ' ' , pair last) description: refusal text ].
	records := self recordsDuring: [
		result := PackageManager apply: (update
			value: { { #instance. 'limited ^ nil'. nil }. { #instance. 'rate ^ rate + 0 * balance'. #rates. below }. { #class. 'label ^ 3'. nil. below } }
			value: { #amount -> #balance }) ].
	self assert: { #classChanged. #(#currency) asArray. 1 } equals: { result kind. result variables asArray. result version }.
	self assert: { { name. #instance. #amount }. { below. #instance. #interest } } equals: (result changes methods collect: [ :each | each asArray ]) asArray.
	self assert: { 'amount ^ balance'. 'interest ^ balance * rate'. 'rate ^ rate + 0 * balance'. 42. 3 } equals: {
		(class >> #amount) sourceCode. (lower >> #interest) sourceCode. (lower >> #rate) sourceCode. under interest. lower label }.
	self assert: #rates equals: (lower >> #rate) category.
	self assert: { { below. #instance } } equals: ((PackageManager implementorsOf: #interest) select: [ :each | (each at: 1) == below ]) asArray.
	self assert: { { below. #class } } equals: ((PackageManager implementorsOf: #label) select: [ :each | (each at: 1) == below ]) asArray.
	records := records select: [ :each | { name. below } includes: each className ].
	self assert: #(#classChanged) asArray equals: (records collect: [ :each | each kind ]) asArray.
	self assert: {
		{ name. #amount. true }. { below. #interest. true }. { below. #label. false }. { name. #limited. false }. { below. #rate. false } }
		equals: ((records first methodsAlong collect: [ :each | { each at: 1. each at: 3. each at: 4 } ]) asArray sorted: [ :a :b | (a at: 2) <= (b at: 2) ]) asArray.
	self assert: result objects >= 2.
	self assert: { nil. 5. 'Ada' } equals: ((1 to: 3) collect: [ :index | object instVarAt: index ]) asArray.
	self assert: { nil. 6. 'Bob'. 7 } equals: ((1 to: 4) collect: [ :index | under instVarAt: index ]) asArray.
	self assert: { 'Ada'. 5. nil. 6 } equals: { object owner. object amount. object limited. under amount }.
	"An order alone: no method changes, and nothing is asked."
	result := PackageManager apply: (ClassUpdate className: name definition: (self header: name keys: ', #superclass : #IdentityObject, #instVars : [ ''owner'', ''currency'', ''balance'' ]') comment: nil).
	self assert: { #classChanged. 0 } equals: { result kind. result variables size }.
	self assert: (result report beginsWith: 'the order of the variables has changed, every value stays') description: result report.
	self assert: { 'Ada'. 5. 'Bob'. 6 } equals: { object owner. object amount. under owner. under amount }
]

{ #category : #'tests - layout' }
ClassDefinitionTest >> testANewNameThatAMethodCannotTakeByItself [
	"D274: where the new name means something else in a method that uses the variable, the whole change is
	refused and names the method and why; with the method corrected in the same save it is made. A dry run
	counts the objects that have something in a variable that goes, before anybody has said whether it goes."
	| var classification package name class below update refusal kept epoch |
	package := self scratchPackage.
	name := self freshName: 'LyClash'.
	class := self define: (self header: name keys: ', #superclass : #IdentityObject, #instVars : [ ''ceiling'' ]') in: package methods: {
		{ #instance. 'atMost: limit ^ ceiling min: limit'. #testing } }.
	below := self define: (self header: (self freshName: 'LyClashBelow') keys: ', #superclass : #' , name) in: package methods: {
		{ #instance. 'ceiling ^ "the ceiling" ceiling'. nil } }.
	kept := { class new. below new. below new }.
	kept doWithIndex: [ :each :index | index > 1 ifTrue: [ each instVarNamed: #ceiling put: index ] ].
	update := [ :methods | ClassUpdate className: name definition: (self header: name keys: ', #superclass : #IdentityObject, #instVars : [ ''limit'' ]') comment: nil methods: methods renamed: { #ceiling -> #limit } ].
	classification := self classify: (self header: name keys: ', #superclass : #IdentityObject, #instVars : [ ''limit'' ]') against: class.
	self assert: { true. #(2) asArray. true } equals: {
		classification changes isOpen. classification changes held asArray. classification text includesSubstring: 'then `ceiling` goes with the values in it' }.
	self assert: { { name. #instance. #atMost:. #ceiling. nil }. { below name. #instance. #ceiling. #ceiling. nil } } equals: ((classification changes users collect: [ :each | each asArray ]) asArray sorted: [ :one :other | (one at: 3) <= (other at: 3) ]).
	classification := PackageManager classify: (ClassDefinitionReader read: (update value: #()) definition) package: nil renamed: #(#(#ceiling #limit)) against: class.
	self assert: { #layoutChanging. #atMost:. 'has an argument or a temporary that is called `limit`'. { { below name. #instance. #ceiling } } } equals: {
		classification kind. classification changes users first at: 3. classification changes users first at: 5. (classification changes methods collect: [ :each | each asArray ]) asArray }.
	epoch := RuntimeDiagnostics codeModificationEpoch.
	refusal := self refusalOf: (update value: #()).
	self assert: { #compileFailed. epoch } equals: { refusal tag. RuntimeDiagnostics codeModificationEpoch }.
	self assert: (refusal text beginsWith: '1 method can''t get the new name without you: ' , name , '>>atMost: has an argument or a temporary that is called `limit`. Send each') description: refusal text.
	PackageManager apply: (update value: { { #instance. 'atMost: aNumber ^ limit min: aNumber'. #testing } }).
	self assert: 'ceiling ^ "the ceiling" limit' equals: (below >> #ceiling) sourceCode.
	self assert: { 2. 3. 1 } equals: { (kept at: 2) ceiling. (kept at: 3) ceiling. (kept at: 3) atMost: 1 }
]

{ #category : #'tests - layout' }
ClassDefinitionTest >> testValuesGoOnlyAsManyAsSomebodyWasTold [
	"§28.3, D274: a ClassUpdate that says what somebody was told of the values that go is refused as soon as
	there are more, with the number of now, what to send and the Classification; with the methods to correct
	where those are missing too. Nothing has changed then. One that says nothing, a program's, isn't held up. A
	method that doesn't parse is told by how it begins."
	| package name class below kept header var refusal epoch |
	package := self scratchPackage.
	name := self freshName: 'LyTold'.
	class := self define: (self header: name keys: ', #superclass : #IdentityObject, #instVars : [ ''owner'', ''limit'', ''note'' ]') in: package methods: {
		{ #instance. 'fee ^ limit'. nil } }.
	below := self define: (self header: (self freshName: 'LyToldBelow') keys: ', #superclass : #' , name) in: package methods: #().
	kept := { class new. class new. below new }.
	kept do: [ :each | each instVarNamed: #limit put: 1 ].
	kept first instVarNamed: #note put: 1.
	header := self header: name keys: ', #superclass : #IdentityObject, #instVars : [ ''owner'' ]'.
	epoch := RuntimeDiagnostics codeModificationEpoch.
	refusal := self refusalOf: (ClassUpdate className: name definition: header comment: nil methods: { { #instance. 'fee ^ 2'. nil } } renamed: nil removed: { #limit -> 2 }).
	self assert: { #refused. #layoutChanging. #(3 1) asArray } equals: { refusal tag. refusal classification kind. refusal classification changes held asArray }.
	self assert: '3 objects have a value in `limit` and 1 object has a value in `note`, and they go with the variables. Tell the user. If they may go, send this again with "removed": {"limit": 3, "note": 1} (a ClassUpdate: removed: { #limit -> 3, #note -> 1 })' equals: refusal text.
	refusal := self refusalOf: (ClassUpdate className: name definition: header comment: nil methods: #() renamed: nil removed: #(#(#limit 3))).
	self assert: { #compileFailed. #fee. 1 } equals: { refusal tag. refusal classification changes users first at: 3. refusal classification changes users size }.
	self assert: (refusal text includesSubstring: '1 method uses `limit`, which goes: ' , name , '>>fee.') description: refusal text.
	self assert: (refusal text endsWith: '1 object has a value in `note`, and it goes with the variable. Tell the user. If it may go, send this again with "removed": {"note": 1} (a ClassUpdate: removed: { #note -> 1 })') description: refusal text.
	refusal := self refusalOf: (ClassUpdate className: name definition: header comment: nil methods: { { #instance. '
	fee ^ ('. nil }. { #instance. 'more ^ )'. nil. below name } } renamed: nil removed: nil).
	self assert: #compileFailed equals: refusal tag.
	self assert: (refusal text includesSubstring: name , '>>(the method that begins with "fee ^ (" and does not parse)') description: refusal text.
	self assert: { epoch. 3 } equals: { RuntimeDiagnostics codeModificationEpoch. class instSize }.
	self should: [ ClassUpdate className: name definition: header comment: nil methods: #() renamed: nil removed: { #limit -> nil } ] raise: InvalidArgument.
	PackageManager apply: (ClassUpdate className: name definition: header comment: nil methods: { { #instance. 'fee ^ 2'. nil } } renamed: nil removed: { #limit -> 3. #note -> 7 }).
	self assert: { 1. 2 } equals: { class instSize. kept last fee }.
	kept do: [ :each | each instVarNamed: #owner put: 1 ].
	PackageManager apply: (ClassUpdate className: name definition: (self header: name keys: ', #superclass : #IdentityObject') comment: nil).
	self assert: 0 equals: class instSize
]

{ #category : #'tests - layout' }
ClassDefinitionTest >> testALayoutChangeIsMadeWholeOrNotAtAll [
	"§28.3, D274: a method that does not compile, a selector that a class may not have and a class variable
	declared above refuse the whole save, and nothing of it is there. A header that changes no
	variable takes no methods."
	| package base name class epoch keys var refusal update |
	package := self scratchPackage.
	base := self define: (self header: (self freshName: 'LyBase') keys: ', #superclass : #IdentityObject, #classVars : [ ''Shared'' ]') in: package.
	name := self freshName: 'LyWhole'.
	keys := ', #superclass : #' , base name , ', #instVars : [ ''alpha'''.
	class := self define: (self header: name keys: keys , ' ]') in: package.
	epoch := RuntimeDiagnostics codeModificationEpoch.
	update := [ :classVariables :methods |
		self refusalOf: (ClassUpdate className: name definition: (self header: name keys: keys , ', ''beta'' ]' , classVariables) comment: 'changed' methods: methods) ].
	refusal := update value: '' value: { { #instance. 'beta ^ beta'. nil }. { #instance. 'gamma ^ gamma'. nil } }.
	self assert: #compileFailed equals: refusal tag.
	self assert: (refusal text includesSubstring: name , '>>gamma').
	refusal := update value: '' value: { { #instance. 'beta ^ beta'. nil }. { #instance. 'identityHash ^ 3'. nil } }.
	self assert: #compileFailed equals: refusal tag.
	refusal := update value: ', #classVars : [ ''Shared'' ]' value: #().
	self assert: #refused equals: refusal tag.
	self assert: (refusal text includesSubstring: 'Shared') description: refusal text.
	self assert: epoch equals: RuntimeDiagnostics codeModificationEpoch.
	self assert: #(#alpha) asArray equals: (class instanceVariableNames collect: [ :each | each asSymbol ]) asArray.
	self assert: class selectors isEmpty.
	self assert: 'defined by ClassDefinitionTest' equals: class comment.
	refusal := self refusalOf: (ClassUpdate className: name definition: (self header: name keys: keys , ' ]') comment: 'changed' methods: { { #instance. 'alpha ^ alpha'. nil } }).
	self assert: { #refused. #(#methods) asArray } equals: { refusal tag. refusal properties asArray }.
	self assert: epoch equals: RuntimeDiagnostics codeModificationEpoch.
	"Nor does the next save meet what the refused ones had made by then: here it puts a variable before the others."
	PackageManager apply: (ClassUpdate className: name definition: (self header: name keys: ', #superclass : #' , base name , ', #instVars : [ ''zero'', ''alpha'' ]') comment: nil methods: { { #instance. 'zero ^ zero'. nil } }).
	self assert: { 2. nil } equals: { class instSize. class new zero }
]

{ #category : #'tests - layout' }
ClassDefinitionTest >> testAMethodThatUsedTheNameOfANewVariableMeansTheVariable [
	"§28.3, D274: a method of the class or of one below it that uses a class variable or a global by the
	name of a new instance variable is compiled anew with the change, as it would mean the variable
	if it were saved again; the answer names it. A method that the save brings is compiled once."
	| package name below class object result texts |
	package := self scratchPackage.
	name := self freshName: 'LyRated'.
	PackageManager apply: (self
		save: (self header: name keys: ', #superclass : #IdentityObject, #classVars : [ ''Rate'' ]')
		in: package
		methods: {
			{ #class. 'initialize Rate := 7'. nil }.
			{ #class. 'rate ^ Rate'. nil }.
			{ #instance. 'rate ^ [ Rate ] value'. nil }.
			{ #instance. 'twice ^ Rate * 2'. nil } }).
	class := Smalltalk at: name.
	below := Smalltalk at: (PackageManager apply: (self
		save: (self header: (self freshName: 'LyRatedBelow') keys: ', #superclass : #' , name)
		in: package
		methods: { { #instance. 'isRated ^ Rate notNil'. nil } })) className.
	object := below new.
	self assert: { 7. 14. true } equals: { object rate. object twice. object isRated }.
	result := PackageManager apply: (ClassUpdate
		className: name
		definition: (self header: name keys: ', #superclass : #IdentityObject, #instVars : [ ''Rate'' ], #classVars : [ ''Rate'' ]')
		comment: nil
		methods: { { #instance. 'twice ^ Rate'. nil } }).
	self assert: { nil. nil. false. 7 } equals: { object rate. object twice. object isRated. class rate }.
	texts := result warnings asArray sorted.
	self assert: 2 equals: texts size.
	self assert: (texts anySatisfy: [ :each | each beginsWith: name , '>>rate used the class variable Rate' ]).
	self assert: (texts anySatisfy: [ :each | each beginsWith: below name , '>>isRated used the class variable Rate' ]).
	self assert: '[ Rate ]' equals: ((class >> #rate) sourceCode copyFrom: 8 to: 15)
]

{ #category : #'tests - layout' }
ClassDefinitionTest >> assertARateDeclared: aDeclaration initialize: aSource twice: aTwiceSource [
	"Of a class with the class variable Rate declared as aDeclaration, 7 in its class side's initialize
	aSource or by its own rule, and of one below it: whoever reads Rate reads 7; once the class has an
	instance variable Rate, each method of both instance sides means it, in a block too, and the answer
	names every one. The class sides go on with the class variable."
	| package name below object result texts |
	package := self scratchPackage.
	name := self freshName: 'LyForm'.
	PackageManager apply: (self
		save: (self header: name keys: ', #superclass : #IdentityObject, #classVars : [ ''' , aDeclaration , ''' ]')
		in: package
		methods: ((aSource isNil ifTrue: [ #() ] ifFalse: [ { { #class. aSource. nil } } ]) , {
			{ #class. 'rate ^ Rate'. nil }.
			{ #instance. 'rate ^ Rate'. nil }.
			{ #instance. 'inABlock ^ [ :x | [ Rate ] value ] value: 1'. nil } })).
	below := Smalltalk at: (PackageManager apply: (self
		save: (self header: (self freshName: 'LyFormBelow') keys: ', #superclass : #' , name)
		in: package
		methods: { { #class. 'below ^ Rate'. nil }. { #instance. aTwiceSource. nil } })) className.
	object := below new.
	self assert: { 7. 7. 14. 7. 7 } equals: { object rate. object inABlock. object twice. below rate. below below }.
	result := PackageManager apply: (ClassUpdate
		className: name
		definition: (self header: name keys: ', #superclass : #IdentityObject, #instVars : [ ''Rate'' ], #classVars : [ ''' , aDeclaration , ''' ]')
		comment: nil).
	self assert: { nil. nil. 7. 7 } equals: { object rate. object inABlock. below rate. below below }.
	self should: [ object twice ] raise: MessageNotUnderstood.
	texts := result warnings asArray sorted.
	self assert: 3 equals: texts size.
	{ name , '>>inABlock'. name , '>>rate'. below name , '>>twice' } do: [ :each |
		self assert: (texts anySatisfy: [ :text | text = (each , ' used the class variable Rate, and means the new instance variable now') ]) description: aDeclaration , ': ' , texts printString ]
]

{ #category : #'tests - layout' }
ClassDefinitionTest >> testAMethodThatUsedAPlainClassVariableMeansTheNewVariable [
	"§28.3, D274: a class variable without a keyword, sealed after its class side's initialize."
	self assertARateDeclared: 'Rate' initialize: 'initialize Rate := 7' twice: 'twice ^ Rate * 2'
]

{ #category : #'tests - layout' }
ClassDefinitionTest >> testAMethodThatUsedAVarClassVariableMeansTheNewVariable [
	"§28.3, D274, ADR-014: a class variable declared var, whose binding is never sealed; a method that
	stores into it too."
	self assertARateDeclared: 'var Rate' initialize: 'initialize Rate := 7' twice: 'twice ^ Rate * 2'.
	self assertARateDeclared: 'var Rate' initialize: 'initialize Rate := 7' twice: 'twice | old | old := Rate. Rate := old. ^ old * 2'
]

{ #category : #'tests - layout' }
ClassDefinitionTest >> testAMethodThatUsedALocalClassVariableMeansTheNewVariable [
	"§28.3, D274: a class variable declared local."
	self assertARateDeclared: 'local Rate := [ 7 ]' initialize: nil twice: 'twice ^ Rate * 2'
]

{ #category : #'tests - layout' }
ClassDefinitionTest >> testAMethodThatUsedADynamicClassVariableMeansTheNewVariable [
	"§28.3, D274: a class variable declared dynamic."
	self assertARateDeclared: 'dynamic Rate := 7' initialize: nil twice: 'twice ^ Rate * 2'
]

{ #category : #'tests - layout' }
ClassDefinitionTest >> testAMethodThatUsedAOnceClassVariableMeansTheNewVariable [
	"§28.3, D274: a class variable declared once."
	self assertARateDeclared: 'once Rate := [ 7 ]' initialize: nil twice: 'twice ^ Rate * 2'
]

{ #category : #'tests - layout' }
ClassDefinitionTest >> testAMethodThatUsedAnInheritedClassVariableMeansTheNewVariable [
	"§28.3, D274: a class variable, plain or declared var, that a class above the changed one declares.
	The methods of the class above keep it."
	#( 'Rate' 'var Rate' ) do: [ :declaration |
		| package above name object result |
		package := self scratchPackage.
		above := Smalltalk at: (PackageManager apply: (self
			save: (self header: (self freshName: 'LyAbove') keys: ', #superclass : #IdentityObject, #classVars : [ ''' , declaration , ''' ]')
			in: package
			methods: { { #class. 'initialize Rate := 7'. nil }. { #instance. 'above ^ Rate'. nil } })) className.
		name := (PackageManager apply: (self
			save: (self header: (self freshName: 'LyHeir') keys: ', #superclass : #' , above name)
			in: package
			methods: { { #instance. 'rate ^ Rate'. nil } })) className.
		object := (Smalltalk at: name) new.
		self assert: { 7. 7 } equals: { object above. object rate }.
		result := PackageManager apply: (ClassUpdate
			className: name
			definition: (self header: name keys: ', #superclass : #' , above name , ', #instVars : [ ''Rate'' ]')
			comment: nil).
		self assert: { 7. nil } equals: { object above. object rate }.
		self assert: { name , '>>rate used the class variable Rate, and means the new instance variable now' } equals: result warnings asArray ]
]

{ #category : #'tests - layout' }
ClassDefinitionTest >> testAMethodThatUsedAGlobalMeansTheNewVariable [
	"§28.3, D274: a global that is no class."
	| package global |
	package := self scratchPackage.
	global := self freshName: 'LyGlobalRate'.
	Smalltalk at: global put: 7.
	[ | class object result |
	class := Smalltalk at: (PackageManager apply: (self
		save: (self header: (self freshName: 'LyGlobal') keys: ', #superclass : #IdentityObject')
		in: package
		methods: { { #instance. 'rate ^ [ ' , global , ' ] value'. nil } })) className.
	object := class new.
	self assert: 7 equals: object rate.
	result := PackageManager apply: (ClassUpdate
		className: class name
		definition: (self header: class name keys: ', #superclass : #IdentityObject, #instVars : [ ''' , global , ''' ]')
		comment: nil).
	self assert: nil equals: object rate.
	self assert: { class name , '>>rate used the global ' , global , ', and means the new instance variable now' } equals: result warnings asArray ]
		ensure: [ Smalltalk removeKey: global ]
]

{ #category : #'tests - meanings' }
ClassDefinitionTest >> assertAGlobalShadowedBy: aDeclaration initially: aValue [
	"Of a class that uses a global on both sides, as one below it does: with a class variable of the
	global's name, declared as aDeclaration, each of these methods means the variable, which has aValue
	at first, and the answer names each. A temporary of the name is left alone."
	| package global |
	package := self scratchPackage.
	global := self freshName: 'LyShadow'.
	Smalltalk at: global put: 7.
	[ | name below object result texts epoch |
	name := self freshName: 'LyUser'.
	PackageManager apply: (self
		save: (self header: name keys: ', #superclass : #IdentityObject')
		in: package
		methods: {
			{ #instance. 'rate ^ [ ' , global , ' ] value'. #accessing }.
			{ #instance. 'mine | ' , global , ' | ' , global , ' := 3. ^ ' , global. nil }.
			{ #class. 'rate ^ ' , global. nil } }).
	below := Smalltalk at: (PackageManager apply: (self
		save: (self header: (self freshName: 'LyUserBelow') keys: ', #superclass : #' , name)
		in: package
		methods: { { #instance. 'below ^ ' , global. nil }. { #class. 'below ^ ' , global. nil } })) className.
	object := below new.
	self assert: { 7. 3. 7. 7. 7 } equals: { object rate. object mine. below rate. object below. below below }.
	epoch := { RuntimeDiagnostics codeModificationEpoch. RuntimeDiagnostics layoutEpoch }.
	result := PackageManager apply: (ClassUpdate
		className: name
		definition: (self header: name keys: ', #superclass : #IdentityObject, #classVars : [ ''' , aDeclaration , ''' ]' withName: global)
		comment: nil).
	self assert: { aValue. 3. aValue. aValue. aValue } equals: { object rate. object mine. below rate. object below. below below }.
	self assert: { #classChanged. nil. nil } equals: { result kind. result variables. result objects }.
	self assert: { (epoch at: 1) + 1. epoch at: 2 } equals: { RuntimeDiagnostics codeModificationEpoch. RuntimeDiagnostics layoutEpoch }.
	texts := { name , '>>rate'. name , ' class>>rate'. below name , '>>below'. below name , ' class>>below' } collect: [ :each |
		each , ' used the global ' , global , ', and means the new class variable now' ].
	self assert: texts asArray sorted equals: result warnings asArray sorted.
	self assert: #accessing equals: ((Smalltalk at: name) >> #rate) category ]
		ensure: [ Smalltalk removeKey: global ]
]

{ #category : #'tests - meanings' }
ClassDefinitionTest >> header: aName keys: aString withName: aSymbol [
	"header:keys: with aSymbol for each NAME of aString."
	| text rest |
	text := StringBuilder new.
	rest := aString substrings: '@'.
	rest doWithIndex: [ :each :index | index = 1 ifFalse: [ text nextPutAll: aSymbol ]. text nextPutAll: each ].
	^ self header: aName keys: text contents
]

{ #category : #'tests - meanings' }
ClassDefinitionTest >> testANewPlainClassVariableIsMeantByWhoUsedAGlobalOfItsName [
	"ADR-021 C.4: after a save the image means what its sources mean; a variable without a keyword."
	self assertAGlobalShadowedBy: '@' initially: nil
]

{ #category : #'tests - meanings' }
ClassDefinitionTest >> testANewVarClassVariableIsMeantByWhoUsedAGlobalOfItsName [
	"ADR-021 C.4: a variable declared var."
	self assertAGlobalShadowedBy: 'var @' initially: nil
]

{ #category : #'tests - meanings' }
ClassDefinitionTest >> testANewLocalClassVariableIsMeantByWhoUsedAGlobalOfItsName [
	"ADR-021 C.4, F.1: a variable declared local, whose rule gives it its value."
	self assertAGlobalShadowedBy: 'local @ := [ 5 ]' initially: 5
]

{ #category : #'tests - meanings' }
ClassDefinitionTest >> testANewDynamicClassVariableIsMeantByWhoUsedAGlobalOfItsName [
	"ADR-021 C.4, F.1: a variable declared dynamic."
	self assertAGlobalShadowedBy: 'dynamic @ := 5' initially: 5
]

{ #category : #'tests - meanings' }
ClassDefinitionTest >> testANewOnceClassVariableIsMeantByWhoUsedAGlobalOfItsName [
	"ADR-021 C.4, F.1: a variable declared once."
	self assertAGlobalShadowedBy: 'once @ := [ 5 ]' initially: 5
]

{ #category : #'tests - meanings' }
ClassDefinitionTest >> testAClassVariableHasItsNameAloneUpAndDownTheLine [
	"ADR-014, ADR-021 C.4: a header with a class variable whose name a class variable above or below has
	is refused, with the sentence that says so: no image is built from such sources."
	| package above name below other check |
	package := self scratchPackage.
	above := (self define: (self header: (self freshName: 'LyOver') keys: ', #superclass : #IdentityObject, #classVars : [ ''var Rate'' ]') in: package) name.
	name := (self define: (self header: (self freshName: 'LyMiddle') keys: ', #superclass : #' , above , ', #classInstVars : [ ''own'' ]') in: package) name.
	below := (self define: (self header: (self freshName: 'LyUnder') keys: ', #superclass : #' , name , ', #classVars : [ ''Limit'' ]') in: package) name.
	other := self header: name keys: ', #superclass : #' , above , ', #classVars : [ ''Other'' ], #classInstVars : [ ''own'' ]'.
	check := [ :declaration :sentence |
		self refusedClassVariable: declaration in: name keys: ', #superclass : #' , above , ', #classInstVars : [ ''own'' ]' text: sentence ].
	check value: 'Rate' value: name , ' has the class variable Rate already, from ' , above , ' above it'.
	check value: 'local Limit := [ 3 ]' value: 'the class ' , below , ' below ' , name , ' has a class variable Limit of its own: give the new one another name'.
	self assert: #classChanged equals: (PackageManager apply: (ClassUpdate className: name definition: other comment: nil)) kind
]

{ #category : #'tests - meanings' }
ClassDefinitionTest >> refusedClassVariable: aDeclaration in: aName keys: aString text: aSentence [
	"The class aName, whose header has the keys aString besides, gets no class variable aDeclaration: the
	dry run and the change say aSentence, and nothing changes."
	| header epoch classification refusal |
	header := self header: aName keys: aString , ', #classVars : [ ''' , aDeclaration , ''' ]'.
	epoch := RuntimeDiagnostics codeModificationEpoch.
	classification := self classify: header against: (Smalltalk at: aName).
	self assert: classification is: #refused deciding: #(#classVariables).
	self assert: aSentence equals: classification text.
	refusal := self refusalOf: (ClassUpdate className: aName definition: header comment: nil).
	self assert: { #refused. aSentence. epoch } equals: { refusal tag. refusal text. RuntimeDiagnostics codeModificationEpoch }
]

{ #category : #'tests - meanings' }
ClassDefinitionTest >> clashWith: aClassName where: aString of: aName [
	"The sentence about the class-side instance variable X of aClassName."
	^ 'the class ' , aClassName , aString , aName , ' has the class-side instance variable X (#classInstVars), and a class variable of this name does not go together with it where one of them is local, dynamic or once: give the new one another name'
]

{ #category : #'tests - meanings' }
ClassDefinitionTest >> testAClassVariableAndAClassSideInstanceVariableOfOneName [
	"§28.3, ADR-014: two classes of one line may have them where the forms go together, which is the rule
	by which an image is built from the same files. Above a class-side instance variable both or none is
	local, dynamic or once. What is taken means the same as in an image from the files: the slot on the
	class sides that have it, the class variable elsewhere."
	| forms facility |
	forms := { 'X'. 'var X'. 'local X := [ 7 ]'. 'dynamic X := 7'. 'once X := [ 7 ]' }.
	facility := [ :form | (form endsWith: 'X') not ].
	forms do: [ :variable |
		forms do: [ :slot |
			| package above below value |
			package := self scratchPackage.
			above := (self define: (self header: (self freshName: 'LyVariableAbove') keys: ', #superclass : #IdentityObject') in: package) name.
			below := Smalltalk at: (PackageManager apply: (self
				save: (self header: (self freshName: 'LySlotBelow') keys: ', #superclass : #' , above , ', #classInstVars : [ ''' , slot , ''' ]')
				in: package
				methods: (((facility value: slot) ifTrue: [ #() ] ifFalse: [ { { #class. 'initialize X := 7'. nil } } ]) , { { #class. 'slot ^ X'. nil } }))) className.
			value := (facility value: variable) ifTrue: [ 7 ] ifFalse: [ nil ].
			self assert: 7 equals: below slot.
			(facility value: variable) == (facility value: slot)
				ifTrue: [
					PackageManager apply: (ClassUpdate className: above definition: (self header: above keys: ', #superclass : #IdentityObject, #classVars : [ ''' , variable , ''' ]') comment: nil).
					PackageManager apply: (MethodSave behavior: (Smalltalk at: above) class source: 'variable ^ X' category: nil).
					PackageManager apply: (MethodSave behavior: (Smalltalk at: above) source: 'variable ^ X' category: nil).
					PackageManager apply: (MethodSave behavior: below class source: 'slot ^ X' category: nil).
					self assert: { 7. value. value } equals: { below slot. (Smalltalk at: above) variable. below new variable } ]
				ifFalse: [
					self
						refusedClassVariable: variable
						in: above
						keys: ', #superclass : #IdentityObject'
						text: (self clashWith: below name where: ' below ' of: above) ] ] ]
]

{ #category : #'tests - meanings' }
ClassDefinitionTest >> testAClassDefinedBesideAClassSideVariableOfTheSameName [
	"§28.3, ADR-014: a class defined at run time goes by the same rule as one that the image is built
	with, in both directions."
	| forms plain |
	forms := { 'X'. 'var X'. 'local X := [ 7 ]'. 'dynamic X := 7'. 'once X := [ 7 ]' }.
	plain := [ :form | form endsWith: 'X' ].
	#( #classVars #classInstVars ) do: [ :upper |
		forms do: [ :above |
			| package superclass |
			package := self scratchPackage.
			superclass := (self define: (self header: (self freshName: 'LyUpper') keys: ', #superclass : #IdentityObject, #' , upper , ' : [ ''' , above , ''' ]') in: package) name.
			forms do: [ :below |
				| save agree lower |
				lower := upper == #classVars ifTrue: [ #classInstVars ] ifFalse: [ #classVars ].
				save := self save: (self header: (self freshName: 'LyLower') keys: ', #superclass : #' , superclass , ', #' , lower , ' : [ ''' , below , ''' ]') in: package methods: #().
				agree := upper == #classVars
					ifTrue: [ (plain value: above) == (plain value: below) ]
					ifFalse: [ (plain value: above) and: [ plain value: below ] ].
				agree
					ifTrue: [ self assert: #classDefined equals: (PackageManager apply: save) kind ]
					ifFalse: [ self assert: ((self refusalOf: save) text includesSubstring: 'the two do not go together') ] ] ] ]
]

{ #category : #'tests - meanings' }
ClassDefinitionTest >> testAClassVariableBelowAClassSideInstanceVariableOfItsName [
	"§28.3, ADR-014: the other way round, where both are plain or var, and both in one class, which never
	goes."
	| forms plain package |
	forms := { 'X'. 'var X'. 'local X := [ 7 ]'. 'dynamic X := 7'. 'once X := [ 7 ]' }.
	plain := [ :form | form endsWith: 'X' ].
	package := self scratchPackage.
	forms do: [ :slot |
		| above |
		above := (self define: (self header: (self freshName: 'LySlotAbove') keys: ', #superclass : #IdentityObject, #classInstVars : [ ''' , slot , ''' ]') in: package) name.
		forms do: [ :variable |
			| below |
			below := (self define: (self header: (self freshName: 'LyVariableBelow') keys: ', #superclass : #' , above) in: package) name.
			((plain value: slot) and: [ plain value: variable ])
				ifTrue: [
					self assert: #classChanged equals: (PackageManager apply: (ClassUpdate
						className: below
						definition: (self header: below keys: ', #superclass : #' , above , ', #classVars : [ ''' , variable , ''' ]')
						comment: nil)) kind ]
				ifFalse: [
					self
						refusedClassVariable: variable
						in: below
						keys: ', #superclass : #' , above
						text: (self clashWith: above where: ' above ' of: below) ] ].
		self
			refusedClassVariable: 'X'
			in: above
			keys: ', #superclass : #IdentityObject, #classInstVars : [ ''' , slot , ''' ]'
			text: above , ' has the class-side instance variable X already (#classInstVars): give the class variable another name' ]
]

{ #category : #'tests - meanings' }
ClassDefinitionTest >> testANewClassVariableOfAValueClassIsMeantByItsMethods [
	"ADR-021 C.4: the objects of a value class have no part in the change; its methods have."
	| package global |
	package := self scratchPackage.
	global := self freshName: 'LyValueShadow'.
	Smalltalk at: global put: 7.
	[ | name class value result |
	name := self freshName: 'LyValueUser'.
	class := Smalltalk at: (PackageManager apply: (self
		save: (self header: name keys: ', #superclass : #ValueObject, #kind : #value, #fields : [ #x ]')
		in: package
		methods: { { #instance. 'rate ^ ' , global. nil }. { #class. 'x: anX ^ self basicNew setX: anX; complete'. nil }. { #instance. 'setX: anX x := anX'. nil }. { #instance. 'x ^ x'. nil } })) className.
	value := class x: 1.
	self assert: 7 equals: value rate.
	result := PackageManager apply: (ClassUpdate
		className: name
		definition: (self header: name keys: ', #superclass : #ValueObject, #kind : #value, #fields : [ #x ], #classVars : [ ''local @ := [ 5 ]'' ]' withName: global)
		comment: nil).
	self assert: { 5. 1. 1 } equals: { value rate. value x. result warnings size } ]
		ensure: [ Smalltalk removeKey: global ]
]

{ #category : #'tests - meanings' }
ClassDefinitionTest >> testANewInstanceVariableAndANewClassVariableOfOneHeader [
	"§28.3, D274: both reach the methods in one event, each on the side that sees it."
	| package name |
	package := self scratchPackage.
	name := self freshName: 'LyBoth'.
	Smalltalk at: #LyBothOne put: 7; at: #LyBothTwo put: 8.
	[ | class object result |
	class := Smalltalk at: (PackageManager apply: (self
		save: (self header: name keys: ', #superclass : #IdentityObject')
		in: package
		methods: { { #instance. 'both ^ { LyBothOne. LyBothTwo }'. nil }. { #class. 'both ^ { LyBothOne. LyBothTwo }'. nil } })) className.
	object := class new.
	result := PackageManager apply: (ClassUpdate
		className: name
		definition: (self header: name keys: ', #superclass : #IdentityObject, #instVars : [ ''LyBothOne'' ], #classVars : [ ''local LyBothTwo := [ 5 ]'' ]')
		comment: nil).
	self assert: { nil. 5. 7. 5 } equals: object both , class both.
	self assert: { #(#LyBothOne) asArray. 1. 2 } equals: { result variables asArray. result objects. result warnings size } ]
		ensure: [ Smalltalk removeKey: #LyBothOne; removeKey: #LyBothTwo ]
]

{ #category : #'tests - meanings' }
ClassDefinitionTest >> testARuleThatUsesTheNameOfANewClassVariable [
	"ADR-021 C.4, F.1: what a rule has made keeps the rule's block, which means the global. So the
	variable is no change in place, in the class and in one below it, and the sentence says why."
	| package global |
	package := self scratchPackage.
	global := self freshName: 'LyRuled'.
	Smalltalk at: global put: 7.
	[ | name below class epoch header classification refusal result |
	name := self freshName: 'LyRuler'.
	class := self define: (self header: name keys: ', #superclass : #IdentityObject, #classVars : [ ''local Cache := [ @ ]'' ]' withName: global) in: package.
	header := self header: name keys: ', #superclass : #IdentityObject, #classVars : [ ''local Cache := [ @ ]'', ''@'' ]' withName: global.
	epoch := RuntimeDiagnostics codeModificationEpoch.
	classification := self classify: header against: class.
	self assert: classification is: #descriptorChanging deciding: #(#classVariables).
	self assert: classification newVersionPossible.
	self assert: 'a rule in the header of ' , name , ' uses the global ' , global , ', and what it has made would go on with that: give the new class variable another name' equals: classification reason.
	refusal := self refusalOf: (ClassUpdate className: name definition: header comment: nil).
	self assert: { #refused. epoch } equals: { refusal tag. RuntimeDiagnostics codeModificationEpoch }.
	below := self freshName: 'LyRuledBelow'.
	self define: (self header: below keys: ', #superclass : #' , name) in: package.
	self deny: (self classify: header against: class) newVersionPossible.
	PackageManager apply: (ClassRemoval className: below).
	result := PackageManager apply: (self version: header in: package methods: { { #class. 'cache ^ Cache'. nil }. { #class. 'initialize ' , global , ' := 5'. nil } }).
	self assert: { #classVersioned. 5 } equals: { result kind. (Smalltalk at: name) cache } ]
		ensure: [ Smalltalk removeKey: global ]
]

{ #category : #'tests - meanings' }
ClassDefinitionTest >> testANewVersionNamesTheMethodsThatMeanSomethingElse [
	"ADR-021 C.5: a new version compiles every method anew. Where a class variable or an instance
	variable is left out whose name a global has, or a new variable has the name of what a method used,
	or the class goes under another whose class variable has the name, the answer names the methods:
	those of the class that don't come with the save."
	| package global other |
	package := self scratchPackage.
	global := self freshName: 'LyLeftOut'.
	other := self freshName: 'LyComesIn'.
	Smalltalk at: global put: 7; at: other put: 8.
	[ | above name version var result |
	above := (self define: (self header: (self freshName: 'LyVersionAbove') keys: ', #superclass : #IdentityObject, #classVars : [ ''local Rate := [ 6 ]'' ]') in: package) name.
	name := self freshName: 'LyVersion'.
	version := [ :keys :methods | PackageManager apply: (self version: (self header: name keys: ', #superclass : #' , above , keys withName: global) in: package methods: methods) ].
	PackageManager apply: (self
		save: (self header: name keys: ', #superclass : #IdentityObject, #instVars : [ ''gone'' ], #classVars : [ ''local @ := [ 5 ]'', ''local Rate := [ 5 ]'' ]' withName: global)
		in: package
		methods: {
			{ #instance. 'left ^ [ ' , global , ' ] value'. nil }.
			{ #instance. 'rate ^ Rate'. nil }.
			{ #instance. 'other ^ ' , other. nil }.
			{ #instance. 'again ^ ' , global. nil }.
			{ #class. 'left ^ ' , global. nil } }).
	self assert: { 5. 5. 8. 5 } equals: { (Smalltalk at: name) new left. (Smalltalk at: name) new rate. (Smalltalk at: name) new other. (Smalltalk at: name) left }.
	result := version value: ', #instVars : [ ''' , other , ''' ]' value: { { #instance. 'again ^ ' , global. nil } }.
	self assert: { 7. 6. nil. 7 } equals: { (Smalltalk at: name) new left. (Smalltalk at: name) new rate. (Smalltalk at: name) new other. (Smalltalk at: name) left }.
	self
		assert: {
			name , ' class>>left used the class variable ' , global , ', and means the global now'.
			name , '>>left used the class variable ' , global , ', and means the global now'.
			name , '>>other used the global ' , other , ', and means the instance variable now'.
			name , '>>rate used the class variable Rate, and means the class variable of ' , above , ' now' }
		equals: result warnings asArray sorted.
	result := version value: ', #instVars : [ ''' , other , ''', ''more'' ]' value: #().
	self assert: 0 equals: result warnings size.
	result := version value: '' value: #().
	self assert: { name , '>>other used the instance variable ' , other , ', and means the global now' } equals: result warnings asArray ]
		ensure: [ Smalltalk removeKey: global; removeKey: other ]
]

{ #category : #'tests - layout' }
ClassDefinitionTest >> testTheClassifierSaysWhatToWriteInstead [
	"D274, §28.3: each header whose new variables the objects that exist can't take is classified with
	a reason that says what to do, and with a new version where one is possible."
	| package name sub class below check keys failure byteClass removed |
	package := self scratchPackage.
	name := self freshName: 'LyReason'.
	keys := ', #superclass : #IdentityObject, #instVars : [ '.
	class := self define: (self header: name keys: keys , '''owner'', ''limit'' ]') in: package.
	check := [ :variables :kind :text :offered |
		| classification |
		classification := self classify: (self header: name keys: keys , variables , ' ]') against: class.
		self assert: classification is: kind deciding: #(#instanceVariables).
		self assert: offered equals: classification newVersionPossible.
		self assert: ((classification reason ifNil: [ classification text ]) includesSubstring: text) description: classification text ].
	check value: '''owner'', ''limit'', ''currency''' value: #layoutChanging value: '`currency` comes and holds nil' value: true.
	check value: '''currency'', ''owner'', ''limit''' value: #layoutChanging value: '`currency` comes and holds nil' value: true.
	check value: '''limit'', ''owner''' value: #layoutChanging value: 'the order of the variables changes, every value stays' value: true.
	check value: '''owner''' value: #layoutChanging value: '`limit` goes, and no object has a value in it' value: true.
	check value: '''owner'', ''currency''' value: #refused value: 'loses `limit` and gets `currency`, and nobody has said' value: false.
	sub := self freshName: 'LyReasonBelow'.
	below := self define: (self header: sub keys: ', #superclass : #' , name , ', #instVars : [ ''rate'' ]') in: package.
	check value: '''owner'', ''limit'', ''rate''' value: #refused value: sub , ' below ' , name , ' has a variable rate' value: false.
	check value: '''owner'', ''limit'', ''currency''' value: #layoutChanging value: 'holds nil' value: false.
	self assert: (self classify: (self header: sub keys: ', #superclass : #' , name , ', #instVars : [ ''rate'', ''owner'' ]') against: below) is: #refused deciding: #(#instanceVariables).
	PackageManager apply: (ClassRemoval className: sub).
	failure := self define: (self header: (self freshName: 'LyFailure') keys: ', #superclass : #Error, #instVars : [ ''code'' ], #escapeSchema : { #tag : #LyFailure, #delivery : #typed, #fields : { #messageText : #immutableText, #code : #completedValue }, #omitting : { #signalContext : nil } }') in: package.
	removed := self classify: (self header: failure name keys: ', #superclass : #Error, #instVars : [ ''code'', ''line'' ], #escapeSchema : { #tag : #LyFailure, #delivery : #typed, #fields : { #messageText : #immutableText, #code : #completedValue }, #omitting : { #signalContext : nil } }') against: failure.
	self assert: removed is: #descriptorChanging deciding: #(#instanceVariables).
	self assert: (removed reason includesSubstring: 'name line in its #fields or #omitting too') description: removed text.
	byteClass := self define: (self header: (self freshName: 'LyBytes') keys: ', #superclass : #IdentityObject, #type : #variableByte') in: package.
	self assert: (self classify: (self header: byteClass name keys: ', #superclass : #IdentityObject, #type : #variableByte, #instVars : [ ''size'' ]') against: byteClass) is: #refused deciding: #(#instanceVariables)
]

{ #category : #'tests - layout' }
ClassDefinitionTest >> testWhatTheRuntimeRefusesIsToldByTheDryRun [
	"§28.3: the dry run asks the runtime too (Behavior class >> privateReshape: with #check), so that
	what it alone knows, here that a kind of Process is protected (§28.2), is said before the save;
	the save itself is refused the same way."
	| package name header class epoch classification refusal |
	package := self scratchPackage.
	name := self freshName: 'LyProtected'.
	class := self define: (self header: name keys: ', #superclass : #Process') in: package.
	self should: [ class basicNew ] raise: ProtectedObjectError.
	header := self header: name keys: ', #superclass : #Process, #instVars : [ ''more'' ]'.
	epoch := RuntimeDiagnostics codeModificationEpoch.
	classification := self classify: header against: class.
	self assert: classification is: #refused deciding: #(#instanceVariables).
	self deny: classification newVersionPossible.
	refusal := self refusalOf: (ClassUpdate className: name definition: header comment: nil).
	self assert: { #refused. #InvalidDeclaration. classification text } equals: { refusal tag. refusal reason. refusal text }.
	self assert: epoch equals: RuntimeDiagnostics codeModificationEpoch
]

{ #category : #'tests - layout' }
ClassDefinitionTest >> testTheObjectsOfARemoteClassKeepTheirVariables [
	"D274: a subclass of RemoteObject gets no new variable in place, and no new version is offered: other
	nodes and homes know its objects as they are. The reason is the text that the nearest class up the line
	declares in a pragma of its class side, read and never run; a pragma without a text counts as none.
	Whoever asks for a new version gets one, with a warning."
	| package name class header reason advised result |
	package := self scratchPackage.
	name := self freshName: 'LyCrate'.
	class := self define: (self header: name keys: ', #superclass : #RemoteObject') in: package.
	header := [ :aName :aSuperclassName | self header: aName keys: ', #superclass : #' , aSuperclassName , ', #instVars : [ ''label'' ]' ].
	reason := [ :aClass | | classification |
		classification := self classify: (header value: aClass name value: aClass superclass name) against: aClass.
		self assert: classification is: #descriptorChanging deciding: #(#instanceVariables).
		self deny: classification newVersionPossible.
		classification reason ].
	self assert: ((reason value: class) beginsWith: 'the objects of ' , name , ' may be known to other nodes').
	advised := self define: (self header: (self freshName: 'LyAdvised') keys: ', #superclass : #' , name) in: package.
	PackageManager apply: (MethodSave behavior: class class source: 'layoutAdvice <layoutAdvice: ''stay as they are: ask the keeper''> ^ self error: ''run''' category: nil).
	self assert: 'the objects of ' , advised name , ' stay as they are: ask the keeper' equals: (reason value: advised).
	PackageManager apply: (MethodSave behavior: advised class source: 'layoutAdvice <layoutAdvice: 7> ^ self error: ''run''' category: nil).
	self assert: 'the objects of ' , advised name , ' stay as they are: ask the keeper' equals: (reason value: advised).
	self assert: #refused equals: (self refusalOf: (ClassUpdate className: advised name definition: (header value: advised name value: name) comment: nil)) tag.
	result := PackageManager apply: (self version: (header value: advised name value: name) in: package methods: #()).
	self assert: { #classVersioned. 2 } equals: { result kind. result version }.
	self assert: (result warnings first includesSubstring: 'A home looks its classes up by name once').
	self deny: (self classify: (self header: name keys: ', #superclass : #RemoteObject, #category : ''Other''') against: class) isDescriptorChanging
]
