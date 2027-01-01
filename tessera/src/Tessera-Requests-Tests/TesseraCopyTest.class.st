"Copies of remote objects (ADR-T01 D.11; the decisions T53 to T57; TesseraCopier), one image: each test reserves its own timeline and opens shops (TesseraShopFixture roots) at homes the identity authority creates, as TesseraRequestsTest does. A stand-in's deepCopy is a local copy of one snapshot, not remote, unchanged by later requests, with the originals' sharing and cycles; an immutable object of another home is copied in and a mutable one refused; level1Copy keeps the objects of other homes as stand-ins of their classes; a local graph holding stand-ins resolves the deeply immutable ones and refuses a mutable one, and so does the deep copy of a shared graph (D180, main's WS-K75), whose walk runs inside one transaction and defers the stand-ins it meets (RemoteDeepCopies): their routes are asked once the walk is complete, outside the transaction, and each copy is put in every place the graph held the stand-in — a slot, a member of an equality Set, a Bag or an IdentitySet, a key or a value of a dictionary; while allocateDuring: selects a shared region every kind of copy is made and is the region's, the copier and its decoders with it; a snapshot past the result bound and a home without a route are refused, the second as transient; a class of another shape or missing is refused; inside a turn a stand-in of another home, sent deepCopy or met by a deep copy's walk, is the turn's UndeclaredRead."
Class {
	#name : #TesseraCopyTest,
	#superclass : #TestCase,
	#instVars : [ 'timeline', 'authority', 'root', 'session' ],
	#category : 'Tessera-Requests-Tests'
}

{ #category : #helpers }
TesseraCopyTest >> assert: aValue names: aStandIn [
	"Whether aValue, a refusal's subject, is the qualified reference of aStandIn's object."
	self assert: (aValue isKindOf: TesseraQualifiedReference).
	self assert: aValue timeline equals: aStandIn timeline.
	self assert: aValue oid equals: aStandIn oid
]

{ #category : #helpers }
TesseraCopyTest >> on: aShop request: aToken send: aSelector with: someArguments [
	^ Tessera atomicOn: aShop requestId: (session requestId: aToken) send: aSelector withArguments: someArguments
]

{ #category : #helpers }
TesseraCopyTest >> openShop [
	"A new home with a shop as its root, its route registered; answers the shop's stand-in."
	| homeId configuration log home reference |
	homeId := (authority request: #createHome) observation value.
	configuration := TesseraHomeConfiguration
		home: homeId
		timeline: timeline
		group: 'group-1' utf8Encoded
		root: #TesseraShopFixture
		classes: #(#TesseraShopFixture #TesseraItemFixture)
		serials: (authority request: #reserveOidsFor:incarnation: with: homeId with: 1) observation value
		manifest: (TesseraSha384 digestOf: 'tessera-copy-test' utf8Encoded)
		credential: (authority request: #credentialBytes) observation value
		floor: (authority request: #floorBytes) observation value.
	log := (Actor spawn: TesseraLocalLog with: (ActorSpec build: [ :spec | spec name: 'tessera log'; arguments: 'group-1' utf8Encoded ])) reference.
	home := TesseraHome spawnWith: configuration log: log.
	reference := (home request: #open) observation value.
	TesseraRouter register: home timeline: timeline home: homeId.
	^ RemoteStandIn for: TesseraShopFixture oid: reference oid timeline: timeline
]

{ #category : #helpers }
TesseraCopyTest >> refusalOf: aBlock [
	"The DeepCopyRefused aBlock signals, or nil."
	^ [ aBlock value. nil ] on: DeepCopyRefused do: [ :refusal | refusal return: refusal ]
]

{ #category : #running }
TesseraCopyTest >> setUp [
	timeline := TesseraRouter reserveTimeline.
	authority := (Actor spawn: TesseraAuthority with: (ActorSpec build: [ :spec | spec name: 'tessera authority'; arguments: 'deployment-copies' utf8Encoded ])) reference.
	root := self openShop.
	session := TesseraSession issuedBy: authority to: 'caller-A' utf8Encoded
]

{ #category : #running }
TesseraCopyTest >> tearDown [
	"Drop the routes of this test's timeline, so that its homes' actors can be reclaimed."
	timeline ifNotNil: [ :each | TesseraRouter unregisterTimeline: each ]
]

{ #category : #tests }
TesseraCopyTest >> testAClassOfAnotherShapeOrMissingIsRefused [
	"T55: a snapshot's class must be this image's, with its instance-variable names in order."
	| copier classOid reordered missing |
	copier := TesseraCopier of: IdentityDictionary new.
	classOid := TesseraObjectCodec classOidOf: TesseraItemFixture.
	reordered := self refusalOf: [ copier admit: { { classOid. 'TesseraItemFixture' utf8Encoded. { 'count' utf8Encoded. 'label' utf8Encoded } } } ].
	self assert: reordered reason equals: #shapeDiffers.
	self assert: reordered subject equals: #TesseraItemFixture.
	self deny: reordered isTransient.
	missing := self refusalOf: [ copier admit: { { classOid. 'TesseraNoSuchFixture' utf8Encoded. #() } } ].
	self assert: missing reason equals: #classMissing.
	self assert: missing subject equals: #TesseraNoSuchFixture.
	self assert: (self refusalOf: [ copier admit: { { classOid. 'TesseraItemFixture' utf8Encoded. { 'label' utf8Encoded. 'count' utf8Encoded } } } ]) isNil
]

{ #category : #tests }
TesseraCopyTest >> testADeepCopyCopiesAnImmutableObjectOfAnotherHome [
	"T53: a deeply immutable object of another home that the graph reaches is fetched from its home and copied in."
	| other item copy |
	other := self openShop.
	item := self on: other request: 'o1' send: #publishNew:count: with: { 'catalog'. 3 }.
	self on: root request: 'r1' send: #keep: with: { item }.
	copy := root deepCopy.
	self deny: copy kept isRemote.
	self assert: (copy kept isKindOf: TesseraItemFixture).
	self assert: copy kept count equals: 3.
	self assert: copy kept label equals: 'catalog'
]

{ #category : #tests }
TesseraCopyTest >> testADeepCopyIsALocalCopyOfOneSnapshot [
	"T53: the copy is an ordinary object of the remote object's class, not remote, its graph read at one revision; later requests do not change it, and changing it changes nothing at the home."
	| copy |
	self on: root request: 'r1' send: #stock:count: with: { 'widget'. 5 }.
	self on: root request: 'r2' send: #stock:count: with: { 'gadget'. 2 }.
	copy := root deepCopy.
	self assert: (copy isKindOf: TesseraShopFixture).
	self deny: copy isRemote.
	self deny: (copy item: 'widget') isRemote.
	self assert: copy labels equals: #('gadget' 'widget') asArray.
	self assert: (copy countOf: 'widget') equals: 5.
	self on: root request: 'r3' send: #stock:count: with: { 'widget'. 4 }.
	self assert: (root countOf: 'widget') equals: 9.
	self assert: (copy countOf: 'widget') equals: 5.
	(copy item: 'gadget') restock: 10.
	self assert: (copy countOf: 'gadget') equals: 12.
	self assert: (root countOf: 'gadget') equals: 2
]

{ #category : #tests }
TesseraCopyTest >> testADeepCopyKeepsSharingAndCycles [
	"An object reached twice is copied once; a cycle stays a cycle."
	| copy |
	self on: root request: 'r1' send: #stock:count: with: { 'widget'. 5 }.
	self on: root request: 'r2' send: #alias:as: with: { 'widget'. 'gizmo' }.
	self on: root request: 'r3' send: #keepSelf with: #().
	copy := root deepCopy.
	self assert: (copy item: 'widget') == (copy item: 'gizmo').
	self assert: copy kept == copy
]

{ #category : #tests }
TesseraCopyTest >> testADeepCopyRefusesAMutableObjectOfAnotherHome [
	"T53, T56: a mutable object of another home cannot be read at the snapshot's revision; the refusal names it and is permanent; deepCopyIfRefused: answers its block."
	| other refusal |
	other := self openShop.
	self on: root request: 'r1' send: #keep: with: { other }.
	refusal := self refusalOf: [ root deepCopy ].
	self assert: refusal notNil.
	self assert: refusal reason equals: #mutableRemoteOfOtherHome.
	self deny: refusal isTransient.
	self assert: refusal subject names: other.
	self assert: (root deepCopyIfRefused: [ :each | each reason ]) equals: #mutableRemoteOfOtherHome
]

{ #category : #tests }
TesseraCopyTest >> testAHomeWithoutARouteIsATransientRefusal [
	"T56: no route to the home is #unreachable, and a retry may succeed."
	| refusal |
	TesseraRouter unregisterTimeline: timeline.
	refusal := self refusalOf: [ root deepCopy ].
	self assert: refusal notNil.
	self assert: refusal reason equals: #unreachable.
	self assert: refusal isTransient.
	self assert: refusal subject names: root
]

{ #category : #tests }
TesseraCopyTest >> testALevel1CopyKeepsObjectsOfOtherHomesAsStandIns [
	"T54: the objects of the home are copied; an object of another home, mutable or immutable, stays a stand-in of its class."
	| other item mutableKept immutableKept |
	other := self openShop.
	item := self on: other request: 'o1' send: #publishNew:count: with: { 'catalog'. 3 }.
	self on: root request: 'r1' send: #stock:count: with: { 'widget'. 5 }.
	self on: root request: 'r2' send: #keep: with: { other }.
	mutableKept := root level1Copy.
	self deny: mutableKept isRemote.
	self assert: (mutableKept countOf: 'widget') equals: 5.
	self assert: mutableKept kept isRemote.
	self assert: mutableKept kept == other.
	self assert: mutableKept kept class == TesseraShopFixture.
	self on: root request: 'r3' send: #keep: with: { item }.
	immutableKept := root level1Copy.
	self assert: immutableKept kept == item.
	self assert: immutableKept kept class == TesseraItemFixture.
	self assert: immutableKept kept count equals: 3
]

{ #category : #tests }
TesseraCopyTest >> testALocalGraphResolvesOnlyDeeplyImmutableObjects [
	"T57: a local deep copy copies in a stand-in of a deeply immutable object, once however often it holds it, and refuses a stand-in of a mutable one."
	| other item holder copy refusal |
	other := self openShop.
	item := self on: other request: 'o1' send: #publishNew:count: with: { 'catalog'. 3 }.
	holder := Array with: item with: (Array with: item with: 7).
	copy := holder deepCopy.
	self deny: (copy at: 1) isRemote description: 'the immutable object is copied in'.
	self assert: (copy at: 1) count = 3 description: 'with its state'.
	self assert: ((copy at: 2) at: 1) == (copy at: 1) description: 'once, however often the graph holds it'.
	self assert: ((copy at: 2) at: 2) = 7 description: 'the local parts copied'.
	refusal := self refusalOf: [ (Array with: item with: root) deepCopy ].
	self assert: refusal notNil description: 'a mutable object is refused'.
	self assert: refusal reason = #mutableRemoteInLocalGraph description: 'as one in a local graph'.
	self deny: refusal isTransient description: 'permanently'.
	self assert: refusal subject names: root.
	self assert: ((Array with: root) deepCopyIfRefused: [ #refused ]) = #refused description: 'deepCopyIfRefused: answers its block'
]

{ #category : #tests }
TesseraCopyTest >> testASnapshotPastTheResultBoundIsRefused [
	"T53: a snapshot whose result would pass the result bound is refused with its size, permanently."
	| refusal |
	self on: root request: 'r1' send: #holdLarge: with: { TesseraProfile resultBound + 1 }.
	refusal := self refusalOf: [ root deepCopy ].
	self assert: refusal notNil.
	self assert: refusal reason equals: #tooLarge.
	self deny: refusal isTransient.
	self assert: refusal subject > TesseraProfile resultBound
]

{ #category : #tests }
TesseraCopyTest >> testInsideATurnAStandInOfAnotherHomeIsAnUndeclaredRead [
	"§1.2 rule 7: inside a turn a stand-in reaches only what was staged; deep-copying an undeclared object of another home is Rejected(UndeclaredRead), R7 reason 9, as a send to it is."
	| shop other reason |
	shop := root.
	other := self openShop.
	reason := [ Tessera atomicOn: shop requestId: (session requestId: 'b1') do: [ other deepCopy ] ] on: TesseraRejected do: [ :e | e return: e reason ].
	self assert: reason equals: 9
]

{ #category : #tests }
TesseraCopyTest >> testInsideAnApplicationsTransactionAStandInIsRefused [
	"ADR-T01 D.11: in a transaction that is not a TESSERA turn the object's home cannot be asked, so a stand-in's copy and a local deep copy meeting one are refused, #insideTransaction, permanently; the refusal crosses the transaction's boundary."
	| other item own inGraph |
	other := self openShop.
	item := self on: other request: 'o1' send: #publishNew:count: with: { 'catalog'. 3 }.
	own := self refusalOf: [ Transaction atomic: [ root deepCopy ] ].
	self assert: own notNil description: 'a stand-in''s own copy is refused'.
	self assert: own reason = #insideTransaction description: 'as one inside a transaction'.
	self deny: own isTransient description: 'permanently'.
	self assert: own subject names: root.
	inGraph := self refusalOf: [ Transaction atomic: [ (Array with: item) deepCopy ] ].
	self assert: inGraph notNil description: 'an immutable object in a local graph is refused too'.
	self assert: inGraph reason = #insideTransaction description: 'for the same reason'.
	self assert: inGraph subject names: item.
	self deny: (Array with: item) deepCopy first isRemote description: 'outside the transaction it is copied in'
]

{ #category : #tests }
TesseraCopyTest >> testASharedObjectsDeepCopyMeetsAStandInOutsideATransaction [
	"D178 (WS-K72) as D180 (WS-K75) amends it, with ADR-T01 D.11: the deep copy of an object another execution may write walks it inside one transaction and defers the stand-ins it meets (RemoteDeepCopies), so a stand-in it holds reaches its class's route outside any transaction once the walk is complete: a deeply immutable object is copied in, once, and a mutable one refused as in any local graph, not as insideTransaction."
	| other item region shared copy refusal |
	other := self openShop.
	item := self on: other request: 'o1' send: #publishNew:count: with: { 'catalog'. 3 }.
	region := SharedRegion create.
	shared := region allocateDuring: [ Array with: item with: item ].
	self assert: shared basicIsShared description: 'an object of a shared region, so its deep copy walks inside one transaction'.
	copy := shared deepCopy.
	self deny: (copy at: 1) isRemote description: 'the immutable object is copied in'.
	self assert: (copy at: 1) count = 3 description: 'with its state'.
	self assert: (copy at: 2) == (copy at: 1) description: 'once, however often the graph holds it'.
	refusal := self refusalOf: [ (region allocateDuring: [ Array with: item with: root ]) deepCopy ].
	self assert: refusal notNil description: 'a mutable object is refused'.
	self assert: refusal reason = #mutableRemoteInLocalGraph description: 'as one in a local graph, outside the walk''s transaction'.
	self deny: refusal isTransient description: 'permanently'.
	self assert: refusal subject names: root
]

{ #category : #helpers }
TesseraCopyTest >> isLeftover: anObject [
	"Whether anObject, found in a deep copy, is a stand-in or a deep copy's placeholder: neither may
	be left in a deep copy's result."
	(Behavior classOf: anObject) == RemoteCopyPlaceholder ifTrue: [ ^ true ].
	^ (Behavior classOf: anObject) describesRemoteObjects and: [ anObject isRemote ]
]

{ #category : #tests }
TesseraCopyTest >> testASharedGraphsStandInsAreCopiedOnceInEveryPlace [
	"D180 (main's WS-K75) with ADR-T01 D.11: the deep copy of a shared graph walks it inside one transaction and defers each stand-in it meets (RemoteDeepCopies); once the walk is complete, outside the transaction, each deeply immutable object is copied in once, however often and wherever the graph holds it — a slot deep in the graph, members of an equality Set (two remote objects), of a Bag (a count of three) and of an IdentitySet, a key and a value of a Dictionary and a key of an IdentityDictionary — and no stand-in or placeholder is left; a mutable object anywhere in it is refused as in a local graph, and inside an application's transaction the copy is refused, insideTransaction."
	| other first second region shared copy firstCopy secondCopy set bag dictionary refusal inside |
	other := self openShop.
	first := self on: other request: 'o1' send: #publishNew:count: with: { 'catalog'. 3 }.
	second := self on: other request: 'o2' send: #publishNew:count: with: { 'spare'. 5 }.
	region := SharedRegion create.
	shared := region allocateDuring: [ | graph |
		graph := Array new: 6.
		graph at: 1 put: (OrderedCollection with: (Array with: first)).
		graph at: 2 put: (Set new add: first; add: second; add: 'x'; yourself).
		graph at: 3 put: (Bag new add: second withOccurrences: 3; add: 'y'; yourself).
		graph at: 4 put: (Dictionary new at: first put: second; at: 'k' put: first; yourself).
		graph at: 5 put: (IdentityDictionary new at: second put: 1; yourself).
		graph at: 6 put: (IdentitySet new add: first; yourself).
		graph ].
	self assert: shared basicIsShared description: 'a shared graph, walked inside one transaction'.
	copy := shared deepCopy.
	firstCopy := (copy at: 1) first first.
	self deny: (self isLeftover: firstCopy) description: 'deep in the graph, copied in'.
	self assert: firstCopy count = 3 description: 'with its state'.
	set := copy at: 2.
	self assert: set size = 3 description: 'the Set keeps its three members'.
	self assert: (set includes: firstCopy) description: 'one copy for every place'.
	secondCopy := set detect: [ :each | each ~~ firstCopy and: [ (each isKindOf: String) not ] ].
	self deny: (self isLeftover: secondCopy) description: 'the second remote object copied in'.
	self assert: secondCopy count = 5 description: 'with its state'.
	bag := copy at: 3.
	self assert: (bag occurrencesOf: secondCopy) = 3 description: 'a Bag keeps the count'.
	self assert: bag size = 4 description: 'and its other member'.
	dictionary := copy at: 4.
	self assert: (dictionary at: firstCopy) == secondCopy description: 'a key and its value'.
	self assert: (dictionary at: 'k') == firstCopy description: 'a value under a local key'.
	self assert: ((copy at: 5) at: secondCopy) = 1 description: 'an IdentityDictionary''s key'.
	self assert: ((copy at: 6) includes: firstCopy) description: 'an IdentitySet''s member'.
	self deny: ((set asArray , bag asArray , dictionary keys asArray , dictionary values asArray , (copy at: 5) keys asArray , (copy at: 6) asArray) anySatisfy: [ :each | self isLeftover: each ]) description: 'nothing remote, no placeholder'.
	refusal := self refusalOf: [ (region allocateDuring: [ Set new add: first; add: root; yourself ]) deepCopy ].
	self assert: refusal notNil description: 'a mutable member is refused'.
	self assert: refusal reason = #mutableRemoteInLocalGraph description: 'as in a local graph'.
	self assert: refusal subject names: root.
	inside := self refusalOf: [ Transaction atomic: [ shared deepCopy ] ].
	self assert: inside notNil description: 'inside an application''s transaction'.
	self assert: inside reason = #insideTransaction description: 'its home cannot be asked there'
]

{ #category : #tests }
TesseraCopyTest >> testAStandInInSeveralVariablesIsCopiedOnceInEachOfThem [
	"D180 with ADR-T01 D.11, for the variables of an ordinary object, inherited ones too, and for a chain of such objects: a stand-in that two variables hold is copied in once and is in both, one beside it in its own, and what was no remote object stays; in a shared region, where the walk defers each, and outside one. The original keeps its stand-ins."
	| other first second region graph |
	other := self openShop.
	first := self on: other request: 'o1' send: #publishNew:count: with: { 'catalog'. 3 }.
	second := self on: other request: 'o2' send: #publishNew:count: with: { 'spare'. 5 }.
	region := SharedRegion create.
	graph := [ | inner | inner := TesseraPocketsFixture new left: second middle: nil right: second next: nil; yourself. TesseraPocketsFixture new left: first middle: second right: first next: inner; yourself ].
	{ region allocateDuring: graph. graph value } do: [ :pockets | | copy inner |
		copy := pockets deepCopy.
		inner := copy next.
		{ copy left. copy middle. copy right. inner left. inner right } do: [ :each | self deny: (self isLeftover: each) ].
		self assert: copy left count equals: 3.
		self assert: copy middle count equals: 5.
		self assert: copy left == copy right.
		self assert: inner left == copy middle.
		self assert: inner right == copy middle.
		self assert: inner middle isNil.
		self assert: inner next isNil.
		self assert: pockets left == first.
		self assert: pockets middle == second.
		self assert: pockets right == first ]
]

{ #category : #tests }
TesseraCopyTest >> testInsideATurnAGraphsStandInIsAskedAfterTheWalk [
	"D180 with ADR-T01 D.11 and §1.2 rule 7: inside a turn a deep copy walks in place in the turn's transaction, defers the stand-ins it meets — here a member of an equality Set, which the turn builds without asking the home (a stand-in answers hash itself: the control turn), and a slot — and asks their routes in the turn once the walk is complete; an undeclared object of another home is then the turn's Rejected(UndeclaredRead), R7 reason 9, as a send to it is."
	| other control reason |
	other := self openShop.
	control := Tessera atomicOn: root requestId: (session requestId: 'b0') do: [ (Array with: (Set new add: other; yourself) with: other) size ].
	self assert: control equals: 2.
	reason := [ Tessera atomicOn: root requestId: (session requestId: 'b1') do: [ (Array with: (Set new add: other; yourself) with: other) deepCopy ] ] on: TesseraRejected do: [ :e | e return: e reason ].
	self assert: reason equals: 9
]

{ #category : #tests }
TesseraCopyTest >> testUnderASharedRegionsAllocationTheCopiesAreTheRegions [
	"D180 (the copies are allocated where the caller allocates) with ADR-T01 D.11: while allocateDuring: selects a shared region, the deep copy of a shared graph holding a stand-in, a stand-in's deepCopy, a resident's snapshot copy and its level1Copy are made, and are the region's objects; the copier, its decoders and the deep copy's map are the region's too, so none of them may hold an ordinary block (Foundation §4.14.5, BoundaryViolation). A refusal is the same as anywhere."
	| other item region shared copy own snapshot level1 refusal |
	other := self openShop.
	item := self on: other request: 'o1' send: #publishNew:count: with: { 'catalog'. 3 }.
	self on: root request: 'r1' send: #stock:count: with: { 'widget'. 5 }.
	region := SharedRegion create.
	shared := region allocateDuring: [ Array with: item with: item ].
	copy := region allocateDuring: [ shared deepCopy ].
	self assert: copy basicIsShared description: 'the graph''s copy is the region''s'.
	self deny: (self isLeftover: (copy at: 1)) description: 'the immutable object is copied in'.
	self assert: (copy at: 1) basicIsShared description: 'its copy too'.
	self assert: (copy at: 1) count = 3 description: 'with its state'.
	self assert: (copy at: 2) == (copy at: 1) description: 'once'.
	own := region allocateDuring: [ item deepCopy ].
	self deny: own isRemote description: 'a stand-in''s deepCopy'.
	self assert: own basicIsShared description: 'the region''s'.
	self assert: own count = 3 description: 'with its state'.
	snapshot := region allocateDuring: [ root deepCopy ].
	self assert: snapshot basicIsShared description: 'a snapshot copy, the region''s'.
	self assert: (snapshot item: 'widget') basicIsShared description: 'every object of it'.
	self assert: (snapshot countOf: 'widget') = 5 description: 'with its state'.
	self on: root request: 'r2' send: #keep: with: { other }.
	level1 := region allocateDuring: [ root level1Copy ].
	self assert: level1 basicIsShared description: 'a level1 copy, the region''s'.
	self assert: level1 kept == other description: 'keeping the object of another home as a stand-in'.
	refusal := self refusalOf: [ region allocateDuring: [ root deepCopy ] ].
	self assert: refusal notNil description: 'a deep copy reaching a mutable object of another home'.
	self assert: refusal reason = #mutableRemoteOfOtherHome description: 'is refused as anywhere'.
	self assert: refusal subject names: other
]

{ #category : #tests }
TesseraCopyTest >> testAKeyThatHoldsAStandInIsFoundInTheCopy [
	"D.11: a member or a key that is no stand-in may hold one, and hash by it — an Array, an Array in an Array, a Dictionary that has such a key itself, an object of a class with its own = and hash. In a deep copy it is found by what it holds then, the copied object in the stand-in's place, in a Dictionary, a Set and a Bag; a stand-in that is the value beside such a key has its copy in that entry, and each collection has as many entries as the original. So too in a shared graph, whose walk runs inside a transaction."
	| other first second region local shared |
	other := self openShop.
	first := self on: other request: 'o1' send: #publishNew:count: with: { 'catalog'. 3 }.
	second := self on: other request: 'o2' send: #publishNew:count: with: { 'spare'. 5 }.
	local := self graphKeyedBy: first and: second.
	self checkKeysOf: local deepCopy.
	region := SharedRegion create.
	shared := region allocateDuring: [ self graphKeyedBy: first and: second ].
	self assert: shared basicIsShared.
	self checkKeysOf: shared deepCopy.
	self checkKeysOf: (region allocateDuring: [ shared deepCopy ]).
	{ first. second } do: [ :each | | copy |
		copy := (Dictionary new at: { each. 2 } put: each; yourself) deepCopy.
		self assert: copy size equals: 1.
		self deny: (self isLeftover: copy values asArray first).
		self assert: (copy at: { copy values asArray first. 2 } ifAbsent: [ #lost ]) == copy values asArray first ].
	self assert: ((local at: 1) at: { first. 2 }) equals: 'plain'.
	self assert: (local at: 1) size equals: 5
]

{ #category : #helpers }
TesseraCopyTest >> graphKeyedBy: first and: second [
	"A Dictionary, a Set and a Bag whose keys and members hold the two stand-ins, then the stand-ins."
	| dictionary inner |
	inner := Dictionary new at: { first. 9 } put: second; yourself.
	dictionary := Dictionary new
		at: { first. 2 } put: 'plain';
		at: { second. 2 } put: first;
		at: { 1. { first. { second } } } put: 'nested';
		at: inner put: 'a dictionary as key';
		at: 'k' put: second;
		yourself.
	^ {
		dictionary.
		Set new add: { first. 2 }; add: { second. 2 }; add: (TesseraPlaceFixture aisle: { first } shelf: 1); add: 7; yourself.
		Bag new add: { first. 2 } withOccurrences: 3; add: { second. 2 }; add: first withOccurrences: 2; yourself.
		first.
		second }
]

{ #category : #helpers }
TesseraCopyTest >> checkKeysOf: copy [
	"What testAKeyThatHoldsAStandInIsFoundInTheCopy says of copy, a deep copy of graphKeyedBy:and:'s."
	| dictionary set bag first second var inner |
	dictionary := copy at: 1. set := copy at: 2. bag := copy at: 3. first := copy at: 4. second := copy at: 5.
	self assert: { first count. second count } equals: { 3. 5 }.
	self assert: { dictionary size. set size. bag size } equals: { 5. 4. 6 }.
	self assert: (dictionary at: { first. 2 } ifAbsent: [ #lost ]) equals: 'plain'.
	self assert: (dictionary at: { second. 2 } ifAbsent: [ #lost ]) == first description: 'a value beside such a key'.
	self assert: (dictionary at: { 1. { first. { second } } } ifAbsent: [ #lost ]) equals: 'nested'.
	inner := Dictionary new at: { first. 9 } put: second; yourself.
	self assert: (dictionary at: inner ifAbsent: [ #lost ]) equals: 'a dictionary as key'.
	self assert: (dictionary at: 'k') == second.
	inner := dictionary keys detect: [ :each | each isKindOf: Dictionary ].
	self assert: (inner at: { first. 9 } ifAbsent: [ #lost ]) == second description: 'inside the key'.
	self assert: { set includes: { first. 2 }. set includes: { second. 2 }. set includes: (TesseraPlaceFixture aisle: { first } shelf: 1). set includes: 7 } equals: { true. true. true. true }.
	self assert: { bag occurrencesOf: { first. 2 }. bag occurrencesOf: { second. 2 }. bag occurrencesOf: first } equals: { 3. 1. 2 }.
	self deny: ((dictionary keys asArray , dictionary values asArray , set asArray , bag asArray) anySatisfy: [ :each | self isLeftover: each ]) description: 'nothing remote, no placeholder'
]
