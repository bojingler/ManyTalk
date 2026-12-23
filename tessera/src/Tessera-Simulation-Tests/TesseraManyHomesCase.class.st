"The ground the tests of storage across a group's homes stand on (TESSERA §2.4, §7.3 'General resource exhaustion test'; TM6's slice 6i2), abstract: setUp opens homeCount homes in one simulated group of three — the case's own first —, each with a root of the case's root class; homes are their IDs, in ascending order, and targets a stand-in of each root, in the same order. The helpers name a home by its place from 1: they deliver a mutation, a strict query or a status lookup to the leader's replica of it (submit:with:token:attempt:home:, query:with:home:, lookUp:with:token:home:), or one delivery to every home at once, so that the homes' entries are in flight together (atEveryHome:); take checkpoint storage from every voter, or give it back (withholdAll:); have the leader checkpoint a home (checkpoint:); and read a home's use of its quota at the leader's store ({ log. copy. holdings }, useOf:; its share of Q, homeShare; the group's use, groupUse, and its normal high-water mark, groupShare) and its replicas' digests (digestsAt:)."
Class {
	#name : #TesseraManyHomesCase,
	#superclass : #TesseraGroupCase,
	#instVars : [ 'homes', 'targets' ],
	#category : 'Tessera-Simulation-Tests'
}

{ #category : #helpers }
TesseraManyHomesCase >> answerFrom: aQueue [
	"The response that came to aQueue, or nil where none did."
	aQueue size = 0 ifTrue: [ ^ nil ].
	^ aQueue next
]

{ #category : #helpers }
TesseraManyHomesCase >> atEveryHome: aBlock [
	"One delivery to every home at once: aBlock, given the home's place, delivers it and answers its queue (deliver:operation:home:); then the world runs. Answers the responses in the homes' order."
	| queues |
	queues := ((1 to: homes size) collect: aBlock) asArray.
	self runFor: self settleTicks.
	^ (queues collect: [ :each | self answerFrom: each ]) asArray
]

{ #category : #helpers }
TesseraManyHomesCase >> attempt: aSelector with: someArguments token: aToken attempt: anInteger home: aPlace [
	"Alice's attempt anInteger of aSelector at home aPlace's root, under aToken."
	^ Tessera attemptOn: (targets at: aPlace) requestId: (alice requestId: aToken) send: aSelector withArguments: someArguments attempt: anInteger
]

{ #category : #helpers }
TesseraManyHomesCase >> checkpoint: aPlace [
	"Have the leader commit a checkpoint of home aPlace, and run until its copies can have qualified."
	(world request: #checkpoint:home:at: withArguments: { self leader. homes at: aPlace. self now } asReadOnlyCopy) observation value.
	self runFor: self settleTicks
]

{ #category : #helpers }
TesseraManyHomesCase >> deliver: aRequest operation: aSelector home: aPlace [
	"Deliver aRequest to the leader's replica of home aPlace now, without running the world; answers the queue its response comes to."
	| replies |
	replies := SharedQueue new: 4.
	(world request: #invoke:operation:node:home:at:replyTo: withArguments: { aRequest. aSelector. self leader. homes at: aPlace. self now. replies reference } asReadOnlyCopy) observation value.
	^ replies
]

{ #category : #helpers }
TesseraManyHomesCase >> digestsAt: aPlace [
	"The state digest of every live replica of home aPlace (asked while no run is under way)."
	^ ((self ask: #roles) collect: [ :each | ((world request: #homeOf:home: withArguments: { each first. homes at: aPlace } asReadOnlyCopy) observation value request: #stateDigest) observation value ]) asArray
]

{ #category : #helpers }
TesseraManyHomesCase >> groupShare [
	^ TesseraProfile storageShareOf: #normal quota: self storeQuota
]

{ #category : #helpers }
TesseraManyHomesCase >> groupUse [
	"Every home's log and holdings at the leader's store together: what the normal high-water mark bounds."
	^ self homeStorage inject: 0 into: [ :sum :each | sum + (each at: 2) + (each at: 4) ]
]

{ #category : #running }
TesseraManyHomesCase >> homeCount [
	"How many homes the group hosts."
	^ 2
]

{ #category : #helpers }
TesseraManyHomesCase >> homeShare [
	^ TesseraProfile homeShareOf: self storeQuota
]

{ #category : #helpers }
TesseraManyHomesCase >> homeStorage [
	"{ home. log. copy. holdings } of every home at the leader's store (TesseraWorld homeStorageAt:)."
	^ (world request: #homeStorageAt: with: self leader) observation value
]

{ #category : #helpers }
TesseraManyHomesCase >> lookUp: aSelector with: someArguments token: aToken home: aPlace [
	| queue |
	queue := self deliver: (self attempt: aSelector with: someArguments token: aToken attempt: 1 home: aPlace) operation: #lookUp: home: aPlace.
	self runFor: self settleTicks.
	^ self answerFrom: queue
]

{ #category : #helpers }
TesseraManyHomesCase >> query: aSelector with: someArguments home: aPlace [
	| queue |
	queue := self deliver: (self queryBytes: aSelector with: someArguments home: aPlace) operation: #query: home: aPlace.
	self runFor: self settleTicks.
	^ self answerFrom: queue
]

{ #category : #helpers }
TesseraManyHomesCase >> queryBytes: aSelector with: someArguments home: aPlace [
	"The canonical bytes of a strict query of home aPlace's root."
	^ TesseraTce encode: (TesseraRecords queryReceiver: (TesseraQualifiedReference timeline: 1 oid: (targets at: aPlace) oid) operation: (TesseraRecords sendOperation: aSelector) arguments: someArguments declared: #())
]

{ #category : #running }
TesseraManyHomesCase >> setUp [
	| opened |
	super setUp.
	opened := OrderedCollection new.
	opened add: { configuration home. target }.
	self homeCount - 1 timesRepeat: [ | further reference |
		further := self newHomeConfiguration.
		reference := self openHome: further.
		opened add: { further home. RemoteStandIn for: (Smalltalk at: self rootClass) oid: reference oid timeline: 1 } ].
	homes := (opened collect: [ :each | each first ]) asArray.
	targets := (opened collect: [ :each | each last ]) asArray
]

{ #category : #helpers }
TesseraManyHomesCase >> submit: aSelector with: someArguments token: aToken attempt: anInteger home: aPlace [
	| queue |
	queue := self deliver: (self attempt: aSelector with: someArguments token: aToken attempt: anInteger home: aPlace) operation: #submit: home: aPlace.
	self runFor: self settleTicks.
	^ self answerFrom: queue
]

{ #category : #helpers }
TesseraManyHomesCase >> useOf: aPlace [
	"{ log. copy. holdings } of home aPlace at the leader's store."
	| row |
	row := self homeStorage detect: [ :each | each first = (homes at: aPlace) ].
	^ { row at: 2. row at: 3. row at: 4 }
]

{ #category : #helpers }
TesseraManyHomesCase >> withholdAll: aBoolean [
	"Checkpoint storage taken from, or given back to, every voter (§7.3): no copy is kept, nothing qualifies, no prefix is dropped."
	#(1 2 3) do: [ :each | self fault: { #withhold. each. aBoolean } asReadOnlyCopy ]
]

{ #category : #running }
TesseraManyHomesCase >> settleTicks [
	"How long the world runs after a delivery, for its answer: 3 s, long enough for an election beside it. A case with large copies runs less, since the simulated store verifies every copy it holds at each heartbeat."
	^ 3000
]
