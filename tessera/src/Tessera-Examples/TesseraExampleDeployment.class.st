"I deploy TESSERA §1.2's example in one image (milestone TM1): a timeline of my own (TesseraRouter reserveTimeline), the Phase 0 identity authority, a one-replica log, one home whose root is a TesseraStock with its blocks of OIDs and effect IDs, its route, and stock, the stand-in a caller holds. sessionFor: issues a caller's session; sell:for: sells one item to a caller under an order ID as a keyed request; attemptFor:token:send:withArguments: makes a raw delivery, for races; outboxItems and entries show what the home recorded. In a workspace: | d s | d := TesseraExampleDeployment withStock: 1. s := d sessionFor: 'alice'. d sell: 'order-1' for: s. d stock count."
Class {
	#name : #TesseraExampleDeployment,
	#superclass : #IdentityObject,
	#instVars : [ 'timeline', 'authority', 'configuration', 'log', 'home', 'stock' ],
	#category : 'Tessera-Examples'
}

{ #category : #'instance creation' }
TesseraExampleDeployment class >> withStock: anInteger [
	"A deployment whose stock holds anInteger items, replenished by the deployer's own request."
	| deployment |
	deployment := self new setUp.
	anInteger > 0 ifTrue: [ deployment replenish: anInteger token: 'deploy' ].
	^ deployment
]

{ #category : #requests }
TesseraExampleDeployment >> attemptFor: aSession token: aToken send: aSelector withArguments: someArguments [
	"A raw delivery of a keyed request, for races and retries sent side by side."
	^ Tessera attemptOn: stock requestId: (aSession requestId: aToken) send: aSelector withArguments: someArguments attempt: 1
]

{ #category : #accessing }
TesseraExampleDeployment >> authority [
	^ authority
]

{ #category : #accessing }
TesseraExampleDeployment >> configuration [
	^ configuration
]

{ #category : #inspecting }
TesseraExampleDeployment >> entries [
	"The log's committed entries, in order."
	^ (log request: #entriesFrom: with: 1) observation value
]

{ #category : #accessing }
TesseraExampleDeployment >> home [
	^ home
]

{ #category : #accessing }
TesseraExampleDeployment >> log [
	^ log
]

{ #category : #inspecting }
TesseraExampleDeployment >> outboxItems [
	^ (home request: #outboxItems) observation value
]

{ #category : #requests }
TesseraExampleDeployment >> replenish: anInteger token: aToken [
	"The deployer's own keyed request."
	^ Tessera atomicOn: stock requestId: ((self sessionFor: 'deployer') requestId: aToken) send: #replenish: withArguments: { anInteger }
]

{ #category : #requests }
TesseraExampleDeployment >> sell: anOrderId for: aSession [
	"TESSERA §1.2's request: sell one item under anOrderId, at most once; answers what remains, or signals TesseraRejected (sold out)."
	^ Tessera atomicOn: stock requestId: (aSession requestId: anOrderId) send: #sellOneFor: withArguments: { anOrderId }
]

{ #category : #callers }
TesseraExampleDeployment >> sessionFor: aCallerName [
	^ TesseraSession issuedBy: authority to: aCallerName utf8Encoded
]

{ #category : #initialization }
TesseraExampleDeployment >> setUp [
	| homeId reference |
	timeline := TesseraRouter reserveTimeline.
	authority := (Actor spawn: TesseraAuthority with: (ActorSpec build: [ :spec | spec name: 'tessera authority'; arguments: 'tessera-example' utf8Encoded ])) reference.
	homeId := (authority request: #createHome) observation value.
	configuration := TesseraHomeConfiguration
		home: homeId
		timeline: timeline
		group: 'group-1' utf8Encoded
		root: #TesseraStock
		classes: #(#TesseraStock)
		serials: (authority request: #reserveOidsFor:incarnation: with: homeId with: 1) observation value
		effects: (authority request: #reserveEffectIdsFor:incarnation: with: homeId with: 1) observation value
		manifest: (TesseraSha384 digestOf: 'tessera-example' utf8Encoded)
		credential: (authority request: #credentialBytes) observation value
		floor: (authority request: #floorBytes) observation value.
	log := (Actor spawn: TesseraLocalLog with: (ActorSpec build: [ :spec | spec name: 'tessera log'; arguments: 'group-1' utf8Encoded ])) reference.
	home := TesseraHome spawnWith: configuration log: log.
	reference := (home request: #open) observation value.
	TesseraRouter register: home timeline: timeline home: homeId.
	stock := RemoteStandIn for: TesseraStock oid: reference oid timeline: timeline
]

{ #category : #accessing }
TesseraExampleDeployment >> stock [
	"The stock's stand-in, as a caller holds it."
	^ stock
]

{ #category : #requests }
TesseraExampleDeployment class >> reserveFrom: stock requestId: requestId orderId: orderId [
	"TESSERA §1.2's example in its own text, the block form of a request (decision T22): the reservation, the recorded value of remaining and the shipment instruction are one transition, made at most once under requestId; answers what remains, or signals TesseraRejected (sold out). The block captures stock, a stand-in, and orderId, a String. ShipOrder is TesseraShipOrder here, and the request ID and the order's token are apart, since a TesseraRequestId is no value of R2."
	^ Tessera atomicOn: stock requestId: requestId do: [
		| remaining |
		remaining := stock reserveOneOrFail.
		Tessera outbox enqueue: (TesseraShipOrder for: orderId).
		remaining ]
]

{ #category : #requests }
TesseraExampleDeployment >> reserve: anOrderId for: aSession [
	"TESSERA §1.2's request in its block form, under anOrderId (TesseraExampleDeployment class >> reserveFrom:requestId:orderId:); sell:for: is the same request in the send form."
	^ self class reserveFrom: stock requestId: (aSession requestId: anOrderId) orderId: anOrderId
]

{ #category : #initialization }
TesseraExampleDeployment >> close [
	"Drop the deployment's routes (TesseraRouter unregisterTimeline:): from then on its stand-ins reach no home, and once nothing else reaches its actors — the home, its log, the authority — a collection reclaims them (ADR-023 D.4). Answers how many routes were dropped."
	^ TesseraRouter unregisterTimeline: timeline
]
