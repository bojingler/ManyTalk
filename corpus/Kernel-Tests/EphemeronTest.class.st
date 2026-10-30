"Ephemeron's tests (ADR-023 A, F.2; slice WS-W1.1): the protocol — key:value:, key, value,
value:, isCleared, new refused —, an identity object and no Association, its key refusing nil and
a value of each kind before anything changes (the owner's decision D47) and taking identity
objects of every kind, its value part taking any object, a simulated clear (instVarAt:put: on the
key and the value part, as the collector clears both, A.7, C.7) after which it reads nil and
value: stores nothing, and the refused subclass and shape (A.6). Every key is held by the test:
none asserts that a key nothing else holds survives (A.4 item 2). Slice WS-W2.2 adds the clearing
legs — a cycle through the value part, chains."
Class {
	#name : #EphemeronTest,
	#superclass : #TestCase,
	#category : 'Kernel-Tests'
}

{ #category : #tests }
EphemeronTest >> testTheProtocol [
	"key:value:, key, value, value:, isCleared (A.2); new is refused, an ephemeron is made with a
	key; a copy is another ephemeron on the same key and value."
	| key ephemeron copy |
	key := WeakElementFixture number: 1.
	ephemeron := Ephemeron key: key value: 'payload'.
	self assert: ephemeron key == key.
	self assert: ephemeron value equals: 'payload'.
	self deny: ephemeron isCleared.
	self assert: (ephemeron value: 42) equals: 42.
	self assert: ephemeron value equals: 42.
	self assert: ephemeron key == key.
	self assert: (ephemeron instVarAt: 1) == key.
	self assert: (ephemeron instVarAt: 2) equals: 42.
	copy := ephemeron copy.
	self deny: copy == ephemeron.
	self assert: copy key == key.
	self assert: copy value equals: 42.
	copy value: 7.
	self assert: ephemeron value equals: 42.
	self should: [ Ephemeron new ] raise: Error
]

{ #category : #tests }
EphemeronTest >> testAnEphemeronIsAnIdentityObjectAndNoAssociation [
	"An ephemeron is an identity object the collector writes, not an Association, which is a value
	(A.2; ADR-009 P2): = is identity."
	| key ephemeron |
	key := WeakElementFixture number: 1.
	ephemeron := Ephemeron key: key value: 2.
	self deny: ephemeron isValue.
	self deny: (ephemeron isKindOf: Association).
	self deny: ephemeron isCollection.
	self deny: ephemeron = (Ephemeron key: key value: 2).
	self assert: ephemeron = ephemeron
]

{ #category : #tests }
EphemeronTest >> testTheKeyRefusesNilAndEveryValue [
	"key:value: refuses nil and a value of each kind as the key with InvalidArgument before anything
	is made — an immediate, true or false, a String, a Symbol, a completed value, a value that
	embeds an identity object (A.3, D47) —, and takes identity objects of every region and kind."
	| objects nilRefusal valueRefusal |
	nilRefusal := [ Ephemeron key: nil value: 1 ] on: InvalidArgument do: [ :e | e return: e messageText ].
	self assert: nilRefusal equals: 'nil cannot be the key of an Ephemeron'.
	WeakElementFixture valuesOfEveryKind do: [ :value |
		self should: [ Ephemeron key: value value: 1 ] raise: InvalidArgument ].
	valueRefusal := [ Ephemeron key: #symbol value: 1 ] on: InvalidArgument do: [ :e | e return: e messageText ].
	self assert: valueRefusal equals: 'Ephemeron refuses a value as its key (an instance of Symbol): a value has no lifetime to end (ADR-023 A.3, D47)'.
	objects := WeakElementFixture identityObjectsOfEveryKind.
	objects do: [ :each | self assert: (Ephemeron key: each value: 1) key == each ]
]

{ #category : #tests }
EphemeronTest >> testTheValuePartTakesAnyObject [
	"The value part takes any object, a value of every kind included, held while the key lives (A.3,
	D47): only the key's position is weak. A nil value part is not a clear."
	| key objects ephemeron |
	key := WeakElementFixture number: 1.
	objects := WeakElementFixture identityObjectsOfEveryKind.
	ephemeron := Ephemeron key: key value: nil.
	self assert: ephemeron value isNil.
	self deny: ephemeron isCleared.
	WeakElementFixture valuesOfEveryKind , objects do: [ :each |
		self assert: (Ephemeron key: key value: each) value == each.
		self assert: (ephemeron value: each) == each.
		self assert: ephemeron value == each ].
	self assert: (Ephemeron key: key value: key) value == key
]

{ #category : #tests }
EphemeronTest >> testASimulatedClearReadsNilAndStoresNothing [
	"The collector clears an ephemeron by setting its key and its value part to nil, without a
	message (C.7, D.1); W1 simulates it with instVarAt:put: (A.7). A cleared ephemeron isCleared,
	reads nil for both, and value: stores nothing into it: a vanished entry never returns (A.4 item
	2). A key cleared alone reads the value part nil as well."
	| key ephemeron keyCleared |
	key := WeakElementFixture number: 1.
	ephemeron := Ephemeron key: key value: 'payload'.
	ephemeron instVarAt: 1 put: nil; instVarAt: 2 put: nil.
	self assert: ephemeron isCleared.
	self assert: ephemeron key isNil.
	self assert: ephemeron value isNil.
	self assert: (ephemeron value: 'later') equals: 'later'.
	self assert: ephemeron value isNil.
	self assert: (ephemeron instVarAt: 2) isNil.
	keyCleared := Ephemeron key: key value: 'payload'.
	keyCleared instVarAt: 1 put: nil.
	self assert: keyCleared isCleared.
	self assert: keyCleared value isNil.
	self assert: keyCleared copy isCleared
]

{ #category : #tests }
EphemeronTest >> testNoSubclassAndNoEphemeronShapeAreDefined [
	"A.6: Ephemeron takes no subclass in M8 and #type #ephemeron is refused until slice WS-W2.2, by
	the run-time definition (Behavior primDefine:, InvalidDeclaration before effect) and by
	ClassDefinitionReader (ParseError), with the texts the Tonel reader and the boot planner give
	(their Rust tests); nothing is defined."
	| name subclassRefusal shapeRefusal |
	name := WeakElementFixture freshClassName: 'W11EphemeronSub'.
	subclassRefusal := [ Behavior primDefine: { #name -> name. #superclass -> #Ephemeron } ]
		on: InvalidDeclaration
		do: [ :e | e return: e messageText ].
	self assert: subclassRefusal equals: 'superclass: ' , (ClassDefinitionReader unsubclassableMessageFor: #Ephemeron).
	self should: [ Behavior primDefine: { #name -> name. #superclass -> Ephemeron. #instVars -> #(#extra) } ] raise: InvalidDeclaration.
	shapeRefusal := [ Behavior primDefine: { #name -> name. #superclass -> #IdentityObject. #type -> #ephemeron. #instVars -> #(#key #value) } ]
		on: InvalidDeclaration
		do: [ :e | e return: e messageText ].
	self assert: shapeRefusal equals: (ClassDefinitionReader unhandledShapeMessageFor: #ephemeron).
	self should: [ ClassDefinitionReader read: 'Class { #name : #' , name , ', #superclass : #Ephemeron }' ] raise: ParseError.
	self should: [ ClassDefinitionReader read: 'Class { #name : #' , name , ', #superclass : #IdentityObject, #type : #ephemeron }' ] raise: ParseError.
	self deny: ((PackageManager definableTypesOf: #identity) includes: #ephemeron).
	self deny: (Smalltalk includesKey: name).
	self assert: Ephemeron subclasses isEmpty
]
