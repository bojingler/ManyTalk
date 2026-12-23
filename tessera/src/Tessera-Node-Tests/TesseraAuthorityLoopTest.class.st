"The identity authority's loop (TesseraAuthorityLoop; TM4's slice 4f4) over real loopback connections in one image: setUp runs it in a Task over a journal on a memory disk (TesseraAuthorityMain authorityOn:…), leases of 4 s, listening on a port the system chooses, which it puts on a cell; the tests reach it with TesseraAuthorityClient and raw sockets, and ask its inbox for its status, a crash and a restart. Every node is told the same facts, every session is a new one, a grant verifies as the voter's lease and a repeat of a granted request is answered with the same statement (L1706), a machine that is no voter is refused, requests that arrive together are granted in one transition, a request the wire does not read or a frame half sent troubles nobody else, and a crash keeps what was recorded. Real time throughout: skipped on manytalk test's virtual clock, as TesseraNodeLoopTest's loops are."
Class {
	#name : #TesseraAuthorityLoopTest,
	#superclass : #TestCase,
	#instVars : [ 'inbox', 'portCell', 'task', 'clients' ],
	#category : 'Tessera-Node-Tests'
}

{ #category : #running }
TesseraAuthorityLoopTest class >> runOn: anInbox port: aCell leaseMillis: aMillis [
	"Run an authority's loop in this process over a journal on a memory disk, listening on a port the system chooses, which goes on aCell, until it is stopped."
	| loop |
	loop := TesseraAuthorityLoop
		authority: (TesseraAuthorityMain authorityOn: TesseraMemoryDisk empty deployment: 'tessera-loop' utf8Encoded voters: 3 leaseMillis: aMillis)
		home: 1
		inbox: anInbox.
	aCell at: 1 put: (loop listenOn: 0).
	^ TesseraNodeLoop run: { loop }
]

{ #category : #helpers }
TesseraAuthorityLoopTest >> ask: aSelector [
	"The loop's answer to a question, or nil when none comes within five seconds."
	| cell |
	cell := SharedQueue new: 1.
	(SharedQueue on: inbox) nextPut: { aSelector. #(). cell reference } asReadOnlyCopy.
	(self waitUntil: [ cell isEmpty not ] millis: 5000) ifFalse: [ ^ nil ].
	^ cell next
]

{ #category : #helpers }
TesseraAuthorityLoopTest >> client [
	"A new client of the authority, closed in tearDown."
	| client |
	client := TesseraAuthorityClient connectToPort: self port within: 2000.
	self assert: client notNil description: 'a connection to the authority'.
	clients add: client.
	^ client
]

{ #category : #helpers }
TesseraAuthorityLoopTest >> holder: aNumber facts: someFacts [
	"A lease holder of node-<aNumber>, built from the facts as a node's is, its timer read now."
	| holder |
	holder := TesseraLeaseHolder
		machine: ('node-' , aNumber printString) utf8Encoded
		group: (someFacts at: 8)
		servingEpoch: (someFacts at: 9)
		suite: TesseraOpenSuite open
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
	| theInbox theCell runner |
	self sleepsInRealTime ifFalse: [ ^ self skip: 'a virtual clock (manytalk test''s reference executor): the authority''s loop runs in real time in the image and under --parallel' ].
	theInbox := TesseraNodeAddress newInbox.
	theCell := SharedStorage size: 1 initial: 0.
	runner := self class.
	inbox := theInbox.
	portCell := theCell.
	clients := OrderedCollection new.
	task := Task execute: [ runner runOn: theInbox port: theCell leaseMillis: 4000 ].
	self assert: (self waitUntil: [ (theCell at: 1) > 0 ] millis: 5000) description: 'the authority listens'
]

{ #category : #helpers }
TesseraAuthorityLoopTest >> sleepsInRealTime [
	"Whether a sleep here takes real time (TesseraNodeLoopTest sleepsInRealTime)."
	| began |
	began := SystemClock monotonicMillis.
	SystemClock sleepMillis: 50.
	^ SystemClock monotonicMillis - began >= 40
]

{ #category : #running }
TesseraAuthorityLoopTest >> tearDown [
	"Close every client, stop the loop and wait until it has answered."
	inbox isNil ifTrue: [ ^ self ].
	clients do: [ :each | [ each close ] on: Error do: [ :e | e return: nil ] ].
	self ask: #stop
]

{ #category : #tests }
TesseraAuthorityLoopTest >> testACrashKeepsWhatWasRecorded [
	"The authority's process ends and starts again over the same journal (L3335): nobody is answered while it is down; afterwards the sessions it issued are replayed, so that the next is a new one, and a grant it recorded is answered again to its request's repeat (L1706)."
	| facts first request granted client |
	facts := self client facts.
	first := (TesseraStatement fromSigned: (self client sessionFor: 'alice')) body first.
	request := (self holder: 1 facts: facts) requestDue.
	granted := self client lease: request within: 3000.
	self assert: (self ask: #crash) equals: true.
	self assert: (TesseraAuthorityClient connectToPort: self port) isNil description: 'nobody listens while the authority is down'.
	self assert: (self ask: #restart) equals: self port.
	client := self client.
	self assert: (TesseraStatement fromSigned: (client sessionFor: 'alice')) body first > first description: 'the sessions issued before the crash are replayed (ASES)'.
	self assert: (client lease: request within: 3000) = granted description: 'a grant recorded before the crash is answered again (L1706)'.
	self assert: client facts = facts
]

{ #category : #tests }
TesseraAuthorityLoopTest >> testAFrameHalfSentStallsNobody [
	| frame half |
	frame := TesseraFrames frameOf: TesseraAuthorityWire deploymentRequest.
	half := NetSocket connectToPort: self port timeoutMillis: 2000.
	half write: (frame copyFrom: 1 to: 6).
	self assert: (self client facts at: 3) equals: 1.
	half write: (frame copyFrom: 7 to: frame size).
	self assert: (TesseraAuthorityWire answerFrom: (TesseraFrames readFrom: half timeout: 3000)) first equals: #facts.
	half close
]

{ #category : #tests }
TesseraAuthorityLoopTest >> testAGrantVerifiesAsTheVotersLease [
	| facts holder statement |
	facts := self client facts.
	holder := self holder: 2 facts: facts.
	statement := self client lease: holder requestDue within: 3000.
	self assert: (holder take: statement).
	holder now: SystemClock continuousMicros.
	self assert: holder isLive.
	self assert: holder remaining > 3000000
]

{ #category : #tests }
TesseraAuthorityLoopTest >> testAMachineThatIsNoVoterIsRefused [
	| client facts |
	client := self client.
	facts := client facts.
	self should: [ client lease: (self holder: 9 facts: facts) requestDue within: 3000 ] raise: TesseraAuthorityRefused.
	self assert: client facts = facts description: 'a refusal is an answer: the connection goes on'
]

{ #category : #tests }
TesseraAuthorityLoopTest >> testARepeatOfAGrantedRequestIsAnsweredWithItsStatement [
	"L1706: a request already granted is answered with the recorded grant's statement."
	| facts request first |
	facts := self client facts.
	request := (self holder: 1 facts: facts) requestDue.
	first := self client lease: request within: 3000.
	self assert: (self client lease: request within: 3000) equals: first
]

{ #category : #tests }
TesseraAuthorityLoopTest >> testARequestTheWireDoesNotReadEndsOnlyItsConnection [
	| client garbage |
	client := self client.
	garbage := NetSocket connectToPort: self port timeoutMillis: 2000.
	TesseraFrames write: #[1 2 3] on: garbage.
	self should: [ TesseraFrames readFrom: garbage timeout: 3000 ] raise: NetError.
	garbage close.
	self assert: (self waitUntil: [ ((self ask: #status) at: 5) = 1 ] millis: 3000) description: 'the garbage''s connection is closed, the client''s kept'.
	self assert: (client facts at: 3) equals: 1
]

{ #category : #tests }
TesseraAuthorityLoopTest >> testEveryNodeIsToldTheDeploymentsFacts [
	| facts |
	facts := self client facts.
	self assert: facts first equals: 'tessera-loop' utf8Encoded.
	self assert: (facts at: 3) equals: 1.
	self assert: (facts at: 4) equals: { 1. TesseraProfile oidReservation }.
	self assert: (facts at: 5) equals: { 1. TesseraProfile effectIdReservation }.
	self assert: (facts at: 10) equals: (TesseraAuthority machinesOf: 3).
	self assert: (facts at: 11) equals: 4000.
	self assert: self client facts = facts description: 'every node is told the same facts'
]

{ #category : #tests }
TesseraAuthorityLoopTest >> testEverySessionIsANewOne [
	| client first second |
	client := self client.
	first := (TesseraStatement fromSigned: (client sessionFor: 'alice')) body.
	second := (TesseraStatement fromSigned: (client sessionFor: 'alice')) body.
	self assert: first last equals: 'alice' utf8Encoded.
	self deny: first first = second first
]

{ #category : #tests }
TesseraAuthorityLoopTest >> testRequestsThatArriveTogetherAreGrantedInOneTransition [
	"Three voters' requests in one write: one transition grants all three (L3333: at most 3 a transition), each answered on the connection."
	| facts socket answers status |
	facts := self client facts.
	socket := NetSocket connectToPort: self port timeoutMillis: 2000.
	socket write: (((1 to: 3) collect: [ :i | TesseraFrames frameOf: (TesseraAuthorityWire leaseRequest: (self holder: i facts: facts) requestDue) ]) inject: ByteArray new into: [ :all :each | all , each ]).
	answers := (1 to: 3) collect: [ :i | TesseraAuthorityWire answerFrom: (TesseraFrames readFrom: socket timeout: 3000) ].
	socket close.
	self assert: (answers allSatisfy: [ :each | each first = #grant ]).
	status := self ask: #status.
	self assert: ((status at: 6) select: [ :each | (each at: 2) = #granted ]) asArray equals: { { ((status at: 6) detect: [ :each | (each at: 2) = #granted ]) first. #granted. 3 } }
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
TesseraAuthorityLoopTest >> testASessionIsRelayedToTheAuthority [
	"A node's server relays a caller's session to the authority's process (TesseraNodeServer home:authorityPort:facts:port:), and refuses it as unavailable while the authority is down (§7.2 L2387)."
	| authorityPort cell cellRef served client statement refusal |
	authorityPort := self port.
	cell := SharedQueue new: 2.
	cellRef := cell reference.
	served := Task execute: [ | server |
		server := TesseraNodeServer home: nil authorityPort: authorityPort facts: #(1 1 nil) port: 0.
		(SharedQueue on: cellRef) nextPut: server port.
		server serveConnections: 1 ].
	client := TesseraNodeClient connectToPort: cell next.
	statement := client sessionFor: 'alice'.
	self assert: (TesseraStatement fromSigned: statement) body last equals: 'alice' utf8Encoded.
	self assert: (self ask: #crash) equals: true.
	refusal := [ client sessionFor: 'bob'. nil ] on: TesseraFrameError do: [ :e | e return: e messageText ].
	self assert: (refusal notNil and: [ refusal includesSubstring: 'the identity authority is unavailable' ]) description: 'refused while the authority is down'.
	client close.
	self assert: served value equals: 2
]

{ #category : #tests }
TesseraAuthorityLoopTest >> testTheDeploymentsFactsAreCachedForANodesRestart [
	"A node asks the authority's process for the deployment's facts once and caches them in its data directory (TesseraNodeMain deploymentFactsAt:deployment:disk:), so that it starts again while the authority is down (§7.2 L2386); facts of another deployment, from the authority or the cache, and a damaged cache are refused."
	| disk facts |
	disk := TesseraMemoryDisk empty.
	facts := TesseraNodeMain deploymentFactsAt: self port deployment: 'tessera-loop' utf8Encoded disk: disk.
	self assert: facts = self client facts.
	self assert: (disk sizeOf: TesseraNodeMain factsPath) notNil.
	self should: [ TesseraNodeMain deploymentFactsAt: self port deployment: 'another' utf8Encoded disk: TesseraMemoryDisk empty ] raise: TesseraAuthorityRefused.
	self assert: (self ask: #crash) equals: true.
	self assert: (TesseraNodeMain deploymentFactsAt: self port deployment: 'tessera-loop' utf8Encoded disk: disk) = facts description: 'the cache serves while the authority is down'.
	self should: [ TesseraNodeMain deploymentFactsAt: self port deployment: 'another' utf8Encoded disk: disk ] raise: TesseraAuthorityRefused.
	disk damage: TesseraNodeMain factsPath at: 30.
	self should: [ TesseraNodeMain deploymentFactsAt: self port deployment: 'tessera-loop' utf8Encoded disk: disk ] raise: TesseraAuthorityRefused
]

{ #category : #tests }
TesseraAuthorityLoopTest >> testAFurtherRangeIsAnsweredByItsNumber [
	"TM4's slice 4f5: the deployment's home asks the authority's process for its next range of OIDs by its number; the answer is the range that follows the first, and asking again for that number answers the same range; a number past the next is refused, and the connection goes on."
	| socket var answer facts |
	facts := self client facts.
	socket := NetSocket connectToPort: self port timeoutMillis: 2000.
	TesseraFrames write: (TesseraAuthorityWire rangeRequest: { 1. 1. #oids. 2 }) on: socket.
	answer := TesseraAuthorityWire answerFrom: (TesseraFrames readFrom: socket timeout: 3000).
	self assert: answer first equals: #range.
	self assert: (answer at: 4) equals: { (facts at: 4) last + 1. (facts at: 4) last * 2 }.
	TesseraFrames write: (TesseraAuthorityWire rangeRequest: { 1. 1. #oids. 2 }) on: socket.
	self assert: (TesseraAuthorityWire answerFrom: (TesseraFrames readFrom: socket timeout: 3000)) = answer description: 'the same range again'.
	TesseraFrames write: (TesseraAuthorityWire rangeRequest: { 1. 1. #oids. 9 }) on: socket.
	self assert: (TesseraAuthorityWire answerFrom: (TesseraFrames readFrom: socket timeout: 3000)) first equals: #refused.
	socket close
]

{ #category : #tests }
TesseraAuthorityLoopTest >> testALookupIsAnsweredUnderTheAuthoritysCredential [
	"TM5's slice 5i2 (§1.2 rule 5, 'The lookup'): a lookup a node relays for a staging leader is answered from the authority's committed state, each OID with the record { home. low. high } of the reserved range that holds it (TESSERA v1.6, slice 5m: the leader caches the range, L445) — the deployment's home and its first range for an OID of that range, nil for one past every range of it and for one of a home that does not exist —, repeating the home and token it names, under the authority's own credential in the role of identity authority (role kind 2), which a leader accepts (TesseraHome isLookupAnswer:)."
	| facts home inRange pastRange noHome socket answer |
	facts := self client facts.
	home := facts at: 3.
	inRange := TesseraOids oidOfHome: home serial: (facts at: 4) first.
	pastRange := TesseraOids oidOfHome: home serial: (facts at: 4) last * 4.
	noHome := TesseraOids oidOfHome: home + 100 serial: 1.
	socket := NetSocket connectToPort: self port timeoutMillis: 2000.
	TesseraFrames write: (TesseraAuthorityWire lookUpRequest: { home. 7. { inRange. pastRange. noHome } }) on: socket.
	answer := TesseraAuthorityWire answerFrom: (TesseraFrames readFrom: socket timeout: 3000).
	socket close.
	self assert: answer first equals: #lookedUp.
	self assert: (answer at: 2) equals: home.
	self assert: (answer at: 3) equals: 7.
	self assert: (answer at: 4) = { { inRange. { home. (facts at: 4) first. (facts at: 4) last } }. { pastRange. nil }. { noHome. nil } } description: 'each OID with the record of the range that holds it, or nil: ' , (answer at: 4) printString.
	self assert: (answer at: 5) = (facts at: 6) description: 'under the authority''s own credential'.
	self assert: ((TesseraCredential fromSigned: (answer at: 5)) hasRoleKind: 2 scope: nil) description: 'in the role of identity authority'
]

{ #category : #tests }
TesseraAuthorityLoopTest >> testACloseAtTheAuthorityAndTheClosedRunsAreAnswered [
	"TM6's slice 6b, records 3 and 4 of the authority's wire: a caller closes its session at the authority's process and is answered with its certification (type 2); another caller's close of an open session is refused; the runs closed at or above an ID come back as type-3 statements, at most the profile's count however many are asked, with whether more remain."
	| socket var answer first second certification run |
	socket := NetSocket connectToPort: self port timeoutMillis: 2000.
	TesseraFrames write: (TesseraAuthorityWire sessionRequest: 'alice') on: socket.
	first := (TesseraStatement fromSigned: (TesseraAuthorityWire answerFrom: (TesseraFrames readFrom: socket timeout: 3000)) last) body first.
	TesseraFrames write: (TesseraAuthorityWire sessionRequest: 'alice') on: socket.
	second := (TesseraStatement fromSigned: (TesseraAuthorityWire answerFrom: (TesseraFrames readFrom: socket timeout: 3000)) last) body first.
	TesseraFrames write: (TesseraAuthorityWire closeRequest: 'alice' session: first) on: socket.
	answer := TesseraAuthorityWire answerFrom: (TesseraFrames readFrom: socket timeout: 3000).
	self assert: answer first equals: #closed.
	certification := TesseraStatement fromSigned: answer last.
	self assert: certification statementType equals: 2.
	self assert: certification body asArray equals: { first }.
	TesseraFrames write: (TesseraAuthorityWire closeRequest: 'bob' session: second) on: socket.
	self assert: (TesseraAuthorityWire answerFrom: (TesseraFrames readFrom: socket timeout: 3000)) first equals: #refused.
	TesseraFrames write: (TesseraAuthorityWire runsRequest: first limit: 1000) on: socket.
	answer := TesseraAuthorityWire answerFrom: (TesseraFrames readFrom: socket timeout: 3000).
	self assert: answer first equals: #runs.
	self assert: (answer at: 2) size equals: 1.
	run := TesseraStatement fromSigned: (answer at: 2) first.
	self assert: run statementType equals: 3.
	self assert: run body asArray equals: { first. first }.
	self deny: (answer at: 3).
	socket close
]
