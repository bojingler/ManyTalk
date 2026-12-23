"I am the identity authority's loop in a process of its own (TM4's slice 4f4; Phase 0's single authority, §6.4.1, across processes): I own the authority (a plain TesseraAuthority over its journal in the process's data directory), the listener nodes and callers connect to, and their connections, and I run in the one process that holds them, as a node's loop does (TesseraNodeLoop run: runs me). Each pass (pass) answers the questions on my inbox, takes new connections (at most four a pass), reads every whole request each connection holds (TesseraFrameReader, never waiting; at most 16 a connection) and answers it on the same connection (TesseraAuthorityWire): the deployment's facts (TesseraAuthority factsOfHome:), a session (issueSessionTo:), a close of a caller's session at the authority (closeSession:requestedBy:) and the runs closed there at or above an ID, at most TesseraProfile certifiedRunsPerAnswer of them (closedRunsFrom:limit:; TM6's slice 6b), each of these three at my clock's reading, to which the authority's clock is moved first so that the sessions whose lifetime has ended are closed before it answers (closeExpiredAt:; §1.5 L812), a further range of a home's reservations by its number (range:of:for:incarnation:; TM4's slice 4f5), a staging leader's lookup (rangeOfOid:; TM5's slice 5i2), or a voter's lease request (requestLease:at:), which is answered at once when the authority refuses it or answers a recorded grant again (L1706), and otherwise waits for a transition, its connection noted. Then, in the same pass, the authority proposes a transition of the waiting requests and commits it (proposeGrantsAt:, commitGrants:at:: recorded before anything is given out, L1705), and each grant goes on the connection its request came on, if that is still open; a grant whose connection is gone is its voter's to ask again, under the same request ID. Once a second the authority closes the sessions whose lifetime ended (closeExpiredAt:), which also records its clock past a minute (ACLK); their certifications are not sent anywhere: a home asks for the closed runs (TM6's slice 6c). A request the wire does not read, or a damaged frame (§7.3), ends its connection alone. My clock (reading) is the authority's clock as its journal's replay left it plus the microseconds the continuous clock (hood item H13) has counted since, read afresh for every act (L2708), so that time stands still on the authority's clock while its process is down (L3333). The questions on my inbox are { selector. arguments. reply cell }: #stop, #status, and for the tests #crash (the authority's process ends: its connections and listener closed, the authority crashed, what waits forgotten) and #restart (it starts again over the same journal and listens on the same port)."
Class {
	#name : #TesseraAuthorityLoop,
	#superclass : #IdentityObject,
	#instVars : [ 'authority', 'home', 'inbox', 'listener', 'port', 'readers', 'asked', 'origin', 'base', 'stopped', 'events', 'sweptAt' ],
	#category : 'Tessera-Node'
}

{ #category : #'instance creation' }
TesseraAuthorityLoop class >> authority: anAuthority home: aHome inbox: anInboxReference [
	"The loop of anAuthority, answering the facts of aHome, its questions on anInboxReference (a SharedQueue's reference, or nil in a process that only serves)."
	^ self new setAuthority: anAuthority home: aHome inbox: anInboxReference
]

{ #category : #connections }
TesseraAuthorityLoop >> acceptCallers [
	"Take the connections made since the last pass, at most four a pass."
	4 timesRepeat: [ | socket |
		socket := listener acceptTimeout: 0.
		socket isNil ifTrue: [ ^ self ].
		readers add: (TesseraFrameReader on: socket) ]
]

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
TesseraAuthorityLoop >> answerTo: aPayload from: aReader [
	"The answer's bytes to one request, or nil for a lease request that waits (its grant goes on aReader once committed). A request the wire does not read is a TesseraFrameError, which ends the connection; one the authority refuses is answered with its reason. The deployment's facts are my home's with the deployment's further homes (TesseraAuthority deploymentFactsOf:), and a further range names the home it is for (TM5's slice 5i1). A staging leader's lookup, which a node relays, is answered from the authority's committed state, each OID with the record of the reservation whose range holds it, { home. low. high }, or nil (TesseraAuthority rangeOfOid:; TESSERA v1.6, slice 5m), under the authority's own credential, in the role of identity authority (§1.2 rule 5, 'The lookup'; TM5's slice 5i2); while the authority refuses, the refusal goes back and the node asks again. A session, a close at the authority and the runs closed there (TM6's slice 6b) are answered at my clock's reading now: the authority's clock is moved to it first, which closes the sessions whose lifetime has ended (closeExpiredAt:; §1.5 L812), so that a session past its lifetime neither counts against the bound nor is answered open; at most TesseraProfile certifiedRunsPerAnswer runs go in one answer, which names again the home and token of a home's request (TM6's slice 6c)."
	| request selector argument |
	request := TesseraAuthorityWire requestFrom: aPayload.
	selector := request first.
	selector = #deployment ifTrue: [ ^ self refusing: nil during: [ TesseraAuthorityWire factsBytes: (authority deploymentFactsOf: home) ] ].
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
				answers: ((argument at: 3) collect: [ :oid | { oid. authority rangeOfOid: oid } ]) asArray
				credential: authority credentialBytes ] ].
	^ self lease: argument from: aReader
]

{ #category : #accessing }
TesseraAuthorityLoop >> authority [
	^ authority
]

{ #category : #connections }
TesseraAuthorityLoop >> closeAll [
	readers do: [ :each | each close ].
	readers := OrderedCollection new.
	listener isNil ifFalse: [ listener close ].
	listener := nil
]

{ #category : #'crash and restart' }
TesseraAuthorityLoop >> crash [
	"The authority's process ends (tests): every connection and the listener closed, the authority crashed, what waits forgotten."
	self closeAll.
	authority crash.
	asked := Dictionary new.
	self note: #(#crashed)
]

{ #category : #connections }
TesseraAuthorityLoop >> drop: aReader [
	readers remove: aReader ifAbsent: [ nil ].
	aReader close
]

{ #category : #leases }
TesseraAuthorityLoop >> grant [
	"A transition of the waiting lease requests, proposed and committed in this pass: the authority records it before anything is given out (L1705), then each grant goes on the connection its request came on if that is still open. A grant whose connection is gone is its voter's to ask again; the authority answers the repeat with the same statement (L1706)."
	| token granted |
	token := authority proposeGrantsAt: self reading.
	token isNil ifTrue: [ ^ self ].
	granted := authority commitGrants: token at: self reading.
	granted do: [ :each | | reader |
		reader := asked removeKey: (each at: 2) ifAbsent: [ nil ].
		(reader notNil and: [ readers includes: reader ]) ifTrue: [
			[ TesseraFrames write: (TesseraAuthorityWire grantBytes: (each at: 2) statement: (each at: 3)) on: reader socket ]
				on: NetError
				do: [ :e | e return: (self drop: reader) ] ] ].
	self note: { #granted. granted size }
]

{ #category : #running }
TesseraAuthorityLoop >> isStopped [
	^ stopped
]

{ #category : #answering }
TesseraAuthorityLoop >> lease: aRequest from: aReader [
	"A voter's lease request { holder. group. request }: the recorded grant's statement again (L1706), the authority's refusal, or nil while it waits for a transition, aReader noted as where its grant goes (a repeat on another connection moves it there)."
	| answer |
	answer := [ authority requestLease: aRequest at: self reading ]
		on: TesseraAuthorityRefused
		do: [ :e | ^ TesseraAuthorityWire refusedBytes: (aRequest at: 3) text: (e messageText ifNil: [ 'refused' ]) ].
	answer = #waiting ifFalse: [ ^ TesseraAuthorityWire grantBytes: (aRequest at: 3) statement: answer ].
	asked at: (aRequest at: 3) put: aReader.
	^ nil
]

{ #category : #connections }
TesseraAuthorityLoop >> listenOn: aPort [
	"Listen on the loopback port aPort, 0 for one the system chooses; answer the port."
	listener := NetListener on: aPort.
	port := listener port.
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
	"One round: the inbox, new connections, every connection's whole requests answered, a transition of the waiting lease requests proposed and committed, expired sessions closed once a second. Nothing but the inbox while the authority is down."
	self serveInbox.
	(stopped or: [ authority isStopped ]) ifTrue: [ ^ self ].
	self acceptCallers.
	self readCallers.
	self grant.
	self sweep
]

{ #category : #accessing }
TesseraAuthorityLoop >> port [
	^ port
]

{ #category : #connections }
TesseraAuthorityLoop >> read: aReader [
	"At most 16 requests of one connection, each answered on it at once, but a lease request that waits for a transition."
	16 timesRepeat: [ | payload answer |
		payload := aReader nextPayload.
		payload isNil ifTrue: [ ^ self ].
		answer := self answerTo: payload from: aReader.
		answer isNil ifFalse: [ TesseraFrames write: answer on: aReader socket ] ]
]

{ #category : #connections }
TesseraAuthorityLoop >> readCallers [
	"The whole requests every connection holds, each answered on it; a connection that ends, carries a damaged frame (§7.3) or a request the wire does not read, or cannot take its answer, is closed alone."
	readers copy do: [ :each |
		[ self read: each ]
			on: NetError, TesseraFrameError
			do: [ :e | e return: (self drop: each) ] ]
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

{ #category : #initialization }
TesseraAuthorityLoop >> setAuthority: anAuthority home: aHome inbox: anInboxReference [
	authority := anAuthority.
	home := aHome.
	inbox := anInboxReference isNil ifTrue: [ nil ] ifFalse: [ SharedQueue on: anInboxReference ].
	listener := nil.
	port := 0.
	readers := OrderedCollection new.
	asked := Dictionary new.
	stopped := false.
	events := OrderedCollection new.
	self startClock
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
	"{ port. whether the authority is down. its clock. how many lease requests wait. how many connections I hold. the last events }, read-only at every level."
	^ { port. authority isStopped. authority clock. authority waitingCount. readers size. events asArray asReadOnlyCopy } asReadOnlyCopy
]

{ #category : #running }
TesseraAuthorityLoop >> stop [
	"Stop: every connection and the listener closed, the authority's journal detached (what it holds staying)."
	stopped := true.
	self closeAll.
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
