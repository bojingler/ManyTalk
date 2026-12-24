"I am the identity authority's loop in a process of its own (TM4's slice 4f4; Phase 0's single authority, §6.4.1, across processes): I own the authority (a TesseraAuthority over its journal in the process's data directory) and the connections of its machine (TesseraConnections), and I run in the one process that holds them, as a node's loop does (TesseraNodeLoop run: runs me).

Whoever speaks to me does so over a channel on which it proved its machine and its role (TM7's slice 7d; §6.5.4): a replica of the lineage's one group, or a caller (TesseraWireRoles admitsAtAuthority:group:). A machine that asks for a key to be certified opens no channel (§6.5.3, 'Enrollment'): I am the desk of my port, and answer its one request where my owner gave me the enrollment master secret's name (enrollingWith:announcing:; slice 7f). A request that the peer's role or machine may not make is answered with a refusal (refusalOfAuthorityRequest:over:group:): a session is issued to the caller that asks for it, a lease to the voter that asks for it, and what a home needs goes to a replica.

Each pass answers the questions on my inbox, steps the connections, and answers every whole request that an open channel holds, at most sixteen of each, on the same channel (TesseraAuthorityWire): the deployment's facts (TesseraAuthority factsOfHome:), a session (issueSessionTo:), a close of a caller's session at the authority (closeSession:requestedBy:) and the runs closed there at or above an ID, at most TesseraProfile certifiedRunsPerAnswer of them (closedRunsFrom:limit:; TM6's slice 6b), each of these three at my clock's reading, to which the authority's clock is moved first so that the sessions whose lifetime has ended are closed before it answers (closeExpiredAt:; §1.5 L812), a further range of a home's reservations by its number (range:of:for:incarnation:; TM4's slice 4f5), a staging leader's lookup (rangeOfOid:; TM5's slice 5i2), or a voter's lease request (requestLease:at:), which is answered at once when the authority refuses it or answers a recorded grant again (L1706), and otherwise waits for a transition, its channel noted. Then, in the same pass, the authority proposes a transition of the waiting requests and commits it (proposeGrantsAt:, commitGrants:at:: recorded before anything is given out, L1705), and each grant goes on the channel its request came on, if that is still open; a grant whose channel is gone is its voter's to ask again, under the same request ID. Once a second the authority closes the sessions whose lifetime ended (closeExpiredAt:), which also records its clock past a minute (ACLK); their certifications are not sent anywhere: a home asks for the closed runs (TM6's slice 6c). A request the wire does not read, or a damaged frame (§7.3), ends its channel alone.

My clock (reading) is the authority's clock as its journal's replay left it plus the microseconds the continuous clock (hood item H13) has counted since, read afresh for every act (L2708), so that time stands still on the authority's clock while its process is down (L3335). The questions on my inbox are { selector. arguments. reply cell }: #stop, #status, and for the tests #crash (the authority's process ends: its connections closed, the authority crashed, what waits forgotten) and #restart (it starts again over the same journal and listens on the same port)."
Class {
	#name : #TesseraAuthorityLoop,
	#superclass : #IdentityObject,
	#instVars : [ 'authority', 'home', 'inbox', 'connections', 'port', 'asked', 'origin', 'base', 'stopped', 'events', 'sweptAt', 'desk', 'told', 'announcer' ],
	#category : 'Tessera-Node'
}

{ #category : #inbox }
TesseraAuthorityLoop >> answer: aQuestion [
	"{ selector. arguments. reply cell }: #stop, #status; #crash and #restart for the tests."
	| selector cell |
	selector := aQuestion first.
	cell := aQuestion at: 3.
	selector = #stop ifTrue: [ self stop. ^ self reply: true to: cell ].
	selector = #status ifTrue: [ ^ self reply: self status to: cell ].
	selector = #crash ifTrue: [ self crash. ^ self reply: true to: cell ].
	selector = #restart ifTrue: [ self restart. ^ self reply: port to: cell ].
	self reply: nil to: cell
]

{ #category : #answering }
TesseraAuthorityLoop >> answerTo: aPayload from: aLink [
	"The answer's bytes to one request, or nil for a lease request that waits (its grant goes on aLink once committed). A request the wire does not read is a TesseraFrameError, which ends the channel; one that the peer may not make, by its role or its machine (TesseraWireRoles; §6.5.3), and one the authority refuses are answered with the reason. The deployment's facts are my home's with the deployment's further homes (TesseraAuthority deploymentFactsOf:), and a further range names the home it is for (TM5's slice 5i1). A staging leader's lookup, which its node sends, is answered from the authority's committed state, each OID with the record of the reservation whose range holds it, { home. low. high }, or nil (TesseraAuthority rangeOfOid:; TESSERA v1.6, slice 5m); the channel says that the identity authority answered (§1.2 rule 5, 'The lookup'; TM5's slice 5i2); while the authority refuses, the refusal goes back and the node asks again. A session, a close at the authority and the runs closed there (TM6's slice 6b) are answered at my clock's reading now: the authority's clock is moved to it first, which closes the sessions whose lifetime has ended (closeExpiredAt:; §1.5 L812), so that a session past its lifetime neither counts against the bound nor is answered open; at most TesseraProfile certifiedRunsPerAnswer runs go in one answer, which names again the home and token of a home's request (TM6's slice 6c)."
	| request selector argument refusal |
	request := TesseraAuthorityWire requestFrom: aPayload.
	selector := request first.
	refusal := TesseraWireRoles refusalOfAuthorityRequest: request over: aLink channel group: self group.
	refusal isNil ifFalse: [
		self note: { #refused. aLink peerMachine. selector }.
		^ TesseraAuthorityWire refusedBytes: (selector = #lease: ifTrue: [ (request at: 2) first at: 3 ] ifFalse: [ nil ]) text: refusal ].
	selector = #deployment ifTrue: [ ^ self refusing: nil during: [ TesseraAuthorityWire factsBytes: (authority deploymentFactsOf: home) ] ].
	selector = #renew ifTrue: [
		^ self refusing: nil during: [
			authority closeExpiredAt: self reading.
			TesseraAuthorityWire renewalBytes: (authority renewUnder: aLink channel peer) ] ].
	argument := (request at: 2) first.
	(#(#session: #close: #runs:) includes: selector) ifTrue: [ self refusing: nil during: [ authority closeExpiredAt: self reading ] ].
	selector = #session: ifTrue: [ ^ self refusing: nil during: [ TesseraAuthorityWire sessionBytes: (authority issueSessionTo: argument) ] ].
	selector = #close: ifTrue: [ ^ self refusing: nil during: [ TesseraAuthorityWire closedBytes: (authority closeSession: (argument at: 2) requestedBy: argument first) ] ].
	selector = #runs: ifTrue: [
		^ self refusing: nil during: [ | answer |
			answer := authority closedRunsFrom: argument first limit: ((argument at: 2) min: TesseraProfile certifiedRunsPerAnswer).
			argument size = 4
				ifTrue: [ TesseraAuthorityWire runsBytes: answer first more: answer last home: (argument at: 3) token: (argument at: 4) ]
				ifFalse: [ TesseraAuthorityWire runsBytes: answer first more: answer last ] ] ].
	selector = #range: ifTrue: [
		^ self refusing: nil during: [
			TesseraAuthorityWire
				rangeBytes: (argument at: 3)
				number: (argument at: 4)
				range: (authority range: (argument at: 4) of: (argument at: 3) for: argument first incarnation: (argument at: 2))
				home: argument first ] ].
	selector = #lookUp: ifTrue: [
		^ self refusing: nil during: [
			TesseraAuthorityWire
				lookedUpBytes: argument first
				token: (argument at: 2)
				answers: ((argument at: 3) collect: [ :oid | { oid. authority rangeOfOid: oid } ]) asArray ] ].
	^ self lease: argument from: aLink
]

{ #category : #accessing }
TesseraAuthorityLoop >> authority [
	^ authority
]

{ #category : #'crash and restart' }
TesseraAuthorityLoop >> crash [
	"The authority's process ends (tests): every connection closed and nobody listening, the authority crashed, what waits forgotten."
	connections close.
	authority crash.
	asked := Dictionary new.
	self note: #(#crashed)
]

{ #category : #leases }
TesseraAuthorityLoop >> grant [
	"A transition of the waiting lease requests, proposed and committed in this pass: the authority records it before anything is given out (L1705), then each grant goes on the channel its request came on if that is still open. A grant whose channel is gone is its voter's to ask again; the authority answers the repeat with the same statement (L1706)."
	| token granted |
	token := authority proposeGrantsAt: self reading.
	token isNil ifTrue: [ ^ self ].
	granted := authority commitGrants: token at: self reading.
	granted do: [ :each |
		connections
			write: (TesseraAuthorityWire grantBytes: (each at: 2) statement: (each at: 3))
			to: (asked removeKey: (each at: 2) ifAbsent: [ nil ]) ].
	self note: { #granted. granted size }
]

{ #category : #running }
TesseraAuthorityLoop >> isStopped [
	^ stopped
]

{ #category : #answering }
TesseraAuthorityLoop >> lease: aRequest from: aLink [
	"A voter's lease request { holder. group. request }: the recorded grant's statement again (L1706), the authority's refusal, or nil while it waits for a transition, aLink noted as where its grant goes (a repeat on another channel moves it there)."
	| answer |
	answer := [ authority requestLease: aRequest at: self reading ]
		on: TesseraAuthorityRefused
		do: [ :e | ^ TesseraAuthorityWire refusedBytes: (aRequest at: 3) text: (e messageText ifNil: [ 'refused' ]) ].
	answer = #waiting ifFalse: [ ^ TesseraAuthorityWire grantBytes: (aRequest at: 3) statement: answer ].
	asked at: (aRequest at: 3) put: aLink.
	^ nil
]

{ #category : #connections }
TesseraAuthorityLoop >> listenOn: aPort [
	"Listen on the loopback port aPort, 0 for one the system chooses, for the machines of the deployment, each in its role, and for those that ask for a key to be certified; answer the port."
	port := connections
		listenOn: aPort
		admitting: [ :context | TesseraWireRoles admitsAtAuthority: context group: self group ]
		whenOpen: nil
		desk: self.
	^ port
]

{ #category : #accessing }
TesseraAuthorityLoop >> note: anEvent [
	"Keep the last 32 events for status."
	events addLast: ({ self reading } , anEvent) asReadOnlyCopy.
	events size > 32 ifTrue: [ events removeFirst ]
]

{ #category : #running }
TesseraAuthorityLoop >> pass [
	"One round: the inbox, the connections stepped, every open channel's whole requests answered, a transition of the waiting lease requests proposed and committed, expired sessions closed once a second. Nothing but the inbox while the authority is down."
	self serveInbox.
	(stopped or: [ authority isStopped ]) ifTrue: [ ^ self ].
	connections step.
	connections read: connections accepted do: [ :link :payload | | answer |
		answer := self answerTo: payload from: link.
		answer isNil ifFalse: [ connections write: answer to: link ] ].
	self grant.
	self sweep
]

{ #category : #accessing }
TesseraAuthorityLoop >> port [
	^ port
]

{ #category : #clock }
TesseraAuthorityLoop >> reading [
	"The authority's clock now, in microseconds: its reading after its replay plus what the continuous clock has counted since (H13), read afresh for every act (L2708)."
	^ base + (SystemClock continuousMicros - origin)
]

{ #category : #answering }
TesseraAuthorityLoop >> refusing: aRequestOrNil during: aBlock [
	"aBlock's answer, or the authority's refusal of aRequestOrNil as an answer of the wire."
	^ aBlock
		on: TesseraAuthorityRefused
		do: [ :e | e return: (TesseraAuthorityWire refusedBytes: aRequestOrNil text: (e messageText ifNil: [ 'refused' ])) ]
]

{ #category : #inbox }
TesseraAuthorityLoop >> reply: aValue to: aCellReference [
	aCellReference isNil ifTrue: [ ^ self ].
	(SharedQueue on: aCellReference) nextPut: aValue
]

{ #category : #'crash and restart' }
TesseraAuthorityLoop >> restart [
	"The authority's process starts again (tests): the authority over the same journal (TesseraAuthority restart), my clock from the reading it replays, listening on the same port."
	authority restart.
	self startClock.
	self listenOn: port.
	self note: #(#restarted)
]

{ #category : #inbox }
TesseraAuthorityLoop >> serveInbox [
	"Answer the questions waiting on the inbox, at most 16 a pass."
	inbox isNil ifTrue: [ ^ self ].
	16 timesRepeat: [
		(stopped or: [ inbox isEmpty ]) ifTrue: [ ^ self ].
		self answer: inbox next ]
]

{ #category : #running }
TesseraAuthorityLoop >> start [
	"Nothing to begin (TesseraNodeLoop run: starts every loop): the authority started on its journal when it was made."
	^ self
]

{ #category : #clock }
TesseraAuthorityLoop >> startClock [
	"My clock from now on: the authority's as its journal's replay left it, going on by the continuous clock."
	base := authority clock.
	origin := SystemClock continuousMicros.
	sweptAt := base
]

{ #category : #accessing }
TesseraAuthorityLoop >> status [
	"{ port. whether the authority is down. its clock. how many lease requests wait. how many channels are open. the last events }, read-only at every level."
	^ { port. authority isStopped. authority clock. authority waitingCount. connections openCount. events asArray asReadOnlyCopy } asReadOnlyCopy
]

{ #category : #running }
TesseraAuthorityLoop >> stop [
	"Stop: every connection closed and nobody listening, the authority's journal detached (what it holds staying)."
	stopped := true.
	connections close.
	[ authority crash ] on: Error do: [ :e | e return: nil ]
]

{ #category : #sessions }
TesseraAuthorityLoop >> sweep [
	"Once a second on my clock: the authority closes the sessions whose lifetime ended, each recorded (closeExpiredAt:), and records its clock once it has gone a minute past its last record (ACLK)."
	| now |
	now := self reading.
	now - sweptAt < 1000000 ifTrue: [ ^ self ].
	sweptAt := now.
	authority closeExpiredAt: now
]

{ #category : #'instance creation' }
TesseraAuthorityLoop class >> authority: anAuthority home: aHome inbox: anInboxReference connections: someConnections [
	"The loop of anAuthority, answering the facts of aHome over someConnections (TesseraConnections), whose machine is certified as the identity authority, its questions on anInboxReference (a SharedQueue's reference, or nil in a process that only serves)."
	^ self new setAuthority: anAuthority home: aHome inbox: anInboxReference connections: someConnections
]

{ #category : #accessing }
TesseraAuthorityLoop >> connections [
	"The connections of my process, for which TesseraNodeLoop run: rests between passes."
	^ connections
]

{ #category : #accessing }
TesseraAuthorityLoop >> group [
	"The number of the lineage's one group (Phase 0)."
	^ authority leaseFacts first
]

{ #category : #initialization }
TesseraAuthorityLoop >> setAuthority: anAuthority home: aHome inbox: anInboxReference connections: someConnections [
	authority := anAuthority.
	home := aHome.
	inbox := anInboxReference isNil ifTrue: [ nil ] ifFalse: [ SharedQueue on: anInboxReference ].
	connections := someConnections.
	connections reporter: [ :link :text | self note: { #ended. link peerMachine. text } ].
	port := 0.
	asked := Dictionary new.
	told := #().
	stopped := false.
	events := OrderedCollection new.
	self startClock
]

{ #category : #enrollment }
TesseraAuthorityLoop >> enrollingWith: aMasterName announcing: aBlock [
	"Answer the machines that ask me to certify a key, their codes judged under the enrollment master secret named aMasterName; before I listen. aBlock is given a line for the deployment's operator whenever a machine's record is contested (§6.5.3, 'What the issuer marks'), and once for each that is so already."
	desk := authority deskWith: aMasterName.
	announcer := aBlock.
	self tellContested
]

{ #category : #enrollment }
TesseraAuthorityLoop >> isRequest: someBytes [
	"Whether someBytes, the first message on a connection to my port, ask for a key to be certified (TesseraIssuerDesk isRequest:)."
	^ TesseraIssuerDesk isRequest: someBytes
]

{ #category : #enrollment }
TesseraAuthorityLoop >> answer: someBytes exporter: aBlock [
	"The answer to a request to certify a key (TesseraIssuerDesk answer:exporter:), my clock moved on first, by which the issuer's epochs are measured. TesseraTrustRefused where the desk refuses, and where this process holds no enrollment master secret: then no code can be judged (§6.5.3, 'The enrollment record'), and what stands goes on standing."
	| answer |
	desk isNil ifTrue: [ ^ TesseraTrustRefused new signal: 'this process holds no enrollment master secret' ].
	authority closeExpiredAt: self reading.
	self tellContested.
	answer := [ desk answer: someBytes exporter: aBlock ] ensure: [ self tellContested ].
	self note: #(#certified).
	^ answer
]

{ #category : #enrollment }
TesseraAuthorityLoop >> tellContested [
	"Say once of each contested machine that it is so, and again where it is marked anew after an operator cleared its mark (TesseraIssuerRecords clearMarkOf:): asked before and after each request."
	| now |
	now := authority contestedMachines.
	now do: [ :each |
		(told includes: each) ifFalse: [
			self note: { #contested. each }.
			announcer isNil ifFalse: [
				announcer value: 'the machine ' , each utf8Decoded , ' is contested: a holder of its enrollment secret asked for a key that its record refuses' ] ] ].
	told := now
]
