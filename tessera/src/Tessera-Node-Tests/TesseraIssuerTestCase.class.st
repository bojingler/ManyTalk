"I hold what tests of machines at the identity authority share and no test of my own (TM7's slices 7f and 7g): the authority's loop (TesseraAuthorityLoop, its desk TesseraIssuerDesk) and the machines' connections over loopback, stepped in turn in one process, under TesseraDigestSuite, whose names are keys and secrets. An operator provisions a machine (expect:, expect:roles:) and gives it a trust store (storeOf:number:); it enrolls by itself (ask:), opens a channel (channelOf:), or has a keeper (keeperOf:), one that stays on its channel (stayingKeeperOf:). turnEpoch is the end of a rotation period."
Class {
	#name : #TesseraIssuerTestCase,
	#superclass : #TesseraTrustTestCase,
	#instVars : [ 'authority', 'loop', 'port', 'lines', 'all', 'keepers' ],
	#category : 'Tessera-Node-Tests'
}

{ #category : #testing }
TesseraIssuerTestCase class >> isAbstract [
	^ self == TesseraIssuerTestCase
]

{ #category : #running }
TesseraIssuerTestCase >> setUp [
	super setUp.
	lines := OrderedCollection new.
	all := OrderedCollection new.
	keepers := OrderedCollection new.
	authority := TesseraTestDeployment authorityOf: 'shop' leaseMillis: 4000 homes: 1.
	self serve: [ :each | each enrollingWith: TesseraTrustSuite masterSecretName announcing: [ :line | lines add: line ] ]
]

{ #category : #running }
TesseraIssuerTestCase >> tearDown [
	all do: [ :each | each close ].
	loop isNil ifFalse: [ loop stop ].
	super tearDown
]

{ #category : #helpers }
TesseraIssuerTestCase >> serve: aBlock [
	"The authority's loop, told what aBlock tells it, listening on a new port."
	loop := TesseraAuthorityLoop authority: authority home: 1 inbox: nil connections: (TesseraConnections trust: authority trust).
	aBlock value: loop.
	port := loop listenOn: 0
]

{ #category : #helpers }
TesseraIssuerTestCase >> expect: aName [
	"The operator admits a voter of group 1 of that name, to enroll in band; its provisioning number."
	^ self expect: aName roles: { self voter }
]

{ #category : #helpers }
TesseraIssuerTestCase >> storeOf: aName number: aNumber [
	"The trust store of a machine that the operator provisioned under aNumber."
	| store |
	store := TesseraTrustStore on: TesseraTrustJournal inMemory suite: self suite.
	self provision: store as: aName number: aNumber.
	^ store
]

{ #category : #helpers }
TesseraIssuerTestCase >> provision: aStore as: aName number: aNumber [
	aStore
		provisionRootKey: (self suite publicKeyOf: 'root')
		deployment: 'shop' utf8Encoded
		lineage: 1
		machine: aName utf8Encoded
		issuerMachine: TesseraTestDeployment authorityMachine
		number: aNumber
]

{ #category : #helpers }
TesseraIssuerTestCase >> connectionsOf: aStore [
	| made |
	made := TesseraConnections trust: aStore trust.
	all add: made.
	^ made
]

{ #category : #helpers }
TesseraIssuerTestCase >> stepUntil: aBlock [
	"The authority's loop and every machine's connections in turn until aBlock holds; fails after 30 s (TesseraTestDeployment until:step:)."
	(TesseraTestDeployment until: aBlock step: [
		TesseraConnections wait: { loop connections } , all asArray millis: 5.
		loop pass.
		all do: [ :each | each step ].
		keepers do: [ :each | each step ] ])
			ifFalse: [ self fail: 'not reached; the loop: ' , loop status printString ]
]

{ #category : #helpers }
TesseraIssuerTestCase >> ask: aStore [
	"aStore's machine asks once; the link, closed."
	^ self ask: aStore at: port
]

{ #category : #helpers }
TesseraIssuerTestCase >> ask: aStore at: aPort [
	| link |
	link := (self connectionsOf: aStore) askAt: aPort millis: 2000 with: [ :exporter | aStore enrollmentOver: exporter ].
	self stepUntil: [ link isClosed ].
	^ link
]

{ #category : #helpers }
TesseraIssuerTestCase >> channelOf: aStore [
	"An open channel of aStore's machine, in its first role, to the authority."
	| link |
	link := (self connectionsOf: aStore)
		connectTo: TesseraTestDeployment authorityMachine
		port: port
		role: aStore trust credential roles first
		peerRole: TesseraTrustRecords identityAuthority
		millis: 2000.
	self stepUntil: [ link isOpen or: [ link isClosed ] ].
	self assert: link isOpen description: link failure printString.
	^ link
]

{ #category : #helpers }
TesseraIssuerTestCase >> renewOn: aLink [
	"The answer to a renewal asked on aLink, as the wire reads it."
	| var payload |
	payload := nil.
	aLink write: TesseraAuthorityWire renewalRequest.
	self stepUntil: [ (payload := aLink nextPayload) notNil ].
	^ TesseraAuthorityWire answerFrom: payload
]

{ #category : #helpers }
TesseraIssuerTestCase >> standingOf: aName [
	^ (authority issuer standingOf: aName utf8Encoded) size
]

{ #category : #helpers }
TesseraIssuerTestCase >> turnEpoch [
	"The issuer's next key epoch, its own machine certified at it; the floor stays one epoch behind. An epoch ends once the authority's clock has passed its beginning, which I wait for: on Windows that clock moves on in steps of up to 15.6 ms, and after a start it goes on from the last reading that a replay finds, which may be an earlier one."
	| epoch |
	epoch := authority epoch.
	authority closeExpiredAt: loop reading.
	authority issuer period: 1 bound: 4.
	[ authority issuer turnEpochs.
	authority epoch > epoch ] whileFalse: [
		SystemClock sleepMillis: 1.
		authority closeExpiredAt: loop reading ].
	authority issuer period: TesseraProfile credentialRotationMicros bound: 4.
	authority certifyMyself
]

{ #category : #helpers }
TesseraIssuerTestCase >> keeperOf: aStore [
	"What keeps the credential of aStore's machine; what it tells its operator comes to lines."
	| keeper |
	keeper := TesseraCredentialKeeper store: aStore at: port telling: [ :why | lines add: why ].
	all add: keeper connections.
	^ keeper
]

{ #category : #helpers }
TesseraIssuerTestCase >> expect: aName roles: someRoles [
	^ authority issuer provision: aName utf8Encoded roles: someRoles
]

{ #category : #helpers }
TesseraIssuerTestCase >> stayingKeeperOf: aName [
	"The machine of that name, a voter provisioned here, enrolled, and its keeper on the channel where it stays; stepUntil: steps it from now on."
	| keeper |
	self expect: aName.
	keeper := self keeperOf: (self storeOf: aName number: 1).
	keeper staying: true.
	keepers add: keeper.
	self stepUntil: [ keeper isStaying ].
	^ keeper
]

{ #category : #fixtures }
TesseraIssuerTestCase >> voter [
	"The role that the authority's loop serves: a replica of its one group."
	^ TesseraTrustRecords replicaOfGroup: 1
]
