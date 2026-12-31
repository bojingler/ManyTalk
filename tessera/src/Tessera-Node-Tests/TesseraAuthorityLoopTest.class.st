"The identity authority's loop (TesseraAuthorityLoop; TM4's slice 4f4) over real loopback connections in one image: setUp runs it in a Task (TesseraTestDeployment runAuthorityOf:…), leases of 4 s, listening on a port the system chooses, which it puts on a cell; the tests reach it over channels, as clients (clientAs:) and as bare links (linkAs:) of machines each in its own role, and ask its inbox for its status, a crash and a restart. Every node is told the same facts, every session is a new one, a grant verifies as the voter's lease and a repeat of a granted request is answered with the same statement (L1717), a machine that is no voter is refused, nobody asks for another (TM7's slice 7d), requests that arrive together are granted in one transition, a request the wire does not read or a frame half sent troubles nobody else, and a crash keeps what was recorded. Real time throughout: skipped on manytalk test's virtual clock, as TesseraNodeLoopTest's loops are."
Class {
	#name : #TesseraAuthorityLoopTest,
	#superclass : #TestCase,
	#instVars : [ 'inbox', 'portCell', 'task', 'clients' ],
	#category : 'Tessera-Node-Tests'
}

{ #category : #helpers }
TesseraAuthorityLoopTest >> ask: aSelector [
	"The loop's answer to a question, or nil when none comes within TesseraTestDeployment patienceMillis."
	^ self ask: aSelector within: TesseraTestDeployment patienceMillis
]

{ #category : #helpers }
TesseraAuthorityLoopTest >> ask: aSelector within: milliseconds [
	"The loop's answer to a question, or nil when none comes in time; an error where its Task ended on one."
	^ TesseraTestDeployment answerTo: aSelector with: #() at: inbox of: task within: milliseconds
]

{ #category : #helpers }
TesseraAuthorityLoopTest >> holder: aNumber facts: someFacts [
	"A lease holder of node-<aNumber>, built from the facts as a node's is, its timer read now."
	| holder |
	holder := TesseraLeaseHolder
		machine: ('node-' , aNumber printString) utf8Encoded
		group: (someFacts at: 8)
		servingEpoch: (someFacts at: 9)
		suite: TesseraTestDeployment suite
		credential: (someFacts at: 6)
		floor: (someFacts at: 7)
		bootNonce: aNumber.
	holder now: SystemClock continuousMicros.
	^ holder
]

{ #category : #helpers }
TesseraAuthorityLoopTest >> port [
	^ portCell at: 1
]

{ #category : #running }
TesseraAuthorityLoopTest >> setUp [
	| theInbox theCell |
	self sleepsInRealTime ifFalse: [ ^ self skip: 'a virtual clock (manytalk test''s reference executor): the authority''s loop runs in real time in the image and under --parallel' ].
	theInbox := TesseraNodeAddress newInbox.
	theCell := SharedStorage size: 1 initial: 0.
	inbox := theInbox.
	portCell := theCell.
	clients := OrderedCollection new.
	task := Task execute: [ TesseraTestDeployment runAuthorityOf: 'tessera-loop' leaseMillis: 4000 homes: 1 inbox: theInbox port: theCell ].
	self assert: (self waitUntil: [ (theCell at: 1) > 0 ] millis: TesseraTestDeployment patienceMillis) description: 'the authority listens'
]

{ #category : #helpers }
TesseraAuthorityLoopTest >> sleepsInRealTime [
	"Whether a sleep here takes real time (TesseraTestDeployment sleepsInRealTime)."
	^ TesseraTestDeployment sleepsInRealTime
]

{ #category : #running }
TesseraAuthorityLoopTest >> tearDown [
	"Close every client, stop the loop and wait until it has answered."
	inbox isNil ifTrue: [ ^ self ].
	clients do: [ :each | [ each close ] on: Error do: [ :e | e return: nil ] ].
	task observation isPending ifTrue: [ self ask: #stop within: TesseraTestDeployment stoppingMillis ]
]

{ #category : #tests }
TesseraAuthorityLoopTest >> testACrashKeepsWhatWasRecorded [
	"The authority's process ends and starts again over the same journal (L3368): nobody is answered while it is down; afterwards the sessions it issued are replayed, so that the next is a new one, and a grant it recorded is answered again to its request's repeat (L1717)."
	| facts first request granted |
	facts := (self clientAs: 'alice') facts.
	first := (TesseraStatement fromSigned: ((self clientAs: 'alice') sessionFor: 'alice')) body first.
	request := (self holder: 1 facts: facts) requestDue.
	granted := (self clientAs: 'node-1') lease: request within: 3000.
	self assert: (self ask: #crash) equals: true.
	self assert: (TesseraTestDeployment clientAs: 'alice' deployment: 'tessera-loop' port: self port within: 0) isNil description: 'nobody listens while the authority is down'.
	self assert: (self ask: #restart) equals: self port.
	self assert: (TesseraStatement fromSigned: ((self clientAs: 'alice') sessionFor: 'alice')) body first > first description: 'the sessions issued before the crash are replayed (ASES)'.
	self assert: ((self clientAs: 'node-1') lease: request within: 3000) = granted description: 'a grant recorded before the crash is answered again (L1717)'.
	self assert: (self clientAs: 'node-1') facts = facts
]

{ #category : #tests }
TesseraAuthorityLoopTest >> testAPortThatIsTakenIsAnErrorAtOnce [
	"While the tests' authority is down, the port beside its own is still taken, the sign by which another run of tests passes both over (TesseraTestDeployment signBeside:). Where somebody has its own port all the same, whoever asks it to come back is told so at once, and not when the test's time is over."
	| began taken told |
	self assert: (self ask: #crash) equals: true.
	self should: [ TesseraConnections listenerAt: self port + 1 ] raise: NetError.
	taken := TesseraConnections listenerAt: self port.
	began := SystemClock monotonicMillis.
	told := [ [ self ask: #restart ] on: IndependentFailure do: [ :e | e return: e messageText ] ] ensure: [ taken close ].
	self assert: (told includesSubstring: 'NetError').
	self assert: SystemClock monotonicMillis - began < 10000
]

{ #category : #tests }
TesseraAuthorityLoopTest >> testAFrameHalfSentStallsNobody [
	| frame half |
	frame := TesseraFrames frameOf: TesseraAuthorityWire deploymentRequest.
	half := self linkAs: 'node-2'.
	half socket write: (frame copyFrom: 1 to: 6).
	self assert: ((self clientAs: 'alice') facts at: 3) equals: 1.
	half socket write: (frame copyFrom: 7 to: frame size).
	self assert: (TesseraAuthorityWire answerFrom: (half nextPayloadWithin: 3000)) first equals: #facts
]

{ #category : #tests }
TesseraAuthorityLoopTest >> testAGrantVerifiesAsTheVotersLease [
	"The lease counts from its request on. How much is left of its 4 s depends on what the machine needed meanwhile, so what is left is compared with the time that has passed."
	| facts holder statement began left passed |
	facts := (self clientAs: 'alice') facts.
	holder := self holder: 2 facts: facts.
	began := SystemClock continuousMicros.
	statement := (self clientAs: 'node-2') lease: holder requestDue within: 3000.
	self assert: (holder take: statement) description: 'the holder takes the grant'.
	left := holder remaining.
	passed := SystemClock continuousMicros - began.
	self assert: left <= 4000000 description: 'no more than the lease is left: ' , left printString.
	self assert: left + passed >= 4000000 description: 'after ' , passed printString , ' µs ' , left printString , ' are left of 4000000'.
	self assert: (holder isLive or: [ SystemClock continuousMicros - began >= 4000000 ]) description: 'the lease is live'
]

{ #category : #tests }
TesseraAuthorityLoopTest >> testAMachineThatIsNoVoterIsRefused [
	"A replica of the group that is no voter of it asks for its own lease; the channel goes on."
	| client facts |
	client := self clientAs: 'node-9'.
	facts := client facts.
	self should: [ client lease: (self holder: 9 facts: facts) requestDue within: 3000 ] raise: TesseraAuthorityRefused.
	self assert: client facts = facts description: 'a refusal is an answer: the channel goes on'
]

{ #category : #tests }
TesseraAuthorityLoopTest >> testARepeatOfAGrantedRequestIsAnsweredWithItsStatement [
	"L1717: a request already granted is answered with the recorded grant's statement, on another channel of its voter too."
	| facts request first |
	facts := (self clientAs: 'alice') facts.
	request := (self holder: 1 facts: facts) requestDue.
	first := (self clientAs: 'node-1') lease: request within: 3000.
	self assert: ((self clientAs: 'node-1') lease: request within: 3000) equals: first
]

{ #category : #tests }
TesseraAuthorityLoopTest >> testARequestTheWireDoesNotReadEndsOnlyItsConnection [
	| client garbage |
	client := self clientAs: 'alice'.
	garbage := self linkAs: 'node-1'.
	garbage write: #[1 2 3].
	self should: [ garbage nextPayloadWithin: 3000 ] raise: NetError.
	self assert: (self waitUntil: [ ((self ask: #status) at: 5) = 1 ] millis: TesseraTestDeployment patienceMillis) description: 'the garbage''s channel is closed, the client''s kept'.
	self assert: (client facts at: 3) equals: 1
]

{ #category : #tests }
TesseraAuthorityLoopTest >> testEveryNodeIsToldTheDeploymentsFacts [
	| facts |
	facts := (self clientAs: 'node-1') facts.
	self assert: facts first equals: 'tessera-loop' utf8Encoded.
	self assert: (facts at: 3) equals: 1.
	self assert: (facts at: 4) equals: { 1. TesseraProfile oidReservation }.
	self assert: (facts at: 5) equals: { 1. TesseraProfile effectIdReservation }.
	self assert: (facts at: 10) equals: (TesseraAuthority machinesOf: 3).
	self assert: (facts at: 11) equals: 4000.
	self assert: (self clientAs: 'node-2') facts = facts description: 'every node is told the same facts'
]

{ #category : #tests }
TesseraAuthorityLoopTest >> testEverySessionIsANewOne [
	| client first second |
	client := self clientAs: 'alice'.
	first := (TesseraStatement fromSigned: (client sessionFor: 'alice')) body.
	second := (TesseraStatement fromSigned: (client sessionFor: 'alice')) body.
	self assert: first last equals: 'alice' utf8Encoded.
	self deny: first first = second first
]

{ #category : #tests }
TesseraAuthorityLoopTest >> testRequestsThatArriveTogetherAreGrantedInOneTransition [
	"Three voters' requests, each on its own channel, that one pass of the loop finds: one transition grants all three (L3366: at most 3 a transition), each answered on its channel. The loop is this test's own, passed by hand, so that the pass comes once all three wait."
	| authority loop port voters links facts answers |
	authority := TesseraTestDeployment authorityOf: 'tessera-loop' leaseMillis: 4000 homes: 1.
	loop := TesseraAuthorityLoop authority: authority home: 1 inbox: nil connections: (TesseraConnections trust: authority trust).
	port := loop listenOn: 0.
	facts := authority deploymentFactsOf: 1.
	voters := (1 to: 3) collect: [ :i | TesseraTestDeployment connectionsOf: 'node-' , i printString deployment: 'tessera-loop' ].
	links := voters collect: [ :each |
		each
			connectTo: TesseraTestDeployment authorityMachine
			port: port
			role: (TesseraTestDeployment roleOf: 'node-1')
			peerRole: TesseraTrustRecords identityAuthority
			millis: 2000 ].
	self assert: (self waitUntil: [ loop pass. voters do: [ :each | each step ]. (links allSatisfy: [ :each | each isOpen ]) and: [ loop connections accepted size = 3 ] ] millis: 5000) description: 'three channels'.
	1 to: 3 do: [ :i | (voters at: i) write: (TesseraAuthorityWire leaseRequest: (self holder: i facts: facts) requestDue) to: (links at: i) ].
	self assert: (self waitUntil: [ (NetSocket readyAmong: (loop connections accepted collect: [ :each | each socket ]) timeoutMillis: 5) size = 3 ] millis: 5000) description: 'three requests wait'.
	loop pass.
	answers := links collect: [ :each | TesseraAuthorityWire answerFrom: (each nextPayloadWithin: 3000) ].
	self assert: (answers allSatisfy: [ :each | each first = #grant ]).
	self assert: ((((loop status at: 6) select: [ :each | (each at: 2) = #granted ]) collect: [ :each | each at: 3 ]) asArray) equals: #(3) asArray.
	voters do: [ :each | each close ].
	loop stop
]

{ #category : #helpers }
TesseraAuthorityLoopTest >> waitUntil: aBlock millis: milliseconds [
	"Whether aBlock answers true within milliseconds, asked every 20 ms."
	| deadline |
	deadline := SystemClock monotonicMillis + milliseconds.
	[ aBlock value ] whileFalse: [
		SystemClock monotonicMillis > deadline ifTrue: [ ^ false ].
		SystemClock sleepMillis: 20 ].
	^ true
]

{ #category : #tests }
TesseraAuthorityLoopTest >> testTheDeploymentsFactsAreCachedForANodesRestart [
	"A node asks the authority's process for the deployment's facts once and caches them in its data directory (TesseraNodeMain deploymentFactsAt:machine:role:over:disk:homes:), so that it starts again while the authority is down (§7.2 L2401); a cache of another deployment and a damaged one are refused."
	| disk facts connections |
	disk := TesseraMemoryDisk empty.
	connections := TesseraTestDeployment connectionsOf: 'node-1' deployment: 'tessera-loop'.
	facts := self factsOver: connections disk: disk.
	self assert: facts = (self clientAs: 'alice') facts.
	self assert: (disk sizeOf: TesseraNodeMain factsPath) notNil.
	self assert: (self ask: #crash) equals: true.
	self assert: (self factsOver: connections disk: disk) = facts description: 'the cache serves while the authority is down'.
	self should: [ self factsOver: (TesseraTestDeployment connectionsOf: 'node-1' deployment: 'another') disk: disk ] raise: TesseraAuthorityRefused.
	disk damage: TesseraNodeMain factsPath at: 30.
	self should: [ self factsOver: connections disk: disk ] raise: TesseraAuthorityRefused
]

{ #category : #tests }
TesseraAuthorityLoopTest >> testFactsOlderThanAHomeAreAskedForAgain [
	"A home was added, and the node is told of one more than its cached facts name (the guide, 'Adding a home'): it asks the authority again, and keeps what it hears. The cache differs from what the authority says in the leases' duration, by which I tell them apart."
	| disk facts connections older |
	disk := TesseraMemoryDisk empty.
	connections := TesseraTestDeployment connectionsOf: 'node-1' deployment: 'tessera-loop'.
	facts := self factsOver: connections disk: disk.
	older := ((1 to: facts size) collect: [ :i | i = 11 ifTrue: [ 77 ] ifFalse: [ facts at: i ] ]) asArray.
	TesseraNodeMain keep: older on: disk.
	self assert: ((self factsOver: connections disk: disk homes: 1) at: 11) equals: 77.
	self assert: ((self factsOver: connections disk: disk homes: 2) at: 11) equals: (facts at: 11).
	self assert: ((self factsOver: connections disk: disk homes: 1) at: 11) equals: (facts at: 11).
	self assert: (TesseraNodeMain homesKeptIn: disk standingFor: connections trust) equals: 1.
	self assert: (TesseraNodeMain homesKeptIn: TesseraMemoryDisk empty standingFor: connections trust) equals: 0
]

{ #category : #tests }
TesseraAuthorityLoopTest >> testAFurtherRangeIsAnsweredByItsNumber [
	"TM4's slice 4f5: the deployment's home asks the authority's process for its next range of OIDs by its number; the answer is the range that follows the first, and asking again for that number answers the same range; a number past the next is refused, and the channel goes on."
	| link answer facts |
	facts := (self clientAs: 'alice') facts.
	link := self linkAs: 'node-1'.
	answer := self ask: (TesseraAuthorityWire rangeRequest: { 1. 1. #oids. 2 }) on: link.
	self assert: answer first equals: #range.
	self assert: (answer at: 4) equals: { (facts at: 4) last + 1. (facts at: 4) last * 2 }.
	self assert: (self ask: (TesseraAuthorityWire rangeRequest: { 1. 1. #oids. 2 }) on: link) = answer description: 'the same range again'.
	self assert: (self ask: (TesseraAuthorityWire rangeRequest: { 1. 1. #oids. 9 }) on: link) first equals: #refused
]

{ #category : #tests }
TesseraAuthorityLoopTest >> testACloseAtTheAuthorityAndTheClosedRunsAreAnswered [
	"TM6's slice 6b, records 3 and 4 of the authority's wire: a caller closes its session at the authority's process and is answered with the certification of its closed run (type 3); another caller's close of an open session is refused, in its own name by the authority and in the owner's by the role; the runs closed at or above an ID come back to a replica as type-3 statements, at most the profile's count however many are asked, with whether more remain."
	| alice bob var answer first second certification run |
	alice := self linkAs: 'alice'.
	bob := self linkAs: 'bob'.
	first := (TesseraStatement fromSigned: (self ask: (TesseraAuthorityWire sessionRequest: 'alice') on: alice) last) body first.
	second := (TesseraStatement fromSigned: (self ask: (TesseraAuthorityWire sessionRequest: 'alice') on: alice) last) body first.
	answer := self ask: (TesseraAuthorityWire closeRequest: 'alice' session: first) on: alice.
	self assert: answer first equals: #closed.
	certification := TesseraStatement fromSigned: answer last.
	self assert: certification statementType equals: 3.
	self assert: certification body asArray equals: { first. first }.
	self assert: (self ask: (TesseraAuthorityWire closeRequest: 'bob' session: second) on: bob) first equals: #refused.
	self assert: (self ask: (TesseraAuthorityWire closeRequest: 'alice' session: second) on: bob) last equals: 'a session is closed by its own caller'.
	answer := self ask: (TesseraAuthorityWire runsRequest: first limit: 1000) on: (self linkAs: 'node-1').
	self assert: answer first equals: #runs.
	self assert: (answer at: 2) asArray equals: { certification signed }.
	run := TesseraStatement fromSigned: (answer at: 2) first.
	self assert: run statementType equals: 3.
	self assert: run body asArray equals: { first. first }.
	self deny: (answer at: 3)
]

{ #category : #helpers }
TesseraAuthorityLoopTest >> clientAs: aMachine [
	"A new client of the authority on aMachine, in its role (TesseraTestDeployment), closed in tearDown."
	| client |
	client := TesseraTestDeployment clientAs: aMachine deployment: 'tessera-loop' port: self port.
	self assert: client notNil description: 'a channel to the authority'.
	clients add: client.
	^ client
]

{ #category : #helpers }
TesseraAuthorityLoopTest >> linkAs: aMachine [
	"An open link of aMachine, in its role, to the authority, closed in tearDown."
	| link |
	link := (TesseraTestDeployment connectionsOf: aMachine deployment: 'tessera-loop')
		openTo: TesseraTestDeployment authorityMachine
		port: self port
		role: (TesseraTestDeployment roleOf: aMachine)
		peerRole: TesseraTrustRecords identityAuthority
		millis: 2000.
	clients add: link.
	^ link
]

{ #category : #helpers }
TesseraAuthorityLoopTest >> ask: aRequest on: aLink [
	"What the authority answers to the request's bytes on aLink (TesseraAuthorityWire answerFrom:)."
	aLink write: aRequest.
	^ TesseraAuthorityWire answerFrom: (aLink nextPayloadWithin: 3000)
]

{ #category : #tests }
TesseraAuthorityLoopTest >> testNobodyAsksForAnother [
	"§6.5.3, 'Role confinement', and §6.5.4: a channel authenticates its peer and no one else. A session goes to the caller that asks, a lease to the voter that asks, and what a home needs to a replica; every refusal is an answer, and the authority notes who asked."
	| alice voter facts lease refused |
	alice := self linkAs: 'alice'.
	voter := self linkAs: 'node-1'.
	facts := (self clientAs: 'node-2') facts.
	lease := (self holder: 2 facts: facts) requestDue.
	refused := {
		self ask: (TesseraAuthorityWire sessionRequest: 'bob') on: alice.
		self ask: (TesseraAuthorityWire leaseRequest: lease) on: alice.
		self ask: (TesseraAuthorityWire rangeRequest: { 1. 1. #oids. 2 }) on: alice.
		self ask: (TesseraAuthorityWire sessionRequest: 'alice') on: voter.
		self ask: (TesseraAuthorityWire leaseRequest: lease) on: voter }.
	self assert: (refused collect: [ :each | each first ]) asSet size equals: 1.
	self assert: refused first first equals: #refused.
	self assert: (refused collect: [ :each | each at: 3 ]) equals: {
		'a session is issued to the caller that asks for it'.
		'a request that only a replica of the group makes'.
		'a request that only a replica of the group makes'.
		'a session is issued to the caller that asks for it'.
		'a lease is granted to the voter that asks for it' }.
	self assert: (refused last at: 2) equals: (lease at: 3).
	self assert: (self ask: (TesseraAuthorityWire sessionRequest: 'alice') on: alice) first equals: #session.
	self assert: (((self ask: #status) at: 6) select: [ :each | (each at: 2) = #refused ]) size equals: 5
]

{ #category : #helpers }
TesseraAuthorityLoopTest >> factsOver: someConnections disk: aDisk [
	^ self factsOver: someConnections disk: aDisk homes: 1
]

{ #category : #helpers }
TesseraAuthorityLoopTest >> factsOver: someConnections disk: aDisk homes: aCount [
	"The deployment's facts as node-1, told of so many homes, takes them at its start."
	^ TesseraNodeMain
		deploymentFactsAt: self port
		machine: TesseraTestDeployment authorityMachine
		role: (TesseraTestDeployment roleOf: 'node-1')
		over: someConnections
		disk: aDisk
		homes: aCount
]

{ #category : #tests }
TesseraAuthorityLoopTest >> testFactsOfAnAuthorityThatNoLongerStandsAreNotTaken [
	"What the authority and a cache say is judged under the machine's own trust: once a floor refuses the authority's credential, its facts are not believed, those cached are asked for again, and no channel to it opens."
	| disk connections trust facts credential |
	disk := TesseraMemoryDisk empty.
	connections := TesseraTestDeployment connectionsOf: 'node-1' deployment: 'tessera-loop'.
	trust := connections trust.
	facts := self factsOver: connections disk: disk.
	self assert: (TesseraNodeMain cachedFactsIn: disk standingFor: trust) equals: facts.
	credential := TesseraCredential fromSigned: (facts at: 6).
	trust
		meetFloor: (trust suite
			signRecord: (TesseraTrustRecords
				floorSuite: trust suite suiteNumber
				deployment: trust deployment
				lineage: trust lineage
				sequence: trust floor sequence + 1
				epoch: trust floor epoch
				revoked: { credential identity }
				retiredSuites: #())
			key: TesseraTrustSuite issuerKeyName)
		issuer: trust issuer.
	self should: [ TesseraNodeMain facts: facts judgedBy: trust ] raise: TesseraTrustRefused.
	self assert: (TesseraNodeMain cachedFactsIn: disk standingFor: trust) isNil.
	self assert: (TesseraAuthorityClient
			to: TesseraTestDeployment authorityMachine
			port: self port
			role: (TesseraTestDeployment roleOf: 'node-1')
			over: connections) isNil
]

{ #category : #tests }
TesseraAuthorityLoopTest >> testALookupIsAnsweredFromTheReservedRanges [
	"TM5's slice 5i2 (§1.2 rule 5, 'The lookup'): a staging leader's lookup is answered from the authority's committed state, each OID with the record { home. low. high } of the reserved range that holds it (TESSERA v1.6, slice 5m: the leader caches the range, L453) — the deployment's home and its first range for an OID of that range, nil for one past every range of it and for one of a home that does not exist —, repeating the home and token it names. The channel says that the identity authority answered."
	| facts home inRange pastRange noHome link answer |
	facts := (self clientAs: 'alice') facts.
	home := facts at: 3.
	inRange := TesseraOids oidOfHome: home serial: (facts at: 4) first.
	pastRange := TesseraOids oidOfHome: home serial: (facts at: 4) last * 4.
	noHome := TesseraOids oidOfHome: home + 100 serial: 1.
	link := self linkAs: 'node-3'.
	answer := self ask: (TesseraAuthorityWire lookUpRequest: { home. 7. { inRange. pastRange. noHome } }) on: link.
	self assert: answer first equals: #lookedUp.
	self assert: (answer at: 2) equals: home.
	self assert: (answer at: 3) equals: 7.
	self assert: (answer at: 4) = { { inRange. { home. (facts at: 4) first. (facts at: 4) last } }. { pastRange. nil }. { noHome. nil } } description: 'each OID with the record of the range that holds it, or nil: ' , (answer at: 4) printString.
	self assert: link channel peer identity equals: (TesseraCredential fromSigned: (facts at: 6)) identity.
	self assert: (link channel peer hasRole: TesseraTrustRecords identityAuthority) description: 'in the role of identity authority'
]
