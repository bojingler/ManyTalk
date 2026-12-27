"Conformance tests for equality across the branches and the protected selectors (§1.7.4, §28.3;
rows F-34.3-347 to F-34.3-357, F-34.3-377 and F-34.3-378): the runtime decides = with a value on
either side, so that an = method of an identity class runs between two identity objects alone; ~=
negates the answer of the receiver's own =; ==, ~~, ~= and identityHash are methods of no class,
nor are = and hash of a value; what super sends, perform: and the reflective queries answer for
them; a class is an identity object; an exception class has no value class beneath it; and stand-ins
of remote objects, which compare by identity on either side (§1.12; F-34.3-889, F-34.3-898). The
fixtures count the activations of their =. The suite runs me under the reference executor and
under --parallel --jit on, where the loops repeat each send with its caches warm. A test that shows
all of a row names it with a <conforms: 'ID'> pragma; the four without one show §1.7.4 where the
rows do not ask: a send of the runtime's own, and a ~= whose = waits, runs again or is left."
Class {
	#name : #IdentityEqualityTest,
	#superclass : #TestCase,
	#category : 'Conformance-Values'
}

{ #category : #tasks }
IdentityEqualityTest class >> differsReading: aCell named: aString [
	"Inside Transaction atomic:, a ~= whose = reads both elements of aCell, waiting at the
	checkpoint #equalHalfway between the two, and answers whether they are equal: the answer ->
	the activations of = that the attempt which committed counts."
	| wrapper |
	Processor activeProcess name: aString.
	wrapper := ConformanceWrapper answering: [ :other | | first |
		first := aCell at: 1.
		Checkpoint reach: #equalHalfway.
		first = (aCell at: 2) ].
	^ Transaction atomic: [ | differs |
		differs := wrapper ~= ConformanceWrapper new.
		differs -> wrapper activations ]
]

{ #category : #support }
IdentityEqualityTest >> values [
	"One value of each representation: immediates, nil, true and false, values of the kernel's
	domains and of a declared class."
	^ { 42. $a. 2.5. nil. true. false. 'text'. #symbol. 1 / 2. 2 raisedTo: 100. ConformanceMeasure amount: 7 }
]

{ #category : #support }
IdentityEqualityTest >> freshName: aPrefix [
	"A Symbol beginning with aPrefix that names no global."
	| var index |
	index := 1.
	[ Smalltalk includesKey: (aPrefix , index printString) asSymbol ] whileTrue: [ index := index + 1 ].
	^ (aPrefix , index printString) asSymbol
]

{ #category : #tests }
IdentityEqualityTest >> testAnIdentityObjectEqualsNoValue [
	<conforms: 'F-34.3-347'>
	| values |
	values := self values.
	1 to: 200 do: [ :i |
		| a b |
		a := ConformanceWrapper new.
		b := ConformanceWrapper new.
		self deny: a = 42.
		self deny: a = nil.
		self deny: a = 'text'.
		self deny: a = (ConformanceMeasure amount: i).
		self deny: 42 = a.
		1 to: values size do: [ :index |
			self deny: a = (values at: index).
			self deny: (values at: index) = a ].
		self assert: 0 equals: a activations.
		self assert: a = b.
		self assert: 1 equals: a activations.
		self assert: 0 equals: b activations.
		"A class is an identity object, a value's class too (§1.11)."
		self assert: a = SmallInteger.
		self assert: 2 equals: a activations ]
]

{ #category : #tests }
IdentityEqualityTest >> testTwoStandInsOfOneObjectAreTheObjectWithoutItsHome [
	<conforms: 'F-34.3-889'>
	"§1.12: what a stand-in answers itself needs no home. The unrouted class has none that could be reached."
	{ RemoteStandInFixture. RemoteStandInUnroutedFixture } do: [ :class |
		| oid one another |
		oid := #[0 1 2 3 4 5 6 7 8 9 10 11 12 13 14 15].
		one := RemoteStandIn for: class oid: oid timeline: 7.
		another := RemoteStandIn for: class oid: oid copy timeline: 7.
		self assert: one == another.
		self deny: one ~~ another.
		self assert: one identityHash equals: another identityHash.
		self assert: (IdentitySet new add: one; add: another; yourself) size equals: 1.
		self assert: one class == class.
		self deny: one = 3.
		self deny: 3 = one ].
	self should: [ (RemoteStandIn for: RemoteStandInUnroutedFixture oid: (ByteArray new: 16) timeline: 7) balance ] raise: RemoteRouteMissing
]

{ #category : #tests }
IdentityEqualityTest >> testAnObjectThatAgreesWithEverythingEqualsNoStandIn [
	<conforms: 'F-34.3-898'>
	"§1.12: with a stand-in on either side = answers what == answers and ~= the negation. The =
	of the other object's class is not activated, through perform: and super neither, a class's own = that
	sends super = among them. And nothing is sent: the stand-in's class has no route, so that a message
	passed on signals RemoteRouteMissing."
	| standIn a b c |
	standIn := RemoteStandIn for: RemoteStandInUnroutedFixture oid: #[1 2 3 4 5 6 7 8 9 10 11 12 13 14 15 16] timeline: 1.
	a := ConformanceWrapper new.
	b := ConformanceTaggedWrapper tag: true answering: true.
	c := ConformanceTargetWrapper on: standIn.
	1 to: 200 do: [ :i |
		self assert: (a = standIn) == false.
		self assert: (standIn = a) == false.
		self assert: (a ~= standIn) == true.
		self assert: (standIn ~= a) == true.
		self assert: (a perform: #= with: standIn) == false.
		self assert: (a perform: #~= with: standIn) == true.
		self assert: (standIn perform: #= withArguments: { a }) == false.
		self assert: (standIn perform: #~= withArguments: { a }) == true.
		self assert: (b superEquals: standIn) == false.
		self assert: (b superDiffers: standIn) == true.
		self assert: (c = a) == false.
		self assert: (c ~= a) == true ].
	self assert: 0 equals: a activations.
	self assert: 0 equals: b activations.
	self assert: 0 equals: b ownActivations.
	self assert: 0 equals: c activations.
	self assert: a = b.
	self assert: 1 equals: a activations.
	c setTarget: b.
	self assert: c = a.
	self assert: 1 equals: c activations.
	self should: [ standIn activations ] raise: RemoteRouteMissing
]

{ #category : #tests }
IdentityEqualityTest >> testAnIdentityObjectEqualsNoValueThroughSuperAndReflection [
	<conforms: 'F-34.3-348'>
	"A super send of =, whose call site is compiled once for every argument, answers an identity
	argument, a value and an identity argument again; every perform: form, Message sendTo: and a
	send the runtime makes from an actor's message decide as the ordinary send."
	| a b |
	a := ConformanceTaggedWrapper tag: true answering: true.
	b := ConformanceWrapper new.
	1 to: 200 do: [ :i |
		self assert: (a superEquals: b).
		self assert: i equals: a activations.
		self values do: [ :each |
			self deny: (a superEquals: each).
			self deny: (a perform: #= with: each).
			self deny: (a perform: #= withArguments: { each }).
			self deny: ((Message selector: #= arguments: { each }) sendTo: a).
			self deny: (each perform: #= with: a).
			self deny: (each perform: #= withArguments: { a }).
			self assert: (a perform: #~= with: each).
			self assert: (a perform: #~= withArguments: { each }).
			self assert: (each perform: #~= with: a).
			self assert: (a superDiffers: each) ].
		self assert: i equals: a activations.
		self assert: 0 equals: a ownActivations ].
	self assert: (a perform: #= with: b).
	self assert: 1 equals: a ownActivations
]

{ #category : #tests }
IdentityEqualityTest >> testARequestOfEqualityDecidesAsASend [
	"§1.7.4, however the comparison is made: the runtime itself sends the selector of an actor's
	message to the behaviour (§15.5). = and ~= with a value activate nothing, with an identity
	object — a class, which crosses as itself — once each."
	| control actor |
	control := Actor spawn: ConformanceWrapper with: (ActorSpec named: 'equality').
	actor := control reference.
	[ self assert: false equals: (actor request: #= with: 42) value.
	self assert: true equals: (actor request: #~= with: 42) value.
	self assert: false equals: (actor request: #= with: nil) value.
	self assert: true equals: (actor request: #~= with: 'text') value.
	self assert: 0 equals: (actor request: #activations) value.
	self assert: true equals: (actor request: #= with: Object) value.
	self assert: 1 equals: (actor request: #activations) value.
	self assert: false equals: (actor request: #~= with: Object) value.
	self assert: 2 equals: (actor request: #activations) value ]
		ensure: [ control close ]
]

{ #category : #tests }
IdentityEqualityTest >> testAHashedCollectionKeepsTheBranchesApart [
	<conforms: 'F-34.3-349'>
	"The wrapper's hash is that of 42 and its = answers true for everything it is asked, which is
	never a value."
	| asked wrapper bag var set var dictionary |
	asked := OrderedCollection new.
	wrapper := ConformanceWrapper answering: [ :other | asked add: other. true ].
	self assert: 42 hash equals: wrapper hash.
	set := Set with: wrapper.
	self deny: (set includes: 42).
	self assert: (set includes: wrapper).
	set add: 42.
	self assert: 2 equals: set size.
	set := Set with: 42.
	self deny: (set includes: wrapper).
	set add: wrapper.
	self assert: 2 equals: set size.
	dictionary := Dictionary new at: wrapper put: #wrapper; yourself.
	self assert: #none equals: (dictionary at: 42 ifAbsent: [ #none ]).
	dictionary at: 42 put: #value.
	self assert: #wrapper equals: (dictionary at: wrapper).
	self assert: #value equals: (dictionary at: 42).
	dictionary := Dictionary new at: 42 put: #value; yourself.
	self assert: #none equals: (dictionary at: wrapper ifAbsent: [ #none ]).
	bag := Bag with: wrapper.
	self assert: 0 equals: (bag occurrencesOf: 42).
	self deny: ((OrderedCollection with: wrapper) includes: 42).
	self deny: ({ 42 } includes: wrapper).
	self assert: (asked allSatisfy: [ :each | each == wrapper ])
]

{ #category : #tests }
IdentityEqualityTest >> testNoClassDefinesAProtectedSelector [
	<conforms: 'F-34.3-350'>
	"Both ways a definition arrives: its source, which the compiler refuses, and a method compiled
	under another selector, which the installation refuses with ProtectedSemanticsError. The root
	classes and the metaclasses are refused alike. = and hash are refused in the value branch and in
	Object; an identity class takes both."
	| binary unary probe |
	binary := Compiler compile: 'probe: anObject ^ true' in: Object classified: #probes.
	unary := Compiler compile: 'probe ^ 7' in: Object classified: #probes.
	{ ConformanceWrapper. ConformanceWrapper class. ConformanceMeasure. ConformanceMeasure class. Object. Object class. IdentityObject. ValueObject. Boolean } do: [ :behavior |
		| epoch |
		epoch := RuntimeDiagnostics codeModificationEpoch.
		#(#== #~~ #~=) do: [ :selector |
			self should: [ Compiler compile: selector , ' anObject ^ true' in: behavior classified: #comparing ] raise: CompilationError.
			self should: [ behavior addSelector: selector withMethod: binary ] raise: ProtectedSemanticsError.
			self deny: (behavior includesSelector: selector) ].
		self should: [ Compiler compile: 'identityHash ^ 7' in: behavior classified: #comparing ] raise: CompilationError.
		self should: [ behavior addSelector: #identityHash withMethod: unary ] raise: ProtectedSemanticsError.
		self deny: (behavior includesSelector: #identityHash).
		self assert: epoch equals: RuntimeDiagnostics codeModificationEpoch ].
	{ Object. ValueObject. ConformanceMeasure. Boolean. True. Integer. SmallInteger. String } do: [ :class |
		self should: [ class addSelector: #= withMethod: binary ] raise: ProtectedSemanticsError.
		self should: [ class addSelector: #hash withMethod: unary ] raise: ProtectedSemanticsError.
		self deny: (class includesSelector: #=).
		self deny: (class includesSelector: #hash) ].
	probe := ConformanceForwarder new.
	[ ConformanceForwarder addSelector: #= withMethod: binary.
	ConformanceForwarder addSelector: #hash withMethod: unary.
	self assert: probe = ConformanceForwarder new.
	self deny: probe = 7.
	self assert: 7 equals: probe hash ]
		ensure: [
			#(#= #hash) do: [ :selector |
				(ConformanceForwarder includesSelector: selector) ifTrue: [ ConformanceForwarder removeSelector: selector ] ] ].
	self deny: probe = ConformanceForwarder new
]

{ #category : #tests }
IdentityEqualityTest >> testTheNegationsNegate [
	<conforms: 'F-34.3-351'>
	"~= negates =, and ~~ negates ==, for two values, two identity objects and one of each in both
	orders, as a special send, through perform: in its forms and through super."
	| o p tagged measure half other operands |
	o := OrderedCollection new.
	p := OrderedCollection new.
	tagged := ConformanceTaggedWrapper tag: false answering: true.
	measure := ConformanceMeasure amount: 7.
	half := 1 / 2.
	other := 3 / 6.
	operands := { 3. 4. 3.0. 0.0. 0.0 negated. $a. nil. true. half. other. 'text'. #text. measure. ConformanceMeasure amount: 7. o. p. (OrderedCollection with: 1). tagged. Object. Object class }.
	1 to: 40 do: [ :i |
		operands do: [ :a |
			operands do: [ :b |
				self assert: (a = b) not equals: a ~= b.
				self assert: (a == b) not equals: a ~~ b.
				self assert: a = b equals: (a perform: #= with: b).
				self assert: a == b equals: (a perform: #== with: b).
				self assert: a ~= b equals: (a perform: #~= with: b).
				self assert: a ~~ b equals: (a perform: #~~ with: b).
				self assert: a = b equals: (a perform: #= withArguments: { b }).
				self assert: a == b equals: (a perform: #== withArguments: { b }).
				self assert: a ~= b equals: (a perform: #~= withArguments: { b }).
				self assert: a ~~ b equals: (a perform: #~~ withArguments: { b }).
				a == b ifTrue: [ self assert: ((a = b) | (a == tagged)) ] ].
			{ tagged. measure } do: [ :sender |
				self assert: (sender == a) not equals: (sender superNotIdentical: a).
				self assert: (sender = a) not equals: (sender superDiffers: a) ] ] ].
	"What the runtime decides, itself."
	self assert: 3 == 3.
	self deny: 3 == 4.
	self assert: half == other.
	self assert: 0.0 = 0.0 negated.
	self deny: 0.0 == 0.0 negated.
	self assert: 3 = 3.0.
	self assert: 3 ~~ 3.0.
	self assert: o ~~ p.
	self assert: o = p.
	self assert: o == o.
	self assert: nil == nil.
	self deny: nil == o.
	self assert: Object == Object.
	self deny: Object == Object class
]

{ #category : #tests }
IdentityEqualityTest >> testNotEqualNegatesTheReceiversEquality [
	<conforms: 'F-34.3-352'>
	1 to: 200 do: [ :i |
		| a b |
		a := ConformanceWrapper new.
		b := ConformanceWrapper new.
		self assert: a ~= 42.
		self assert: 42 ~= a.
		self assert: a ~= nil.
		self assert: nil ~= a.
		self assert: a ~= 'text'.
		self assert: 0 equals: a activations.
		self deny: a ~= b.
		self assert: 1 equals: a activations.
		self assert: 0 equals: b activations.
		self assert: (ConformanceWrapper answering: false) ~= b ]
]

{ #category : #tests }
IdentityEqualityTest >> testNotEqualWhoseEqualityWaits [
	"§1.7.4: the negation belongs to the answer of the send of =. It is there when the process waits
	inside = and is run again, and = is activated once."
	#(true false) do: [ :answer |
		| wrapper |
		wrapper := ConformanceWrapper answering: [ :other | [ answer ] future value ].
		self assert: answer not equals: wrapper ~= ConformanceWrapper new.
		self assert: answer not equals: (wrapper perform: #~= with: ConformanceWrapper new).
		self assert: 2 equals: wrapper activations ]
]

{ #category : #tests }
IdentityEqualityTest >> testNotEqualInAnAttemptThatRunsAgain [
	"§1.7.4, §16.5. The first attempt is held inside the = of a ~=, where it has read 0; another transaction then
	writes both elements, so that the attempt fails validation there and runs again: the negation
	waiting below the = goes with it, and the answer is one negation of the second attempt's =."
	| cells script var task |
	cells := SharedStorage size: 2 initial: 0.
	script := ScheduleScript named: #notEqualRunsAgain.
	script checkpoint: #equalHalfway for: 'attempt352' occurrence: 1.
	script checkpoint: #written352.
	script order: #written352 before: #equalHalfway.
	self runSchedule: script during: [
		task := Task execute: [ IdentityEqualityTest differsReading: cells named: 'attempt352' ].
		Checkpoint await: #equalHalfway.
		Transaction atomic: [
			cells at: 1 put: 1.
			cells at: 2 put: 2 ].
		Checkpoint reach: #written352.
		self assert: true -> 1 equals: task observation value ]
]

{ #category : #tests }
IdentityEqualityTest >> testNotEqualWhoseEqualityEndsOtherwise [
	"§1.7.4: an answer a handler supplies to a signal inside = by resuming it is an answer of = and is
	negated; what leaves the ~= — a handler's return:, a non-local return — takes no answer of = and
	is not."
	| other var wrapper |
	other := ConformanceWrapper new.
	wrapper := ConformanceWrapper answering: [ :each | Warning signal: 'which?' ].
	self deny: ([ wrapper ~= other ] on: Warning do: [ :e | e resume: true ]).
	self assert: ([ wrapper ~= other ] on: Warning do: [ :e | e resume: false ]).
	self assert: ([ wrapper ~= other ] on: Warning do: [ :e | e return: true ]).
	self assert: #left equals: ([ wrapper ~= other ] on: Warning do: [ :e | e return: #left ]).
	self assert: #outside equals: (self leaveNotEqualWith: #outside).
	self assert: true equals: (self leaveNotEqualWith: true).
	wrapper := ConformanceWrapper answering: [ :each | [ Warning signal: 'which?'. true ] on: Warning do: [ :e | e return: false ] ].
	self assert: wrapper ~= other.
	wrapper := ConformanceWrapper answering: [ :each | [ Error signal: 'no answer' ] on: Error do: [ :e | e retryUsing: [ true ] ] ].
	self deny: wrapper ~= other
]

{ #category : #support }
IdentityEqualityTest >> leaveNotEqualWith: anObject [
	"A ~= left by a non-local return from inside its =: answers anObject."
	(ConformanceWrapper answering: [ :each | ^ anObject ]) ~= ConformanceWrapper new.
	^ #notLeft
]

{ #category : #tests }
IdentityEqualityTest >> testNotEqualNeedsABoolean [
	<conforms: 'F-34.3-353'>
	"The failure is the sender's: = has returned, and the statement of the ~= signals. What = did
	is done, its ensure: blocks among it, and a handler = set up is not asked."
	| other |
	other := ConformanceWrapper new.
	{ 3. nil. #maybe. Object. other } do: [ :answer |
		| wrapper done text |
		done := OrderedCollection new.
		wrapper := ConformanceWrapper answering: [ :each |
			[ [ answer ] ensure: [ done add: #equal ] ] on: Error do: [ :e | e return: true ] ].
		text := [ | differs |
			differs := wrapper ~= other.
			done add: #answered.
			differs ]
			on: Error
			do: [ :e |
				done add: #failed.
				self assert: (e isKindOf: Error).
				e return: e messageText ].
		self assert: #(#equal #failed) asArray equals: done asArray.
		self assert: (text includesSubstring: '~= needs a Boolean') description: text printString.
		self should: [ wrapper perform: #~= with: other ] raise: Error.
		self should: [ [ wrapper ~= other ] on: Error do: [ :e | e resume: true ] ] raise: Error.
		self assert: #again equals: ([ wrapper ~= other ] on: Error do: [ :e | e retryUsing: [ #again ] ]).
		"= itself answers what its method answers."
		self assert: answer == (wrapper = other) ]
]

{ #category : #tests }
IdentityEqualityTest >> testSuperNotEqualNegatesTheReceiversOwnEquality [
	<conforms: 'F-34.3-354'>
	#(true false) do: [ :own |
		| tagged other |
		tagged := ConformanceTaggedWrapper tag: own answering: own not.
		other := ConformanceWrapper new.
		1 to: 100 do: [ :i |
			self assert: own not equals: (tagged superDiffers: other).
			self assert: i equals: tagged ownActivations.
			self assert: i - 1 equals: tagged activations.
			self assert: own equals: (tagged differsAbove: other).
			self assert: i equals: tagged ownActivations.
			self assert: i equals: tagged activations ] ]
]

{ #category : #tests }
IdentityEqualityTest >> testSuperOfAProtectedSelectorIsTheSendToSelf [
	<conforms: 'F-34.3-355'>
	"In a method of an identity class ==, ~~ and identityHash, in one of a value class all six. A
	class without a superclass: mt-interp's interpreter tests, a_super_send_of_a_protected_selector."
	| tagged measure same |
	tagged := ConformanceTaggedWrapper new.
	measure := ConformanceMeasure amount: 7.
	same := ConformanceMeasure amount: 7.
	1 to: 100 do: [ :i |
		self assert: (tagged superIdentical: tagged).
		self deny: (tagged superIdentical: measure).
		self deny: (tagged superNotIdentical: tagged).
		self assert: (tagged superNotIdentical: measure).
		self assert: tagged identityHash equals: tagged superIdentityHash.
		self assert: (measure superEquals: same).
		self deny: (measure superEquals: (ConformanceMeasure amount: i + 7)).
		self deny: (measure superEquals: tagged).
		self deny: (measure superDiffers: same).
		self assert: (measure superDiffers: tagged).
		self assert: (measure superIdentical: same).
		self deny: (measure superIdentical: tagged).
		self deny: (measure superNotIdentical: same).
		self assert: (measure superNotIdentical: tagged).
		self assert: measure hash equals: measure superHash.
		self assert: measure identityHash equals: measure superIdentityHash ].
	self assert: 0 equals: tagged activations + tagged ownActivations
]

{ #category : #tests }
IdentityEqualityTest >> testReflectiveQueriesAboutProtectedSelectors [
	<conforms: 'F-34.3-356'>
	"Understood by every object, defined by no class, no method found; a reflective send answers
	what the ordinary send answers."
	{ { ConformanceWrapper. ConformanceWrapper new. #() }.
		{ ConformanceForwarder. ConformanceForwarder new. #() }.
		{ OrderedCollection. OrderedCollection new. #() }.
		{ Metaclass. Object class. #() }.
		{ ConformanceMeasure. ConformanceMeasure amount: 7. #(#= #hash) }.
		{ SmallInteger. 7. #(#= #hash) }.
		{ UndefinedObject. nil. #(#= #hash) }.
		{ String. 'text'. #(#= #hash) } } do: [ :each |
		| class instance |
		class := each at: 1.
		instance := each at: 2.
		(#(#== #~~ #~= #identityHash) , (each at: 3)) do: [ :selector |
			self assert: (class canUnderstand: selector).
			self assert: (instance respondsTo: selector).
			class withAllSuperclasses do: [ :behavior |
				self deny: (behavior includesSelector: selector).
				self deny: (behavior selectors includes: selector).
				self deny: (behavior methodDictionary includesKey: selector).
				self assert: (behavior canUnderstand: selector) ].
			self assert: nil equals: (class lookupSelector: selector).
			self assert: #none equals: (class compiledMethodAt: selector ifAbsent: [ #none ]).
			self should: [ class compiledMethodAt: selector ] raise: KeyNotFound.
			self should: [ class removeSelector: selector ] raise: KeyNotFound ].
		self assert: instance identityHash equals: (instance perform: #identityHash).
		self assert: instance hash equals: (instance perform: #hash).
		self values , { class } do: [ :argument |
			self assert: instance = argument equals: (instance perform: #= with: argument).
			self assert: instance ~= argument equals: (instance perform: #~= with: argument).
			self assert: instance == argument equals: (instance perform: #== with: argument).
			self assert: instance ~~ argument equals: (instance perform: #~~ with: argument) ] ].
	self deny: (OrderedCollection canUnderstand: #conformanceNoSuchSelector)
]

{ #category : #tests }
IdentityEqualityTest >> testReflectiveQueriesAboutAnIdentityClassesOwnEquality [
	<conforms: 'F-34.3-357'>
	| forwarder |
	#(#= #hash) do: [ :selector |
		self assert: (ConformanceWrapper includesSelector: selector).
		self assert: ConformanceWrapper >> selector == (ConformanceWrapper lookupSelector: selector).
		self assert: ConformanceTaggedWrapper >> selector == (ConformanceTaggedWrapper lookupSelector: selector).
		self deny: (ConformanceForwarder includesSelector: selector).
		self assert: (ConformanceForwarder canUnderstand: selector).
		self assert: (IdentityObject includesSelector: selector).
		self assert: IdentityObject >> selector == (ConformanceForwarder lookupSelector: selector) ].
	forwarder := ConformanceForwarder new.
	1 to: 100 do: [ :i |
		self assert: #forwarded equals: forwarder conformanceNoSuchSelector.
		self assert: true equals: forwarder == forwarder.
		self assert: true equals: (forwarder ~~ i).
		self assert: true equals: (forwarder ~= i).
		self assert: false equals: (forwarder ~= forwarder).
		self assert: true equals: (forwarder ~= ConformanceForwarder new).
		self assert: false equals: (forwarder = i).
		self assert: forwarder identityHash isInteger.
		self assert: forwarder identityHash equals: (forwarder perform: #identityHash).
		self assert: forwarder identityHash equals: forwarder hash ]
]

{ #category : #tests }
IdentityEqualityTest >> testAClassIsAnIdentityObject [
	<conforms: 'F-34.3-377'>
	| first second callable control |
	first := ValueClass named: #ConformanceDeclared fields: #(x y) equalityKey: #(x y).
	second := ValueClass named: #ConformanceDeclared fields: #(x y) equalityKey: #(x y).
	self deny: first == second.
	self deny: first = second.
	self assert: first ~~ second.
	self assert: first ~= second.
	self assert: first == first.
	self assert: first = first.
	self assert: 1 equals: (Set with: first with: first) size.
	self assert: 2 equals: (Set with: first with: second) size.
	{ 42. nil. 'text'. #(1 2). (first fromFields: #(1 2)) } do: [ :value |
		self assert: value isValue.
		self deny: value class isValue.
		self deny: value class = value ].
	"A class reference crosses every boundary as itself: an argument, a safe callable's capture, a
	message's argument and its reply, a future's result."
	self assert: ([ :class | class ] value: first) == first.
	self assert: (({ first } parallelCollect: [ :class | class ]) at: 1) == first.
	self assert: (Task execute: [ first ]) observation value == first.
	self assert: [ first ] future value == first.
	callable := [ first ] asSafeCallable.
	self assert: callable value == first.
	self assert: [ callable value ] future value == first.
	control := Actor spawn: ConformanceEcho with: (ActorSpec named: 'echo').
	[ self assert: (control reference request: #echo: with: first) value == first.
	self assert: (control reference request: #echo: with: second) value == second ]
		ensure: [ control close ]
]

{ #category : #tests }
IdentityEqualityTest >> testAnExceptionIsAnIdentityObject [
	<conforms: 'F-34.3-378'>
	"No value class lies beneath an exception class (§1.11), declared at run time or read from a
	header; two exceptions with equal fields are two objects."
	| name before first second |
	name := self freshName: 'ConformanceValueFault'.
	before := Smalltalk allClasses size.
	{ #Exception. #Error. #ZeroDivide } do: [ :superclass |
		self should: [ Behavior primDefine: { #name -> name. #superclass -> superclass. #kind -> #value. #fields -> #() } ] raise: InvalidDeclaration.
		self should: [ Behavior primDefine: { #name -> name. #superclass -> superclass. #kind -> #abstract } ] raise: InvalidDeclaration ].
	self deny: (Smalltalk includesKey: name).
	self assert: before equals: Smalltalk allClasses size.
	first := Error new messageText: 'equal'; yourself.
	second := Error new messageText: 'equal'; yourself.
	self assert: first messageText equals: second messageText.
	self deny: first == second.
	self deny: first = second.
	self assert: first ~= second.
	self deny: first isValue
]
