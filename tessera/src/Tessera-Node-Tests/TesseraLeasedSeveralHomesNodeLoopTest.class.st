"TesseraSeveralHomesNodeLoopTest's three loops of two homes under fencing mechanism 3 (§6.4.3), every test of it run again so (TM5's slice 5i2, T52), as TesseraLeasedNodeLoopTest runs TesseraNodeLoopTest's: setUp runs the identity authority's loop with the deployment's two homes in a Task of its own (TesseraTestDeployment runAuthorityOf:…), prepares the replicas from the facts it answers (prepareFrom:), and runs the node loops each holding its voter's lease from the authority's process, as TesseraNodeMain's nodes do; sessions come from the authority's process over the wire. With the loops connected to the authority, a stager's lookup of an OID no home holds goes over its loop's channel to the authority's process and comes back to the stager with the credential of the authority's machine (TesseraNodeLoop lookUp:, lookedUp:)."
Class {
	#name : #TesseraLeasedSeveralHomesNodeLoopTest,
	#superclass : #TesseraSeveralHomesNodeLoopTest,
	#instVars : [ 'authorityInbox', 'portCell', 'authorityTask' ],
	#category : 'Tessera-Node-Tests'
}

{ #category : #helpers }
TesseraLeasedSeveralHomesNodeLoopTest >> sessionOf: aCallerName [
	"A new session of aCallerName, issued to it by the authority's process over the wire."
	| client |
	client := TesseraTestDeployment clientAs: aCallerName deployment: 'tessera-node' port: (portCell at: 1).
	^ [ TesseraSession caller: aCallerName utf8Encoded statement: (client sessionFor: aCallerName) ] ensure: [ client close ]
]

{ #category : #running }
TesseraLeasedSeveralHomesNodeLoopTest >> setUp [
	"The authority's loop with the deployment's two homes in a Task of its own, and from its facts a replica of each home on each of three leased loops (prepareFrom:)."
	| theInbox theCell runner thePort client facts theAddresses theHomes theGroup theRanges |
	self sleepsInRealTime ifFalse: [ ^ self skip: 'a virtual clock (manytalk test''s reference executor): the authority''s and the nodes'' loops run in real time in the image and under --parallel' ].
	theInbox := TesseraNodeAddress newInbox.
	theCell := SharedStorage size: 1 initial: 0.
	authorityInbox := theInbox.
	portCell := theCell.
	authorityTask := self startAuthority: theInbox cell: theCell.
	self assert: (self waitUntil: [ (theCell at: 1) > 0 ] millis: self patience) description: 'the authority listens'.
	thePort := theCell at: 1.
	client := TesseraTestDeployment clientAs: 'alice' deployment: 'tessera-node' port: thePort.
	facts := client facts.
	client close.
	self prepareFrom: facts.
	theAddresses := addresses.
	theHomes := homes.
	theGroup := configurations first group.
	theRanges := self firstRanges.
	runner := self class.
	task := Task execute: [ runner runLoopsAt: theAddresses homes: theHomes group: theGroup ranges: theRanges facts: facts authorityPort: thePort ]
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
	"A request at home 2 that declares for reading an OID of a home the authority never issued awaits a lookup at the identity authority (§1.2 rule 5, 'An OID that no home holds'; §7.2 L2287; TM5's slice 5i2): the stager's port puts it on its loop's inbox, the loop sends it on its connection to the authority's process (TesseraNodeLoop lookUp:), whose answer — no reserved range holds the OID — comes back to the stager under the authority's credential (lookedUp:), and the attempt is rejected NotYetPublished naming the OID, the turn's own home and the revision of its state the evaluation read, as on a simulated group (TesseraLookupTest): below the revision the turn is recorded at, by more than one where a tick was appended while it was evaluated (L456, L2287; TESSERA v1.6, slice 5m)."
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

{ #category : #running }
TesseraLeasedSeveralHomesNodeLoopTest class >> runLoopsAt: someAddresses homes: someHomes group: aGroup ranges: someRanges facts: someFacts authorityPort: aPort [
	"Run one loop per address in this process (loopsAt:homes:group:ranges:), each holding its voter's lease from the authority on aPort, until each is stopped."
	| loops |
	loops := self loopsAt: someAddresses homes: someHomes group: aGroup ranges: someRanges.
	^ TesseraTestDeployment run: loops after: [ loops do: [ :each |
		each
			lease: (TesseraNodeMain holderFor: each id facts: someFacts suite: TesseraTestDeployment suite)
			authority: TesseraTestDeployment authorityMachine
			port: aPort ] ]
]

{ #category : #running }
TesseraLeasedSeveralHomesNodeLoopTest >> startAuthority: anInbox cell: aCell [
	"The authority's loop in a Task of its own, its port on aCell once it listens."
	^ Task execute: [ TesseraTestDeployment runAuthorityOf: 'tessera-node' leaseMillis: 4000 homes: 2 inbox: anInbox port: aCell ]
]
