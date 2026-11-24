"Tessera-Requests against TESSERA §1.1.4 and §1.4 and ADR-T01 D, one image: each test reserves its own timeline, opens shops (TesseraShopFixture roots) at homes the identity authority creates, registers their routes, and works on them as a caller does, through stand-ins and the façade Tessera."
Class {
	#name : #TesseraRequestsTest,
	#superclass : #TestCase,
	#instVars : [ 'timeline', 'authority', 'root', 'session' ],
	#category : 'Tessera-Requests-Tests'
}

{ #category : #helpers }
TesseraRequestsTest >> on: aShop request: aToken send: aSelector with: someArguments [
	^ Tessera atomicOn: aShop requestId: (session requestId: aToken) send: aSelector withArguments: someArguments
]

{ #category : #helpers }
TesseraRequestsTest >> openShop [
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
		manifest: (TesseraSha384 digestOf: 'tessera-requests-test' utf8Encoded)
		credential: (authority request: #credentialBytes) observation value
		floor: (authority request: #floorBytes) observation value.
	log := (Actor spawn: TesseraLocalLog with: (ActorSpec build: [ :spec | spec name: 'tessera log'; arguments: 'group-1' utf8Encoded ])) reference.
	home := TesseraHome spawnWith: configuration log: log.
	reference := (home request: #open) observation value.
	TesseraRouter register: home timeline: timeline home: homeId.
	^ RemoteStandIn for: TesseraShopFixture oid: reference oid timeline: timeline
]

{ #category : #running }
TesseraRequestsTest >> setUp [
	timeline := TesseraRouter reserveTimeline.
	authority := (Actor spawn: TesseraAuthority with: (ActorSpec build: [ :spec | spec name: 'tessera authority'; arguments: 'deployment-requests' utf8Encoded ])) reference.
	root := self openShop.
	session := TesseraSession issuedBy: authority to: 'caller-A' utf8Encoded
]

{ #category : #tests }
TesseraRequestsTest >> testAMutatingSendOutsideARequestIsRefused [
	self should: [ root bump ] raise: TesseraMutationRequiresRequest.
	self assert: root sold equals: 0
]

{ #category : #tests }
TesseraRequestsTest >> testARecordedRejectionIsSignalledAgainOnRetry [
	| first again |
	self on: root request: 'r1' send: #stock:count: with: { 'widget'. 1 }.
	first := [ self on: root request: 'r2' send: #reserve:of: with: { 2. 'widget' } ] on: TesseraRejected do: [ :e | e return: { e reason. e detail } ].
	self assert: first equals: { 1. #(#signal #Error 'not enough widget') }.
	self on: root request: 'r3' send: #stock:count: with: { 'widget'. 5 }.
	again := [ self on: root request: 'r2' send: #reserve:of: with: { 2. 'widget' } ] on: TesseraRejected do: [ :e | e return: e reason ].
	self assert: again = 1 description: 'a recorded rejection is permanent (§1.4)'.
	self assert: (root countOf: 'widget') equals: 6
]

{ #category : #tests }
TesseraRequestsTest >> testARequestRunsOnceUnderItsKey [
	self assert: (self on: root request: 'r1' send: #stock:count: with: { 'widget'. 5 }) equals: 5.
	self assert: (self on: root request: 'r1' send: #stock:count: with: { 'widget'. 5 }) = 5 description: 'the retry answers the recorded result; it does not run again'.
	self assert: (root countOf: 'widget') equals: 5.
	self should: [ self on: root request: 'r1' send: #stock:count: with: { 'widget'. 6 } ] raise: TesseraRequestIdConflict.
	self assert: (self on: root request: 'r2' send: #stock:count: with: { 'widget'. 5 }) equals: 10
]

{ #category : #tests }
TesseraRequestsTest >> testAResultIsAStandInOfItsClass [
	| item |
	self on: root request: 'r1' send: #stock:count: with: { 'widget'. 5 }.
	item := self on: root request: 'r2' send: #item: with: { 'widget' }.
	self assert: item class equals: TesseraItemFixture.
	self assert: item isRemote.
	self assert: item count equals: 5.
	self assert: item label equals: 'widget'.
	self assert: item == (root item: 'widget') description: 'a query answers a stand-in of the same object'.
	self deny: item == root
]

{ #category : #tests }
TesseraRequestsTest >> testASendInsideATurnToAnotherHomeIsRecordedAsUndeclaredRead [
	| other reason queried |
	other := self openShop.
	self on: other request: 'r1' send: #stock:count: with: { 'widget'. 4 }.
	self assert: (other countOf: 'widget') equals: 4.
	reason := [ self on: root request: 'r2' send: #countAt:of: with: { other. 'widget' } ] on: TesseraRejected do: [ :e | e return: e reason ].
	self assert: reason = 9 description: 'Rejected(UndeclaredRead), R7 reason 9'.
	queried := [ root countAt: other of: 'widget' ] on: TesseraRejected do: [ :e | e return: e reason ].
	self assert: queried = 9 description: 'a query that sends to another home fails the same way'
]

{ #category : #tests }
TesseraRequestsTest >> testASendToAStandInIsAStrictQuery [
	self assert: (self on: root request: 'r1' send: #stock:count: with: { 'widget'. 5 }) equals: 5.
	self assert: (root countOf: 'widget') equals: 5.
	self assert: root sold equals: 0.
	self assert: root labels equals: #('widget')
]

{ #category : #tests }
TesseraRequestsTest >> testAStandInArgumentIsTheResidentAtItsHome [
	| item |
	self on: root request: 'r1' send: #stock:count: with: { 'widget'. 5 }.
	item := root item: 'widget'.
	self assert: (root countOfItem: item) equals: 5.
	self on: root request: 'r2' send: #reserve:of: with: { 2. 'widget' }.
	self assert: (root countOfItem: item) equals: 3
]

{ #category : #tests }
TesseraRequestsTest >> testAStandInIsOfItsObjectsClassAndAnswersItsProtocolLocally [
	self assert: root class equals: TesseraShopFixture.
	self assert: root isRemote.
	self assert: (root isKindOf: TesseraObject).
	self assert: (root isKindOf: RemoteObject).
	self assert: root == (RemoteStandIn for: TesseraShopFixture oid: root oid timeline: timeline) description: 'identity is the OID and the timeline (ADR-T01 D.4)'.
	self assert: root timeline equals: timeline
]
