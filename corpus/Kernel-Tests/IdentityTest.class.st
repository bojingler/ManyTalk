"I pin the administrator's decision D190, identity is the VM's (slice WS-K93; ADR-004's and
ADR-036's notes of the slice), in what concerns nil, true and false. That the runtime answers ==
and ~~ for every receiver before any lookup, and that no class defines either, is the matter of
Conformance-Values' IdentityEqualityTest (§1.7.4; F-34.3-350, F-34.3-351, F-34.3-356). The == nil
fast path of both executors answers nil against every other immediate or reference. nil, true and
false are the one instance of their class each: basicNew, basicNew:, new and fromFields: refuse a
second, every copy answers the receiver itself, and their classes take no subclass by any route
that defines a class. The suite runs me under the reference executor and under --parallel --jit
on, where each loop compiles its method at the first activation and repeats it with the sends'
caches warm."
Class {
	#name : #IdentityTest,
	#superclass : #TestCase,
	#category : 'Kernel-Tests'
}

{ #category : #support }
IdentityTest >> refusalOf: aBlock [
	"The messageText of the Error aBlock signals, or nil."
	^ [ aBlock value. nil ] on: Error do: [ :e | e return: e messageText ]
]

{ #category : #tests }
IdentityTest >> testTheNilTestOfEveryKindOfOperand [
	"D190 (1): == and ~~ against nil — the inlined ifNil: family's test, nil's fast path in both
	executors — answer nil identical to itself alone: against SmallIntegers, a Character, Floats, a
	LargeInteger, completed values (a Fraction, a String, a Symbol), identity objects, classes, true
	and false, on either side, and the inlined forms take each for a non-nil receiver."
	| operands |
	operands := { 3. -1. 0. (2 raisedTo: 61). $a. 2.5. 1.0e300. (2 raisedTo: 100). 'text'. #symbol. 3 / 4. OrderedCollection new. Message basicNew. Object. UndefinedObject. true. false }.
	1 to: 200 do: [ :i |
		self assert: nil == nil.
		self deny: nil ~~ nil.
		operands do: [ :each |
			self deny: each == nil.
			self deny: nil == each.
			self assert: each ~~ nil.
			self assert: nil ~~ each.
			self assert: (each ifNil: [ #nil ]) == each.
			self assert: #notNil equals: (each ifNil: [ #nil ] ifNotNil: [ :x | #notNil ]).
			self assert: #notNil equals: (each ifNotNil: [ :x | #notNil ] ifNil: [ #nil ]) ].
		self assert: #nil equals: (nil ifNil: [ #nil ] ifNotNil: [ :x | #notNil ]).
		self assert: (nil ifNotNil: [ :x | #notNil ]) isNil ]
]

{ #category : #tests }
IdentityTest >> testNilTrueAndFalseHaveOneInstanceEach [
	"D190 (2) (the administrator: 'there are only one instance of each class by definition'):
	basicNew, basicNew: and fromFields: refuse UndefinedObject, True and False with
	ProtectedObjectError (§28.2), where an abstract class's signals an Error, new with its own
	refusal; nil, true and false, copied in every way, answer themselves."
	self assert: (self refusalOf: [ Boolean basicNew ]) equals: 'cannot instantiate Boolean'.
	{ UndefinedObject. True. False } do: [ :class |
		self should: [ class basicNew ] raise: ProtectedObjectError.
		self should: [ class basicNew: 2 ] raise: ProtectedObjectError.
		self should: [ class new ] raise: Error.
		self should: [ class fromFields: #() ] raise: ProtectedObjectError ].
	"Nor a number or a character, which would go wherever a value may."
	{ SmallInteger. Float. Character } do: [ :class |
		self should: [ class fromFields: #() ] raise: ProtectedObjectError.
		self should: [ class fromFields: { 3 } ] raise: ProtectedObjectError ].
	{ nil. true. false } do: [ :each |
		self assert: each shallowCopy == each.
		self assert: each copy == each.
		self assert: each deepCopy == each.
		self assert: (each perform: #shallowCopy) == each.
		self assert: { each } deepCopy first == each.
		self assert: (OrderedCollection with: each) copy first == each ]
]

{ #category : #tests }
IdentityTest >> testNilTrueAndFalseTakeNoSubclass [
	"D190 (4) (the administrator: 'we should not allow subclasses of UndefinedObject, True and False
	and we should state why. One can still clone that to another tree.'): the run-time definition
	refuses one with InvalidDeclaration, the superclass given by name or as the class, and the
	reader with ParseError, each with the text that says why; nothing is defined. Boolean stays
	open."
	| name |
	name := WeakElementFixture freshClassName: 'K93Sub'.
	{ #UndefinedObject. #True. #False } do: [ :superclass |
		| bySymbol byClass |
		bySymbol := [ Behavior primDefine: { #name -> name. #superclass -> superclass } ]
			on: InvalidDeclaration
			do: [ :e | e return: e messageText ].
		self assert: bySymbol equals: 'superclass: ' , (ClassDefinitionReader unsubclassableMessageFor: superclass).
		byClass := [ Behavior primDefine: { #name -> name. #superclass -> (Smalltalk at: superclass). #kind -> #value } ]
			on: InvalidDeclaration
			do: [ :e | e return: e messageText ].
		self assert: byClass equals: bySymbol.
		self should: [ ClassDefinitionReader read: 'Class { #name : #' , name , ', #superclass : #' , superclass , ' }' ] raise: ParseError.
		self assert: (Smalltalk at: superclass) subclasses isEmpty ].
	self assert: ((ClassDefinitionReader unsubclassableMessageFor: #True) includesSubstring: 'one instance of their class each').
	self deny: (Smalltalk includesKey: name).
	self assert: (ClassDefinitionReader unsubclassableMessageFor: #Boolean) isNil.
	self assert: (ClassDefinitionReader read: 'Class { #name : #' , name , ', #superclass : #Boolean, #kind : #value }') superclassName equals: #Boolean
]

{ #category : #tests }
IdentityTest >> testNilTrueAndFalseTakeNoNewVersion [
	"D190 (its slice's review): a new version of UndefinedObject, True or False — a fresh class
	under the name, which basicNew would instantiate, its instances answering isNil or ifTrue: as
	nil or a Boolean while the identity test takes them for other objects — is refused by the
	run-time definition with InvalidDeclaration, whoever asks (the manager refuses a new version
	of any kernel class besides: PackageManagerTest); nil, true and false keep their classes."
	{ #UndefinedObject -> #ValueObject. #True -> #Boolean. #False -> #Boolean } do: [ :pair |
		| refusal |
		refusal := [ Behavior primDefine: { #name -> pair key. #superclass -> pair value. #kind -> #value } ]
			on: InvalidDeclaration
			do: [ :e | e return: e messageText ].
		self assert: refusal equals: 'name: #' , pair key , ' takes no new version: nil, true and false are the one instance of their class each, by definition, and a version''s instances would answer as they do while the identity test takes them for other objects' ].
	self assert: nil class == UndefinedObject.
	self assert: true class == True.
	self assert: false class == False.
	self assert: (Smalltalk at: #True) == True
]
