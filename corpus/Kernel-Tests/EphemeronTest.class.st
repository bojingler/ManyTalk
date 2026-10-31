"Ephemeron's tests (ADR-023 A, F.2; slice WS-W1.1): the protocol — key:value:, key, value,
value:, isCleared, new refused —, an identity object and no Association, its key refusing nil and
a value of each kind before anything changes (the owner's decision D47) and taking identity
objects of every kind, its value part taking any object, a simulated clear (instVarAt:put: on the
key and the value part, as the collector clears both, A.7, C.7) after which it reads nil and
value: stores nothing, and the refused subclass (A.6). Every key is held by the test: none asserts
that a key nothing else holds survives (A.4 item 2) but where M8's runtime holds strongly. Slice
WS-W2.2 adds the clearing legs (B.3, C.5, D.1): after RuntimeDiagnostics collectGarbage an
ephemeron whose key only its own value part reaches — made by a returned helper — is cleared, key
and value part together, and stays cleared; a chain keeps every link while its first key is held
and loses them all with it; a key reached only through another ephemeron's value part lives with
that ephemeron; the key's store refuses a value by its header's branch (D47), a value whose class
redefines isValue included, while the value part takes any object; #type #ephemeron is admitted
for an identity class and refused for a value class; and the strong holds keep what nothing else
reaches — region 0 (WeakElementFixture's boot-time ephemeron), a shared region, an owner inside
Transaction atomic: —, the private hold clearing it once the transaction has ended."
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
EphemeronTest >> testNoSubclassButTheEphemeronShapeIsDefined [
	"A.6: Ephemeron takes no subclass in M8, by the run-time definition (Behavior primDefine:,
	InvalidDeclaration before effect) and by ClassDefinitionReader (ParseError), with the texts the
	Tonel reader and the boot planner give (their Rust tests); since slice WS-W2.2 #type #ephemeron
	is admitted for an identity class — Ephemeron's own shape, Behavior >> instanceShape
	#ephemeron — and refused for a value class; nothing is defined but the ephemeron class, whose
	instances are ephemerons like mine: their key refuses a value and the collector keeps it while
	the test holds it."
	| name subclassRefusal pairing instance key refusal |
	self assert: Ephemeron instanceShape equals: #ephemeron.
	name := WeakElementFixture freshClassName: 'W22EphemeronSub'.
	subclassRefusal := [ Behavior primDefine: { #name -> name. #superclass -> #Ephemeron } ]
		on: InvalidDeclaration
		do: [ :e | e return: e messageText ].
	self assert: subclassRefusal equals: 'superclass: ' , (ClassDefinitionReader unsubclassableMessageFor: #Ephemeron).
	self should: [ Behavior primDefine: { #name -> name. #superclass -> Ephemeron. #instVars -> #(#extra) } ] raise: InvalidDeclaration.
	self should: [ ClassDefinitionReader read: 'Class { #name : #' , name , ', #superclass : #Ephemeron }' ] raise: ParseError.
	self deny: (Smalltalk includesKey: name).
	self assert: Ephemeron subclasses isEmpty.
	self assert: (ClassDefinitionReader read: 'Class { #name : #' , name , ', #superclass : #IdentityObject, #type : #ephemeron, #instVars : [ ''key'', ''value'' ] }') type equals: #ephemeron.
	self should: [ ClassDefinitionReader read: 'Class { #name : #' , name , ', #superclass : #ValueObject, #kind : #value, #type : #ephemeron }' ] raise: ParseError.
	self should: [ Behavior primDefine: { #name -> name. #superclass -> #ValueObject. #kind -> #value. #type -> #ephemeron } ] raise: InvalidDeclaration.
	self assert: ((PackageManager definableTypesOf: #identity) includes: #ephemeron).
	self deny: ((PackageManager definableTypesOf: #value) includes: #ephemeron).
	self assert: (PackageManager shapeOfType: #ephemeron) equals: #ephemeron.
	pairing := Behavior primDefine: { #name -> name. #superclass -> #IdentityObject. #type -> #ephemeron. #instVars -> #(#key #value) }.
	self assert: pairing instanceShape equals: #ephemeron.
	instance := pairing basicNew.
	self assert: (instance instVarAt: 1) isNil.
	self should: [ instance instVarAt: 1 put: 3 ] raise: InvalidArgument.
	refusal := [ instance instVarAt: 1 put: 'text' ] on: InvalidArgument do: [ :e | e return: e messageText ].
	self assert: (refusal beginsWith: name , ' refuses a value as its key').
	key := WeakElementFixture number: 1.
	self assert: (instance instVarAt: 1 put: key) == key.
	self assert: (instance instVarAt: 2 put: 'any value') equals: 'any value'.
	self should: [ instance basicAt: 1 put: key ] raise: SubscriptOutOfBounds.
	RuntimeDiagnostics collectGarbage.
	self assert: (instance instVarAt: 1) == key.
	self assert: (instance instVarAt: 2) equals: 'any value'.
	self deny: (Smalltalk includesKey: name)
]

{ #category : #support }
EphemeronTest class >> ephemeronWithTransientKey [
	"An Ephemeron whose key, a fresh fixture, only its own value part reaches once this frame has
	returned — a value that refers back to its key (ADR-023 D.1) —; made with candidacy off
	(WeakArrayTest class >> withoutSpeculation:, ADR-022 D.5's lazy sweep)."
	^ WeakArrayTest withoutSpeculation: [
		| key |
		key := WeakElementFixture number: 77.
		Ephemeron key: key value: (Array with: key with: (WeakElementFixture number: 78)) ]
]

{ #category : #support }
EphemeronTest class >> chainOf: count from: aHolder [
	"count Ephemerons in a chain, answered in an Array from the last link to the first: the first
	link's key is the fixture slot 1 of aHolder holds, and each link's value part is the next
	link's key, a fresh fixture that only that value part reaches once this frame has returned;
	the last link's value part is a fresh fixture too. Made with candidacy off."
	^ WeakArrayTest withoutSpeculation: [
		| links |
		links := OrderedCollection new.
		(1 to: count)
			inject: (aHolder at: 1)
			into: [ :key :index |
				| next |
				next := WeakElementFixture number: 100 + index.
				links addFirst: (Ephemeron key: key value: next).
				next ].
		links asArray ]
]

{ #category : #support }
EphemeronTest class >> pairThrough: aHolder [
	"Two Ephemerons, answered as { first. second }: the first's key is the fixture slot 1 of
	aHolder holds, its value part the second's key, a fresh fixture that only that value part
	reaches once this frame has returned (ADR-023 D.1: a key reached only through another
	ephemeron's value part). Made with candidacy off."
	^ WeakArrayTest withoutSpeculation: [
		| inner |
		inner := WeakElementFixture number: 2.
		{ Ephemeron key: (aHolder at: 1) value: inner. Ephemeron key: inner value: (Array with: inner) } ]
]

{ #category : #tests }
EphemeronTest >> testACollectionClearsAnEphemeronWhoseKeyNothingElseReaches [
	"W2.2 (ADR-023 B.3, D.1; A.4 items 1 and 2): in the test's own region RuntimeDiagnostics
	collectGarbage clears an ephemeron whose key only its own value part reaches — made by a helper
	whose frame has returned —, key and value part together: it isCleared, reads nil for both, and
	value: stores nothing into it from then on, through every later collection; an ephemeron whose
	key the test holds keeps its key and its value part, which refers back to the key. The second
	field of RuntimeDiagnostics weakReferences counts the clear, read before the ephemeron exists,
	since a collection may fall anywhere after it (the parallel executor, MANYTALK_GC_STRESS)."
	| before key kept dropped |
	before := RuntimeDiagnostics weakReferences at: 2.
	key := WeakElementFixture number: 1.
	kept := Ephemeron key: key value: (Array with: key).
	dropped := EphemeronTest ephemeronWithTransientKey.
	RuntimeDiagnostics collectGarbage.
	self deny: kept isCleared.
	self assert: kept key == key.
	self assert: kept value first == key.
	self assert: dropped isCleared.
	self assert: dropped key isNil.
	self assert: dropped value isNil.
	self assert: (dropped instVarAt: 2) isNil description: 'the value part is cleared with the key'.
	self assert: (RuntimeDiagnostics weakReferences at: 2) > before.
	self assert: (dropped value: 3) equals: 3.
	RuntimeDiagnostics collectGarbage.
	self assert: dropped isCleared.
	self assert: (dropped instVarAt: 2) isNil.
	self assert: kept key == key
]

{ #category : #tests }
EphemeronTest >> testAChainLivesAsLongAsItsFirstKey [
	"A chain of ephemerons, each value part the next link's key (ADR-023 D.1: the fixpoint's chain,
	which costs what independent keys cost): while the test holds the first key every link keeps its
	key and its value part through forced collections, each value part still the next link's key;
	once the test lets go of the first key, one collection clears every link."
	| holder chain |
	holder := Array with: (WeakElementFixture number: 1).
	chain := EphemeronTest chainOf: 6 from: holder.
	RuntimeDiagnostics collectGarbage.
	self assert: (chain noneSatisfy: [ :each | each isCleared ]).
	1 to: 5 do: [ :index | self assert: (chain at: index + 1) value == (chain at: index) key ].
	self assert: chain last key == (holder at: 1).
	RuntimeDiagnostics collectGarbage.
	self assert: (chain noneSatisfy: [ :each | each isCleared ]).
	holder at: 1 put: nil.
	RuntimeDiagnostics collectGarbage.
	self assert: (chain allSatisfy: [ :each | each isCleared ]).
	self assert: (chain allSatisfy: [ :each | each value isNil ])
]

{ #category : #tests }
EphemeronTest >> testAKeyReachedOnlyThroughAnotherEphemeronsValuePartLivesWithIt [
	"ADR-023 D.1: an ephemeron whose key only another ephemeron's value part reaches is kept while
	that other ephemeron's key is reached from elsewhere — and its own value part, which refers
	back to its key, keeps nothing —; once the test lets go of the first key, one collection
	clears both."
	| holder pair |
	holder := Array with: (WeakElementFixture number: 1).
	pair := EphemeronTest pairThrough: holder.
	RuntimeDiagnostics collectGarbage.
	self deny: pair first isCleared.
	self deny: pair last isCleared.
	self assert: pair last key == pair first value.
	self assert: pair last value first == pair last key.
	holder at: 1 put: nil.
	RuntimeDiagnostics collectGarbage.
	self assert: pair first isCleared.
	self assert: pair last isCleared
]

{ #category : #tests }
EphemeronTest >> testTheKeyRefusesAValueByItsBranch [
	"D47 in the runtime (slice WS-W2.2; row R-28.4-04): the store of an ephemeron's key —
	instVarAt: 1 put:, which key:value: uses — refuses every value with InvalidArgument before any
	change, decided by the object's header branch, so that a value whose class redefines isValue is
	refused by key:value: and by WeakIdentityKeyDictionary >> at:put: too; nil and identity objects
	of every kind are stored (a simulated clear writes nil); the value part takes any object, by
	reflection too; an ephemeron key:value: made has no indexed part, so basicAt:put: writes
	nothing (an indexed slot would lie after the named ones, never the key)."
	| key ephemeron textRefusal disguised disguisedRefusal |
	key := WeakElementFixture number: 1.
	ephemeron := Ephemeron key: key value: 2.
	WeakElementFixture valuesOfEveryKind do: [ :value |
		self should: [ ephemeron instVarAt: 1 put: value ] raise: InvalidArgument.
		self assert: ephemeron key == key ].
	textRefusal := [ ephemeron instVarAt: 1 put: 'text' ] on: InvalidArgument do: [ :e | e return: e messageText ].
	self assert: textRefusal equals: 'Ephemeron refuses a value as its key (an instance of String): a value has no lifetime to end (ADR-023 A.3, D47)'.
	disguised := WeakDisguisedValue number: 5.
	self deny: disguised isValue.
	disguisedRefusal := [ Ephemeron key: disguised value: 1 ] on: InvalidArgument do: [ :e | e return: e messageText ].
	self assert: disguisedRefusal equals: 'Ephemeron refuses a value as its key (an instance of WeakDisguisedValue): a value has no lifetime to end (ADR-023 A.3, D47)'.
	self should: [ ephemeron instVarAt: 1 put: disguised ] raise: InvalidArgument.
	self should: [ WeakIdentityKeyDictionary new at: disguised put: 1 ] raise: InvalidArgument.
	self assert: ephemeron key == key.
	WeakElementFixture identityObjectsOfEveryKind do: [ :each |
		self assert: (ephemeron instVarAt: 1 put: each) == each ].
	self assert: (ephemeron instVarAt: 1 put: key) == key.
	WeakElementFixture valuesOfEveryKind do: [ :value |
		self assert: (ephemeron instVarAt: 2 put: value) == value ].
	self assert: (ephemeron instVarAt: 2 put: disguised) == disguised.
	self assert: ephemeron basicSize equals: 0.
	self should: [ ephemeron basicAt: 1 put: 3 ] raise: SubscriptOutOfBounds.
	self assert: ephemeron key == key.
	self assert: ephemeron value == disguised
]

{ #category : #tests }
EphemeronTest >> testRegionZeroHoldsStrongly [
	"C.2 (ADR-023 B.2, D.1): an Ephemeron of region 0 — WeakElementFixture's, made by its class-side
	initialize at boot — keeps its key, which only its own value part reaches, through the image's
	save and load and every collection: a clear would be a write no orec records."
	| ephemeron |
	ephemeron := WeakElementFixture regionZeroEphemeron.
	RuntimeDiagnostics collectGarbage.
	self deny: ephemeron isCleared.
	self assert: ephemeron key number equals: 0.
	self assert: ephemeron value first == ephemeron key.
	self assert: ((RuntimeDiagnostics ownerOf: ephemeron) at: 1) equals: #image
]

{ #category : #tests }
EphemeronTest >> testStrongInsideATransactionAndInASharedRegion [
	"C.3 a and C.2 (ADR-023 B.2, D.1): an ephemeron whose key only its own value part reaches keeps
	both through a forced collection while its owner is inside a transaction attempt — and is
	cleared by the first collection after the commit —, and keeps them for good in a shared
	region."
	| holder clearedInside shared sharedEphemeron |
	holder := Array new: 1.
	clearedInside := Transaction atomic: [
		holder at: 1 put: EphemeronTest ephemeronWithTransientKey.
		RuntimeDiagnostics collectGarbage.
		(holder at: 1) isCleared ].
	self deny: clearedInside.
	RuntimeDiagnostics collectGarbage.
	self assert: (holder at: 1) isCleared.
	shared := SharedRegion create.
	sharedEphemeron := shared allocateDuring: [ EphemeronTest ephemeronWithTransientKey ].
	self assert: ((RuntimeDiagnostics ownerOf: sharedEphemeron) at: 1) equals: #shared.
	RuntimeDiagnostics collectGarbage.
	self deny: sharedEphemeron isCleared.
	self assert: sharedEphemeron key number equals: 77
]
