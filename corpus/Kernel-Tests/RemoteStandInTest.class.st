"The stand-in of a remote object (ADR-T01 B.1, D.1-D.4, F row H1; the decision T10; slice
tessera-hood-standin): an object of the remote object's own class marked by
the header bit H0.6, which the virtual machine dispatches into RemoteStandIn's own protocol and
otherwise forwards to its class's remoteForward:arguments:to:, without a Message and without
doesNotUnderstand:. The fixture RemoteStandInFixture answers every forward with the read-only
record { selector. arguments. standIn }; RemoteStandInUnroutedFixture defines no route. The tests
check what a stand-in answers itself (class, isKindOf:, respondsTo:, the local printString, oid
and timeline, the header queries basicIsInRegion and basicIsShared, false wherever it was made),
what it forwards (an unknown selector with its arguments, instVarAt:, basicAt:, basicSize,
also inside Transaction atomic:), what its five perform: forms send again (#== and #~~ answered by
the runtime, D190; its own protocol; any other selector forwarded as itself; a wrong count refused
here), its identity by OID and timeline (==, =, hash, an IdentitySet and a Set), its crossing of an actor
request, a future and a shared cell, the maker's refusals,
that basicNew of a remote class makes an ordinary resident while the two kernel classes are
abstract, and the copies (ADR-T01 D.11, the decisions T53 to T57; D174 (3) as amended): a stand-in's
deepCopy, level1Copy and a local deep copy meeting it go to its class's remoteCopyOf:mode:in: in
modes #deep, #level1 and #inGraph, one copy per stand-in in a deep copy; an unrouted stand-in's
copies signal RemoteRouteMissing; a DeepCopyRefused is answered by deepCopyIfRefused:'s block and
crosses a transaction's boundary as itself; a resident is deep-copied as an identity object is,
keeping sharing and cycles, and its level1Copy keeps the stand-ins it meets; a deep copy asks a
route only once its walk is complete (D180; RemoteDeepCopies): outside the transaction that walks a
shared graph, inside the caller's, its copy put in a slot, a member's and a key's place
(describesRemoteObjects finds the remote objects). They run under both executors and under both
Level 0 modes."
Class {
	#name : #RemoteStandInTest,
	#superclass : #TestCase,
	#category : 'Kernel-Tests'
}

{ #category : #support }
RemoteStandInTest >> oid [
	^ #[0 1 2 3 4 5 6 7 8 9 10 11 12 13 14 15]
]

{ #category : #support }
RemoteStandInTest >> otherStandIn [
	^ RemoteStandIn for: RemoteStandInFixture oid: #[15 14 13 12 11 10 9 8 7 6 5 4 3 2 1 0] timeline: 7
]

{ #category : #support }
RemoteStandInTest >> placeholdersIn: aCollection [
	"How many of aCollection's elements are a deep copy's placeholders (RemoteCopyPlaceholder)."
	^ (aCollection select: [ :each | (Behavior classOf: each) == RemoteCopyPlaceholder ]) size
]

{ #category : #support }
RemoteStandInTest >> standIn [
	^ RemoteStandIn for: RemoteStandInFixture oid: self oid timeline: 7
]

{ #category : #tests }
RemoteStandInTest >> testClassAndReflectionAnswerFromTheRealClass [
	| s |
	s := self standIn.
	self assert: s class == RemoteStandInFixture.
	self assert: (s isKindOf: RemoteStandInFixture).
	self assert: (s isKindOf: RemoteObject).
	self deny: (s isKindOf: RemoteStandIn).
	self deny: (s isKindOf: IdentityObject).
	self assert: (s isMemberOf: RemoteStandInFixture).
	self assert: (s respondsTo: #balance:).
	self assert: (s respondsTo: #copy).
	self deny: (s respondsTo: #oid).
	self deny: (s respondsTo: #frobnicate)
]

{ #category : #tests }
RemoteStandInTest >> testTheProtocolAnswersLocally [
	| s |
	s := self standIn.
	self assert: s yourself == s.
	self deny: s isNil.
	self assert: s notNil.
	self assert: (s ifNil: [ #none ]) == s.
	self assert: (s ifNotNil: [ :x | x ]) == s.
	self assert: (s ifNil: [ #none ] ifNotNil: [ :x | #some ]) equals: #some.
	self deny: s isValue.
	self assert: s isRemote.
	self assert: s oid equals: self oid.
	self assert: (s oid isKindOf: ByteArray).
	self assert: s timeline equals: 7.
	self assert: s printString equals: 'a RemoteStandInFixture (remote 000102030405060708090a0b0c0d0e0f)'.
	self assert: s displayString equals: s printString
]

{ #category : #tests }
RemoteStandInTest >> testAnUnknownSelectorIsForwardedWithItsArguments [
	| s answer |
	s := self standIn.
	answer := s deposit: 5 into: #savings.
	self assert: answer isReadOnly.
	self assert: (answer at: 1) equals: #deposit:into:.
	self assert: (answer at: 2) size equals: 2.
	self assert: ((answer at: 2) at: 1) equals: 5.
	self assert: ((answer at: 2) at: 2) equals: #savings.
	self assert: (answer at: 3) == s.
	self assert: ((s balance) at: 1) equals: #balance.
	self assert: ((s balance) at: 2) size equals: 0
]

{ #category : #tests }
RemoteStandInTest >> testPerformSendsTheSelectorAgain [
	"A stand-in carries Object's five perform: forms (ADR-T01 D.3; ADR-004's note for TESSERA's
	merge): #== and #~~ are answered by the runtime as for every receiver (D190), the protocol
	answers what it defines, any other selector is forwarded as itself, never as perform:, and a
	wrong count is refused here, not forwarded."
	| s one two three |
	s := self standIn.
	self assert: (s perform: #== with: self standIn).
	self deny: (s perform: #== with: self otherStandIn).
	self deny: (s perform: #~~ with: self standIn).
	self assert: (s perform: #~~ withArguments: (Array with: self oid)).
	self assert: (s perform: #class) == RemoteStandInFixture.
	self assert: (s perform: #timeline) equals: 7.
	self assert: (s perform: #isRemote).
	one := s perform: #deposit: withArguments: (Array with: 5).
	self assert: (one at: 1) equals: #deposit:.
	self assert: ((one at: 2) at: 1) equals: 5.
	two := s perform: #transfer:to: with: 5 with: 6.
	self assert: (two at: 1) equals: #transfer:to:.
	self assert: (two at: 2) size equals: 2.
	three := s perform: #move:from:to: with: 1 with: 2 with: 3.
	self assert: (three at: 1) equals: #move:from:to:.
	self assert: ((three at: 2) at: 3) equals: 3.
	self should: [ s perform: #deposit: withArguments: #() ] raise: InvalidArgument.
	self assert: (Transaction atomic: [ (s perform: #deposit: with: 5) at: 1 ]) equals: #deposit:
]

{ #category : #tests }
RemoteStandInTest >> testAPerformedSelectorGoesByItsCharacters [
	"§1.1: a completed Symbol that the program has built is == to the literal. So what the runtime or the
	stand-ins' protocol answers is answered here for it too, = by identity (§1.12) among it, and nothing of
	that is sent to the home. Any other selector is forwarded as the literal."
	| s made answer |
	made := [ :text | | bytes |
		bytes := Symbol basicNew: text size.
		text asByteArray doWithIndex: [ :byte :index | bytes basicAt: index put: byte ].
		bytes complete ].
	s := RemoteStandIn for: RemoteStandInUnroutedFixture oid: self oid timeline: 7.
	self assert: (s perform: (made value: '==') with: s) == true.
	self assert: (s perform: (made value: '=') with: self otherStandIn) == false.
	self assert: (s perform: (made value: '~=') withArguments: { s }) == false.
	self assert: (s perform: (made value: 'class')) == RemoteStandInUnroutedFixture.
	self assert: (s perform: (made value: 'timeline')) equals: 7.
	self assert: (Transaction atomic: [ s perform: (made value: 'isRemote') ]) == true.
	answer := self standIn perform: (made value: 'deposit:') with: 5.
	self assert: (answer at: 1) equals: #deposit:.
	self assert: ((answer at: 2) at: 1) equals: 5
]

{ #category : #tests }
RemoteStandInTest >> testReflectionAndCopyAreForwarded [
	"instVarAt: (which never reads the body) and copy are no part of the protocol; perform: sends its
	selector again, which is forwarded as itself."
	| s performed inspected |
	s := self standIn.
	performed := s perform: #balance: with: 3.
	self assert: (performed at: 1) equals: #balance:.
	self assert: ((performed at: 2) at: 1) equals: 3.
	self assert: (performed at: 3) == s.
	inspected := s instVarAt: 1.
	self assert: (inspected at: 1) equals: #instVarAt:.
	self assert: ((inspected at: 2) at: 1) equals: 1.
	self assert: ((s copy) at: 1) equals: #copy
]

{ #category : #tests }
RemoteStandInTest >> testTheHeaderQueriesAnswerFromTheStandInsHeader [
	"basicIsInRegion and basicIsShared read the stand-in's own header (ADR-T01 D.3 as amended
	2026-12-15): false, a stand-in being immutable, wherever it was made, a shared region's
	allocation included, and nothing is forwarded; the slot accessors stay forwarded, as instVarAt:
	is."
	| s region made |
	s := self standIn.
	self assert: s basicIsInRegion == false.
	self assert: s basicIsShared == false.
	region := SharedRegion create.
	made := region allocateDuring: [ self standIn ].
	self assert: made basicIsInRegion == false.
	self assert: made basicIsShared == false.
	self assert: (s basicSize at: 1) equals: #basicSize.
	self assert: ((s basicAt: 1) at: 1) equals: #basicAt:
]

{ #category : #tests }
RemoteStandInTest >> testEqualityWithAValueIsTheRuntimes [
	"§1.7.4: = with a value on either side is false and ~= true, and nothing goes to the home,
	whatever form sends them."
	| s |
	s := self standIn.
	self assert: (s = 3) == false.
	self assert: (3 = s) == false.
	self assert: (s ~= 'text') == true.
	self assert: (#(1 2) ~= s) == true.
	self assert: (s perform: #= with: #balance) == false
]

{ #category : #tests }
RemoteStandInTest >> testEqualityWithAStandInIsIdentity [
	"§1.12: with a stand-in on either side = answers what == answers, and its hash is its identityHash. The =
	and hash of the class, which agree with everything here, decide within the home alone, and nothing is
	sent: neither class has a route that would answer. So a Set holds the stand-ins of two objects that are
	equal at their home."
	{ RemoteAgreeingFixture. RemoteStandInUnroutedFixture } do: [ :class |
		| one same another |
		one := RemoteStandIn for: class oid: self oid timeline: 7.
		same := RemoteStandIn for: class oid: self oid timeline: 7.
		another := RemoteStandIn for: class oid: #[15 14 13 12 11 10 9 8 7 6 5 4 3 2 1 0] timeline: 7.
		self assert: (one = one) == true.
		self assert: (one = same) == true.
		self assert: (one ~= same) == false.
		self assert: (one = another) == false.
		self assert: (one ~= another) == true.
		self assert: (one perform: #= with: same) == true.
		self assert: (one perform: #~= withArguments: { another }) == true.
		{ class basicNew. IdentityObject new. OrderedCollection new. Object } do: [ :each |
			self assert: (one = each) == false.
			self assert: (each = one) == false.
			self assert: (one ~= each) == true.
			self assert: (each ~= one) == true ].
		self assert: one hash equals: 16r0C0D0E0F.
		self assert: one identityHash equals: 16r0C0D0E0F.
		self assert: (one perform: #hash) equals: 16r0C0D0E0F.
		self assert: (one perform: #hash withArguments: #()) equals: 16r0C0D0E0F.
		self assert: (Transaction atomic: [ { one = same. one = another. one ~= another. one hash = same hash } ]) asArray equals: { true. false. true. true }.
		self assert: (Set new add: one; add: same; add: another; yourself) size equals: 2.
		self assert: ((OrderedCollection with: another with: one) includes: same).
		self assert: (Dictionary new at: one put: 1; at: another put: 2; at: same put: 3; yourself) size equals: 2 ].
	self assert: RemoteAgreeingFixture basicNew = RemoteAgreeingFixture basicNew description: 'two residents ask their class'.
	self assert: RemoteAgreeingFixture basicNew hash equals: 0
]

{ #category : #tests }
RemoteStandInTest >> testAResidentsEqualityIsItsIdentity [
	"RemoteObject's own defaults, as IdentityObject's (§1.7.4: Object has neither)."
	| one other |
	one := RemoteStandInFixture basicNew.
	other := RemoteStandInFixture basicNew.
	self assert: one = one.
	self deny: one = other.
	self assert: one ~= other.
	self assert: one hash equals: one identityHash.
	self deny: one = 3
]

{ #category : #tests }
RemoteStandInTest >> testAResidentsOwnEqualityIsNotAskedAboutAValue [
	"§1, §1.7.4: it counts as an identity object. Its class's = decides against another object, and against a value
	nobody's does: false on either side."
	| one |
	one := RemoteAgreeingFixture basicNew.
	self assert: one = RemoteAgreeingFixture basicNew.
	self assert: one = IdentityObject new.
	self deny: IdentityObject new = one.
	self deny: one == RemoteAgreeingFixture basicNew.
	#(3 'text' nil #(1)) do: [ :value |
		self deny: one = value.
		self deny: value = one.
		self deny: (one perform: #= with: value).
		self assert: one ~= value.
		self assert: value ~= one ]
]

{ #category : #tests }
RemoteStandInTest >> testIdentityIsTheOidAndTheTimeline [
	| a b other elsewhere set |
	a := self standIn.
	b := self standIn.
	other := RemoteStandIn for: RemoteStandInFixture oid: self oid timeline: 8.
	elsewhere := RemoteStandIn for: RemoteStandInFixture oid: #[0 1 2 3 4 5 6 7 8 9 10 11 12 13 14 16] timeline: 7.
	self assert: a == b.
	self deny: a ~~ b.
	self assert: a hash equals: b hash.
	self assert: a identityHash equals: b identityHash.
	self assert: a identityHash equals: 16r0C0D0E0F.
	self deny: a == other.
	self assert: a ~~ other.
	self deny: a == elsewhere.
	self deny: a == self oid.
	self deny: self oid == a.
	self deny: a == RemoteStandInFixture basicNew.
	"The OID's last four bytes, big-endian, modulo 2^30 (TESSERA edition 18 R5.4)."
	self
		assert: (RemoteStandIn for: RemoteStandInFixture oid: #[255 255 255 255 255 255 255 255 0 0 0 0 255 255 255 255] timeline: 0) identityHash
		equals: (2 raisedTo: 30) - 1.
	set := IdentitySet new.
	set add: a; add: b; add: other.
	self assert: set size equals: 2.
	self assert: (set includes: self standIn).
	self deny: (set includes: elsewhere)
]

{ #category : #tests }
RemoteStandInTest >> testAStandInCrossesAnActorRequestAFutureAndASharedCell [
	| s log recorder cell |
	s := self standIn.
	log := SharedStorage size: 4 initial: 0.
	recorder := (Actor spawn: ActorTestRecorder with: (ActorSpec build: [ :spec | spec name: 'standIns'; arguments: log ])) reference.
	self assert: (recorder request: #note: with: s) value == recorder.
	self assert: (log at: 1) equals: 1.
	self assert: (log at: 2) == s.
	self assert: (log at: 2) oid equals: self oid.
	self assert: [ s ] future value == s.
	self assert: [ RemoteStandIn for: RemoteStandInFixture oid: #[0 1 2 3 4 5 6 7 8 9 10 11 12 13 14 15] timeline: 7 ] future value == s.
	cell := SharedStorage size: 1 initial: nil.
	cell at: 1 put: s.
	self assert: [ (cell at: 1) timeline ] future value equals: 7
]

{ #category : #support }
RemoteStandInTest >> requesting: aSelector ofAnActorFor: aClass timeline: anInteger [
	"What goes to the home as an actor that has a stand-in for its receiver gets one request, and what the request answers: a value, or the text of
	its failure."
	| s actor var answer sent |
	s := RemoteStandIn for: aClass oid: self oid timeline: anInteger.
	actor := (Actor spawn: [ s ] asSafeCallable) reference.
	sent := RemoteServedFixture sentDuring: [
		answer := [ (actor request: aSelector) value ] on: Error do: [ :e | e return: e messageText ] ].
	^ { sent asArray. answer }
]

{ #category : #tests }
RemoteStandInTest >> testAnActorsTurnSendsWhatTheProgramHasWritten [
	"§15.12.3: a stand-in is data that all may share, so it can be the receiver of an actor's turns. The runtime's own question before a turn goes to
	the home only where the remote object's class has an answer of its own. Where the home can't be reached, the turn fails at the message
	that was sent."
	| var answer |
	self assert: { #(#balance) asArray. 7 } equals: (self requesting: #balance ofAnActorFor: RemoteServedFixture timeline: 7).
	self assert: { #(#acceptsActorMessage: #balance) asArray. 7 } equals: (self requesting: #balance ofAnActorFor: RemoteChoosyFixture timeline: 7).
	answer := self requesting: #secret ofAnActorFor: RemoteChoosyFixture timeline: 7.
	self assert: #(#acceptsActorMessage:) asArray equals: (answer at: 1).
	self assert: ((answer at: 2) includesSubstring: 'outside its protocol').
	answer := self requesting: #balance ofAnActorFor: RemoteServedFixture timeline: 0.
	self assert: { #(#balance) asArray. 'no home for balance' } equals: answer.
	"Without an actor nobody asks."
	self assert: 8 equals: (RemoteStandIn for: RemoteChoosyFixture oid: self oid timeline: 7) secret
]

{ #category : #tests }
RemoteStandInTest >> testAForwardInsideATransaction [
	| s answer |
	s := self standIn.
	answer := Transaction atomic: [ s deposit: 5 ].
	self assert: (answer at: 1) equals: #deposit:.
	self assert: (answer at: 3) == s.
	self assert: (Transaction atomic: [ s printString ]) equals: s printString.
	self assert: (Transaction atomic: [ (RemoteStandIn for: RemoteStandInFixture oid: self oid timeline: 7) == s ])
]

{ #category : #tests }
RemoteStandInTest >> testAnUnroutedClassSignalsRemoteRouteMissing [
	| s refusal |
	s := RemoteStandIn for: RemoteStandInUnroutedFixture oid: self oid timeline: 1.
	self assert: s class == RemoteStandInUnroutedFixture.
	refusal := [ s reserve: 3. nil ] on: RemoteRouteMissing do: [ :e | e return: e ].
	self assert: refusal notNil.
	self assert: refusal selector equals: #reserve:.
	self assert: refusal className asString equals: 'RemoteStandInUnroutedFixture'.
	self assert: (refusal messageText includesSubstring: 'no route serves').
	self assert: (refusal isKindOf: Error).
	self assert: (ExceptionEscapeSchema for: RemoteRouteMissing) notNil
]

{ #category : #tests }
RemoteStandInTest >> testTheMakerRefusesBeforeAnyEffect [
	self should: [ RemoteStandIn for: Object oid: self oid timeline: 1 ] raise: InvalidArgument.
	self should: [ RemoteStandIn for: OrderedCollection oid: self oid timeline: 1 ] raise: InvalidArgument.
	self should: [ RemoteStandIn for: RemoteObject oid: self oid timeline: 1 ] raise: InvalidArgument.
	self should: [ RemoteStandIn for: RemoteStandIn oid: self oid timeline: 1 ] raise: InvalidArgument.
	self should: [ RemoteStandIn for: RemoteStandInFixture class oid: self oid timeline: 1 ] raise: InvalidArgument.
	self should: [ RemoteStandIn for: RemoteStandInFixture oid: #[1 2 3] timeline: 1 ] raise: InvalidArgument.
	self should: [ RemoteStandIn for: RemoteStandInFixture oid: 'abcdefghijklmnop' timeline: 1 ] raise: InvalidArgument.
	self should: [ RemoteStandIn for: RemoteStandInFixture oid: self oid timeline: -1 ] raise: InvalidArgument.
	self should: [ RemoteStandIn for: RemoteStandInFixture oid: self oid timeline: (2 raisedTo: 64) ] raise: InvalidArgument.
	self should: [ RemoteStandIn for: RemoteStandInFixture oid: self oid timeline: 1.5 ] raise: InvalidArgument.
	self
		assert: (RemoteStandIn for: RemoteStandInFixture oid: self oid timeline: (2 raisedTo: 64) - 1) timeline
		equals: (2 raisedTo: 64) - 1
]

{ #category : #tests }
RemoteStandInTest >> testAStandInTravelsInTheImage [
	"The boot phase made it; the build saved it with its header and every session loads it."
	| persisted |
	persisted := RemoteStandInFixture persisted.
	self assert: persisted class == RemoteStandInFixture.
	self assert: persisted isRemote.
	self assert: persisted oid equals: #[1 2 3 4 5 6 7 8 9 10 11 12 13 14 15 16].
	self assert: persisted timeline equals: 3.
	self assert: persisted identityHash equals: 16r0D0E0F10.
	self assert: persisted == (RemoteStandIn for: RemoteStandInFixture oid: #[1 2 3 4 5 6 7 8 9 10 11 12 13 14 15 16] timeline: 3).
	self assert: ((persisted deposit: 1) at: 3) == persisted
]

{ #category : #tests }
RemoteStandInTest >> testBasicNewMakesAnOrdinaryResident [
	| resident |
	resident := RemoteStandInFixture basicNew.
	self assert: resident class == RemoteStandInFixture.
	self deny: resident isValue.
	self assert: (resident balance: 3; balance) equals: 3.
	self assert: resident printString equals: 'a RemoteStandInFixture'.
	self deny: resident isRemote.
	self assert: (resident respondsTo: #isRemote).
	self assert: self standIn isRemote.
	self should: [ 3 isRemote ] raise: MessageNotUnderstood.
	self assert: resident == resident.
	self assert: resident copy class == RemoteStandInFixture.
	self deny: resident copy == resident.
	self assert: RemoteObject isAbstract.
	self assert: RemoteStandIn isAbstract.
	self deny: RemoteStandInFixture isAbstract.
	self should: [ RemoteObject basicNew ] raise: Error.
	self should: [ RemoteStandIn basicNew ] raise: Error.
	self assert: RemoteObject superclass == Object.
	self assert: RemoteStandIn superclass == RemoteObject
]

{ #category : #tests }
RemoteStandInTest >> testACopyOfAStandInGoesToItsClasssRoute [
	"ADR-T01 D.11: deepCopy is mode #deep, level1Copy mode #level1, a stand-in met by a local deep
	copy mode #inGraph, copied once however often the graph holds it; copy stays a forward."
	| standIn deep level1 holder copy |
	standIn := self standIn.
	deep := standIn deepCopy.
	self assert: (deep at: 1) equals: #copied.
	self assert: (deep at: 2) equals: #deep.
	self assert: (deep at: 3) == standIn.
	level1 := standIn level1Copy.
	self assert: (level1 at: 2) equals: #level1.
	self assert: (level1 at: 3) == standIn.
	holder := Array with: standIn with: (Array with: standIn with: 3).
	copy := holder deepCopy.
	self deny: copy == holder.
	self assert: ((copy at: 1) at: 2) equals: #inGraph.
	self assert: ((copy at: 1) at: 3) == standIn.
	self deny: (copy at: 2) == (holder at: 2).
	self assert: ((copy at: 2) at: 1) == (copy at: 1).
	self assert: ((copy at: 2) at: 2) equals: 3.
	self assert: (standIn copy at: 1) equals: #copy
]

{ #category : #tests }
RemoteStandInTest >> testAnUnroutedStandInsCopiesSignalRemoteRouteMissing [
	"No route serves the class: deepCopy, level1Copy and a deep copy meeting the stand-in signal
	RemoteRouteMissing, naming the copy's selector."
	| unrouted |
	unrouted := RemoteStandIn for: RemoteStandInUnroutedFixture oid: self oid timeline: 7.
	self
		assert: ([ unrouted deepCopy. nil ] on: RemoteRouteMissing do: [ :missing | missing return: missing selector ])
		equals: #deepCopy.
	self
		assert: ([ unrouted level1Copy. nil ] on: RemoteRouteMissing do: [ :missing | missing return: missing selector ])
		equals: #level1Copy.
	self should: [ (Array with: 1 with: unrouted) deepCopy ] raise: RemoteRouteMissing.
	self should: [ unrouted copy ] raise: RemoteRouteMissing
]

{ #category : #tests }
RemoteStandInTest >> testARefusedDeepCopyAnswersTheBlock [
	"ADR-T01 D.11, the decisions T56 and T57: a route's DeepCopyRefused carries its reason, its
	subject and whether a retry may help; deepCopyIfRefused: answers its block's value, given the
	refusal, as the stand-in's own protocol and as Object's for a graph holding the stand-in; a
	graph that is not refused is copied; the refusal crosses a transaction's boundary as itself."
	| refused answer holder copy plain crossed |
	refused := RemoteStandIn for: RemoteStandInFixture oid: self oid timeline: 0.
	answer := refused deepCopyIfRefused: [ :refusal |
		{ refusal reason. refusal subject. refusal isTransient. refusal class } ].
	self assert: (answer at: 1) equals: #fixtureRefusal.
	self assert: (answer at: 2) equals: 0.
	self assert: (answer at: 3).
	self assert: (answer at: 4) == DeepCopyRefused.
	self assert: (refused deepCopyIfRefused: [ #refused ]) equals: #refused.
	holder := Array with: 1 with: refused.
	self assert: (holder deepCopyIfRefused: [ #refused ]) equals: #refused.
	self should: [ holder deepCopy ] raise: DeepCopyRefused.
	copy := (Array with: 1 with: self standIn) deepCopyIfRefused: [ #refused ].
	self assert: ((copy at: 2) at: 2) equals: #inGraph.
	plain := (Array with: 1 with: 2) deepCopyIfRefused: [ #refused ].
	self assert: (plain at: 1) equals: 1.
	self assert: (plain at: 2) equals: 2.
	crossed := [ Transaction atomic: [ refused deepCopy ]. nil ]
		on: DeepCopyRefused
		do: [ :refusal | refusal return: { refusal reason. refusal subject. refusal isTransient } ].
	self assert: (crossed at: 1) equals: #fixtureRefusal.
	self assert: (crossed at: 2) equals: 0.
	self assert: (crossed at: 3)
]

{ #category : #tests }
RemoteStandInTest >> testADeepCopyCopiesAResidentAsAnIdentityObject [
	"D174 (3): a resident, an identity object of the caller's, is copied with what it owns, each
	object once; a stand-in it holds goes to its class's route, once (ADR-T01 D.11)."
	| resident inner copy cyclic cyclicCopy shared sharedCopy holder holderCopy |
	inner := Array with: 1 with: 2.
	resident := RemoteStandInFixture basicNew.
	resident balance: inner.
	copy := resident deepCopy.
	self assert: copy class == RemoteStandInFixture.
	self deny: copy == resident.
	self deny: copy isRemote.
	self deny: copy balance == inner.
	self assert: (copy balance at: 1) equals: 1.
	self assert: (copy balance at: 2) equals: 2.
	self assert: resident balance == inner.
	cyclic := RemoteStandInFixture basicNew.
	cyclic balance: cyclic.
	cyclicCopy := cyclic deepCopy.
	self deny: cyclicCopy == cyclic.
	self assert: cyclicCopy balance == cyclicCopy.
	shared := Array with: resident with: resident.
	sharedCopy := shared deepCopy.
	self deny: (sharedCopy at: 1) == resident.
	self assert: (sharedCopy at: 1) == (sharedCopy at: 2).
	self deny: (sharedCopy at: 1) balance == inner.
	holder := RemoteStandInFixture basicNew.
	holder balance: (Array with: self standIn with: self standIn).
	holderCopy := holder deepCopy.
	self assert: ((holderCopy balance at: 1) at: 2) equals: #inGraph.
	self assert: (holderCopy balance at: 1) == (holderCopy balance at: 2)
]

{ #category : #tests }
RemoteStandInTest >> testALevel1CopyOfAResidentKeepsItsStandIns [
	"ADR-T01 D.11, the decision T54: a resident's level1Copy copies what the caller owns, as
	deepCopy does, and keeps every stand-in it meets as itself, with no route asked (an unrouted
	one too)."
	| unrouted inner resident copy |
	unrouted := RemoteStandIn for: RemoteStandInUnroutedFixture oid: self oid timeline: 7.
	inner := Array with: unrouted with: self standIn.
	resident := RemoteStandInFixture basicNew.
	resident balance: inner.
	copy := resident level1Copy.
	self deny: copy == resident.
	self assert: copy class == RemoteStandInFixture.
	self deny: copy balance == inner.
	self assert: (copy balance at: 1) == unrouted.
	self assert: (copy balance at: 2) == self standIn.
	self assert: resident balance == inner
]

{ #category : #tests }
RemoteStandInTest >> testADeepCopyOfASharedGraphAsksTheRouteAfterItsTransaction [
	"D180 (slice WS-K75) with ADR-T01 D.11: the deep copy of a graph another execution may write
	walks it inside one transaction and defers the stand-ins it meets (RemoteDeepCopies), so each
	reaches its class's route once the walk is complete, outside that transaction, once however
	often the graph holds it; its copy is put in every place the walk kept it — a slot, a member
	of an IdentitySet, a Set and a Bag (its count kept), a key and a value of an IdentityDictionary
	and a Dictionary — and no placeholder is left. The fixture's copies hold the stand-in."
	| standIn other region shared copy record otherRecord identitySet set bag identityDictionary dictionary |
	standIn := self standIn.
	other := self otherStandIn.
	region := SharedRegion create.
	shared := region allocateDuring: [ | graph |
		graph := Array new: 6.
		graph at: 1 put: standIn.
		graph at: 2 put: (IdentitySet new add: standIn; add: other; add: 3; yourself).
		graph at: 3 put: (Set new add: standIn; yourself).
		graph at: 4 put: (Bag new add: standIn withOccurrences: 2; yourself).
		graph at: 5 put: (IdentityDictionary new at: standIn put: other; at: 5 put: standIn; yourself).
		graph at: 6 put: (Dictionary new at: standIn put: 6; yourself).
		graph ].
	self assert: shared basicIsShared.
	copy := shared deepCopy.
	record := copy at: 1.
	self assert: (record at: 1) equals: #copied.
	self assert: (record at: 2) equals: #inGraph.
	self assert: (record at: 3) == standIn.
	self deny: (record at: 4).
	identitySet := copy at: 2.
	self assert: identitySet size equals: 3.
	self assert: (identitySet includes: record).
	self assert: (identitySet includes: 3).
	otherRecord := identitySet detect: [ :each | each ~~ record and: [ each ~~ 3 ] ].
	self assert: (otherRecord at: 3) == other.
	self deny: (otherRecord at: 4).
	set := copy at: 3.
	self assert: set size equals: 1.
	self assert: set asArray first == record.
	bag := copy at: 4.
	self assert: bag size equals: 2.
	self assert: (bag asArray allSatisfy: [ :each | each == record ]).
	identityDictionary := copy at: 5.
	self assert: identityDictionary size equals: 2.
	self assert: (identityDictionary at: record) == otherRecord.
	self assert: (identityDictionary at: 5) == record.
	dictionary := copy at: 6.
	self assert: dictionary size equals: 1.
	self assert: dictionary keys asArray first == record.
	self assert: dictionary values asArray first equals: 6.
	self assert: (self placeholdersIn: identitySet asArray , set asArray , bag asArray) equals: 0.
	self assert: (self placeholdersIn: identityDictionary keys asArray , dictionary keys asArray) equals: 0
]

{ #category : #tests }
RemoteStandInTest >> testADeepCopyAsksTheRouteInsideTheCallersTransaction [
	"D180 with ADR-T01 D.11: inside the caller's transaction the walk is part of it, and so is its
	afterWalk: a stand-in's route is asked there, once the walk is complete (TESSERA's refuses
	there, insideTransaction, unless the transaction is a turn). Outside one, an owned graph's
	walk asks it outside any transaction."
	| standIn inside outside |
	standIn := self standIn.
	inside := Transaction atomic: [ (Array with: standIn with: (Array with: standIn)) deepCopy ].
	self assert: ((inside at: 1) at: 4).
	self assert: ((inside at: 2) at: 1) == (inside at: 1).
	outside := (Array with: standIn) deepCopy.
	self deny: ((outside at: 1) at: 4)
]

{ #category : #tests }
RemoteStandInTest >> testOnlyRemoteObjectClassesDescribeRemoteObjects [
	"A deep copy asks a referent's class describesRemoteObjects before it asks the referent isRemote
	(RemoteDeepCopies >> defersCopyOf:): true for RemoteObject and its subclasses, a stand-in's class
	among them, false for any other class and for a metaclass."
	self assert: RemoteObject describesRemoteObjects.
	self assert: RemoteStandInFixture describesRemoteObjects.
	self assert: (Behavior classOf: self standIn) describesRemoteObjects.
	self deny: Object describesRemoteObjects.
	self deny: Array describesRemoteObjects.
	self deny: RemoteObject class describesRemoteObjects.
	self deny: (RemoteDeepCopies new defersCopyOf: RemoteStandInFixture basicNew).
	self assert: (RemoteDeepCopies new defersCopyOf: self standIn).
	self deny: (RemoteLevel1Copies new defersCopyOf: self standIn).
	self deny: (RemoteDeepCopies new defersCopyOf: 3)
]

{ #category : #tests }
RemoteStandInTest >> testAnotherExtensionsDeferredReferentsAreItsOwn [
	"DeepCopies offers defersCopyOf: and afterWalk to an extension: what one defers beside the
	stand-ins stays in deferred, in its order, for its own afterWalk, which runs after the stand-ins
	have their copies (RemoteDeepCopies >> afterWalk)."
	| copies holder standIn other |
	copies := RemoteDeepCopies new.
	standIn := self standIn.
	other := OrderedCollection new.
	holder := Array with: other with: standIn with: other.
	copies defer: other as: #slot extra: 1 in: holder.
	copies defer: standIn as: #slot extra: 2 in: holder.
	copies defer: other as: #slot extra: 3 in: holder.
	copies afterWalk.
	self assert: (holder at: 1) == other.
	self assert: ((holder at: 2) at: 1) equals: #copied.
	self assert: (copies deferred collect: [ :each | each at: 4 ]) asArray equals: { 1. 3 }
]

{ #category : #support }
RemoteStandInTest >> keysFoundIn: aDictionary [
	"Whether each key of aDictionary, an Array that may hold such a Dictionary, is found by an equal one, in
	the Dictionaries that its keys hold too."
	^ aDictionary keys asArray allSatisfy: [ :key |
		(aDictionary includesKey: key copy) and: [ (key first isKindOf: Dictionary) not or: [ self keysFoundIn: key first ] ] ]
]

{ #category : #tests }
RemoteStandInTest >> testADeepCopyPlacesAKeyAfterWhatTheKeyHolds [
	"D.11: a key that holds a stand-in hashes by the copy that takes its place, and that copy by what it
	holds in turn, a Dictionary here whose own key waits for the copy of a third object. Each is placed after
	what it holds, in whatever order the walk meets the objects, and is found."
	| numbers |
	numbers := #(#(1 2 3) #(3 2 1) #(2 1 3) #(1) #(4) #(4 2) #(2 4) #(4 3 2 1)).
	numbers do: [ :each | | copy |
		copy := (each asArray collect: [ :number | RemoteStagedFixture number: number ]) deepCopy.
		copy do: [ :dictionary |
			self assert: dictionary size equals: 1.
			self assert: (self keysFoundIn: dictionary) description: each printString ] ].
	numbers do: [ :each | | original copy |
		original := Dictionary new.
		each do: [ :number | original at: { RemoteStagedFixture number: number } put: number ].
		copy := original deepCopy.
		self assert: copy size equals: each size.
		self assert: (self keysFoundIn: copy) description: 'as keys, ' , each printString ]
]

{ #category : #tests }
RemoteStandInTest >> testADeepCopyFindsAKeyWhoseClassCopiesItself [
	"D.11: a class's own deepCopyInto: may send deepCopyIn: to what it holds and store the copy itself. The walk
	is not asked for the slot then, and knows by what it has deferred since that the key holds a stand-in; a
	part that was walked before is found too."
	| part var copy var key |
	part := { RemoteStagedFixture number: 1 }.
	{ { DeepCopyWrapperFixture on: part. nil }. { DeepCopyWrapperFixture on: { DeepCopyWrapperFixture on: part }. part }. { { DeepCopyWrapperFixture on: part }. nil } } do: [ :each |
		copy := { each at: 2. Dictionary new at: (each at: 1) put: 'found'; yourself } deepCopy.
		key := (copy at: 2) keys asArray first.
		self assert: ((copy at: 2) at: key ifAbsent: [ #lost ]) equals: 'found'.
		self assert: (copy at: 2) size equals: 1 ].
	copy := (Dictionary new at: (DeepCopyWrapperFixture on: part) put: 1; yourself) deepCopy.
	key := copy keys asArray first part first.
	self assert: (self keysFoundIn: key).
	self assert: (copy includesKey: (DeepCopyWrapperFixture on: { key }))
]

{ #category : #tests }
RemoteStandInTest >> testADeepCopyFindsAKeyThatNamesItsOwner [
	"D.11: a key may hash by an object that is walked still when the key is stored, the owner of the Dictionary
	here, by a slot that has its copy later. It is found all the same, a stand-in in that slot or none."
	{ RemoteStagedFixture number: 3. { RemoteStagedFixture number: 2 }. { 'a' } } do: [ :account | | copy key |
		copy := (DeepCopyOwnerFixture new account: account; yourself) deepCopy.
		key := copy table keys asArray first.
		self assert: key first == copy.
		self assert: (copy table at: key ifAbsent: [ #lost ]) equals: 'first'.
		self assert: copy table size equals: 1 ]
]

{ #category : #tests }
RemoteStandInTest >> testADeepCopyStoresAKeyWithoutRemoteObjectsAsItself [
	"D.11: only a key that holds a stand-in waits for its place, behind a placeholder. A Dictionary of a
	class with a rule for its keys gets each of its keys' copies during the walk, as on a walk that knows
	nothing of stand-ins: beside a remote object, and where a deep copy walks with RemoteDeepCopies from the
	start, under allocateDuring: of a shared region (LocalDeepCopies)."
	| checked var copy region shared |
	checked := DeepCopyCheckedDictionary new at: { 1. 2 } put: 3; yourself.
	copy := { self standIn. checked } deepCopy.
	self assert: ((copy at: 2) at: { 1. 2 }) equals: 3.
	region := SharedRegion create.
	shared := region allocateDuring: [ { DeepCopyCheckedDictionary new at: { 1. 2 } put: 3; yourself } ].
	copy := region allocateDuring: [ shared deepCopy ].
	self assert: ((copy at: 1) at: { 1. 2 }) equals: 3
]

{ #category : #tests }
RemoteStandInTest >> testInlinedControlRefusesAStandIn [
	"The virtual machine sends mustBeBoolean where a conditional's receiver is no Boolean: the
	stand-ins' protocol answers it, and no home is asked, whose answer would choose a branch."
	| standIn |
	standIn := self standIn.
	self should: [ standIn ifTrue: [ 1 ] ifFalse: [ 2 ] ] raise: Error.
	self should: [ standIn ifFalse: [ 1 ] ] raise: Error.
	self should: [ standIn and: [ 5 ] ] raise: Error.
	self should: [ standIn or: [ 5 ] ] raise: Error.
	self should: [ [ standIn ] whileTrue: [ self fail ] ] raise: Error
]

{ #category : #tests }
RemoteStandInTest >> testAWeakStructureRefusesAStandIn [
	"§28.4: two stand-ins of one object are ==, so the lifetime of one says nothing of the other: a weak slot
	and an ephemeron's key refuse a stand-in as they refuse a value (ADR-023 A.3, D47), and the
	structure stays as it was."
	| standIn set dictionary array |
	standIn := self standIn.
	set := WeakIdentitySet new.
	dictionary := WeakIdentityKeyDictionary new.
	array := WeakArray new: 1.
	self should: [ set add: standIn ] raise: InvalidArgument.
	self should: [ dictionary at: standIn put: 1 ] raise: InvalidArgument.
	self should: [ array at: 1 put: standIn ] raise: InvalidArgument.
	self should: [ array basicAt: 1 put: standIn ] raise: InvalidArgument.
	self should: [ Ephemeron key: standIn value: 1 ] raise: InvalidArgument.
	self assert: set isEmpty.
	self assert: dictionary isEmpty.
	self deny: (set includes: standIn).
	self assert: (array at: 1) isNil.
	dictionary at: set put: standIn.
	self assert: (dictionary at: set) == standIn description: 'a value part holds any object'
]

{ #category : #tests }
RemoteStandInTest >> testACopyOfASharedResidentIsMadeInOneTransaction [
	"A resident that another execution may write is copied as an identity object is (IdentityObject >>
	copy, D178): in one transaction, so that no copy holds slots of two commits; the caller's own is
	copied without one."
	| region shared own arrivals |
	arrivals := [ RuntimeDiagnostics checkpointTrace count: [ :each | each == #atomicEntered ] ].
	own := RemoteStandInFixture basicNew balance: 3; yourself.
	region := SharedRegion create.
	shared := region allocateDuring: [ RemoteStandInFixture basicNew balance: 4; yourself ].
	self assert: shared basicIsShared.
	self assert: own copy balance equals: 3.
	self assert: arrivals value equals: 0.
	self assert: shared copy balance equals: 4.
	self assert: arrivals value equals: 1.
	self deny: shared copy == shared
]

{ #category : #tests }
RemoteStandInTest >> testADeepCopyWithoutStandInsIsMainsWalk [
	"A program without remote objects pays nothing for them at any referent (LocalDeepCopies): the
	map asks what DeepCopies' own asks, and the walk is complete with it, outside a transaction and
	inside one."
	| graph |
	#(#defersCopyOf: #copyOf:inSlot:of: #copyOfMember:occurrences:of: #copyOfKey:value:into:) do: [ :each |
		self deny: (LocalDeepCopies includesSelector: each) description: each printString ].
	graph := Array with: (Set with: 1 with: (OrderedCollection with: 2)) with: (Dictionary new at: 1 put: (Array with: 3); yourself).
	self deny: (LocalDeepCopies walkOf: graph) isNil.
	self deny: (Transaction atomic: [ LocalDeepCopies walkOf: graph ]) isNil.
	self assert: ((LocalDeepCopies walkOf: graph) result at: 2) values first asArray equals: { 3 }
]

{ #category : #tests }
RemoteStandInTest >> testADeepCopyBeginsAnewWhereItMeetsAStandIn [
	"Wherever the stand-in stands — a slot, a member, a key, a value, deep in the graph or in an
	object another execution may write — the walk that knows nothing of it is abandoned, no message
	goes to its home, and its route is asked once, outside the walk's transaction."
	| standIn shared graphs |
	standIn := self standIn.
	shared := SharedRegion create allocateDuring: [ Array new: 1 ].
	Transaction atomic: [ shared at: 1 put: standIn ].
	graphs := {
		Array with: 1 with: standIn.
		Set with: 1 with: standIn.
		(Bag new add: standIn withOccurrences: 2; yourself).
		(IdentityDictionary new at: standIn put: 1; yourself).
		(Dictionary new at: 1 put: standIn; yourself).
		Array with: (OrderedCollection with: (Array with: standIn)).
		Array with: shared }.
	graphs do: [ :graph |
		self assert: (LocalDeepCopies walkOf: graph) isNil.
		self assert: (Transaction atomic: [ LocalDeepCopies walkOf: graph ]) isNil ].
	self assert: ((graphs first deepCopy at: 2) copyFrom: 1 to: 2) equals: { #copied. #inGraph }.
	self assert: ((graphs at: 2) deepCopy anySatisfy: [ :each | each class == Array and: [ (each at: 1) = #copied ] ]).
	self assert: (((graphs last deepCopy at: 1) at: 1) at: 4) equals: false.
	self assert: (Transaction atomic: [ ((graphs last deepCopy at: 1) at: 1) at: 4 ]) equals: true
]

{ #category : #tests }
RemoteStandInTest >> testAWeakDictionaryRefusesAStandInBeforeItsBlock [
	| dictionary var ran |
	dictionary := WeakIdentityKeyDictionary new.
	ran := false.
	self should: [ dictionary at: self standIn ifAbsentPut: [ ran := true. 5 ] ] raise: InvalidArgument.
	self deny: ran.
	self assert: dictionary size equals: 0
]

{ #category : #tests }
RemoteStandInTest >> testADeepCopyInsideAnotherWalksOnce [
	"A chain of objects whose class deep-copies its next link by itself (RemoteCopyChain), a stand-in
	at each link: only the outermost copy tries the walk that knows nothing of stand-ins, so the
	links are copied twice at most, and not twice as often with each link."
	| chain copy |
	chain := RemoteCopyChain ofLinks: 12 around: self standIn.
	copy := chain deepCopy.
	self assert: copy links equals: 12.
	self assert: copy remote first equals: #copied.
	self assert: chain copies first <= 24 description: chain copies first printString , ' copies of 12 links'
]

{ #category : #tests }
RemoteStandInTest >> testAnArgumentThatIsAStandInIsNotRefused [
	"The kernel refuses an argument that does not answer a message (InvalidArgument). A stand-in forwards it,
	although respondsTo: says no; the fixture's answer adds nothing to the list."
	self assert: 1 equals: (#(1) , self standIn) size.
	self assert: (InvalidArgument isAnswerOf: self standIn to: #size).
	self deny: (InvalidArgument isAnswerOf: 3 to: #size)
]
