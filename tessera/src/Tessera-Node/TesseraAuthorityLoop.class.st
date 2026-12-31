"I am the identity authority's loop in a process of its own (TM4's slice 4f4; Phase 0's single authority, §6.4.1, across processes): I own the authority (a TesseraAuthority over its journal in the process's data directory) and the connections of its machine (TesseraConnections), and I run in the one process that holds them, as a node's loop does (TesseraNodeLoop run: runs me).

Whoever speaks to me does so over a channel on which it proved its machine and its role (TM7's slice 7d; §6.5.4): a replica of the lineage's one group, or a caller (TesseraWireRoles admitsAtAuthority:group:). A machine that asks for a key to be certified opens no channel (§6.5.3, 'Enrollment'): I am the desk of my port, and answer its one request where my owner gave me the enrollment master secret's name (enrollingWith:announcing:; slice 7f). A request that the peer's role or machine may not make is answered with a refusal (refusalOfAuthorityRequest:over:group:): a session is issued to the caller that asks for it, a lease to the voter that asks for it, and what a home needs goes to a replica.

Each pass answers the questions on my inbox, steps the connections, and answers every whole request that an open channel holds, at most sixteen of each, on the same channel (TesseraAuthorityWire): the deployment's facts (TesseraAuthority factsOfHome:), a session (issueSessionTo:), a close of a caller's session at the authority (closeSession:requestedBy:) and the runs closed there at or above an ID, at most TesseraProfile certifiedRunsPerAnswer of them (closedRunsFrom:limit:; TM6's slice 6b), each of these three at my clock's reading, to which the authority's clock is moved first so that the sessions whose lifetime has ended are closed before it answers (closeExpiredAt:; §1.5 L822), a further range of a home's reservations by its number (range:of:for:incarnation:; TM4's slice 4f5), a staging leader's lookup (rangeOfOid:; TM5's slice 5i2), or a voter's lease request (requestLease:at:), which is answered at once when the authority refuses it or answers a recorded grant again (L1717), and otherwise waits for a transition, its channel noted; a session's statement anew where a floor refuses the credential that signed the one its caller holds (attestSession:for:; §6.5.5, 'Re-attestation'; TM7's slice 7g). Then, in the same pass, the authority proposes a transition of the waiting requests and commits it (proposeGrantsAt:, commitGrants:at:: recorded before anything is given out, L1716), and each grant goes on the channel its request came on, if that is still open; a grant whose channel is gone is its voter's to ask again, under the same request ID. Once a second the issuer has its turn (TesseraIssuingAuthority turn; slice 7g): the epoch and the floor move on by the rotation period, and this machine's own credential with them. A machine that asked for its renewal and stays on that channel (§6.5.3, 'Renewal') hears of whatever changed, unasked: the floor, its credential at the new epoch, the authority's (tellStaying). An operator's act (act:from:) comes in the role of a caller that the authority obeys, and is answered with what stands of the machine then. One act may wait: a revocation that finds the floor's list full raises the floor, and first every machine in reach opens its channel again under the newest epoch, for the opening deadline at most (waitForMachines:), so that none of them has to enroll. A key rotation that raises the floor waits for the same (holdsRiseFor:; slice 7h): its request ends unanswered meanwhile, and the machine asks again. A machine that a new rotation order names hears of it at once where it stays (tellOrdersTo:), and this machine rotates its own key in the issuer's turn. New secrets for a machine that is expected again go into the directory that my owner names (provisioningBy:), never on a channel.

Once a second, too, the authority closes the sessions whose lifetime ended (closeExpiredAt:), which also records its clock past a minute (ACLK); nothing is signed or sent for them: a home asks for the closed runs (TM6's slice 6c). A request the wire does not read, or a damaged frame (§7.3), ends its channel alone.

Where the authority passes from a fenced lineage to the next one (TM9's slice 9g0), my door passes with it before anything else is answered (followLineage).

My clock (reading) is the authority's clock as its journal's replay left it plus the microseconds the continuous clock (hood item H13) has counted since, read afresh for every act (L2723), so that time stands still on the authority's clock while its process is down (L3368). The questions on my inbox are { selector. arguments. reply cell }: #stop, #status, and for the tests #crash (the authority's process ends: its connections closed, the authority crashed, what waits forgotten) and #restart (it starts again over the same journal and listens on the same port)."
Class {
	#name : #TesseraAuthorityLoop,
	#superclass : #IdentityObject,
	#instVars : [ 'authority', 'home', 'inbox', 'connections', 'port', 'asked', 'origin', 'base', 'stopped', 'events', 'sweptAt', 'desk', 'told', 'announcer', 'staying', 'toldNow', 'heldActs', 'setup', 'reachMicros', 'riseBy', 'coming', 'keyWords', 'place', 'awaitsDoor', 'orders' ],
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
	"The answer's bytes to one request, or nil for a lease request that waits (its grant goes on aLink once committed). A request the wire does not read is a TesseraFrameError, which ends the channel; one that the peer may not make, by its role or its machine (TesseraWireRoles; §6.5.3), and one the authority refuses are answered with the reason. The deployment's facts are my home's with the deployment's further homes (TesseraAuthority deploymentFactsOf:), and a further range names the home it is for (TM5's slice 5i1). A staging leader's lookup, which its node sends, is answered from the authority's committed state, each OID with the record of the reservation whose range holds it, { home. low. high }, or nil (TesseraAuthority rangeOfOid:; TESSERA v1.6, slice 5m); the channel says that the identity authority answered (§1.2 rule 5, 'The lookup'; TM5's slice 5i2); while the authority refuses, the refusal goes back and the node asks again. A session, a close at the authority and the runs closed there (TM6's slice 6b) are answered at my clock's reading now: the authority's clock is moved to it first, which closes the sessions whose lifetime has ended (closeExpiredAt:; §1.5 L822), so that a session past its lifetime neither counts against the bound nor is answered open; at most TesseraProfile certifiedRunsPerAnswer runs go in one answer, which names again the home and token of a home's request (TM6's slice 6c)."
	| request selector argument refusal |
	request := TesseraAuthorityWire requestFrom: aPayload.
	selector := request first.
	refusal := TesseraWireRoles refusalOfAuthorityRequest: request over: aLink channel group: self group.
	refusal isNil ifFalse: [
		self note: { #refused. aLink peerMachine. selector }.
		^ TesseraAuthorityWire refusedBytes: (selector = #lease: ifTrue: [ (request at: 2) first at: 3 ] ifFalse: [ selector = #step: ifTrue: [ TesseraAuthorityWire nameOfStep: (request at: 2) first first ] ifFalse: [ nil ] ]) text: refusal ].
	selector = #deployment ifTrue: [ ^ self refusing: nil during: [ TesseraAuthorityWire factsBytes: ((request at: 2) isEmpty ifTrue: [ self facts ] ifFalse: [ authority lineageFactsOf: home ]) ] ].
	selector = #renew ifTrue: [ ^ self renew: aLink staying: ((request at: 2) notEmpty and: [ (request at: 2) first ]) rotating: (request at: 2) size = 2 ].
	argument := (request at: 2) first.
	selector = #act: ifTrue: [ ^ self act: argument from: aLink ].
	selector = #step: ifTrue: [ ^ self step: argument from: aLink ].
	selector = #attest: ifTrue: [ ^ self refusing: nil during: [ TesseraAuthorityWire sessionBytes: (authority attestSession: (argument at: 2) for: argument first) ] ].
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
	staying := OrderedCollection new.
	coming := Dictionary new.
	heldActs := OrderedCollection new.
	self note: #(#crashed)
]

{ #category : #leases }
TesseraAuthorityLoop >> grant [
	"A transition of the waiting lease requests, proposed and committed in this pass: the authority records it before anything is given out (L1716), then each grant goes on the channel its request came on if that is still open. A grant whose channel is gone is its voter's to ask again; the authority answers the repeat with the same statement (L1717)."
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
	"A voter's lease request { holder. group. request }: the recorded grant's statement again (L1717), the authority's refusal, or nil while it waits for a transition, aLink noted as where its grant goes (a repeat on another channel moves it there)."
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
	"Listen at the place aPort (TesseraConnections), whose port may be 0 for one the system chooses, for the machines of the deployment, each in its role, and for those that ask for a key to be certified; answer the port."
	connections endIdleAfter: TesseraConnections idleMicros.
	port := connections
		listenOn: aPort
		admitting: [ :context | TesseraWireRoles admitsAtAuthority: context group: self group ]
		whenOpen: nil
		desk: self.
	place := TesseraConnections place: aPort withPort: port.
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
	"One round: the inbox, the connections stepped, every open channel's whole requests answered, a transition of the waiting lease requests proposed and committed, expired sessions closed and the epoch moved on once a second, the revocations that waited carried out, and every machine that stays told what changed. Nothing but the inbox while the authority is down."
	self serveInbox.
	(stopped or: [ authority isStopped ]) ifTrue: [ ^ self ].
	connections step.
	connections read: connections accepted do: [ :link :payload |
		self isInItsLineage ifTrue: [ | answer |
			answer := self answerTo: payload from: link.
			answer isNil ifFalse: [ connections write: answer to: link ] ] ].
	self followLineage.
	self grant.
	self sweep.
	self serveHeldActs.
	self tellStaying
]

{ #category : #running }
TesseraAuthorityLoop >> restMillis [
	"How long I may rest now if no connection ends the rest before (TesseraNodeLoop class >> run:): not at all while a revocation waits for the machines in reach (serveHeldActs); else until my connections or the next sweep are due."
	heldActs isEmpty ifFalse: [ ^ 0 ].
	^ connections restMillis min: (sweptAt + 1000000 - self reading + 999) // 1000
]

{ #category : #accessing }
TesseraAuthorityLoop >> port [
	^ port
]

{ #category : #clock }
TesseraAuthorityLoop >> reading [
	"The authority's clock now, in microseconds: its reading after its replay plus what the continuous clock has counted since (H13), read afresh for every act (L2723)."
	^ base + (SystemClock continuousMicros - origin)
]

{ #category : #clock }
TesseraAuthorityLoop >> letPass: someMicros [
	"Move my clock on by someMicros (tests), in place of waiting for so long."
	base := base + someMicros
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
	self listenOn: place.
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
	"Once a second on my clock: the authority closes the sessions whose lifetime ended, each recorded (closeExpiredAt:), and records its clock once it has gone a minute past its last record (ACLK); and it moves the epoch and the floor on where the rotation period asks for it (TesseraIssuingAuthority turn; TM7's slice 7g)."
	| now |
	now := self reading.
	now - sweptAt < 1000000 ifTrue: [ ^ self ].
	sweptAt := now.
	awaitsDoor == true ifTrue: [ self listenAgain ].
	authority closeExpiredAt: now.
	authority turn.
	self tellKeyWords
]

{ #category : #machines }
TesseraAuthorityLoop >> tellKeyWords [
	"Say what became of an order to change this machine's own key, each time that it is another thing than the last."
	authority keyWords = keyWords ifTrue: [ ^ self ].
	keyWords := authority keyWords.
	(keyWords isNil or: [ announcer isNil ]) ifFalse: [ announcer value: keyWords ]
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
	self speakOver: someConnections.
	port := 0.
	asked := Dictionary new.
	told := #().
	staying := OrderedCollection new.
	coming := Dictionary new.
	toldNow := nil.
	heldActs := OrderedCollection new.
	reachMicros := TesseraProfile openingDeadlineMicros.
	riseBy := nil.
	keyWords := nil.
	authority holdingRises: [ :machine | self holdsRiseFor: machine ].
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

{ #category : #machines }
TesseraAuthorityLoop >> renew: aLink staying: aBoolean rotating: anotherBoolean [
	"The answer to a renewal on aLink (TesseraIssuingAuthority renewUnder:; renewInPlaceUnder: for a machine that rotates its key in place of it where an order names it). A machine that stays is told on the same channel, as long as it is open, whenever there is another answer (tellStaying). It stays on one channel: an older one is closed, since a path that forgot it told nobody, and a rise of the floor would wait for it (behind)."
	aBoolean ifTrue: [
		staying copy do: [ :each |
			(each ~~ aLink and: [ each peerMachine = aLink peerMachine ]) ifTrue: [
				staying remove: each.
				each isClosed ifFalse: [ connections end: each with: 'a newer channel of the same machine' ] ] ].
		coming removeKey: aLink peerMachine ifAbsent: [ nil ].
		(staying anySatisfy: [ :each | each == aLink ]) ifFalse: [ staying addLast: aLink ] ].
	^ self refusing: nil during: [
		authority closeExpiredAt: self reading.
		TesseraAuthorityWire renewalBytes: (anotherBoolean
			ifTrue: [ authority renewInPlaceUnder: aLink channel peer ]
			ifFalse: [ authority renewUnder: aLink channel peer ]) ]
]

{ #category : #machines }
TesseraAuthorityLoop >> tellStaying [
	"Where the floor, the epoch or this machine's own credential is another than I last told: send every machine that stays its renewal under them (§6.5.3, 'The size of a floor statement': a credential at the newest epoch 'to every machine that it can reach'). A machine to which the issuer issues nothing any more is told nothing. Where the floor refuses the credential of its channel, the channel has ended by now."
	| now |
	self dropClosed.
	now := authority standingNow.
	(toldNow notNil and: [ (1 to: now size) allSatisfy: [ :i | (toldNow at: i) = (now at: i) ] ]) ifTrue: [ ^ self ].
	toldNow := now.
	staying do: [ :each | | renewal |
		renewal := [ authority renewUnder: each channel peer ] on: TesseraAuthorityRefused do: [ :e | e return: nil ].
		renewal isNil ifFalse: [ connections write: (TesseraAuthorityWire renewalBytes: renewal) to: each ] ].
	self note: { #told. staying size. now at: 2 }
]

{ #category : #machines }
TesseraAuthorityLoop >> behind [
	"The machines in reach that have not opened their channel again under the present epoch, by their identities: such a machine may not hold its new credential yet. In reach is one with a channel open to the issuer, or that had one which ended less than an opening deadline ago (§6.5.3, 'The size of a floor statement'), as it does when the machine changed its key: until it is back it is waited for. One to which the issuer issues nothing is not waited for."
	| found |
	self dropClosed.
	found := (staying select: [ :each | each isOpen and: [ each channel peer epoch < authority epoch ] ]) collect: [ :each | each peerMachine ].
	coming keysAndValuesDo: [ :machine :until | self reading < until ifTrue: [ found add: machine ] ].
	^ found select: [ :each | authority issuesTo: each ]
]

{ #category : #machines }
TesseraAuthorityLoop >> dropClosed [
	"Forget the channels that ended, and note until when their machines count as in reach (behind): for an opening deadline."
	staying copy do: [ :each |
		each isClosed ifTrue: [
			staying remove: each.
			coming at: each peerMachine put: self reading + reachMicros ] ]
]

{ #category : #administration }
TesseraAuthorityLoop >> act: anAct from: aLink [
	"The answer to an operator's act { name. argument. key }, asked on aLink by the caller of its channel; nil for a revocation that raises the floor while a machine in reach has not taken its credential at the present epoch: that one waits until each has, or for an opening deadline at most (serveHeldActs)."
	| caller |
	caller := aLink channel peerRole at: 2.
	self note: { #act. caller. anAct first }.
	^ self refusing: nil during: [
		authority closeExpiredAt: self reading.
		authority checkAdministrator: caller.
		(authority raisesFloorBy: anAct caller: caller)
			ifTrue: [
				heldActs addLast: { aLink. anAct. caller. self reading + reachMicros. authority epoch. authority issuer floor sequence. aLink channel peer }.
				nil ]
			ifFalse: [ self carryOut: anAct by: caller ] ]
]

{ #category : #administration }
TesseraAuthorityLoop >> carryOut: anAct by: aCaller [
	| name argument var account |
	name := anAct first.
	argument := anAct at: 2.
	name == #revoke ifTrue: [ account := authority revoke: argument caller: aCaller key: (anAct at: 3) ].
	name == #exclude ifTrue: [ account := authority exclude: argument caller: aCaller ].
	name == #clearMark ifTrue: [ account := authority clearMarkOf: argument caller: aCaller ].
	name == #account ifTrue: [ account := authority accountOf: argument words: 'stands' ].
	name == #order ifTrue: [
		account := authority order: argument caller: aCaller key: (anAct at: 3).
		self tellOrdersTo: argument ].
	name == #withdraw ifTrue: [ account := authority withdraw: argument caller: aCaller key: (anAct at: 3) ].
	name == #expect ifTrue: [ account := authority accountOf: argument first words: (self expect: argument first roles: (argument at: 2)) ].
	^ TesseraAuthorityWire accountBytes: account
]

{ #category : #administration }
TesseraAuthorityLoop >> serveHeldActs [
	"Carry out the revocations that waited, in their order, once no machine in reach is behind, or when their time is up: the machines that were not reached are refused then, and enroll again (§6.5.3, 'The size of a floor statement'). One whose operator the floor refuses by now is not carried out, though it had arrived before (§6.5.4, 'Ending'): its channel has ended."
	heldActs asArray do: [ :each |
		(self isDue: each) ifTrue: [ | var answer |
			heldActs remove: each.
			(authority issuer floor refusesCredentialRecord: (each at: 7)) ifFalse: [
				answer := self refusing: nil during: [ self carryOut: (each at: 2) by: (each at: 3) ].
				connections write: answer to: each first ] ] ]
]

{ #category : #administration }
TesseraAuthorityLoop >> provisioningBy: aSetup [
	"Machines are provisioned while I run by aSetup, a TesseraTrustSetup over my process's directories (its expect:roles:by:)."
	setup := aSetup
]

{ #category : #administration }
TesseraAuthorityLoop >> waitForMachines: someMicros [
	"How long a revocation that raises the floor waits for the machines in reach (serveHeldActs): an opening deadline, unless told."
	reachMicros := someMicros
]

{ #category : #administration }
TesseraAuthorityLoop >> isDue: aHeldAct [
	"Whether the revocation { its link. the act. the caller. until when it waits. the epoch and the floor's sequence it waits under. the credential of its channel } is to be carried out now. Where another act raised the floor since, the next rise is to a later epoch: it is prepared again, and the machines in reach get their time again."
	| sequence |
	sequence := authority issuer floor sequence.
	(aHeldAct at: 6) = sequence ifFalse: [
		aHeldAct at: 6 put: sequence.
		([ authority raisesFloorBy: (aHeldAct at: 2) caller: (aHeldAct at: 3) ] on: TesseraAuthorityRefused do: [ :e | e return: false ]) ifFalse: [ ^ true ].
		(aHeldAct at: 5) = authority epoch ifFalse: [
			aHeldAct at: 5 put: authority epoch; at: 4 put: self reading + reachMicros ] ].
	^ self reading >= (aHeldAct at: 4) or: [ self behind isEmpty ]
]

{ #category : #administration }
TesseraAuthorityLoop >> expect: someBytes roles: someRoles [
	"Provision the machine of that name for an operator, and write what is carried to it; what was done, in words. Files that cannot be written are refused with the reason, and do not end this process: the machine is provisioned, and the same act asked again writes them."
	| name number var failure words |
	setup isNil ifTrue: [ ^ TesseraAuthorityRefused new signal: 'no machine is provisioned over this process' ].
	name := setup class nameFrom: someBytes.
	setup checkMasterSecretOf: authority.
	number := authority expect: someBytes roles: someRoles.
	words := [ setup handOver: name number: number by: authority ] on: Error do: [ :e | failure := e messageText. e return: nil ].
	words isNil ifTrue: [ ^ TesseraAuthorityRefused new signal: 'provisioned ' , name , ' under number ' , number printString , ', but its files could not be written: ' , failure printString ].
	^ words
]

{ #category : #machines }
TesseraAuthorityLoop >> holdsRiseFor: aMachineId [
	"Whether a rotation of the machine's key that raises the floor waits still: while another machine in reach has not opened again under the present epoch, for an opening deadline at most from the first time that the rise was wanted at this epoch, as for a revocation (serveHeldActs; §6.5.3, 'The size of a floor statement'). The machine itself is answered under the new epoch, and is not waited for."
	(riseBy notNil and: [ riseBy first = authority epoch ]) ifFalse: [ riseBy := { authority epoch. self reading + reachMicros } ].
	^ self reading < (riseBy at: 2) and: [ self behind anySatisfy: [ :each | each ~= aMachineId ] ]
]

{ #category : #machines }
TesseraAuthorityLoop >> tellOrdersTo: aMachineId [
	"A rotation order was placed for the machine: tell it on each channel where it stays (§6.5.3, 'Key rotation' 2). One that stays nowhere hears of it when it renews."
	staying do: [ :each |
		(each isOpen and: [ each channel peer machineId = aMachineId ]) ifTrue: [ | renewal |
			renewal := [ authority renewInPlaceUnder: each channel peer ] on: TesseraAuthorityRefused do: [ :e | e return: nil ].
			renewal isNil ifFalse: [ connections write: (TesseraAuthorityWire renewalBytes: renewal) to: each ] ] ]
]

{ #category : #lineages }
TesseraAuthorityLoop >> isInItsLineage [
	"Whether my connections speak in the lineage that the authority serves. After a fence they do not: whoever holds a channel then proved a credential of the fenced lineage, and is answered nothing more, a session or a lease least of all (§6.4.3, step 2)."
	^ connections trust == authority trust
]

{ #category : #lineages }
TesseraAuthorityLoop >> followLineage [
	"Where the authority serves another lineage than my connections speak in, close them all and listen at the same place as this machine is certified in the lineage it serves now: an opening, a request for a credential and every channel names its lineage (R9.4, R9.5), so no machine of the fenced one comes in again, whatever it still holds. What waited for an answer there gets none. Credentials are asked for under the new issuer's own enrollment master secret, where this machine holds one."
	| waited |
	self isInItsLineage ifTrue: [ ^ self ].
	waited := heldActs size + asked size.
	connections close.
	self speakOver: (TesseraConnections trust: authority trust).
	asked := Dictionary new.
	told := #().
	staying := OrderedCollection new.
	coming := Dictionary new.
	toldNow := nil.
	heldActs := OrderedCollection new.
	riseBy := nil.
	desk isNil ifFalse: [
		desk := (authority trust suite holdsSecret: authority masterSecretName) ifTrue: [ authority deskWith: authority masterSecretName ] ifFalse: [ nil ] ].
	announcer isNil ifFalse: [
		announcer value: 'this machine serves lineage ' , authority lineage printString , ' now' , (desk isNil ifTrue: [ ', and certifies no machine over a connection: it holds no enrollment master secret of it' ] ifFalse: [ '' ]) ].
	port = 0 ifFalse: [ self listenAgain ].
	self note: { #lineage. authority lineage. waited }
]

{ #category : #lineages }
TesseraAuthorityLoop >> speakOver: someConnections [
	connections := someConnections.
	connections reporter: [ :link :text | self note: { #ended. link peerMachine. text } ]
]

{ #category : #restoring }
TesseraAuthorityLoop >> step: aStep from: aLink [
	"The answer to a step of a restoration, asked on aLink, my clock moved on first (TesseraRestorationDesk)."
	self note: { #step. aLink peerMachine. aStep first }.
	^ self refusing: (TesseraAuthorityWire nameOfStep: aStep first) during: [
		authority closeExpiredAt: self reading.
		(TesseraRestorationDesk
			authority: authority
			setup: setup
			provisioning: [ :machine :roles | self expect: machine roles: roles ])
				orders: (orders ifNil: [ orders := Dictionary new ]);
				answer: aStep on: aLink channel ]
]

{ #category : #restoring }
TesseraAuthorityLoop >> facts [
	"The deployment's facts in the form that a node of the first lineage asks for. It names neither a lineage nor a backup: in a later one such a node would begin its homes empty, so it is refused there; a node of a later lineage asks for the other form (TesseraAuthority lineageFactsOf:)."
	authority lineage = 1 ifFalse: [ ^ TesseraAuthorityRefused new signal: 'lineage ' , authority lineage printString , ' began from a backup, of which these facts do not tell' ].
	^ authority deploymentFactsOf: home
]

{ #category : #restoring }
TesseraAuthorityLoop >> announcing: aBlock [
	"aBlock is given each line for the deployment's operator, where I certify no machine over a connection too (enrollingWith:announcing:)."
	announcer := aBlock
]

{ #category : #lineages }
TesseraAuthorityLoop >> listenAgain [
	"Listen where I did, after the fence. Somebody else may have taken the port since I closed it: that does not end my process, which is said, and tried again once a second (sweep)."
	| failed |
	failed := [ self listenOn: place. false ] on: NetError do: [ :e |
		(awaitsDoor == true or: [ announcer isNil ]) ifFalse: [ announcer value: 'nobody reaches this machine: ' , (e messageText ifNil: [ e class name ]) ].
		e return: true ].
	(awaitsDoor == true and: [ failed not and: [ announcer notNil ] ]) ifTrue: [ announcer value: 'this machine listens again' ].
	awaitsDoor := failed
]
