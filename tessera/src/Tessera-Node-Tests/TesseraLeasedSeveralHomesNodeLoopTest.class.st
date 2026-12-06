"TesseraSeveralHomesNodeLoopTest's three loops of two homes under fencing mechanism 3 (§6.4.3), every test of it run again so (TM5's slice 5i2, T52), as TesseraLeasedNodeLoopTest runs TesseraNodeLoopTest's: setUp runs the identity authority's loop in a Task of its own, which makes the deployment's two homes (TesseraAuthorityMain authorityOn:deployment:voters:leaseMillis:homes:), builds each home's configuration from the facts it answers (TesseraNodeMain configurationFromFacts:index:root:classes:), and runs the node loops each holding its voter's lease from the authority's process and its node's machine credential built from the facts (TesseraNodeMain machineCredentialFrom:node:), as TesseraNodeMain's nodes do; sessions come from the authority's process over the wire. With the loops connected to the authority, a stager's lookup of an OID no home holds goes over its loop's connection to the authority's process and comes back to the stager under the authority's credential (TesseraNodeLoop lookUp:, lookedUp:)."
Class {
	#name : #TesseraLeasedSeveralHomesNodeLoopTest,
	#superclass : #TesseraSeveralHomesNodeLoopTest,
	#instVars : [ 'authorityInbox', 'portCell', 'authorityTask' ],
	#category : 'Tessera-Node-Tests'
}

{ #category : #running }
TesseraLeasedSeveralHomesNodeLoopTest class >> runAuthorityOn: anInbox port: aCell leaseMillis: aMillis [
	"Run the authority's loop in this process over a journal on a memory disk, with the deployment's two homes, listening on a port the system chooses, which goes on aCell, until it is stopped."
	| loop |
	loop := TesseraAuthorityLoop
		authority: (TesseraAuthorityMain authorityOn: TesseraMemoryDisk empty deployment: 'tessera-node' utf8Encoded voters: 3 leaseMillis: aMillis homes: 2)
		home: 1
		inbox: anInbox.
	aCell at: 1 put: (loop listenOn: 0).
	^ TesseraNodeLoop run: { loop }
]

{ #category : #running }
TesseraLeasedSeveralHomesNodeLoopTest class >> runLoopsAt: someAddresses homes: someHomes group: aGroup credentials: someCredentials facts: someFacts authorityPort: aPort [
	"Run one loop per address in this process (loopsAt:homes:group:credentials:), each holding its voter's lease from the authority on aPort, until each is stopped."
	| loops |
	loops := self loopsAt: someAddresses homes: someHomes group: aGroup credentials: someCredentials.
	loops do: [ :each | each lease: (TesseraNodeMain holderFor: each id facts: someFacts) authorityPort: aPort ].
	^ TesseraNodeLoop run: loops
]

{ #category : #helpers }
TesseraLeasedSeveralHomesNodeLoopTest >> sessionOf: aCallerName [
	"A new session of aCallerName, issued by the authority's process over the wire."
	| client |
	client := TesseraAuthorityClient connectToPort: (portCell at: 1) within: 2000.
	^ [ TesseraSession caller: aCallerName utf8Encoded statement: (client sessionFor: aCallerName) ] ensure: [ client close ]
]

{ #category : #running }
TesseraLeasedSeveralHomesNodeLoopTest >> setUp [
	"The authority's loop making the deployment's two homes, each home's configuration from its facts, a replica of each on each of three leased loops, each loop holding its node's machine credential from the facts."
	| theInbox theCell runner thePort client facts theConfigurations theAddresses theHomes theGroup theCredentials |
	self sleepsInRealTime ifFalse: [ ^ self skip: 'a virtual clock (manytalk test''s reference executor): the authority''s and the nodes'' loops run in real time in the image and under --parallel' ].
	theInbox := TesseraNodeAddress newInbox.
	theCell := SharedStorage size: 1 initial: 0.
	runner := self class.
	authorityInbox := theInbox.
	portCell := theCell.
	authorityTask := Task execute: [ runner runAuthorityOn: theInbox port: theCell leaseMillis: 4000 ].
	self assert: (self waitUntil: [ (theCell at: 1) > 0 ] millis: 5000) description: 'the authority listens'.
	thePort := theCell at: 1.
	client := TesseraAuthorityClient connectToPort: thePort within: 2000.
	facts := client facts.
	client close.
	theConfigurations := ((1 to: 2) collect: [ :index |
		(TesseraNodeMain configurationFromFacts: facts index: index root: #TesseraShopFixture classes: #(#TesseraShopFixture #TesseraItemFixture #TesseraShelfFixture)) withTicksOf: 640000 rateBound: 101 / 100 ]) asArray asReadOnlyCopy.
	theAddresses := ((1 to: 3) collect: [ :i | TesseraNodeAddress node: i inbox: TesseraNodeAddress newInbox life: TesseraNodeAddress newLife ]) asArray asReadOnlyCopy.
	theHomes := (theAddresses collect: [ :address |
		(theConfigurations collect: [ :each | { each home. TesseraHome spawnWith: each log: (address forHome: each home) } asReadOnlyCopy ]) asArray asReadOnlyCopy ]) asArray asReadOnlyCopy.
	theCredentials := ((1 to: 3) collect: [ :i | { TesseraNodeMain machineCredentialFrom: facts node: i. facts at: 8 } asReadOnlyCopy ]) asArray asReadOnlyCopy.
	theGroup := theConfigurations first group.
	configurations := theConfigurations.
	addresses := theAddresses.
	homes := theHomes.
	task := Task execute: [ runner runLoopsAt: theAddresses homes: theHomes group: theGroup credentials: theCredentials facts: facts authorityPort: thePort ]
]

{ #category : #running }
TesseraLeasedSeveralHomesNodeLoopTest >> tearDown [
	"The node loops stopped (TesseraSeveralHomesNodeLoopTest tearDown), then the authority's, once."
	| cell |
	super tearDown.
	authorityInbox isNil ifTrue: [ ^ self ].
	cell := SharedQueue new: 1.
	(SharedQueue on: authorityInbox) nextPut: { #stop. #(). cell reference } asReadOnlyCopy.
	self waitUntil: [ cell isEmpty not ] millis: 5000.
	authorityInbox := nil
]

{ #category : #tests }
TesseraLeasedSeveralHomesNodeLoopTest >> testAnOidNoHomeHoldsIsLookedUpAtTheAuthoritysProcess [
	"A request at home 2 that declares for reading an OID of a home the authority never issued awaits a lookup at the identity authority (§1.2 rule 5, 'An OID that no home holds'; §7.2 L2256; TM5's slice 5i2): the stager's port puts it on its loop's inbox, the loop sends it on its connection to the authority's process (TesseraNodeLoop lookUp:), whose answer — no reserved range holds the OID — comes back to the stager under the authority's credential (lookedUp:), and the attempt is rejected NotYetPublished naming the OID, the turn's own home and the revision of its state the evaluation read, as on a simulated group (TesseraLookupTest): below the revision the turn is recorded at, by more than one where a tick was appended while it was evaluated (L443, L2256; TESSERA v1.6, slice 5m)."
	| unheld standIn response read |
	self openAll.
	unheld := TesseraOids oidOfHome: (configurations at: 2) home + 50 serial: 1.
	standIn := RemoteStandIn for: TesseraShelfFixture oid: unheld timeline: 1.
	response := self queued: (self attemptAt: 2 send: #labelOf: with: { standIn } reading: { standIn } token: 'unheld') index: 2.
	self assert: (response notNil and: [ response isRejected ]) description: 'not rejected: ' , response printString.
	read := ((response outcomeRecord at: 3) at: 3).
	self assert: (read isInteger and: [ read < response revision ]) description: 'the revision read is not below the turn''s: ' , response outcomeRecord printString.
	self
		assert: response outcome = (TesseraTce encode: (TesseraRecords notYetPublished: (TesseraQualifiedReference timeline: 1 oid: unheld) home: (configurations at: 2) home position: read))
		description: 'another rejection: ' , response outcomeRecord printString
]
