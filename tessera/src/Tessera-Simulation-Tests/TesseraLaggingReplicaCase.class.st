"The ground of the cases of TESSERA §7.2 in which a replica of the first home lags what it publishes (TM5's slices 5e5c and 5e6), abstract, with no tests of its own, so that each case runs once (TesseraMoreThanARequestTest, TesseraFurtherWaitTest, TesseraChainBehindALaggingReplicaTest, and TesseraLookedUpRangeTest, which shrinks the ranges so that B publishes in a range only a lookup gives A; slice 5m): on the ground of TesseraSeveralGroupsCase, B is the first home, A the second, and C a third home in A's group (third, thirdTarget), opened at setUp with the gate's staged-byte bound and the profile's deadline. cutOffTheStagersSupplier cuts B's voter on A's leader's machine off from every other voter, the first group's leader moved off that machine first, so that its replica of B lags whatever B commits from then on (lagging): a stager of the second group fetches an object of B there first (TesseraWorld fetch:home:token:supplier:replica:incarnation:), finds nothing published under an OID it lags, and, once an answer shows the OID published, has the fetch, which names the answer's revision, declined and asks another supplier. That replica is this port's stand-in for 'every replica of B but its leader lags' and, where the behaviour is the same, for a member that has been collected: deletion is disabled in the gate's configuration, and the cases that need a collected member as such are not run (ADR-T01, finding 8). B's and C's objects are published by publishAtB:with:reading:token: and publishAtC:with:reading:token:. A's staging deadline is the profile's 10 seconds, so that a pass outlasts the holds a case scripts (secondDeadlineMicros). The helpers read A's requester records (requestsToB), A's place holds (holdsAtA), the world's fetch log (fetchesOfBSince:) and, while the world runs, what A's parked stagings keep (parkedMemoryAtA), asked only while A's leader has no turn that waits for its proposal: a question to it then would wait behind that turn, and the world, which the test runs, would never answer the proposal (TesseraWorld waitsForProposal:)."
Class {
	#name : #TesseraLaggingReplicaCase,
	#superclass : #TesseraSeveralGroupsCase,
	#instVars : [ 'third', 'thirdTarget', 'lagging' ],
	#category : 'Tessera-Simulation-Tests'
}

{ #category : #helpers }
TesseraLaggingReplicaCase >> attemptReading: someStandIns token: aToken [
	"Bob's key at A declaring someStandIns for reading and sending labelOf: to the first."
	^ Tessera attemptOn: secondTarget reading: someStandIns testing: #() requestId: (bob requestId: aToken) send: #labelOf: withArguments: { someStandIns first } attempt: 1
]

{ #category : #helpers }
TesseraLaggingReplicaCase >> cutOffTheStagersSupplier [
	"Cut B's voter on A's leader's machine off from every other voter, the first group's leader moved off that machine first (as TesseraSeveralGroupsTest testAFetchALaggingSupplierDeclinesGoesToAnotherSupplier does), so that its replica of B lags whatever B commits from now on: lagging is that voter, the supplier every fetch of B from A's leader goes to first."
	| machine |
	machine := (self leaderOfGroup: 2) - 1 \\ 3 + 1.
	self leader = machine ifTrue: [
		self fault: { #crash. machine } asReadOnlyCopy.
		self runFor: 3000.
		self fault: { #restart. machine } asReadOnlyCopy.
		self runFor: 3000 ].
	self deny: self leader = machine description: 'the first group''s leader is still on the stager''s machine ' , machine printString.
	lagging := machine.
	self fault: { #partition. { { machine } asReadOnlyCopy. (#(1 2 3 4 5 6) reject: [ :each | each = machine ]) asReadOnlyCopy } asReadOnlyCopy } asReadOnlyCopy
]

{ #category : #helpers }
TesseraLaggingReplicaCase >> digestOf: anAttempt [
	"The digest of anAttempt's key, by which A's records name it (TesseraHome receive:)."
	^ TesseraRecords digestOf: (TesseraTce decode: anAttempt key)
]

{ #category : #helpers }
TesseraLaggingReplicaCase >> fetchesOfBSince: aMark [
	"From the world's fetch log after its first aMark entries, A's leader's fetches for reading of objects of B — a limit above zero; a probe's is zero (§1.2 rule 8) —: { the suppliers each root was fetched from, in order, by root. the fetches still unanswered } (TesseraWorld fetchLog)."
	| log suppliers out |
	log := self ask: #fetchLog.
	suppliers := Dictionary new.
	out := Set new.
	(aMark + 1 to: log size) do: [ :index | | each |
		each := log at: index.
		((each at: 2) = #fetch and: [ (each at: 6) > 0 and: [ (TesseraOids homeOf: (each at: 5)) = configuration home ] ]) ifTrue: [
			(suppliers at: (each at: 5) ifAbsentPut: [ OrderedCollection new ]) add: (each at: 4) first.
			out add: (each at: 3) ].
		(each at: 2) = #reply ifTrue: [ out remove: (each at: 3) ifAbsent: [ nil ] ] ].
	^ { suppliers. out size }
]

{ #category : #helpers }
TesseraLaggingReplicaCase >> holdsAtA [
	"The places A's leader gave up, { pass. queued. taken. ended. released. outcome. members. key } each (TesseraHome placeHolds)."
	^ self askSecondGroupHome: second home selector: #placeHolds
]

{ #category : #helpers }
TesseraLaggingReplicaCase >> namedOf: aDigest in: aRequest [
	"How many OIDs of the attempt of aDigest aRequest names."
	^ (aRequest at: 4) inject: 0 into: [ :sum :each | each first = aDigest ifTrue: [ sum + (each at: 3) ] ifFalse: [ sum ] ]
]

{ #category : #helpers }
TesseraLaggingReplicaCase >> publishAtB: aSelector with: someArguments reading: someReads token: aToken [
	"Alice's key aToken at B, its binding declaring someReads for reading, sending aSelector with someArguments to B's root, committed by the first group's leader, the world run a second longer: a stand-in of the object it answers."
	| replies response |
	replies := self deliver: (Tessera attemptOn: target reading: someReads testing: #() requestId: (alice requestId: aToken) send: aSelector withArguments: someArguments attempt: 1) operation: #submit: at: self leader after: 0.
	self assert: (self run: [ replies size > 0 ] within: 20000) description: aToken , ' was not decided at B'.
	response := replies next.
	self assert: (response notNil and: [ response isCommitted ]) description: aToken , ' was not published at B: ' , response printString.
	self runFor: 1000.
	^ RemoteStandIn for: (Smalltalk at: #TesseraShelfFixture) oid: response result oid timeline: 1
]

{ #category : #helpers }
TesseraLaggingReplicaCase >> publishAtC: aSelector with: someArguments reading: someReads token: aToken [
	"Alice's key aToken at C, its binding declaring someReads for reading, sending aSelector with someArguments to C's root, committed at C, the world run half a second longer: a stand-in of the object it answers."
	| replies response |
	replies := self deliver: (Tessera attemptOn: thirdTarget reading: someReads testing: #() requestId: (alice requestId: aToken) send: aSelector withArguments: someArguments attempt: 1) toSecondGroupHome: third home.
	self assert: (self run: [ replies size > 0 ] within: 20000) description: aToken , ' was not decided at C'.
	response := replies next.
	self assert: (response notNil and: [ response isCommitted ]) description: aToken , ' was not published at C: ' , response printString.
	self runFor: 500.
	^ RemoteStandIn for: (Smalltalk at: #TesseraShelfFixture) oid: response result oid timeline: 1
]

{ #category : #helpers }
TesseraLaggingReplicaCase >> publishHolderOf: aRoot [
	"C's object that holds references to every entry of aRoot, an object of B (TesseraShopFixture publishHolderOf:), its key declaring aRoot for reading: a stand-in of it."
	^ self publishAtC: #publishHolderOf: with: { aRoot } reading: { aRoot } token: 'holder'
]

{ #category : #helpers }
TesseraLaggingReplicaCase >> requestsToB [
	"A's leader's requests for observations to B, in the order they were sent, { token. home. how many OIDs it names. named. left. sent. answered. awaiting } each, named { key digest. OIDs it awaits. of them named. token of its first pass } each (TesseraHome requesterRecords)."
	^ ((self askSecondGroupHome: second home selector: #requesterRecords) select: [ :each | (each at: 2) = configuration home ]) asArray
]

{ #category : #helpers }
TesseraLaggingReplicaCase >> roundsOf: aDigest in: someRequests [
	"The requests to B that name the attempt of aDigest or leave it, from the first sent after it began to wait to the last that names it: its rounds (§2.3, 'Rounds are bounded')."
	| involved var rounds |
	involved := OrderedCollection new.
	rounds := #().
	someRequests do: [ :request |
		((request at: 4) anySatisfy: [ :each | each first = aDigest ])
			ifTrue: [
				involved add: request.
				rounds := involved asArray ]
			ifFalse: [ ((request at: 5) anySatisfy: [ :each | each first = aDigest ]) ifTrue: [ involved add: request ] ] ].
	^ rounds
]

{ #category : #helpers }
TesseraLaggingReplicaCase >> run: aBlock within: someTicks [
	"Run the world 50 ticks at a time until aBlock answers true, at most someTicks; answers whether it did."
	| var waited |
	waited := 0.
	[ aBlock value or: [ waited >= someTicks ] ] whileFalse: [
		self runFor: 50.
		waited := waited + 50 ].
	^ aBlock value
]

{ #category : #helpers }
TesseraLaggingReplicaCase >> runUntilDecided: someReplies [
	"Run the world until every key is answered, within 30 seconds of its time."
	self assert: (self run: [ someReplies allSatisfy: [ :each | each size > 0 ] ] within: 30000) description: 'keys undecided: ' , (someReplies count: [ :each | each size = 0 ]) printString
]

{ #category : #running }
TesseraLaggingReplicaCase >> secondDeadlineMicros [
	"A's staging deadline: the profile's 10 seconds, not the one second of TesseraSeveralGroupsCase, so that a pass outlasts the holds a case scripts and its rounds of requests to B (reported in docs/profile.md); a case that needs B slower than the deadline says less."
	^ TesseraProfile stagingDeadlineMicros
]

{ #category : #running }
TesseraLaggingReplicaCase >> setUp [
	super setUp.
	third := (self newHomeConfigurationInGroup: ((self ask: #groupNames) at: 2)) withStagedBytes: TesseraProfile gateStagedBytes places: 4 deadline: TesseraProfile stagingDeadlineMicros.
	thirdTarget := RemoteStandIn for: (Smalltalk at: self rootClass) oid: (self openHome: third) oid timeline: 1
]

{ #category : #checks }
TesseraLaggingReplicaCase >> stagingMillisOf: aDigest [
	"How long the key of aDigest fetched in its one pass at A, from taking its place to the end of its fetching, in milliseconds (TesseraHome placeHolds)."
	| holds |
	holds := self holdsAtA select: [ :each | (each at: 8) = aDigest ].
	self assert: 1 equals: holds size.
	^ ((holds first at: 4) - (holds first at: 3)) // 1000
]

{ #category : #helpers }
TesseraLaggingReplicaCase >> parkedMemoryAtA [
	"What A's stagings that await publication keep, their places given up (TesseraHome parkedMemory), or nil while A's leader has a turn that waits for its proposal: a question to it then would wait behind that turn, and the world, which this test runs, would never answer the proposal (TesseraWorld waitsForProposal:)."
	| replica |
	replica := { self leaderOfGroup: 2. second home } asReadOnlyCopy.
	(world request: #waitsForProposal: with: replica) observation value ifTrue: [ ^ nil ].
	^ self askSecondGroupHome: second home selector: #parkedMemory
]
