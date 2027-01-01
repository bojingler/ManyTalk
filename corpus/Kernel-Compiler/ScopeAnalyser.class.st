"I am the class context of a Behavior for the compiler (ADR-021 B.1), the mirror of
mt_compiler::scope's ClassContext and GlobalScope as mt_boot::live::class_context builds them
from an image: the instance variables of the receiver in layout order — the whole superclass
chain, root first (Behavior >> allInstanceVariableNames, read since slice WS-K44 without a
message to the class: Behavior withAllSuperclassesOf:, instanceVariableNamesOf:,
classVariableNamesOf:, classSideDeclarationsOf:), prefixed for a class-like receiver (a
metaclass, or a class whose chain holds Behavior, Class or Metaclass) with the sixteen runtime
slots of a class object (classObjectSlotNames, mt_boot::CLASS_OBJECT_SLOT_NAMES: names no source
can spell, which give the declared variables their indices) —, the class variables visible to a
method with their declaring classes (the instance side's chain, the class itself first, so a
subclass's variable shadows a superclass's), the globals of Smalltalk and the special names self,
super, thisContext, nil, true and false, which the code generator resolves in that order: a
temporary, an instance variable, a class variable, a global, else `undeclared variable x`. The
class context of a metaclass is the class side: className is the instance side's name,
methodClassName #'Foo class'. Since slice WS-K43 the names of the class and of its chain are read
through Behavior nameOf:, the names they were defined under, so that a class whose class side
overrides name compiles for itself, as the assembling primitive checks.

Every class-side name carries its form (ADR-021 F.1; slice WS-B6.3), read from the declarations
record of its declaring class (Class >> classSideDeclarations, the metaclass's { name. form } pairs)
as live::class_context reads it: a class variable's form — #constant without an entry, #var,
#local, #dynamic or #once (formOfClassVariable:) — and, on the class side, the form of each
class-side instance variable a class of the chain declares local, dynamic or once (slotForms,
ClassContext::slot_forms); classSideFormOf: answers a name's form as ClassContext::class_side_form
does, the class variable first. CodeGenerator desugars a name whose form holds a facility (local,
dynamic, once) into the facility's value and value: sends, as mt_compiler::codegen does. The
temporaries policy of a class is its package's #temporaries (ADR-012 §6), read from the Package
record Smalltalk packages carries (temporariesPolicyOfPackage:, WS-B7.1's records), #immutable
without one; the corpus has no #classic package. receiverKind answers what self is for BoundaryRules (ReceiverKind::of_chain):
#shareable for a class side, a value or a class, #owned below IdentityObject, #unknown for a root.
primitiveEffectOf: answers the primitive table's effect category of a named primitive
(GlobalScope::primitive_effect: PrimitiveModel registeredEffectOf:, the registry of the running VM).

named:instanceVariables:classVariables:meta: builds a class context no Behavior of the image backs —
the mirror of ClassContext::new with a GlobalNames or PermissiveGlobals scope, for the tests that
reproduce the Rust compiler's own fixtures (the golden methods, the manifest and boundary cases):
the instance variables exactly as given, the class variables declared by the class itself as
constants (addClassVariable:declaredBy: adds a superclass's, addClassVariable:declaredBy:form: one
with a form, declareSlot:form: gives a class-side instance variable a form), the globals of
Smalltalk unless globals:
names them or bePermissive makes every capitalised name one, no primitive known until
declarePrimitive:effect:, and the receiver kind given by receiverKind: (#unknown by default).
forDefinition:superclass:meta: builds the context of a class that does not exist yet (slice
WS-C8.2): the class a ClassDefinition describes under a superclass of the image — the chain read
as for: reads it, the definition's names and forms as the class's own, the VM's primitive table
and Smalltalk's globals —, so that PackageManager compiles every method of a class definition or
a new version before anything is defined (ADR-021 C.3, C.5), and the models assemble into the
class Behavior primDefine: then makes. Pure reads of protected metadata (ADR-009 P8)."
Class {
	#name : #ScopeAnalyser,
	#superclass : #IdentityObject,
	#instVars : [ 'behavior', 'className', 'isMeta', 'instanceVariables', 'classVariables', 'classVariableForms', 'slotForms', 'globals', 'primitives', 'declaredReceiverKind' ],
	#category : 'Kernel-Compiler'
}

{ #category : #'instance creation' }
ScopeAnalyser class >> for: aBehavior [
	"The class context of a class or metaclass object."
	^ self new setBehavior: aBehavior
]

{ #category : #'instance creation' }
ScopeAnalyser class >> for: aBehavior changing: aClass to: aDefinition [
	"The class context aBehavior will have once the variables of aClass, itself or a class above it, are
	those of aDefinition, which adds instance and class variables to it (§28.3, D274): PackageManager
	compiles methods for the class as it is after a change before it makes the change."
	^ self new setBehavior: aBehavior changing: aClass to: aDefinition
]

{ #category : #'instance creation' }
ScopeAnalyser class >> forDefinition: aClassDefinition superclass: aClass meta: aBoolean [
	"The class context of the class aClassDefinition describes under aClass — its instance side, or
	its class side when aBoolean — before that class exists (ADR-021 C.3, C.5; slice WS-C8.2): what
	for: answers for the class Behavior primDefine: makes from the definition, so that
	PackageManager compiles a new class's methods, and recompiles a new version's, before anything
	is defined. The superclass chain's names and forms are read from the image as for: reads them,
	the definition's own — its instance variables or fields, its class variables and class-side
	instance variables with their forms — are the class's; the primitive table is the VM's registry
	and the globals are Smalltalk's, as for a Behavior; receiverKind answers what the class's self
	would be."
	^ self new setDefinition: aClassDefinition superclass: aClass meta: aBoolean
]

{ #category : #'instance creation' }
ScopeAnalyser class >> named: aClassName instanceVariables: instanceVariableNames classVariables: classVariableNames meta: aBoolean [
	"A class context no Behavior backs (ClassContext::new): the instance variables exactly as
	given — no runtime slots are added for a class side —, the class variables declared by the
	class itself, Smalltalk's globals, no primitive known."
	^ self new setName: aClassName instanceVariables: instanceVariableNames classVariables: classVariableNames meta: aBoolean
]

{ #category : #constants }
ScopeAnalyser class >> classObjectSlotNames [
	"The sixteen runtime slots of a class object (mt_core::layout::class_object, ADR-005), the
	instance variables a class-like receiver has before its declared ones
	(mt_boot::CLASS_OBJECT_SLOT_NAMES)."
	^ #(#'<superclass>' #'<methodDictionary>' #'<format>' #'<name>' #'<instanceVariableNames>' #'<classVariables>' #'<category>' #'<comment>' #'<thisClass>' #'<classIndex>' #'<kind>' #'<descriptor>' #'<subclasses>' #'<package>' #'<domain>' #'<exportProjection>')
]

{ #category : #constants }
ScopeAnalyser class >> classLikeNames [
	"The classes whose instance side is laid out as a class object (live::class_context)."
	^ #(#Behavior #Class #Metaclass)
]

{ #category : #constants }
ScopeAnalyser class >> forms [
	"The forms of a class-side name (ADR-014 §2; ADR-021 F.1; mt_syntax::ClassSideForm)."
	^ #(#constant #var #local #dynamic #once)
]

{ #category : #constants }
ScopeAnalyser class >> facilityForms [
	"The forms whose binding holds a facility the compiler reads with value and stores with value:
	behind the name (ClassSideForm::has_facility)."
	^ #(#local #dynamic #once)
]

{ #category : #forms }
ScopeAnalyser class >> formOf: aSymbol in: declarations [
	"The form a declarations record (Class >> classSideDeclarations) gives aSymbol: its entry's
	form when that is a marker, #constant without an entry (live::class_context's form_of:
	ClassSideForm::from_marker, unwrap_or_default)."
	declarations do: [ :pair |
		(pair at: 1) == aSymbol ifTrue: [
			^ (#(#var #local #dynamic #once) includes: (pair at: 2)) ifTrue: [ pair at: 2 ] ifFalse: [ #constant ] ] ].
	^ #constant
]

{ #category : #policies }
ScopeAnalyser class >> temporariesPolicyOf: aBehavior [
	"The #temporaries policy of the package the class was loaded from (ADR-012 §6)."
	^ self temporariesPolicyOfPackage: (Behavior packageOf: aBehavior)
]

{ #category : #policies }
ScopeAnalyser class >> temporariesPolicyOfPackage: aPackageNameOrNil [
	"The #temporaries policy of the package's record in Smalltalk packages (ADR-012 §6; ADR-021
	C.1, slice WS-B7.1's Package values), as compile_method_into_image reads it
	(ImageView::package_temporaries): #immutable for a class of no package (declared at run time)
	or a package the image has no record of."
	| record |
	aPackageNameOrNil isNil ifTrue: [ ^ #immutable ].
	record := Smalltalk packageNamed: aPackageNameOrNil asSymbol ifAbsent: [ nil ].
	record isNil ifTrue: [ ^ #immutable ].
	^ (BindingRules policies includes: record temporaries)
		ifTrue: [ record temporaries ]
		ifFalse: [ #immutable ]
]

{ #category : #initialization }
ScopeAnalyser >> setBehavior: aBehavior [
	self setBehavior: aBehavior changing: nil to: nil
]

{ #category : #initialization }
ScopeAnalyser >> setBehavior: aBehavior changing: aClassOrNil to: aDefinitionOrNil [
	"live::class_context: the instance variables of the chain root first (behind the runtime slots
	for a class-like receiver), the class variables of the instance side's chain with their
	declaring classes and forms, and on the class side the forms of the class-side instance
	variables the chain declares local, dynamic or once — every form from the declaring class's
	record. The own instance variables and class variables of aClassOrNil are aDefinitionOrNil's, those
	of every other class its own."
	| instanceSide chain names forms |
	behavior := aBehavior.
	isMeta := Behavior isMeta: aBehavior.
	instanceSide := Behavior instanceSideOf: aBehavior.
	className := (Behavior nameOf: instanceSide) asSymbol.
	chain := Behavior withAllSuperclassesOf: aBehavior.
	names := OrderedCollection new.
	(isMeta or: [ chain anySatisfy: [ :each | self class classLikeNames includes: (Behavior nameOf: each) asSymbol ] ])
		ifTrue: [ names addAll: self class classObjectSlotNames ].
	chain reverseDo: [ :each | names addAll: ((each == aClassOrNil ifTrue: [ aDefinitionOrNil slotNames ] ifFalse: [ Behavior instanceVariableNamesOf: each ]) collect: [ :name | name asSymbol ]) ].
	instanceVariables := names asArray.
	classVariables := OrderedCollection new.
	forms := OrderedCollection new.
	slotForms := Dictionary new.
	(Behavior withAllSuperclassesOf: instanceSide) do: [ :each |
		| changing declarations own |
		changing := each == aClassOrNil.
		declarations := changing ifTrue: [ aDefinitionOrNil classSideForms ] ifFalse: [ Behavior classSideDeclarationsOf: each ].
		own := changing ifTrue: [ aDefinitionOrNil classVariableNames ] ifFalse: [ Behavior classVariableNamesOf: each ].
		own do: [ :name |
			classVariables add: (BindingReference classVariable: name asSymbol of: (Behavior nameOf: each) asSymbol).
			forms add: (self class formOf: name asSymbol in: declarations) ].
		isMeta ifTrue: [
			(Behavior instanceVariableNamesOf: (Behavior classOf: each)) do: [ :name |
				| form |
				form := self class formOf: name asSymbol in: declarations.
				(self class facilityForms includes: form) ifTrue: [ slotForms at: name asSymbol put: form ] ] ] ].
	classVariables := classVariables asArray.
	classVariableForms := forms asArray
]

{ #category : #initialization }
ScopeAnalyser >> setDefinition: aDefinition superclass: aSuperclass meta: aBoolean [
	"setBehavior: for the class aDefinition describes, not yet defined: the superclass's chain read
	from the image, the definition's declarations first among the class variables and last among
	the instance variables, as the class primDefine: makes would answer them."
	| chain names forms ownForms |
	behavior := nil.
	isMeta := aBoolean.
	className := aDefinition name asSymbol.
	chain := Behavior withAllSuperclassesOf: (aBoolean ifTrue: [ Behavior classOf: aSuperclass ] ifFalse: [ aSuperclass ]).
	names := OrderedCollection new.
	(isMeta or: [ chain anySatisfy: [ :each | self class classLikeNames includes: (Behavior nameOf: each) asSymbol ] ])
		ifTrue: [ names addAll: self class classObjectSlotNames ].
	chain reverseDo: [ :each | names addAll: ((Behavior instanceVariableNamesOf: each) collect: [ :name | name asSymbol ]) ].
	names addAll: (isMeta ifTrue: [ aDefinition classInstanceVariableNames ] ifFalse: [ aDefinition slotNames ]).
	instanceVariables := names asArray.
	ownForms := aDefinition classSideForms.
	classVariables := OrderedCollection new.
	forms := OrderedCollection new.
	slotForms := Dictionary new.
	aDefinition classVariables do: [ :each |
		classVariables add: (BindingReference classVariable: each name asSymbol of: className).
		forms add: (self class formOf: each name asSymbol in: ownForms) ].
	isMeta ifTrue: [
		aDefinition classInstanceVariables do: [ :each |
			(self class facilityForms includes: each form) ifTrue: [ slotForms at: each name asSymbol put: each form ] ] ].
	(Behavior withAllSuperclassesOf: aSuperclass) do: [ :each |
		| declarations |
		declarations := Behavior classSideDeclarationsOf: each.
		(Behavior classVariableNamesOf: each) do: [ :name |
			classVariables add: (BindingReference classVariable: name asSymbol of: (Behavior nameOf: each) asSymbol).
			forms add: (self class formOf: name asSymbol in: declarations) ].
		isMeta ifTrue: [
			(Behavior instanceVariableNamesOf: (Behavior classOf: each)) do: [ :name |
				| form |
				form := self class formOf: name asSymbol in: declarations.
				(self class facilityForms includes: form) ifTrue: [ slotForms at: name asSymbol put: form ] ] ] ].
	classVariables := classVariables asArray.
	classVariableForms := forms asArray.
	declaredReceiverKind := isMeta
		ifTrue: [ #shareable ]
		ifFalse: [ self class receiverKindOfChain: (Behavior withAllSuperclassesOf: aSuperclass) ]
]

{ #category : #initialization }
ScopeAnalyser >> setName: aClassName instanceVariables: instanceVariableNames classVariables: classVariableNames meta: aBoolean [
	behavior := nil.
	isMeta := aBoolean.
	className := aClassName asSymbol.
	instanceVariables := (instanceVariableNames asArray collect: [ :each | each asSymbol ]) asReadOnlyCopy.
	classVariables := (classVariableNames asArray collect: [ :each | BindingReference classVariable: each asSymbol of: className ]) asReadOnlyCopy.
	classVariableForms := (classVariables collect: [ :each | #constant ]) asReadOnlyCopy.
	slotForms := Dictionary new.
	primitives := Dictionary new.
	declaredReceiverKind := #unknown
]

{ #category : #'synthetic contexts' }
ScopeAnalyser >> addClassVariable: aSymbol declaredBy: aClassName [
	"Another visible class variable, a constant declared by a superclass (ClassContext's
	class_variables pushed with a declaring_class); the class's own come first."
	self addClassVariable: aSymbol declaredBy: aClassName form: #constant
]

{ #category : #'synthetic contexts' }
ScopeAnalyser >> addClassVariable: aSymbol declaredBy: aClassName form: aForm [
	"Another visible class variable with its form (ClassVariable's form; ADR-021 F.1): #constant,
	#var, #local, #dynamic or #once."
	(self class forms includes: aForm) ifFalse: [ ^ self error: 'unknown class-side form ' , aForm printString ].
	classVariables := (classVariables copyWith: (BindingReference classVariable: aSymbol asSymbol of: aClassName asSymbol)) asReadOnlyCopy.
	classVariableForms := (classVariableForms copyWith: aForm) asReadOnlyCopy
]

{ #category : #'synthetic contexts' }
ScopeAnalyser >> declareSlot: aSymbol form: aForm [
	"Give a class-side instance variable of a class-side context a form (ClassContext's
	slot_forms; ADR-021 F.1): a facility form is recorded, #constant or #var leaves the slot plain."
	(self class forms includes: aForm) ifFalse: [ ^ self error: 'unknown class-side form ' , aForm printString ].
	(self class facilityForms includes: aForm)
		ifTrue: [ slotForms at: aSymbol asSymbol put: aForm ]
		ifFalse: [ slotForms removeKey: aSymbol asSymbol ifAbsent: [ nil ] ]
]

{ #category : #'synthetic contexts' }
ScopeAnalyser >> globals: aCollection [
	"Resolve globals among these names only (GlobalNames), not among Smalltalk's."
	globals := (aCollection asArray collect: [ :each | each asSymbol ]) asReadOnlyCopy
]

{ #category : #'synthetic contexts' }
ScopeAnalyser >> bePermissive [
	"Every capitalised name is a global (PermissiveGlobals)."
	globals := #permissive
]

{ #category : #'synthetic contexts' }
ScopeAnalyser >> declarePrimitive: aSymbol effect: anEffect [
	"Record a primitive's effect category (GlobalNames::declare_primitive); a context built from a
	Behavior answers the VM's registry instead."
	primitives isNil ifTrue: [ ^ self error: 'a context built from a Behavior knows the primitive table' ].
	primitives at: aSymbol asSymbol put: anEffect
]

{ #category : #'synthetic contexts' }
ScopeAnalyser >> receiverKind: aKind [
	"What self is in a method of a context no Behavior backs: #owned, #shareable or #unknown."
	declaredReceiverKind := aKind
]

{ #category : #accessing }
ScopeAnalyser >> behavior [
	^ behavior
]

{ #category : #accessing }
ScopeAnalyser >> className [
	"The instance side's name (ClassContext::class_name)."
	^ className
]

{ #category : #accessing }
ScopeAnalyser >> methodClassName [
	"#Foo, or #'Foo class' for a class side (ClassContext::method_class_name)."
	^ isMeta ifTrue: [ (className asString , ' class') asSymbol ] ifFalse: [ className ]
]

{ #category : #testing }
ScopeAnalyser >> isMeta [
	^ isMeta
]

{ #category : #accessing }
ScopeAnalyser >> instanceVariables [
	"The instance variable names in layout order, an Array of Symbols."
	^ instanceVariables
]

{ #category : #accessing }
ScopeAnalyser >> instanceVariableCount [
	^ instanceVariables size
]

{ #category : #accessing }
ScopeAnalyser >> indexOfInstanceVariable: aSymbol [
	"The 0-based slot of the instance variable, or nil."
	| index |
	index := instanceVariables indexOf: aSymbol.
	^ index = 0 ifTrue: [ nil ] ifFalse: [ index - 1 ]
]

{ #category : #accessing }
ScopeAnalyser >> classVariables [
	"The visible class variables as BindingReferences (name and declaring class), the class's
	own first."
	^ classVariables
]

{ #category : #accessing }
ScopeAnalyser >> classVariableNamed: aSymbol [
	"The BindingReference of the innermost class variable named aSymbol, or nil."
	^ classVariables detect: [ :each | each name == aSymbol ] ifNone: [ nil ]
]

{ #category : #accessing }
ScopeAnalyser >> formOfClassVariable: aSymbol [
	"The form of the innermost visible class variable named aSymbol (ADR-021 F.1; ClassVariable's
	form): #constant, #var, #local, #dynamic or #once; nil for a name that is no class variable."
	classVariables doWithIndex: [ :each :index |
		each name == aSymbol ifTrue: [ ^ classVariableForms at: index ] ].
	^ nil
]

{ #category : #accessing }
ScopeAnalyser >> slotForms [
	"The forms of the class-side instance variables declared local, dynamic or once, by name
	(ClassContext::slot_forms); empty for an instance-side context."
	^ slotForms
]

{ #category : #accessing }
ScopeAnalyser >> classSideFormOf: aSymbol [
	"The form of the class-side name aSymbol as this context sees it (ClassContext::class_side_form):
	a class variable's form; on the class side, a class-side instance variable's slot form or
	#constant; nil for a name that is neither."
	(self formOfClassVariable: aSymbol) ifNotNil: [ :form | ^ form ].
	(isMeta and: [ instanceVariables includes: aSymbol ]) ifTrue: [ ^ slotForms at: aSymbol ifAbsent: [ #constant ] ].
	^ nil
]

{ #category : #testing }
ScopeAnalyser >> isGlobal: aSymbol [
	"Whether aSymbol names a global binding (GlobalScope::is_global): one of Smalltalk's, or of
	the names a synthetic context was given, or any capitalised name for a permissive one."
	globals isNil ifTrue: [ ^ Smalltalk includesKey: aSymbol ].
	globals == #permissive ifTrue: [ ^ aSymbol isEmpty not and: [ aSymbol first isUppercase ] ].
	^ globals includes: aSymbol
]

{ #category : #accessing }
ScopeAnalyser >> primitiveEffectOf: aSymbol [
	"The effect category the primitive table records for a named primitive, or nil
	(GlobalScope::primitive_effect): the VM's registry for a context built from a Behavior, the
	declared primitives of a synthetic one."
	primitives isNil ifTrue: [ ^ PrimitiveModel registeredEffectOf: aSymbol ].
	^ primitives at: aSymbol asSymbol ifAbsent: [ nil ]
]

{ #category : #testing }
ScopeAnalyser >> isSpecialName: aSymbol [
	^ Scanner isReservedWord: aSymbol
]

{ #category : #accessing }
ScopeAnalyser >> receiverKind [
	"What self is in a method of the behavior (ReceiverKind::of_chain): #shareable for a class
	side, below ValueObject, Behavior or RemoteStandIn; #owned below IdentityObject or
	RemoteObject; #unknown for a root."
	behavior == nil ifTrue: [ ^ declaredReceiverKind ].
	isMeta ifTrue: [ ^ #shareable ].
	^ self class receiverKindOfChain: (Behavior withAllSuperclassesOf: behavior)
]

{ #category : #accessing }
ScopeAnalyser class >> receiverKindOfChain: classes [
	"What self is for instances of the first of classes, a class followed by its superclasses
	(ReceiverKind::of_chain): #shareable below ValueObject or Behavior, #owned below
	IdentityObject, #unknown for a root. Below the third root RemoteObject (ADR-T01 B.1, the
	decision T10) a resident is #owned, an identity object of its home's region, and the
	stand-ins' protocol RemoteStandIn runs on stand-ins, #shareable: a stand-in crosses every
	boundary as an ActorReference does (D.1)."
	classes do: [ :each |
		| name |
		name := (Behavior nameOf: each) asSymbol.
		(name == #ValueObject or: [ name == #Behavior or: [ name == #RemoteStandIn ] ])
			ifTrue: [ ^ #shareable ].
		(name == #IdentityObject or: [ name == #RemoteObject ]) ifTrue: [ ^ #owned ] ].
	^ #unknown
]

{ #category : #accessing }
ScopeAnalyser >> temporariesPolicy [
	"The #temporaries policy of the behavior's package; #immutable for a synthetic context."
	behavior == nil ifTrue: [ ^ #immutable ].
	^ self class temporariesPolicyOf: behavior
]

{ #category : #printing }
ScopeAnalyser >> printOn: aStream [
	aStream nextPutAll: 'a ScopeAnalyser for '; nextPutAll: self methodClassName asString
]
