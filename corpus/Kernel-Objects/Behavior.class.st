"I am the minimal protocol of a class: instance creation, the superclass chain, the method
dictionary and selector lookup (spec §28.1–28.3). Classes are runtime metadata (§4.9): their
storage is runtime-protected, so my accessors are primitives and the ordinary access barrier
rejects reflective slot access. Code modification (addSelector:withMethod:, removeSelector:) is a
synchronisation boundary that invalidates dispatch assumptions (§28.3); it is forbidden inside a
transaction, and an attempt to install =, ==, hash or identityHash on a value class, or to
change a layout that existing values depend on, is rejected with ProtectedSemanticsError before
effect. The primitive methods are privateAddSelector:withMethod: and privateRemoveSelector:,
which announce nothing; every other selector is System's extensions, which announce every change
that succeeded to SystemChangeNotifier (ADR-014 §5, ADR-017 J) — since slice WS-MV1 (ADR-035 K.2,
J.9) the primitives' own selectors primAddSelector:withMethod: and primRemoveSelector: too, so
that only the private ones, which the boot's load step, PackageManager's compound sequences and the
announcing methods send, change code without a record of their own. A class of any kind is
defined at run time by Behavior primDefine: aClassDefinition (ADR-021 C.3, C.8; slice WS-A11.1;
announced as #classDeclared since WS-MV1, Behavior privateDefine: the primitive): an Array of key -> value
pairs with the keys of the Tonel header, validated completely before effect, answering the class
unbound and unsealed — its class-side initialize stores into the fresh bindings, Class >>
privateSealDefined seals them and Class >> primBind publishes the subclasses links and the name
last, so Smalltalk allClasses lists the class only then; the class gets the boot's generated
initializeDeclaredBindings for its local, dynamic and once bindings (ADR-021 F.1), and the
facilities that method would bind (ProcessLocal, DynamicBinding, WriteOnce) are built into the
image-shared region by the primitive itself from the declarations' rules (the owner's decision
D37, question 16), so the method never runs at run time. methodDictionary and subclasses answer copies of one
published version (ADR-021 L.12): a snapshot taken while another process installs or defines is
consistent. instanceShape (slice WS-E8.4) answers the shape a header's #type gives the
instances, which PackageManager's classifier compares a header with (slice WS-C8.2). Behavior
nameOf: aClass (slice WS-K43) answers the name a class was defined under without a message to
it: the name the tools, the change records and the files go by, whatever the class's own name
answers. Since the slice's review its siblings — classOf:, isClass:, isMeta:, instanceSideOf:,
classSideOf:, packageOf:, categoryOf:, commentOf: — read the rest of a class's own state the same
way, since a class's class side may override any message sent to the class, and
methodsHoldingBindingsNamed: finds the code that holds a name's bindings."
Class {
	#name : #Behavior,
	#superclass : #IdentityObject,
	#category : 'Kernel-Objects'
}

{ #category : #'instance creation' }
Behavior >> new [
	^ self basicNew initialize
]

{ #category : #'instance creation' }
Behavior >> new: anInteger [
	^ (self basicNew: anInteger) initialize
]

{ #category : #'instance creation' }
Behavior >> basicNew [
	"Allocate an instance in the selected allocation domain (§4.12.2); for a concrete value
	class the result is construction storage until complete is sent. Fails for an abstract
	class and for a class with an indexed part."
	<primitive: #basicNew>
	^ self error: 'cannot instantiate ', self name
]

{ #category : #'instance creation' }
Behavior >> basicNew: anInteger [
	"Allocate an instance with anInteger indexed slots (nil or 0 filled)."
	<primitive: #basicNewSize>
	^ self error: 'cannot instantiate ', self name, ' with ', anInteger printString, ' indexed slots'
]

{ #category : #accessing }
Behavior >> superclass [
	<primitive: #behaviorSuperclass>
	self primitiveFailed
]

{ #category : #accessing }
Behavior >> name [
	<primitive: #behaviorName>
	self primitiveFailed
]

{ #category : #accessing }
Behavior class >> nameOf: aBehavior [
	"The name aBehavior was defined and bound under (ADR-021 C.5, C.6; §28.6.6; slice WS-K43): a
	class's name Symbol, 'Foo class' for its metaclass — what Behavior >> name answers — read
	without a message to aBehavior (the behaviorNameOf primitive), so that a class whose class
	side overrides name, which is legal, is still named by its binding's name. The tools, the
	change records and the files go by it; what an application's name answers is its own."
	<primitive: #behaviorNameOf>
	^ InvalidArgument signal: 'nameOf: takes a class or a metaclass'
]

{ #category : #accessing }
Behavior class >> classOf: anObject [
	"The class of anObject — a class's metaclass, a metaclass's Metaclass —, read without a message
	to it (the objectClassOf primitive, SystemChange class >> classOf:'s; slice WS-K43's review): a
	class's class side may override class, and the tools go by the class's own state."
	<primitive: #objectClassOf>
	self primitiveFailed
]

{ #category : #testing }
Behavior class >> isClass: anObject [
	"Whether anObject is a behavior — a class or a metaclass, what Behavior >> isClass answers true
	for —, told without a message to it (isMeta:, classOf:; slice WS-K43's review): a class side
	may override isClass."
	^ (self isMeta: anObject) or: [ self isMeta: (self classOf: anObject) ]
]

{ #category : #testing }
Behavior class >> isMeta: anObject [
	"Whether anObject is a metaclass, told without a message to it (classOf:; slice WS-K43's
	review): a class side may override isMeta."
	^ (self classOf: anObject) == Metaclass
]

{ #category : #accessing }
Behavior class >> instanceSideOf: aBehavior [
	"The class a behavior is a side of: aBehavior itself for a class, its sole instance for a
	metaclass, told without a message to a class (isMeta:; a metaclass's messages are Metaclass's,
	the kernel's; slice WS-K43's review): a class side may override instanceSide."
	^ (self isMeta: aBehavior)
		ifTrue: [ aBehavior soleInstance ]
		ifFalse: [ aBehavior ]
]

{ #category : #accessing }
Behavior class >> classSideOf: aBehavior [
	"The metaclass of the class a behavior is a side of (instanceSideOf:, classOf:; slice WS-K43's
	review): a class side may override class."
	^ self classOf: (self instanceSideOf: aBehavior)
]

{ #category : #accessing }
Behavior class >> packageOf: aBehavior [
	"The package of the class a behavior is a side of — what ClassDescription >> package answers,
	nil for a class declared at run time — read without a message to it (the behaviorPackageOf
	primitive; slice WS-K43's review): the class's files and the kernel's refusals go by it, never
	by a class-side override of package."
	^ self primPackageOf: (self instanceSideOf: aBehavior)
]

{ #category : #accessing }
Behavior class >> categoryOf: aBehavior [
	"The header's category of the class a behavior is a side of, read without a message to it (the
	behaviorCategoryOf primitive; slice WS-K43's review): what the class's file and its header say."
	^ self primCategoryOf: (self instanceSideOf: aBehavior)
]

{ #category : #accessing }
Behavior class >> commentOf: aBehavior [
	"The comment of the class a behavior is a side of, '' when none, read without a message to it
	(the behaviorCommentOf primitive; slice WS-K43's review): what the class's file says."
	^ self primCommentOf: (self instanceSideOf: aBehavior)
]

{ #category : #reflection }
Behavior class >> methodsHoldingBindingsNamed: aSymbol [
	"Every method of every class and metaclass the class table records whose literal frame, or a
	nested block's, holds a global binding of the key aSymbol — the { key. value } Array Smalltalk
	bindingAt: answers, the name's bound binding or one a removal left its value (§28.6.6) —, as a
	flat Array of behavior, selector, binding triples (the methodsHoldingBindingsNamed primitive;
	slice WS-K43's review). The walk copies no method dictionary and no frame, and sees every
	dictionary in one published version. A retired version's methods are among them, which the
	tools leave out; a class no path of the image reaches — an abandoned definition's, one not
	bound yet, unlinked from its superclass — is never answered (slice WS-K43's re-check, n5)."
	<primitive: #methodsHoldingBindingsNamed>
	^ InvalidArgument signal: 'methodsHoldingBindingsNamed: takes a Symbol'
]

{ #category : #private }
Behavior class >> primPackageOf: aClass [
	<primitive: #behaviorPackageOf>
	^ InvalidArgument signal: 'packageOf: takes a class or a metaclass'
]

{ #category : #private }
Behavior class >> primCategoryOf: aClass [
	<primitive: #behaviorCategoryOf>
	^ InvalidArgument signal: 'categoryOf: takes a class or a metaclass'
]

{ #category : #private }
Behavior class >> primCommentOf: aClass [
	<primitive: #behaviorCommentOf>
	^ InvalidArgument signal: 'commentOf: takes a class or a metaclass'
]

{ #category : #accessing }
Behavior >> instanceVariableNames [
	"The names of the named slots declared by the receiver (not its superclasses), as an
	Array of Strings."
	<primitive: #behaviorInstVarNames>
	self primitiveFailed
]

{ #category : #accessing }
Behavior >> instanceShape [
	"The shape of the receiver's instances as far as the runtime records it, a Symbol a class
	header's #type names (ADR-004; slice WS-E8.4): #immediate for the class of an immediate kind
	(SmallInteger, Character), #bytes, #words, #weak, #ephemeron (since slice WS-W2.2, ADR-023
	D.1) or #compiledMethod by the instances' format,
	and #pointers for instances of named and indexed slots alike — #normal and #variable lower to
	the one format, and nothing records which of the two a header declared. ToolSession
	definitionOf: renders it as the header's #type."
	<primitive: #behaviorInstanceShape>
	self primitiveFailed
]

{ #category : #accessing }
Behavior >> allInstanceVariableNames [
	| names |
	names := OrderedCollection new.
	self superclass ifNotNil: [ :sup | names addAll: sup allInstanceVariableNames ].
	names addAll: self instanceVariableNames.
	^ names asArray
]

{ #category : #accessing }
Behavior >> subclasses [
	"The direct subclasses, as an Array in no particular order."
	<primitive: #behaviorSubclasses>
	self primitiveFailed
]

{ #category : #accessing }
Behavior >> allSubclasses [
	| all |
	all := OrderedCollection new.
	self subclasses do: [ :each |
		all add: each.
		all addAll: each allSubclasses ].
	^ all
]

{ #category : #accessing }
Behavior >> withAllSubclasses [
	"The receiver followed by all its subclasses, as an OrderedCollection."
	| all |
	all := OrderedCollection with: self.
	all addAll: self allSubclasses.
	^ all
]

{ #category : #accessing }
Behavior >> withAllSuperclasses [
	| all var class |
	all := OrderedCollection new.
	class := self.
	[ class isNil ] whileFalse: [
		all add: class.
		class := class superclass ].
	^ all
]

{ #category : #'accessing method dictionary' }
Behavior >> methodDictionary [
	"A snapshot of the receiver's own methods as an IdentityDictionary from selector to
	CompiledMethod. Modifying the snapshot does not modify the class."
	<primitive: #behaviorMethodDictionary>
	self primitiveFailed
]

{ #category : #'accessing method dictionary' }
Behavior >> compiledMethodAt: aSymbol ifAbsent: aBlock [
	^ (self primMethodAt: aSymbol) ifNil: [ aBlock value ]
]

{ #category : #'accessing method dictionary' }
Behavior >> compiledMethodAt: aSymbol [
	^ self compiledMethodAt: aSymbol ifAbsent: [ KeyNotFound signalFor: aSymbol ]
]

{ #category : #'accessing method dictionary' }
Behavior >> >> aSymbol [
	^ self compiledMethodAt: aSymbol
]

{ #category : #'accessing method dictionary' }
Behavior >> primMethodAt: aSymbol [
	"The receiver's own CompiledMethod for aSymbol, or nil."
	<primitive: #behaviorMethodAt>
	self primitiveFailed
]

{ #category : #'accessing method dictionary' }
Behavior >> selectors [
	^ self methodDictionary keys
]

{ #category : #'accessing method dictionary' }
Behavior >> protocols [
	"The names of the protocols the receiver's own methods are filed under (their categories,
	'as yet unclassified' for a method without one), sorted, as an Array of Strings. An
	immutable read of protected metadata through the method dictionary snapshot."
	| names |
	names := Set new.
	self methodDictionary do: [ :method | names add: (self protocolOf: method) ].
	^ names sorted
]

{ #category : #'accessing method dictionary' }
Behavior >> selectorsInProtocol: aString [
	"The receiver's own selectors filed under the protocol aString ('as yet unclassified'
	selects the methods without a category), sorted, as an Array of Symbols."
	| selectors |
	selectors := OrderedCollection new.
	self methodDictionary keysAndValuesDo: [ :selector :method |
		(self protocolOf: method) = aString ifTrue: [ selectors add: selector ] ].
	^ selectors sorted
]

{ #category : #'accessing method dictionary' }
Behavior >> protocolOf: aCompiledMethod [
	"The protocol name of aCompiledMethod as a String: its category, or 'as yet unclassified'."
	^ aCompiledMethod category
		ifNil: [ 'as yet unclassified' ]
		ifNotNil: [ :category | category asString ]
]

{ #category : #'accessing method dictionary' }
Behavior >> includesSelector: aSymbol [
	^ (self primMethodAt: aSymbol) notNil
]

{ #category : #'accessing method dictionary' }
Behavior >> lookupSelector: aSymbol [
	"The method found by dispatch for aSymbol, or nil."
	| var class |
	class := self.
	[ class isNil ] whileFalse: [
		(class primMethodAt: aSymbol) ifNotNil: [ :method | ^ method ].
		class := class superclass ].
	^ nil
]

{ #category : #'accessing method dictionary' }
Behavior >> canUnderstand: aSymbol [
	^ (self lookupSelector: aSymbol) notNil
]

{ #category : #'code modification' }
Behavior >> privateAddSelector: aSymbol withMethod: aCompiledMethod [
	"Install aCompiledMethod under aSymbol (§28.3): the code-modification primitive, without the
	announcement. Rejected with InvalidArgument unless the receiver is the class aCompiledMethod
	was compiled for or a subclass of it, so that every method a receiver runs was compiled for
	an ancestor of its class and stores only into instance variables it has (§28.3: active
	storage safety; the administrator's decision D141); with ProtectedSemanticsError when aSymbol
	is a protected semantic operation of a value class; TransactionEffectError inside a
	transaction. The announcing primAddSelector:withMethod: and addSelector:withMethod: (System)
	call me and then announce the change to SystemChangeNotifier (ADR-017 J; ADR-035 K.2, slice
	WS-MV1); the boot's load step and PackageManager's class definitions, whose own record covers
	the installation, call me alone. Since the review of slice WS-MV1 (M1) the primitive installs
	only inside the build's load step or for a sender in one of those classes
	(isCodeModifyingCaller:, mt_interp's CODE_MODIFYING_CLASSES); sent by anything else, it fails
	before effect and I announce the change as primAddSelector:withMethod: does."
	<primitive: #behaviorInstallMethod>
	(Behavior isCodeModifyingCaller: thisContext sender) ifFalse: [ ^ self primAddSelector: aSymbol withMethod: aCompiledMethod ].
	^ self error: 'cannot install ', aSymbol printString, ' in ', (Behavior nameOf: self)
]

{ #category : #'code modification' }
Behavior >> privateRemoveSelector: aSymbol [
	"Remove the method installed under aSymbol (§28.3), without the announcement; KeyNotFound
	when there is none. The announcing primRemoveSelector: and removeSelector: (System) call me and
	announce the change (slice WS-MV1); sent from elsewhere outside the load step, I announce as
	primRemoveSelector: does (the review's M1, isCodeModifyingCaller:)."
	<primitive: #behaviorRemoveSelector>
	(Behavior isCodeModifyingCaller: thisContext sender) ifFalse: [ ^ self primRemoveSelector: aSymbol ].
	^ KeyNotFound signalFor: aSymbol
]

{ #category : #'code modification' }
Behavior class >> isCodeModifyingCaller: aContextOrNil [
	"Whether aContextOrNil, the sender of a private code-modification method, runs a method — a
	block's home method — of the classes whose methods may send one outside the build's load step:
	Behavior, Class, ValueClass, SystemDictionary and PackageManager, either side (ADR-035 K.2;
	slice WS-MV1, the review's M1; the primitives' own check is mt_interp's code_change_permitted,
	CODE_MODIFYING_CLASSES). A private method's body asks it when its primitive failed: for any
	other sender the primitive refused, and the body announces the change instead. It goes by the
	class's name, the primitives by identity (the kernel's classes' indices): a sender of a class
	merely named so is refused by the primitive and, passing here, ends in the body's error — the
	change refused, never made unannounced."
	| var code class |
	aContextOrNil isNil ifTrue: [ ^ false ].
	code := aContextOrNil method.
	(code isKindOf: CompiledMethod) ifFalse: [ code := [ code method ] on: Error do: [ :error | error return: nil ] ].
	(code isKindOf: CompiledMethod) ifFalse: [ ^ false ].
	class := code methodClass.
	class isNil ifTrue: [ ^ false ].
	^ self codeModifyingClassNames includes: (Behavior nameOf: class instanceSide) asSymbol
]

{ #category : #'code modification' }
Behavior class >> codeModifyingClassNames [
	"The classes whose methods may send a private code-modification method outside the load step."
	^ #(#Behavior #Class #PackageManager #SystemDictionary #ValueClass)
]

{ #category : #testing }
Behavior >> inheritsFrom: aClass [
	| var class |
	class := self superclass.
	[ class isNil ] whileFalse: [
		class == aClass ifTrue: [ ^ true ].
		class := class superclass ].
	^ false
]

{ #category : #testing }
Behavior >> includesBehavior: aClass [
	^ self == aClass or: [ self inheritsFrom: aClass ]
]

{ #category : #testing }
Behavior >> isClass [
	^ true
]

{ #category : #testing }
Behavior >> isMeta [
	^ false
]

{ #category : #testing }
Behavior >> isValueClass [
	"Whether instances belong to the value branch."
	^ self includesBehavior: ValueObject
]

{ #category : #testing }
Behavior >> isAbstract [
	"Whether the runtime refuses to instantiate the receiver (Object, the branch roots,
	abstract value classes and classes declared abstract)."
	<primitive: #behaviorIsAbstract>
	self primitiveFailed
]

{ #category : #printing }
Behavior >> printOn: aStream [
	aStream nextPutAll: self name
]

{ #category : #'class definition' }
Behavior class >> privateDefine: aClassDefinition [
	"Define a class of any kind from a whole ClassDefinition (ADR-021 C.3, C.8; spec §28.3,
	§1.7.1, §1.8, §4.9.1): an Array of key -> value Associations (or { key. value } pairs) with the
	keys of the Tonel header — #name (a Symbol; bound in Smalltalk only to a class whose new
	version this is, C.5), #superclass (a class or its name; never Object itself, §1's two roots),
	#kind (#identity, the default, #value or #abstract), #type, #instVars or #fields, #equalityKey,
	#constraints, #classVars and #classInstVars (each entry a declaration of the header's grammar —
	'Limit', 'var Hits', 'local Cache := [ Dictionary new ]', 'dynamic Current := nil' — or
	{ name. form. rule } with the rule's source text, the forms var, local, dynamic and once of
	§4.9.1), #category, #package, #comment,
	#escapeSchema (an Exception subclass only), #exportProjection. Validated completely before
	effect, here and in the image builder; the refusal is InvalidDeclaration naming the problem.
	Answers the new class unbound and unsealed: its class-side initialize may bind its class
	variables, privateSealDefined seals them and primBind publishes the subclasses links and the
	name last (C.3's sequence, run by WS-C8.2's PackageManager); until then Smalltalk allClasses
	does not list it. The class side gets the generated initializeDeclaredBindings the boot would
	generate from the same header (F.1), and the facilities it would bind — a ProcessLocal, a
	DynamicBinding, a WriteOnce — are built into the image-shared region by the primitive from the
	rules, a literal or a block (a block becomes the safe callable asSafeCallable makes with the
	class as self), and stored into the fresh bindings and slots (C.8, the owner's decision D37 question
	16): the method is never run at run time, an expression rule is refused, and a hand-written
	initialize stays under ADR-011 E.3 and keeps only shareable data. The receiver plays no part
	(Behavior privateDefine: ...). TransactionEffectError inside a transaction. The primitive,
	without the announcement: Behavior primDefine: (System) calls me and announces the unbound
	class as #classDeclared (slice WS-MV1); PackageManager's sequences call me alone. Sent from
	elsewhere outside the build's load step, I announce as primDefine: does (the review's M1)."
	<primitive: #classDefine>
	(Behavior isCodeModifyingCaller: thisContext sender) ifFalse: [ ^ self primDefine: aClassDefinition ].
	^ InvalidDeclaration signal: 'invalid class definition: ', aClassDefinition printString
]
