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
methodsHoldingBindingsNamed: finds the code that holds a name's bindings. Since slice WS-K44 the
rest of the reflective protocol is read so too — superclassOf:, subclassesOf:,
instanceVariableNamesOf:, instanceShapeOf:, classVariableNamesOf:, classSideDeclarationsOf:,
classVariableBindingOf:at:, valueDescriptorOf:, methodDictionaryOf: and methodOf:at:, one
primitive behind them all, behaviorReadOf, which runs the instance-side row on the class passed as
an argument, and composites over them (withAllSuperclassesOf:, allInstanceVariableNamesOf:,
allSubclassesOf:, includesSelector:in:, lookupSelector:in:, isValueClass:, protocolsOf: and kin)
— and a class's code is changed without a message to it: privateIn:addSelector:withMethod:,
privateIn:removeSelector:, privateSealDefined:, privateBind:, privateIn:update: and
privateSealClassSideOf: (behaviorModifyOf, the code-modification rows run the same way), with
System's announcing in:addSelector:withMethod: and in:removeSelector:, the one install point that
the instance side's primAddSelector:withMethod: and primRemoveSelector: call. The tools, the
classifier, the in-image compiler and the boot take these; an application's own code sends the
class its own messages, overridden or not (D6)."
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
	class, for a class with an indexed part and for UndefinedObject, True and False, the one
	instance of each of which is nil, true and false (the administrator's decision D190)."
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
Behavior class >> methodsUsingInstanceVariables: someNames of: aClass [
	"Which methods of aClass and of the classes below it read or store one of the instance variables
	someNames that aClass itself declares, told by their code and not by a source: a flat Array of
	behavior, selector, name triples, a method once for each name, classes that no name is bound to
	among them. It is what a change that removes or renames such a variable has to bring anew
	(§28.3)."
	<primitive: #methodsUsingInstanceVariables>
	^ InvalidArgument signal: 'methodsUsingInstanceVariables:of: takes names and a class'
]

{ #category : #reflection }
Behavior class >> methodsHoldingBindingsNamed: aSymbol [
	"Every method of every class and metaclass the class table records whose literal frame, or a
	nested block's, holds a binding of the key aSymbol — the { key. value } Array Smalltalk
	bindingAt: answers, the name's bound binding or one a removal left its value (§28.6.6), or a
	class variable's of any form, what Class >> classVariableBindingAt: answers —, as a flat Array
	of behavior, selector, binding triples (the methodsHoldingBindingsNamed primitive;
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

{ #category : #'reading a class' }
Behavior class >> superclassOf: aBehavior [
	"The superclass of aBehavior, nil for the root — what Behavior >> superclass answers — read
	without a message to aBehavior (slice WS-K44): the behaviorReadOf primitive runs the
	instance-side row, behaviorSuperclass, on aBehavior as its receiver. A class side may override
	superclass, which is legal (D6); the tools, the classifier and the in-image compiler go by the
	class's own chain."
	<primitive: #behaviorReadOf>
	^ InvalidArgument signal: 'superclassOf: takes a class or a metaclass'
]

{ #category : #'reading a class' }
Behavior class >> subclassesOf: aBehavior [
	"The direct subclasses of aBehavior, a fresh Array of one published version — what Behavior >>
	subclasses answers — read without a message to it (behaviorReadOf; slice WS-K44)."
	<primitive: #behaviorReadOf>
	^ InvalidArgument signal: 'subclassesOf: takes a class or a metaclass'
]

{ #category : #'reading a class' }
Behavior class >> instanceVariableNamesOf: aBehavior [
	"The names of the named slots aBehavior itself declares, as Strings — what Behavior >>
	instanceVariableNames answers — read without a message to it (behaviorReadOf; slice WS-K44)."
	<primitive: #behaviorReadOf>
	^ InvalidArgument signal: 'instanceVariableNamesOf: takes a class or a metaclass'
]

{ #category : #'reading a class' }
Behavior class >> instanceShapeOf: aBehavior [
	"The shape of aBehavior's instances — what Behavior >> instanceShape answers, the header's
	#type in its vocabulary — read without a message to it (behaviorReadOf; slice WS-K44)."
	<primitive: #behaviorReadOf>
	^ InvalidArgument signal: 'instanceShapeOf: takes a class or a metaclass'
]

{ #category : #'reading a class' }
Behavior class >> classVariableNamesOf: aClass [
	"The names of the class variables aClass's header declares, as Strings — what Class >>
	classVariableNames answers — read without a message to it (behaviorReadOf; slice WS-K44)."
	<primitive: #behaviorReadOf>
	^ InvalidArgument signal: 'classVariableNamesOf: takes a class'
]

{ #category : #'reading a class' }
Behavior class >> classSideDeclarationsOf: aClass [
	"The forms aClass's header gives its class-side variables, { name. form } pairs — what Class >>
	classSideDeclarations answers — read without a message to it (behaviorReadOf; slice WS-K44)."
	<primitive: #behaviorReadOf>
	^ InvalidArgument signal: 'classSideDeclarationsOf: takes a class'
]

{ #category : #'reading a class' }
Behavior class >> classVariableBindingOf: aClass at: aSymbol [
	"The binding object of the class variable aSymbol that aClass or a superclass declares — what
	Class >> classVariableBindingAt: answers — read without a message to aClass (behaviorReadOf;
	slice WS-K44). KeyNotFound when none is declared."
	<primitive: #behaviorReadOf>
	^ KeyNotFound signalFor: aSymbol
]

{ #category : #'reading a class' }
Behavior class >> valueDescriptorOf: aClass [
	"The ValueDescriptor of a concrete value class, nil for any other class — what ValueObject class
	>> valueDescriptor answers — read without a message to it (behaviorReadOf; slice WS-K44)."
	<primitive: #behaviorReadOf>
	(self isClass: aClass) ifTrue: [ ^ nil ].
	^ InvalidArgument signal: 'valueDescriptorOf: takes a class'
]

{ #category : #'reading a class' }
Behavior class >> fieldConstraintsOf: aClass [
	"The constraints of a value class's representation fields (§1.9.2), a read-only Array parallel to
	allInstanceVariableNamesOf: with the constraint Symbol of each field or nil — of a concrete class
	what its ValueDescriptor has, of an abstract one, which has no descriptor, what its header and its
	superclasses' declare —, or nil for a class that records none: an abstract value class without a
	constrained field, own or inherited, and an identity class. Read without a message to aClass (the
	behaviorFieldConstraintsOf primitive)."
	<primitive: #behaviorFieldConstraintsOf>
	^ InvalidArgument signal: 'fieldConstraintsOf: takes a class'
]

{ #category : #'reading a class' }
Behavior class >> methodDictionaryOf: aBehavior [
	"A snapshot of aBehavior's own methods, an IdentityDictionary from selector to CompiledMethod
	of one published version — what Behavior >> methodDictionary answers — read without a message
	to it (behaviorReadOf; slice WS-K44)."
	<primitive: #behaviorReadOf>
	^ InvalidArgument signal: 'methodDictionaryOf: takes a class or a metaclass'
]

{ #category : #'reading a class' }
Behavior class >> methodOf: aBehavior at: aSymbol [
	"aBehavior's own CompiledMethod for aSymbol, or nil — what Behavior >> compiledMethodAt:ifAbsent:
	answers with nil for the absent one — read without a message to aBehavior (behaviorReadOf, the
	row of primMethodAt:; slice WS-K44)."
	<primitive: #behaviorReadOf>
	^ InvalidArgument signal: 'methodOf:at: takes a class or a metaclass and a Symbol'
]

{ #category : #'protected selectors' }
Behavior class >> protectedSelectors [
	"The selectors protected in every class (§1.7.4): operations of the runtime, which answers a
	send of one, through super or perform: too, before any lookup. No class defines one: the
	compilers refuse the source (mt_compiler's PROTECTED_SELECTORS), addSelector:withMethod: the
	method."
	^ #(#== #~~ #~= #identityHash)
]

{ #category : #'protected selectors' }
Behavior class >> protectedValueSelectors [
	"The selectors protected for a value besides (§1.7.4): no class of the value branch defines
	one, nor does Object above both branches. In an identity class they are ordinary methods."
	^ #(#= #hash)
]

{ #category : #'protected selectors' }
Behavior class >> protects: aSymbol in: aBehavior [
	"Whether aSymbol is a protected selector of aBehavior (§1.7.4): understood by its instances
	and defined by no class, so that a lookup finds no method. Told without a message to
	aBehavior, as the other readings of a class are."
	^ (self protectedSelectors includes: aSymbol)
		or: [ (self protectedValueSelectors includes: aSymbol)
			and: [ aBehavior == Object or: [ self isValueClass: aBehavior ] ] ]
]

{ #category : #'reading a class' }
Behavior class >> includesSelector: aSymbol in: aBehavior [
	"Whether aBehavior itself defines aSymbol (methodOf:at:; slice WS-K44)."
	^ (self methodOf: aBehavior at: aSymbol) notNil
]

{ #category : #'reading a class' }
Behavior class >> selectorsOf: aBehavior [
	"The selectors aBehavior itself defines, from one snapshot (methodDictionaryOf:; slice WS-K44)."
	^ (self methodDictionaryOf: aBehavior) keys
]

{ #category : #'reading a class' }
Behavior class >> lookupSelector: aSymbol in: aBehavior [
	"The method dispatch finds for aSymbol in aBehavior — its own, else its superclasses', nearest
	first — or nil, what Behavior >> lookupSelector: answers, walked through superclassOf: and
	methodOf:at: (slice WS-K44). Nil for a protected selector too, which has no method and is
	understood all the same (protects:in:, §1.7.4)."
	| var class |
	class := aBehavior.
	[ class == nil ] whileFalse: [
		(self methodOf: class at: aSymbol) ifNotNil: [ :method | ^ method ].
		class := self superclassOf: class ].
	^ nil
]

{ #category : #'reading a class' }
Behavior class >> withAllSuperclassesOf: aBehavior [
	"aBehavior and its superclasses, nearest first, as an OrderedCollection — what Behavior >>
	withAllSuperclasses answers — walked through superclassOf: (slice WS-K44), its end told by
	identity (==, which no class overrides; isNil is a message)."
	| all var class |
	all := OrderedCollection new.
	class := aBehavior.
	[ class == nil ] whileFalse: [
		all add: class.
		class := self superclassOf: class ].
	^ all
]

{ #category : #'reading a class' }
Behavior class >> allInstanceVariableNamesOf: aBehavior [
	"The names of every named slot of aBehavior's instances, the root's first — what Behavior >>
	allInstanceVariableNames answers — read along withAllSuperclassesOf: (slice WS-K44)."
	| var names |
	[
		| epoch |
		"Several steps, and a change of two classes of the line (§28.3) may come in between: then once more."
		epoch := RuntimeDiagnostics layoutEpoch.
		names := OrderedCollection new.
		(self withAllSuperclassesOf: aBehavior) reverseDo: [ :each | names addAll: (self instanceVariableNamesOf: each) ].
		RuntimeDiagnostics layoutEpoch = epoch ] whileFalse.
	^ names asArray
]

{ #category : #'reading a class' }
Behavior class >> allSubclassesOf: aBehavior [
	"Every subclass of aBehavior, depth first, as an OrderedCollection — what Behavior >>
	allSubclasses answers — walked through subclassesOf: (slice WS-K44)."
	| all |
	all := OrderedCollection new.
	(self subclassesOf: aBehavior) do: [ :each |
		all add: each.
		all addAll: (self allSubclassesOf: each) ].
	^ all
]

{ #category : #'reading a class' }
Behavior class >> withAllSubclassesOf: aBehavior [
	"aBehavior followed by every subclass of it (allSubclassesOf:; slice WS-K44)."
	| all |
	all := OrderedCollection with: aBehavior.
	all addAll: (self allSubclassesOf: aBehavior).
	^ all
]

{ #category : #'reading a class' }
Behavior class >> isValueClass: aBehavior [
	"Whether aBehavior's instances belong to the value branch — what Behavior >> isValueClass
	answers — told along withAllSuperclassesOf: (slice WS-K44), each class compared by identity:
	includes: would send it =, which a class side may override (the review's M1)."
	^ (self withAllSuperclassesOf: aBehavior) anySatisfy: [ :each | each == ValueObject ]
]

{ #category : #'reading a class' }
Behavior class >> protocolOfMethod: aCompiledMethod [
	"The protocol name of aCompiledMethod as a String, its category or 'as yet unclassified' — what
	Behavior >> protocolOf: answers, which no class's state decides (slice WS-K44)."
	^ aCompiledMethod category
		ifNil: [ 'as yet unclassified' ]
		ifNotNil: [ :category | category asString ]
]

{ #category : #'reading a class' }
Behavior class >> protocolsOf: aBehavior [
	"The protocols aBehavior's own methods are filed under, sorted — what Behavior >> protocols
	answers — from one snapshot (methodDictionaryOf:; slice WS-K44)."
	| names |
	names := Set new.
	(self methodDictionaryOf: aBehavior) do: [ :method | names add: (self protocolOfMethod: method) ].
	^ names sorted
]

{ #category : #'reading a class' }
Behavior class >> selectorsByProtocolOf: aBehavior [
	"A Dictionary from each protocol of aBehavior's own methods to its selectors, sorted: what protocolsOf: and
	selectorsIn:protocol: answer, all at once and from one snapshot."
	| protocols |
	protocols := Dictionary new.
	(self methodDictionaryOf: aBehavior) keysAndValuesDo: [ :selector :method |
		(protocols at: (self protocolOfMethod: method) ifAbsentPut: [ OrderedCollection new ]) add: selector ].
	protocols keys do: [ :each | protocols at: each put: (protocols at: each) sorted ].
	^ protocols
]

{ #category : #'reading a class' }
Behavior class >> selectorsIn: aBehavior protocol: aString [
	"aBehavior's own selectors filed under the protocol aString, sorted — what Behavior >>
	selectorsInProtocol: answers — from one snapshot (methodDictionaryOf:; slice WS-K44)."
	| selectors |
	selectors := OrderedCollection new.
	(self methodDictionaryOf: aBehavior) keysAndValuesDo: [ :selector :method |
		(self protocolOfMethod: method) = aString ifTrue: [ selectors add: selector ] ].
	^ selectors sorted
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
	"Once more where a change of two classes of my line (§28.3) has come in between."
	| var names |
	[
		| epoch |
		epoch := RuntimeDiagnostics layoutEpoch.
		names := OrderedCollection new.
		self superclass ifNotNil: [ :sup | names addAll: sup allInstanceVariableNames ].
		names addAll: self instanceVariableNames.
		RuntimeDiagnostics layoutEpoch = epoch ] whileFalse.
	^ names asArray
]

{ #category : #accessing }
Behavior >> instVarNames [
	"Pharo's and VisualWorks' name for instanceVariableNames: the Strings of the slots the receiver
	declares."
	^ self instanceVariableNames
]

{ #category : #accessing }
Behavior >> allInstVarNames [
	"Pharo's and VisualWorks' name for allInstanceVariableNames: the superclasses' slots first."
	^ self allInstanceVariableNames
]

{ #category : #accessing }
Behavior >> instSize [
	"The number of named instance variables of the receiver's instances, inherited ones
	included: the range of instVarAt:."
	^ self allInstanceVariableNames size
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

{ #category : #accessing }
Behavior >> allSuperclasses [
	"The superclasses, nearest first, as an OrderedCollection."
	^ self withAllSuperclasses allButFirst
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
	"The method found by dispatch for aSymbol, or nil. Nil for a protected selector too, which has
	no method and is understood all the same (canUnderstand:, §1.7.4)."
	| var class |
	class := self.
	[ class isNil ] whileFalse: [
		(class primMethodAt: aSymbol) ifNotNil: [ :method | ^ method ].
		class := class superclass ].
	^ nil
]

{ #category : #'accessing method dictionary' }
Behavior >> allSelectors [
	"The selectors of the methods the receiver's instances have: the receiver's own and its
	superclasses', as a Set of Symbols. The protected selectors, which every object understands and
	no class defines (protects:in:, §1.7.4), are not among them."
	| all |
	all := Set new.
	self withAllSuperclasses do: [ :each | all addAll: each selectors ].
	^ all
]

{ #category : #'accessing method dictionary' }
Behavior >> whichClassIncludesSelector: aSymbol [
	"The class on the receiver's superclass chain, the receiver first, whose own methods hold
	aSymbol — where dispatch finds it —, or nil."
	^ self withAllSuperclasses detect: [ :each | each includesSelector: aSymbol ] ifNone: [ nil ]
]

{ #category : #'accessing method dictionary' }
Behavior >> sourceCodeAt: aSymbol [
	"The source of the receiver's own method for aSymbol (nil in an image built without sources);
	KeyNotFound when the receiver has none."
	^ (self compiledMethodAt: aSymbol) sourceCode
]

{ #category : #copying }
Behavior >> deepCopyInto: copies [
	"A class is its own deep copy (D174 (3))."
	^ self
]

{ #category : #copying }
Behavior >> deepCopiesBySnapshot [
	"I am my own deep copy (deepCopyInto:), whoever may write me: deepCopy answers me as myself and
	never reads me (IdentityObject >> deepCopiesBySnapshot; D174 (3), D180)."
	^ false
]

{ #category : #'accessing method dictionary' }
Behavior >> canUnderstand: aSymbol [
	"Whether the receiver's instances understand aSymbol: a protected selector, which the runtime
	answers and no class defines (§1.7.4), or one a lookup finds a method for."
	^ (Behavior protects: aSymbol in: self) or: [ (self lookupSelector: aSymbol) notNil ]
]

{ #category : #'code modification' }
Behavior >> privateAddSelector: aSymbol withMethod: aCompiledMethod [
	"Install aCompiledMethod under aSymbol (§28.3): the code-modification primitive, without the
	announcement. Rejected with InvalidArgument unless the receiver is the class aCompiledMethod
	was compiled for or a subclass of it, so that every method a receiver runs was compiled for
	an ancestor of its class and stores only into instance variables it has (§28.3: active
	storage safety; the administrator's decision D141); with ProtectedSemanticsError when aSymbol
	is ==, ~~, ~= or identityHash, in any class, or = or hash in Object or a class of the value
	branch (§1.7.4); TransactionEffectError inside a transaction. The announcing primAddSelector:withMethod: and addSelector:withMethod: (System)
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
Behavior class >> privateIn: aBehavior addSelector: aSymbol withMethod: aCompiledMethod [
	"aBehavior privateAddSelector: aSymbol withMethod: aCompiledMethod without a message to
	aBehavior (slice WS-K44): the behaviorModifyOf primitive runs the install row,
	behaviorInstallMethod, on aBehavior as its receiver — the same refusals (D141's ancestry, the
	protected selectors of §1.7.4, TransactionEffectError), the same world stop and epoch
	advance, nothing announced —, so that a class side that overrides addSelector:withMethod: or
	its private and announcing forms keeps no tool's install from being made. PackageManager's
	sequences call me under their own record; the announcing in:addSelector:withMethod: (System)
	calls me and announces. Sent from elsewhere outside the build's load step, I announce as
	in:addSelector:withMethod: does (isCodeModifyingCaller:, mt_interp's code_change_permitted)."
	<primitive: #behaviorModifyOf>
	(Behavior isClass: aBehavior) ifFalse: [ ^ InvalidArgument signal: 'privateIn:addSelector:withMethod: takes a class or a metaclass' ].
	(Behavior isCodeModifyingCaller: thisContext sender) ifFalse: [ ^ self in: aBehavior addSelector: aSymbol withMethod: aCompiledMethod ].
	^ self error: 'cannot install ', aSymbol printString, ' in ', (Behavior nameOf: aBehavior)
]

{ #category : #'code modification' }
Behavior class >> privateIn: aBehavior removeSelector: aSymbol [
	"aBehavior privateRemoveSelector: aSymbol without a message to aBehavior (behaviorModifyOf, the
	removal row behaviorRemoveSelector; slice WS-K44), nothing announced; KeyNotFound when there is
	no such method. The announcing in:removeSelector: (System) calls me; sent from elsewhere outside
	the load step, I announce as it does."
	<primitive: #behaviorModifyOf>
	(Behavior isClass: aBehavior) ifFalse: [ ^ InvalidArgument signal: 'privateIn:removeSelector: takes a class or a metaclass' ].
	(Behavior isCodeModifyingCaller: thisContext sender) ifFalse: [ ^ self in: aBehavior removeSelector: aSymbol ].
	^ KeyNotFound signalFor: aSymbol
]

{ #category : #'class definition' }
Behavior class >> privateSealDefined: aClass [
	"aClass privateSealDefined without a message to aClass (behaviorModifyOf, the row classSeal;
	slice WS-K44): the class side of a class Behavior primDefine: answered and nothing has bound
	yet is sealed, as Class >> privateSealDefined says, so that a class side defining
	privateSealDefined keeps no definition from completing. ADR-021 C.3."
	<primitive: #behaviorModifyOf>
	^ self error: 'only a class defined and not yet bound is sealed here'
]

{ #category : #'class definition' }
Behavior class >> privateBind: aClass [
	"aClass privateBind without a message to aClass (behaviorModifyOf, the row classBind; slice
	WS-K44): aClass linked into its superclass's subclasses and its name bound, or rebound for a
	new version, in one publication, as Class >> privateBind says and refuses, nothing announced;
	PackageManager's sequences call me under their own record. Sent from elsewhere outside the
	build's load step, the class's primBind announces it. ADR-021 C.3."
	<primitive: #behaviorModifyOf>
	((Behavior isClass: aClass) and: [ (Behavior isMeta: aClass) not ]) ifFalse: [ ^ InvalidArgument signal: 'privateBind: takes a class' ].
	(Behavior isCodeModifyingCaller: thisContext sender) ifFalse: [ ^ aClass primBind ].
	^ self error: 'cannot bind ', (Behavior nameOf: aClass), ': a class is bound once, after privateSealDefined, under a name that is free or names a class'
]

{ #category : #'class definition' }
Behavior class >> privateSealClassSideOf: aClass [
	"aClass privateSealClassSide without a message to aClass (behaviorModifyOf, the row
	bindingsSeal; slice WS-K44): the boot phase's seal of a class side, which Smalltalk
	bootstrapSeal runs for every class, so that a class side defining privateSealClassSide — an
	application's under build --project — leaves none unsealed. It fails anywhere but the boot
	process. ADR-014."
	<primitive: #behaviorModifyOf>
	^ self error: 'class-side state is sealed by the boot phase and code modification only'
]

{ #category : #'class definition' }
Behavior class >> privateIn: aClass update: aClassUpdate [
	"aClass privateUpdate: aClassUpdate without a message to aClass (behaviorModifyOf, the row
	classUpdate; slice WS-K44): the ordinary header changes of ADR-021 C.4 in place, as Class >>
	privateUpdate: says and refuses, nothing announced; PackageManager's ordinary header change
	calls me under its own record. Sent from elsewhere outside the build's load step, the class's
	primUpdate: announces it."
	<primitive: #behaviorModifyOf>
	((Behavior isClass: aClass) and: [ (Behavior isMeta: aClass) not ]) ifFalse: [ ^ InvalidArgument signal: 'privateIn:update: takes a class' ].
	(Behavior isCodeModifyingCaller: thisContext sender) ifFalse: [ ^ aClass primUpdate: aClassUpdate ].
	^ InvalidDeclaration signal: 'invalid class update for ', (Behavior nameOf: aClass), ': ', aClassUpdate printString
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
	class == nil ifTrue: [ ^ false ].
	^ self codeModifyingClassNames includes: (Behavior nameOf: (Behavior instanceSideOf: class)) asSymbol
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
Behavior >> describesRemoteObjects [
	"Whether my instances are remote objects, RemoteObject's subclasses' (ADR-T01
	B.1): false; RemoteObject's class side answers true. A deep copy asks it of a referent's class,
	so that it sends isRemote to remote objects alone (RemoteDeepCopies >> defersCopyOf:)."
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
Behavior class >> privateReshape: aLayoutChange [
	"Change the named instance variables of ordinary identity classes while instances of them exist
	(spec §28.3, Layout modification of identity classes): in one event every instance of a changed
	class and of the classes below it has the new layout, wherever it lies and whoever owns it. What
	a variable held stays, an added one holds nil, and no method of an instance runs. The argument
	is an Array of key -> value Associations (or { key. value } pairs):
	#classes — { aClass. names } for each changed class, its own variables after the change, in
	order; the classes below are found and not listed;
	#layoutEpoch — what RuntimeDiagnostics layoutEpoch answered before the caller read the layouts;
	#renamed — { aClass. oldName. newName } for each variable that only gets another name, whose contents
	stay; it has to be there, if only empty, where a class loses a variable and gets one;
	#methods — { aBehavior. aMethodModel. aSourceOrNil. aCategoryOrNil }, compiled for the layout
	after the change, installed in the same event;
	#update — { aClass. aClassUpdate } for each class whose comment, category, package or class
	variables change in the same event, with what privateUpdate: takes; the methods may use a class
	variable that it adds;
	#agreed — where one class changes, how many instances at most may hold something in each variable that it
	loses, in their order: more refuse it;
	#check — true to change nothing and hear what would be refused.
	Answers { aClass. instances. renumbered } for each class at or below a changed one: how many
	instances it has, some of them perhaps garbage, and how many of its methods and blocks got
	new slot numbers; for a #check with a fourth element, an Array that says for each variable that
	goes, in their order, how many instances hold something other than nil in it. For this a
	collection comes first, if any does, so that no garbage is among them. Refused before any effect: with InvalidDeclaration the change itself — a
	value class, a class of the kernel's packages or of protected objects, a name that a class
	above or below has, a removed variable that a method uses which #methods doesn't bring anew
	(methodsUsingInstanceVariables:of:), a header change that privateUpdate: refuses; with CompilationError a method;
	with CodeChangeConflict where another change of a layout or of an updated class came between; with ResourceExhausted where memory is short. Code that
	runs while its variable goes signals FieldRemoved at the access. Changes code without a record of its own: primReshape: announces."
	<primitive: #classReshape>
	^ InvalidArgument signal: 'privateReshape: takes an Array of pairs, from a caller that announces the change'
]

{ #category : #'class definition' }
Behavior class >> privateDefine: aClassDefinition [
	"Define a class of any kind from a whole ClassDefinition (ADR-021 C.3, C.8; spec §28.3,
	§1.7.1, §1.8, §4.9.1): an Array of key -> value Associations (or { key. value } pairs) with the
	keys of the Tonel header — #name (a Symbol; bound in Smalltalk only to a class whose new
	version this is, C.5), #superclass (a class or its name; never Object itself, §1's roots),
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
