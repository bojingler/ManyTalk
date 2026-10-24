"I am the class context of a Behavior for the compiler (ADR-021 B.1), the mirror of
mt_compiler::scope's ClassContext and GlobalScope as mt_boot::live::class_context builds them
from an image: the instance variables of the receiver in layout order — the whole superclass
chain, root first (Behavior >> allInstanceVariableNames), prefixed for a class-like receiver (a
metaclass, or a class whose chain holds Behavior, Class or Metaclass) with the sixteen runtime
slots of a class object (classObjectSlotNames, mt_boot::CLASS_OBJECT_SLOT_NAMES: names no source
can spell, which give the declared variables their indices) —, the class variables visible to a
method with their declaring classes (the instance side's chain, the class itself first, so a
subclass's variable shadows a superclass's), the globals of Smalltalk and the special names self,
super, thisContext, nil, true and false, which the code generator resolves in that order: a
temporary, an instance variable, a class variable, a global, else `undeclared variable x`. The
class context of a metaclass is the class side: className is the instance side's name,
methodClassName #'Foo class'.

Class variables carry their forms (F.1) as #constant until WS-B7.1's package records and
WS-B6.3's desugaring give the compiler the local, dynamic and once facilities; to this slice every
form is a binding literal (BindingReference), as the Rust compiler compiles it today. The
temporaries policy of a class is its package's #temporaries (ADR-012 §6): #immutable, read from
Smalltalk packages only when WS-B7.1's records exist (temporariesPolicyOfPackage:); the corpus has
no #classic package. receiverKind answers what self is for BoundaryRules (ReceiverKind::of_chain):
#shareable for a class side, a value or a class, #owned below IdentityObject, #unknown for a root.
Pure reads of protected metadata (ADR-009 P8)."
Class {
	#name : #ScopeAnalyser,
	#superclass : #IdentityObject,
	#instVars : [ 'behavior', 'className', 'isMeta', 'instanceVariables', 'classVariables' ],
	#category : 'Kernel-Compiler'
}

{ #category : #'instance creation' }
ScopeAnalyser class >> for: aBehavior [
	"The class context of a class or metaclass object."
	^ self new setBehavior: aBehavior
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

{ #category : #policies }
ScopeAnalyser class >> temporariesPolicyOf: aBehavior [
	"The #temporaries policy of the package the class was loaded from (ADR-012 §6)."
	^ self temporariesPolicyOfPackage: aBehavior instanceSide package
]

{ #category : #policies }
ScopeAnalyser class >> temporariesPolicyOfPackage: aPackageNameOrNil [
	"#immutable, or the policy the package record of WS-B7.1 declares once Smalltalk packages
	exists (a record answering temporaries); a class of no package (declared at run time) and an
	image without records compile under #immutable, as compilerCompile does."
	aPackageNameOrNil isNil ifTrue: [ ^ #immutable ].
	(Smalltalk includesKey: #packages) ifFalse: [ ^ #immutable ].
	^ [ | records record |
		records := Smalltalk at: #packages.
		record := (records isCollection ifTrue: [ records ] ifFalse: [ #() ])
			detect: [ :each | (each respondsTo: #name) and: [ each name asSymbol == aPackageNameOrNil asSymbol ] ]
			ifNone: [ nil ].
		(record notNil and: [ (record respondsTo: #temporaries) and: [ BindingRules policies includes: record temporaries ] ])
			ifTrue: [ record temporaries ]
			ifFalse: [ #immutable ] ] on: Error do: [ :error | error return: #immutable ]
]

{ #category : #initialization }
ScopeAnalyser >> setBehavior: aBehavior [
	| instanceSide chain names |
	behavior := aBehavior.
	isMeta := aBehavior isMeta.
	instanceSide := aBehavior instanceSide.
	className := instanceSide name asSymbol.
	chain := aBehavior withAllSuperclasses.
	names := OrderedCollection new.
	(isMeta or: [ chain anySatisfy: [ :each | self class classLikeNames includes: each name asSymbol ] ])
		ifTrue: [ names addAll: self class classObjectSlotNames ].
	chain reverseDo: [ :each | names addAll: (each instanceVariableNames collect: [ :name | name asSymbol ]) ].
	instanceVariables := names asArray.
	classVariables := OrderedCollection new.
	instanceSide withAllSuperclasses do: [ :each |
		each classVariableNames do: [ :name |
			classVariables add: (BindingReference classVariable: name asSymbol of: each name asSymbol) ] ].
	classVariables := classVariables asArray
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
	"The form of a visible class variable (F.1): #constant for every one until WS-B7.1's records
	and WS-B6.3's desugaring; nil for a name that is no class variable."
	^ (self classVariableNamed: aSymbol) isNil ifTrue: [ nil ] ifFalse: [ #constant ]
]

{ #category : #testing }
ScopeAnalyser >> isGlobal: aSymbol [
	"Whether aSymbol names a global binding (GlobalScope::is_global)."
	^ Smalltalk includesKey: aSymbol
]

{ #category : #testing }
ScopeAnalyser >> isSpecialName: aSymbol [
	^ Scanner isReservedWord: aSymbol
]

{ #category : #accessing }
ScopeAnalyser >> receiverKind [
	"What self is in a method of the behavior (ReceiverKind::of_chain): #shareable for a class
	side, below ValueObject or Behavior; #owned below IdentityObject; #unknown for a root."
	isMeta ifTrue: [ ^ #shareable ].
	behavior withAllSuperclasses do: [ :each |
		| name |
		name := each name asSymbol.
		(name == #ValueObject or: [ name == #Behavior ]) ifTrue: [ ^ #shareable ].
		name == #IdentityObject ifTrue: [ ^ #owned ] ].
	^ #unknown
]

{ #category : #accessing }
ScopeAnalyser >> temporariesPolicy [
	"The #temporaries policy of the behavior's package."
	^ self class temporariesPolicyOf: behavior
]

{ #category : #printing }
ScopeAnalyser >> printOn: aStream [
	aStream nextPutAll: 'a ScopeAnalyser for '; nextPutAll: self methodClassName asString
]
