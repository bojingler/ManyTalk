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

{ #category : #walking }
TesseraExampleDeployment class >> say: aString [
	Transcript show: aString; cr
]

{ #category : #walking }
TesseraExampleDeployment class >> describe: aResponse [
	"A response in a few words: committed with its answer, or rejected with the recorded detail."
	aResponse isCommitted ifTrue: [ ^ 'committed, answer ' , aResponse value printString ].
	aResponse isRejected ifTrue: [ ^ 'rejected, ' , (TesseraRejected outcome: aResponse outcome) detail printString ].
	^ aResponse printString
]

{ #category : #walking }
TesseraExampleDeployment class >> shipmentsOf: aDeployment [
	"The instructions of the deployment's outbox items, in the order of their effect IDs."
	^ (aDeployment outboxItems collect: [ :each | TesseraValues valueOf: ((TesseraTce decode: (each at: 3)) at: 7) ]) asArray
]

{ #category : #walking }
TesseraExampleDeployment class >> walk [
	"The walk (walkSaying:), each step written to the Transcript. Evaluate it in a workspace and read the Transcript; the Processes view shows the deployment's actors meanwhile. Answers the state digest the two replicas agree on, in hex."
	^ self walkSaying: [ :line | self say: line ]
]

{ #category : #walking }
TesseraExampleDeployment class >> walkSaying: aBlock [
	"A walk through TESSERA §1.2's example in one image (milestone TM1), each step's sentence given to aBlock: deploy; two buyers race for the last item; both retry under their keys after a restock; a receipt and its log entry; §1.2's block as written; a replica rebuilt from the log; close. Answers the state digest the two replicas agree on, in hex."
	| d alice bob a b ra rb before alicesRetry bobsRetry receipt entry transition version reserved replica digest |
	d := self withStock: 1.
	aBlock value: '1. Deployed: an identity authority, a log and a home whose root is a TesseraStock with 1 item. Its stand-in is of class ' , d stock class name asString , ', OID ' , (TesseraTce hexOf: d stock oid) , ' (the home''s ID in the upper 8 bytes), timeline ' , d stock timeline printString , '; its count, a strict query of its home and logged as an observation: ' , d stock count printString , '.'.
	alice := d sessionFor: 'alice'.
	bob := d sessionFor: 'bob'.
	a := d home request: #submit: with: (d attemptFor: alice token: 'order-a' send: #sellOneFor: withArguments: { 'order-a' }).
	b := d home request: #submit: with: (d attemptFor: bob token: 'order-b' send: #sellOneFor: withArguments: { 'order-b' }).
	ra := a observation value.
	rb := b observation value.
	aBlock value: '2. Alice and Bob race for the last item, their requests sent side by side. Alice: ' , (self describe: ra) , '. Bob: ' , (self describe: rb) , '. The outbox: ' , (self shipmentsOf: d) printString , ' — the sale and its shipment are one transition.'.
	d replenish: 5 token: 'restock'.
	before := d entries size.
	alicesRetry := (d home request: #submit: with: (d attemptFor: alice token: 'order-a' send: #sellOneFor: withArguments: { 'order-a' })) observation value.
	bobsRetry := (d home request: #submit: with: (d attemptFor: bob token: 'order-b' send: #sellOneFor: withArguments: { 'order-b' })) observation value.
	aBlock value: '3. After a restock of 5, both retry under their keys (same session, same token). Alice: ' , (self describe: alicesRetry) , ', the same receipt: ' , (alicesRetry receipt = ra receipt) printString , '. Bob: ' , (self describe: bobsRetry) , ' — a recorded outcome is permanent. New log entries for the two retries: ' , (d entries size - before) printString , '.'.
	receipt := TesseraTce decode: ra receipt.
	entry := d entries detect: [ :each | (TesseraTce decode: each payload) first = 64 and: [ ((TesseraTce decode: each payload) at: 2) = (receipt at: 2) ] ].
	transition := TesseraTce decode: entry payload.
	version := (TesseraHomeEntries versionsOf: transition) first.
	aBlock value: '4. Alice''s receipt (record 22): home revision ' , (receipt at: 4) printString , ', outcome ' , (receipt at: 6) printString , ', effects ' , ((receipt at: 7) collect: [ :each | { each first. TesseraTce hexOf: each last } ]) printString , '. Its log entry, index ' , entry index printString , ' (record 64), holds no method to rerun but the stock''s new version — object ' , (TesseraTce hexOf: (TesseraObjectVersions oidOf: version)) , ', fields ' , (TesseraObjectVersions namedOf: version) printString , ' — and the instruction ' , (TesseraValues valueOf: (transition at: 6) first last) printString , '.'.
	reserved := d reserve: 'order-c' for: alice.
	aBlock value: '5. §1.2''s request in its own text (TesseraExampleDeployment class >> reserveFrom:requestId:orderId:), its block shipped to the home by its code identity: ' , reserved printString , ' left; again under its key: ' , (d reserve: 'order-c' for: alice) printString , '. The outbox: ' , (self shipmentsOf: d) printString , '.'.
	replica := TesseraHome spawnWith: d configuration log: d log.
	aBlock value: '6. A second replica replays the log to revision ' , (replica request: #recover) observation value printString , ' (the home''s: ' , (d home request: #revision) observation value printString , '); the same state digest: ' , ((replica request: #stateDigest) observation value = (d home request: #stateDigest) observation value) printString , '.'.
	digest := TesseraTce hexOf: (d home request: #stateDigest) observation value.
	aBlock value: '7. Closed: ' , d close printString , ' route dropped; the next collection reclaims the deployment''s actors.'.
	^ digest
]
