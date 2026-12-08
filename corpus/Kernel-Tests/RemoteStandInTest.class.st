"The stand-in of a remote object (ADR-T01 B.1, D.1-D.4, F row H1; the decision T10; slice
tessera-hood-standin on the branch TESSERA): an object of the remote object's own class marked by
the header bit H0.6, which the virtual machine dispatches into RemoteStandIn's own protocol and
otherwise forwards to its class's remoteForward:arguments:to:, without a Message and without
doesNotUnderstand:. The fixture RemoteStandInFixture answers every forward with the read-only
record { selector. arguments. standIn }; RemoteStandInUnroutedFixture defines no route. The tests
check what a stand-in answers itself (class, isKindOf:, respondsTo:, the local printString, oid
and timeline), what it forwards (an unknown selector with its arguments, perform:, instVarAt:,
=, also inside Transaction atomic:), its identity by OID and timeline (==, hash, an IdentitySet),
its crossing of an actor request, a future and a shared cell, the maker's refusals, that
basicNew of a remote class makes an ordinary resident while the two kernel classes are abstract,
and the copies (ADR-T01 D.11, the decisions T53 to T57; D174 (3) as amended): a stand-in's
deepCopy, level1Copy and a local deep copy meeting it go to its class's remoteCopyOf:mode:in: in
modes #deep, #level1 and #inGraph, one copy per stand-in in a deep copy; an unrouted stand-in's
copies signal RemoteRouteMissing; a DeepCopyRefused is answered by deepCopyIfRefused:'s block and
crosses a transaction's boundary as itself; a resident is deep-copied as an identity object is,
keeping sharing and cycles, and its level1Copy keeps the stand-ins it meets. They run under both
executors and under both Level 0 modes."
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
RemoteStandInTest >> testReflectionAndEqualityAreForwarded [
	"perform:, instVarAt: (which never reads the body) and = are no part of the protocol."
	| s performed inspected equal |
	s := self standIn.
	performed := s perform: #balance: with: 3.
	self assert: (performed at: 1) equals: #perform:with:.
	self assert: ((performed at: 2) at: 1) equals: #balance:.
	self assert: ((performed at: 2) at: 2) equals: 3.
	inspected := s instVarAt: 1.
	self assert: (inspected at: 1) equals: #instVarAt:.
	self assert: ((inspected at: 2) at: 1) equals: 1.
	equal := s = s.
	self assert: (equal at: 1) equals: #=.
	self assert: ((equal at: 2) at: 1) == s.
	self assert: ((s copy) at: 1) equals: #copy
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
	"The OID's last four bytes, big-endian, modulo 2^30 (TESSERA edition 16 R5.4)."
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
