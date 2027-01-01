"I am TESSERA's identity authority in Phase 0 (§1.1.1, §6.4.1), a single instance: the behaviour of an actor, each request one of my turns, answered with integers, byte strings, symbols and read-only arrays, or a plain object that a simulated world steps or a process's loop serves (TesseraAuthorityLoop; TM4's slice 4f4). I issue home IDs that are never reused (createHome), each home's allocation incarnations (incarnationOf:, abandonIncarnationOf: for a clone or a restore), and ranges of OID serials and effect-ID serials to a home and its current incarnation (reserveOidsFor:incarnation:, reserveEffectIdsFor:incarnation:): a reservation is recorded before it is answered and is never withdrawn, shrunk, moved or given out again, so the set of reserved ranges only grows (§1.1.1, 'Reservations are monotone'), and homeOfOid: answers the home whose reserved range holds an OID, or nil when none does. A home's further ranges are keyed (TM4's slice 4f5; 4f's Q12): range:of:for:incarnation: answers the range of a kind with that number for the home's incarnation — its first the one its configuration holds —, reserving it when it is the next and answering the recorded one to a repeat, so that a lost answer, or two leaders asking in turn, never reserve a range twice; its size is Appendix A's (2^20 OIDs, 2^16 effect IDs), or what rangeSizes: set for a gate run, which reports it. rangesOf: answers a home's first two ranges, factsOfHome: what every node of a deployment builds its home's configuration and its lease holder from, and ensureGenesisHome makes the deployment's home and its first reservations, each only while missing (TM4's slice 4f4). I issue sessions (issueSessionTo:) and close them at their caller's request (closeSession:requestedBy:), each by a statement I sign as the authority through the trust seam (edition 18, R9.3, types 1 and 3); and as the issuer I certify machine credentials out of band, at initialization (Phase 0a), with the floor that accepts them. Every session is issued with the maximum open lifetime T_session (§1.5 'Session lifetime'; TesseraProfile sessionLifetimeMicros, 7 days, which a gate run scales to no less than 60 seconds with sessionLifetime: and reports), measured on my own clock from its issuance; I close a session when its lifetime ends, and my statement that the closed run which holds it is closed at the authority (type 3; certificationOfRun:) is the certification on which every home closes it, recorded there or not (TM4's slice 4d; one of a single session, type 2, certificationOf:, serves a home as well, and no request of the wire asks for it).

I keep the sessions open at the authority by ID, each with its caller and the reading of its issue, in the order of their issue, and the sessions closed at the authority as runs of IDs (TesseraIdRuns; TM6's slice 6b): a closed session's caller is no longer kept, and a close of a session already closed is answered with the certification of its run, whoever asks, since that statement serves whoever presents it (§1.5 L832). Before I answer any act, and whenever my clock moves, I close every open session whose lifetime has ended, oldest first, each recorded (ACLS), so that no answer of mine shows a session open past its lifetime (§1.5 L822; expireSessions); closeExpiredAt: moves my clock to a reading and answers the runs of the sessions that closed by it, signing nothing. I issue no session while as many are open as Appendix A allows (TesseraProfile openSessionsAtTheAuthority, 100,000, which a gate run scales with openSessionsBound: and reports; openSessionCount), and refuse the request with LimitExceeded(openSessions) (TesseraOpenSessionsExceeded), issuing and recording nothing (L823, L2556). I certify a range [low, high] only where every ID in it is a session I issued and closed (certificationFrom:to:, type 3, fence [2, high], body [low, high], the form of edition 18's TS-STMT-01; L832, L3275), and I answer the maximal runs closed at or above an ID, at most as many as asked (TesseraProfile certifiedRunsPerAnswer for a home), each its own type-3 statement, with whether more remain (closedRunsFrom:limit:), from which a home learns what it may close (TM6's slice 6c).

Nobody can make me sign at will (TM7's slice 7i; §6.3): a certification is signed once for each maximal run of closed sessions, an issuance stated anew once for its session, a lease once for its request, and each is given again to whoever asks until the run grows, the session closes or Δ_guard has passed since the grant (signedOnce:about:body:do:). What I signed under a credential that is not my present one is given to nobody and signed anew when next asked for. It is kept in memory alone: after a start each statement is signed once again.

I grant the leases of fencing mechanism 3 (§6.4.3; Appendix A, Leases; TM4's slice 4f1) to the voters of my lineage's one group, which my genesis numbers 1 and lists by machine ID (TS-STMT-04's form, node-1 to node-3 by default). A voter asks with requestLease:at: { holder. group. request }, its 16-byte request ID fixed at its first sending: a new request waits in one queue in arrival order (#waiting), and so does its repeat, keeping its place; a request already granted is answered with the recorded grant's statement (L1717), unless the grant is older than Δ_guard on my clock, when a repeat is refused (the TESSERA session's decision on 4f's Q1: request IDs are unique for the holder's life, from a boot nonce and a counter). proposeGrantsAt: fixes the next transition's grants — waiting requests in arrival order, at most one per scope (holder × group, L1714, L2727) and at most TesseraProfile grantsPerTransition (3, L3366) — and answers its token, or nil while none waits or one is outstanding; commitGrants:at: records them and only then answers { holder. request. statement } for each, one statement per holder, never a batch (L2023): type 13, subject [null, null, group], fence [7, servingEpoch], body [holder, request, duration in milliseconds] (R9.3). A request that arrives while a transition is outstanding waits for the next (L1716, L2726); a crash between proposal and commit gives nothing out ('whole or not at all', L2726). lastGrantReading and guardEndsAt (the last grant + Δ_guard, L1705) serve restoration and a run's oracle; lineageMechanisms: answers #(2 3) for my lineage (L2566).

Every act that changes my state is one record of my journal (TesseraAuthorityJournal), appended and made durable before I answer it (L1572, L1574, L3368), and my state is what replaying the journal rebuilds (start): the genesis AGEN [80, deployment, lineage, mechanisms, servingEpoch, groupNumber, machines, leaseMillis], written at my first start, then AHOM [81, home], AINC [82, home, incarnation], ARNG [83, kind (1 OIDs, 2 effect IDs), home, incarnation, low, high, requestKey], the request key a further range's number or nil, ASES [84, session, caller, reading], ACLS [85, session, reading], AGRT [86, reading, servingEpoch, grants], each grant [holder, group, request, leaseMillis], ACLK [87, reading], written when my clock has gone a minute past its last recorded reading, ALIF [88, sessionLifetimeMicros], ARSZ [89, oidRangeSize, effectRangeSize] and ABND [90, openSessionsBound] (TM6's slice 6b), and ARAT [105, sessionRate] (TM7's slice 7o). Waiting requests and an outstanding proposal are not recorded: a crash forgets them, and the voters ask again. My clock is a monotonic reading in microseconds that only grows, the readings I am given (on a simulated group the world's time; across processes the authority process's timer), and after a restart it starts from the largest reading my journal holds: time stands still while I am down, so Δ_guard then waits longer in real time, which is safe, and sessions expire later by the downtime, during which no session expiry is certified anyway (L3368). setDeployment: keeps a journal in memory of my own; setDeployment:machines:lease:journal: takes one a world or a process keeps. My lineage and timeline are 1, the production timeline of Phase 0, and my serving epoch is 1.

A simulated world stops me and starts me again in place, so that the references to me stay good (TM4's slice 4f3; §7.2 L2402, §7.6 L2722, L2726): crash detaches my journal, what it holds staying, forgets what waits and what is outstanding, and refuses every act with TesseraAuthorityUnavailable until restart (checkAvailable), which starts me on my journal's store under its writer's next incarnation (TesseraAuthorityJournal reopened) and replays it; isStopped says which. What only inspects me (my clock, my journal, the counts, the trust and lease values a world already holds) stays answered while I am down. leaseFacts answers what a world needs of my genesis to hold my leases: { groupNumber. servingEpoch. machines. leaseDuration. leaseGuard }.

I keep the deployment's recovery lineages and its registered backups (TesseraLineages; TM9's slices 9a2 and 9e2; records 120 to 133), and my own lineage, serving epoch, group and lease are the current one's of them. registerBackup:statement:credential: registers a backup when it is made. A restoration (§6.4.3) is reserveLineageFor:groups:caller:key:, fenceLineage:caller:key:, which passes to the new lineage in one record (passTo:fencing:), confirmBackupTo:in:storage: for each machine, and declareBaselineOf:accepting:caller:key:; giveUpBodyOf:caller:key: ends the retention of what an old lineage's voters hold, by the deployment's policy, which keepOldData: states and oldDataKept tells, and giveUpUnaskedTheBodyOf:caller:key: whatever is open; take:for:in:caller:key: takes an operator's order for a home. The profile disables it (checkRestores), and nobody may order any of it unless named (restoredBy:bodiesGivenUpBy:lossesDecidedBy:oneHolder:).

addToOutstanding: is a broken variant for the tests (§7.6 L2730, its first): a request that arrives while a transition is outstanding is added to it, which the run's oracle must catch."
Class {
	#name : #TesseraAuthority,
	#superclass : #IdentityObject,
	#instVars : [ 'deployment', 'lineage', 'timeline', 'suite', 'issuerKey', 'credential', 'nextHome', 'incarnations', 'reservations', 'nextSerials', 'nextSession', 'openSessions', 'openOrder', 'closedSessions', 'openSessionsBound', 'sessionRate', 'issuedLately', 'issuedTo', 'clock', 'sessionLifetime', 'journal', 'mechanisms', 'servingEpoch', 'groupNumber', 'machines', 'leaseDuration', 'waiting', 'outstanding', 'nextToken', 'grants', 'lastGrantReading', 'clockRecorded', 'stopped', 'addsToOutstanding', 'rangeSizes', 'kept', 'keptUnder', 'lineages', 'restores', 'restorers', 'relinquishers', 'deciders', 'oneHolder', 'reservedAt' ],
	#category : 'Tessera-Authority'
}

{ #category : #'instance creation' }
TesseraAuthority class >> newActorBehaviour: aDeployment [
	"aDeployment is the deployment's name, or { name. the lease's duration in microseconds } for a gate run's scaled lease (T39). No image carries an identity authority (TesseraImageGuard)."
	aDeployment isArray ifFalse: [ ^ TesseraImageGuard standIn: (self new setDeployment: aDeployment) ].
	^ TesseraImageGuard standIn: (self new setDeployment: aDeployment first machines: self defaultMachines lease: aDeployment last journal: TesseraAuthorityJournal inMemory)
]

{ #category : #homes }
TesseraAuthority >> abandonIncarnationOf: aHome [
	"A clone or a restore: what the old incarnation did not give out stays reserved to it, and burned (AINC)."
	| next |
	self checkAvailable.
	next := (self incarnationOf: aHome) + 1.
	self record: { 82. aHome. next }.
	^ next
]

{ #category : #sessions }
TesseraAuthority >> closeSession: aSession requestedBy: aCallerIdentity [
	"Closed at the authority at its caller's request (§1.5), recorded (ACLS), answered with my certification of the closed run that holds it (type 3, certificationOfRun:), on which every home closes it. An open session is closed only at its caller's request; one already closed is answered with that certification, whoever asks, since I no longer keep its caller and the statement serves whoever presents it (§1.5 L832; TM6's slice 6b), and it is signed only where the run has grown since I last signed it (TM7's slice 7i); one never issued is refused."
	| held |
	self checkAvailable.
	held := openSessions at: aSession ifAbsent: [ nil ].
	held ifNotNil: [ :open |
		(open at: 1) = aCallerIdentity ifFalse: [ ^ TesseraAuthorityRefused new signal: 'session ' , aSession printString , ' is another caller''s' ].
		self record: { 85. aSession. clock } ].
	^ self certificationOfRun: ((closedSessions runHolding: aSession) ifNil: [
		^ TesseraAuthorityRefused new signal: 'no session ' , aSession printString ])
]

{ #category : #homes }
TesseraAuthority >> createHome [
	"A home ID never issued before, with its first allocation incarnation (AHOM)."
	| home |
	self checkAvailable.
	home := nextHome.
	self record: { 81. home }.
	^ home
]

{ #category : #trust }
TesseraAuthority >> credentialBytes [
	"My own credential, by which my statements verify."
	^ self credential signed
]

{ #category : #trust }
TesseraAuthority >> floorBytes [
	"The issuer's floor in my lineage (floorBytesOf:)."
	^ self floorBytesOf: lineage
]

{ #category : #trust }
TesseraAuthority >> floorBytesOf: aLineage [
	"The issuer's floor in aLineage: epoch 1, nothing revoked, no suite retired."
	^ suite
		signRecord: (TesseraTrustRecords floorSuite: suite suiteNumber deployment: deployment lineage: aLineage sequence: 1 epoch: 1 revoked: #() retiredSuites: #())
		key: TesseraTrustSuite issuerKeyName
]

{ #category : #reservations }
TesseraAuthority >> homeOfOid: anOid [
	"The home whose reserved range holds anOid, or nil when no range does (rangeOfOid:)."
	^ (self rangeOfOid: anOid) ifNotNil: [ :range | range first ]
]

{ #category : #homes }
TesseraAuthority >> incarnationOf: aHome [
	self checkAvailable.
	^ incarnations at: aHome ifAbsent: [ TesseraAuthorityRefused new signal: 'no home ' , aHome printString ]
]

{ #category : #trust }
TesseraAuthority >> issueCredentialFor: aMachineId roles: someRoles publicKey: aPublicKey [
	"As the issuer, out of band at initialization (Phase 0a): a machine credential of epoch 1."
	^ suite
		signRecord: (TesseraTrustRecords machineCredentialSuite: suite suiteNumber deployment: deployment lineage: lineage epoch: 1 machine: aMachineId roles: someRoles publicKey: aPublicKey)
		key: TesseraTrustSuite issuerKeyName
]

{ #category : #sessions }
TesseraAuthority >> issueSessionTo: aCallerIdentity [
	"A new session of aCallerIdentity, by its statement of issuance (type 1): body [sessionId, callerIdentity]. It is open for T_session from now on my clock (§1.5 'Session lifetime'), recorded (ASES) before it is answered. Refused with LimitExceeded(openSessions) (TesseraOpenSessionsExceeded), nothing issued or recorded, while as many sessions are open at the authority as the bound allows (§1.5 L823, L2556; TM6's slice 6b); the sessions whose lifetime has ended are closed first (checkAvailable). Refused with LimitExceeded(sessionRate) (TesseraSessionRateExceeded), nothing issued or recorded either, where this caller had as many sessions as the deployment's rate allows within the last minute of my clock (sessionRate:; §1.5 L824; TM7's slice 7o)."
	| session |
	self checkAvailable.
	openSessions size >= openSessionsBound ifTrue: [
		^ TesseraOpenSessionsExceeded new signal: 'LimitExceeded(openSessions): ' , openSessionsBound printString , ' sessions are open at the authority' ].
	(self issuedLatelyTo: aCallerIdentity) >= sessionRate ifTrue: [
		^ TesseraSessionRateExceeded new signal: 'LimitExceeded(sessionRate): ' , sessionRate printString , ' sessions were issued to this caller within a minute' ].
	session := nextSession.
	self record: { 84. session. aCallerIdentity. clock }.
	^ self issuanceOf: session to: aCallerIdentity
]

{ #category : #trust }
TesseraAuthority >> issuerKey [
	^ issuerKey
]

{ #category : #reservations }
TesseraAuthority >> reservationCount [
	^ reservations size
]

{ #category : #reservations }
TesseraAuthority >> reserve: aKind size: aSize for: aHome incarnation: anIncarnation [
	"Record the range before answering it (ARNG): [kind, home, incarnation, low, high], serials of the home, no request key."
	^ self reserve: aKind size: aSize for: aHome incarnation: anIncarnation key: nil
]

{ #category : #reservations }
TesseraAuthority >> reserveEffectIdsFor: aHome incarnation: anIncarnation [
	^ self reserve: #effectIds size: (rangeSizes at: 2) for: aHome incarnation: anIncarnation
]

{ #category : #reservations }
TesseraAuthority >> reserveOidsFor: aHome incarnation: anIncarnation [
	^ self reserve: #oids size: rangeSizes first for: aHome incarnation: anIncarnation
]

{ #category : #initialization }
TesseraAuthority >> setDeployment: aDeployment [
	"An authority nothing restarts: a journal in memory of my own, the default voters and the profile's lease."
	^ self setDeployment: aDeployment machines: self class defaultMachines lease: TesseraProfile leaseDurationMicros journal: TesseraAuthorityJournal inMemory
]

{ #category : #sessions }
TesseraAuthority >> stateOfSession: aSession [
	"#open while aSession is open at the authority, #closed once it is closed there, #unknown for an ID never issued."
	self checkAvailable.
	(openSessions includesKey: aSession) ifTrue: [ ^ #open ].
	(closedSessions includes: aSession) ifTrue: [ ^ #closed ].
	^ #unknown
]

{ #category : #trust }
TesseraAuthority >> statementOfType: aType fence: aFence body: aBody [
	"A statement I sign as the authority about my timeline and no home or group of its own (statementOfType:subject:fence:body:)."
	^ self statementOfType: aType subject: { timeline. nil. nil } fence: aFence body: aBody
]

{ #category : #sessions }
TesseraAuthority >> certificationOf: aSession [
	"My statement that aSession is closed at the authority (type 2, R9.3): body [sessionId], fence [2, sessionId], signed at each call, so that no request of the wire leads here: a close is answered with the certification of its run (certificationOfRun:; TM7's slice 7i). It serves whoever presents it to a home, and the home closes the session on it, recorded there or not (§1.5 'On the identity authority's certification'); the home takes it for the range of one (TM6's slice 6a). Refused while the session is open, or was never issued."
	self checkAvailable.
	(closedSessions includes: aSession) ifFalse: [
		^ TesseraAuthorityRefused new signal: ((openSessions includesKey: aSession)
			ifTrue: [ 'session ' , aSession printString , ' is open at the authority' ]
			ifFalse: [ 'no session ' , aSession printString ]) ].
	^ self statementOfType: 2 fence: { 2. aSession } body: { aSession }
]

{ #category : #sessions }
TesseraAuthority >> closeExpiredAt: aMicros [
	"My clock reads aMicros (advanceTo:), which closes every open session whose T_session has ended, measured on my clock from its issuance (§1.5 'Session lifetime': the authority closes the session at the authority when that lifetime ends), each recorded (ACLS; expireSessions). Answers the runs of the sessions this closed, { low. high } each in order. Nothing is signed for them: whoever asks for the closed runs gets the certification (closedRunsFrom:limit:; TM7's slice 7i)."
	| before |
	before := closedSessions.
	self checkAvailable.
	self advanceTo: aMicros.
	^ (closedSessions difference: before) runs
]

{ #category : #sessions }
TesseraAuthority >> sessionLifetime: aMicros [
	"A gate run's T_session, in microseconds, for the sessions issued from now on and those open (Appendix A: at most 7 days; a gate run may scale it to no less than 60 seconds and must report the value used), recorded (ALIF). Answers it."
	self checkAvailable.
	aMicros < 60000000 ifTrue: [ ^ TesseraAuthorityRefused new signal: 'T_session is scaled to no less than 60 seconds' ].
	self record: { 88. aMicros }.
	^ sessionLifetime
]

{ #category : #configuration }
TesseraAuthority class >> defaultMachines [
	"The voters of the one group, by machine ID (TS-STMT-04's form): node-1 to node-3, Appendix A's H = 3."
	^ ((1 to: TesseraProfile leasesPerGroup) collect: [ :each | ('node-' , each printString) utf8Encoded ]) asArray asReadOnlyCopy
]

{ #category : #initialization }
TesseraAuthority >> setDeployment: aDeployment machines: someMachineIds lease: aDurationMicros journal: aJournal [
	"Start on aJournal (start): at the first start the genesis of aDeployment, whose group's voters are someMachineIds and whose leases last aDurationMicros (whole milliseconds; a gate run's scaled lease, T39, or TesseraProfile leaseDurationMicros); after a restart my state as the journal rebuilds it, the genesis's values taken over."
	aDurationMicros \\ 1000 = 0 ifFalse: [ ^ TesseraAuthorityRefused new signal: 'a lease lasts whole milliseconds (R9.3)' ].
	deployment := aDeployment.
	lineage := 1.
	timeline := 1.
	suite := self ownSuite.
	issuerKey := 'TS-0 issuer' utf8Encoded.
	mechanisms := #().
	servingEpoch := 1.
	groupNumber := 1.
	machines := someMachineIds asArray asReadOnlyCopy.
	leaseDuration := aDurationMicros.
	nextHome := 1.
	incarnations := Dictionary new.
	reservations := OrderedCollection new.
	nextSerials := Dictionary new.
	nextSession := 1001.
	openSessions := Dictionary new.
	openOrder := OrderedCollection new.
	closedSessions := TesseraIdRuns empty.
	openSessionsBound := TesseraProfile openSessionsAtTheAuthority.
	sessionRate := TesseraProfile sessionRate.
	issuedLately := OrderedCollection new.
	issuedTo := Dictionary new.
	clock := 0.
	clockRecorded := 0.
	sessionLifetime := TesseraProfile sessionLifetimeMicros.
	rangeSizes := { TesseraProfile oidReservation. TesseraProfile effectIdReservation } asReadOnlyCopy.
	waiting := OrderedCollection new.
	outstanding := nil.
	nextToken := 1.
	grants := Dictionary new.
	lineages := nil.
	reservedAt := 0.
	lastGrantReading := nil.
	keptUnder := nil.
	self forgetSigned.
	stopped := false.
	journal := aJournal.
	self start
]

{ #category : #journal }
TesseraAuthority >> start [
	"An empty journal: write my genesis (item 7, L1589). Otherwise replay it, from a genesis of my deployment, refusing another's."
	| records |
	records := journal records.
	records isEmpty ifTrue: [
		^ self record: { 80. deployment. lineage. #(2 3). servingEpoch. groupNumber. machines. leaseDuration // 1000 } ].
	(records first first = 80 and: [ (records first at: 2) = deployment ]) ifFalse: [
		^ TesseraAuthorityRefused new signal: 'the journal is not the genesis of deployment ' , deployment printString ].
	records do: [ :each | self apply: each ]
]

{ #category : #journal }
TesseraAuthority >> record: aRecord [
	"Record an act before it is answered (L1572, L3368): aRecord made durable in my journal, then applied, the one change of my state, which a replay makes again (apply:)."
	journal append: aRecord.
	self apply: aRecord.
	^ aRecord
]

{ #category : #journal }
TesseraAuthority >> apply: aRecord [
	"The change of state aRecord stands for, by its number (my class comment lists them)."
	| number |
	number := aRecord first.
	number = 80 ifTrue: [ ^ self applyGenesis: aRecord ].
	number = 81 ifTrue: [ incarnations at: (aRecord at: 2) put: 1. nextHome := nextHome max: (aRecord at: 2) + 1. lineages noteHome: (aRecord at: 2). ^ self ].
	number = 82 ifTrue: [ incarnations at: (aRecord at: 2) put: (aRecord at: 3). ^ self ].
	number = 83 ifTrue: [ ^ self applyRange: aRecord ].
	number = 84 ifTrue: [ ^ self applySession: aRecord ].
	number = 85 ifTrue: [ ^ self applyClose: aRecord ].
	number = 86 ifTrue: [ ^ self applyGrants: aRecord ].
	number = 87 ifTrue: [ ^ self observe: (aRecord at: 2) ].
	number = 88 ifTrue: [ sessionLifetime := aRecord at: 2. ^ self ].
	number = 89 ifTrue: [ rangeSizes := { aRecord at: 2. aRecord at: 3 } asReadOnlyCopy. ^ self ].
	number = 90 ifTrue: [ openSessionsBound := aRecord at: 2. ^ self ].
	number = 105 ifTrue: [ sessionRate := aRecord at: 2. ^ self ].
	(number between: 120 and: 133) ifTrue: [ ^ self applyLineage: aRecord ].
	^ TesseraLogFault new signal: 'no authority record ' , number printString
]

{ #category : #journal }
TesseraAuthority >> applyGenesis: aRecord [
	"AGEN [80, deployment, lineage, mechanisms, servingEpoch, groupNumber, machines, leaseMillis]: the values my lineage was created with, which a restart takes over."
	deployment := aRecord at: 2.
	lineage := aRecord at: 3.
	mechanisms := (aRecord at: 4) asReadOnlyCopy.
	servingEpoch := aRecord at: 5.
	groupNumber := aRecord at: 6.
	machines := (aRecord at: 7) asReadOnlyCopy.
	leaseDuration := (aRecord at: 8) * 1000.
	lineages := TesseraLineages beginningWith: (TesseraLineage number: lineage mechanisms: mechanisms epoch: servingEpoch groups: { { groupNumber. machines. nil } asReadOnlyCopy } asReadOnlyCopy lease: leaseDuration declared: true).
	credential := self openCredential
]

{ #category : #journal }
TesseraAuthority >> applyRange: aRecord [
	"ARNG [83, kind, home, incarnation, low, high, requestKey]: kind 1 OIDs, 2 effect IDs; the request key (TM4's slice 4f5) is nil until ranges are asked for by a leader."
	| kind high |
	kind := #(#oids #effectIds) at: (aRecord at: 2).
	high := aRecord at: 6.
	reservations add: { kind. aRecord at: 3. aRecord at: 4. aRecord at: 5. high } asReadOnlyCopy.
	nextSerials at: { kind. aRecord at: 3 } asReadOnlyCopy put: high + 1
]

{ #category : #journal }
TesseraAuthority >> applySession: aRecord [
	"ASES [84, session, caller, reading]: issued, open from reading on, the newest in the order of issue."
	| session |
	session := aRecord at: 2.
	openSessions at: session put: { aRecord at: 3. aRecord at: 4 } asReadOnlyCopy.
	openOrder addLast: session.
	nextSession := nextSession max: session + 1.
	issuedLately addLast: { aRecord at: 3. aRecord at: 4 } asReadOnlyCopy.
	issuedTo at: (aRecord at: 3) put: (issuedTo at: (aRecord at: 3) ifAbsent: [ 0 ]) + 1.
	self observe: (aRecord at: 4).
	self forgetIssuesPast
]

{ #category : #journal }
TesseraAuthority >> applyClose: aRecord [
	"ACLS [85, session, reading]: closed at the authority, its ID joining the closed runs; the order of issue drops it when it reaches the front (expireSessions). Of what I keep signed (signedOnce:about:body:do:), its issuance goes, and the certification of the run that started behind it, which is part of its own run now."
	openSessions removeKey: (aRecord at: 2) ifAbsent: [ nil ].
	closedSessions := closedSessions union: (TesseraIdRuns from: (aRecord at: 2) to: (aRecord at: 2)).
	(kept at: 1) removeKey: (aRecord at: 2) ifAbsent: [ nil ].
	(kept at: 3) removeKey: (aRecord at: 2) + 1 ifAbsent: [ nil ].
	self observe: (aRecord at: 3)
]

{ #category : #journal }
TesseraAuthority >> applyGrants: aRecord [
	"AGRT [86, reading, servingEpoch, grants]: each grant [holder, group, request, leaseMillis] given at reading, its request no longer waiting; a fifth element where the request named the storage of the voter's log, which is the holder's from the first such grant on. What waits for another storage of the same holder is dropped."
	| reading granted |
	reading := aRecord at: 2.
	granted := (aRecord at: 4) collect: [ :each | each at: 3 ].
	(aRecord at: 4) do: [ :each |
		grants at: (each at: 3) put: { each at: 1. each at: 2. each at: 3. (each at: 4) * 1000. reading } asReadOnlyCopy.
		(each size > 4 and: [ (lineages storageOf: { each at: 2. each at: 1 }) isNil ]) ifTrue: [ lineages noteStorage: (each at: 5) of: (each at: 1) in: (each at: 2) ] ].
	waiting := (waiting reject: [ :each | (granted includes: (each at: 3)) or: [ self isOfAnotherStorage: each ] ]) asOrderedCollection.
	lastGrantReading := reading.
	self observe: reading
]

{ #category : #clock }
TesseraAuthority >> observe: aReading [
	"A reading a record holds: my clock and its last recorded reading are at least it."
	clock := clock max: aReading.
	clockRecorded := clockRecorded max: aReading
]

{ #category : #clock }
TesseraAuthority >> advanceTo: aReading [
	"My clock reads aReading (a monotonic reading: an earlier one is ignored); once it has gone a minute past its last recorded reading, ACLK records it, so that a restart loses at most a minute of my time. The sessions whose lifetime has ended by then are closed (expireSessions; TM6's slice 6b)."
	clock := clock max: aReading.
	clock - clockRecorded >= 60000000 ifTrue: [ self record: { 87. clock } ].
	self expireSessions.
	^ clock
]

{ #category : #clock }
TesseraAuthority >> clock [
	^ clock
]

{ #category : #leases }
TesseraAuthority >> requestLease: aRequest at: aReading [
	"A voter's lease request { holder. group. request }, with the identity of the storage that holds its log as a fourth element in a node's (TesseraFileStore storageId; a simulated one has none), (§6.4.3, L1714–1718, L1730), my clock reading aReading: #waiting while it waits for a transition, in one queue in arrival order, a repeat keeping its place; the recorded grant's statement for a request already granted (L1717), unless the grant is older than Δ_guard on my clock (Q1); refused for a holder that is not a voter of my group, another group, or a request ID of another length than 16 bytes (R9.3). Under the broken variant addToOutstanding: a new request that arrives while a transition is outstanding joins it, if its scope is not in it and it has room (L2730's first; L2726 forbids it)."
	| holder group request grant its |
	self checkAvailable.
	holder := aRequest at: 1.
	group := aRequest at: 2.
	request := aRequest at: 3.
	self advanceTo: aReading.
	its := lineages current groupNumbered: group.
	its isNil ifTrue: [ ^ TesseraAuthorityRefused new signal: 'no group ' , group printString , ' in lineage ' , lineage printString ].
	((its at: 2) includes: holder) ifFalse: [ ^ TesseraAuthorityRefused new signal: 'machine ' , holder printString , ' is no voter of group ' , group printString ].
	((request isKindOf: ByteArray) and: [ request size = 16 ]) ifFalse: [ ^ TesseraAuthorityRefused new signal: 'a lease request is named by 16 bytes (R9.3)' ].
	grant := grants at: request ifAbsent: [ nil ].
	grant notNil ifTrue: [
		((grant at: 1) = holder and: [ (grant at: 2) = group ]) ifFalse: [ ^ TesseraAuthorityRefused new signal: 'request ' , request printString , ' was granted to another scope' ].
		clock - (grant at: 5) > self leaseGuard ifTrue: [ ^ TesseraAuthorityRefused new signal: 'request ' , request printString , ' was granted more than Δ_guard ago' ].
		^ self statementOfGrant: grant ].
	(self isOfAnotherStorage: aRequest) ifTrue: [ ^ TesseraAuthorityRefused new signal: self class otherStorage , ': ' , holder utf8Decoded , ' had its leases on a storage that holds its log, and asks with one that does not. What it acknowledged there is not here. It must not come back as the same voter' ].
	lineages checkLeaseOf: { group. holder } at: clock.
	lineages show: { group. holder } at: clock.
	(addsToOutstanding == true and: [ outstanding notNil and: [ ((outstanding at: 2) anySatisfy: [ :each | (each at: 1) = holder and: [ (each at: 2) = group ] ]) not and: [ (outstanding at: 2) size < TesseraProfile grantsPerTransition ] ] ])
		ifTrue: [
			outstanding := { outstanding first. ((outstanding at: 2) , { { holder. group. request } asReadOnlyCopy }) asReadOnlyCopy } asReadOnlyCopy.
			^ #waiting ].
	(waiting anySatisfy: [ :each | (each at: 3) = request ]) ifFalse: [ waiting add: (aRequest copyFrom: 1 to: aRequest size) asArray asReadOnlyCopy ].
	^ #waiting
]

{ #category : #leases }
TesseraAuthority class >> otherStorage [
	"How my refusal of a voter that comes back without its log begins (requestLease:at:)."
	^ 'another storage'
]

{ #category : #leases }
TesseraAuthority >> isOfAnotherStorage: aRequest [
	"Whether the holder of aRequest { holder. group. request } or { holder. group. request. storage } had a lease on another storage than the one it names, or names none now. A voter whose disk is gone has lost what it acknowledged and whom it voted for (§2.1, L904): with an empty log it would help to elect a leader that lacks answered requests."
	| its |
	its := lineages storageOf: { aRequest at: 2. aRequest at: 1 }.
	its isNil ifTrue: [ ^ false ].
	^ aRequest size < 4 or: [ (aRequest at: 4) ~= its ]
]

{ #category : #leases }
TesseraAuthority >> proposeGrantsAt: aReading [
	"Fix the grants of my next transition, my clock reading aReading: the waiting requests in arrival order, at most one per scope (holder × group; L1714, L2727) and at most TesseraProfile grantsPerTransition (L3366). Answers the transition's token for commitGrants:at:, or nil while none waits or a transition is outstanding (L1716, L2726: what arrives meanwhile waits for the next)."
	| chosen token |
	self checkAvailable.
	self advanceTo: aReading.
	(outstanding notNil or: [ waiting isEmpty ]) ifTrue: [ ^ nil ].
	chosen := OrderedCollection new.
	waiting do: [ :each |
		(chosen size < TesseraProfile grantsPerTransition and: [ (chosen anySatisfy: [ :other | (other at: 1) = (each at: 1) and: [ (other at: 2) = (each at: 2) ] ]) not ])
			ifTrue: [ chosen add: each ] ].
	token := nextToken.
	nextToken := nextToken + 1.
	outstanding := { token. chosen asArray asReadOnlyCopy } asReadOnlyCopy.
	^ token
]

{ #category : #leases }
TesseraAuthority >> commitGrants: aToken at: aReading [
	"Commit the outstanding transition aToken, my clock reading aReading: its grants recorded (AGRT) before anything is given out, then { holder. request. statement } for each, one statement per holder (L2023), made from the record (L1716)."
	| chosen record |
	self checkAvailable.
	(outstanding notNil and: [ outstanding first = aToken ]) ifFalse: [ ^ TesseraAuthorityRefused new signal: 'no outstanding transition ' , aToken printString ].
	chosen := outstanding at: 2.
	self advanceTo: aReading.
	record := { 86. clock. servingEpoch. (chosen collect: [ :each | (({ each at: 1. each at: 2. each at: 3. leaseDuration // 1000 }) , (each allButFirst: 3)) asArray ]) asArray }.
	outstanding := nil.
	self record: record.
	self forgetOldGrants.
	^ (chosen collect: [ :each | { each at: 1. each at: 3. self statementOfGrant: (grants at: (each at: 3)) } asReadOnlyCopy ]) asArray asReadOnlyCopy
]

{ #category : #leases }
TesseraAuthority >> statementOfGrant: aGrant [
	"The lease of mechanism 3 that aGrant { holder. group. request. durationMicros. reading } records (R9.3, type 13; TS-STMT-04's shape): subject [null, null, group], fence [7, servingEpoch], body [holder, request, duration in milliseconds]. Signed once (signedOnce:about:body:do:): a repeat of the request gets the same bytes."
	| body |
	body := { aGrant at: 1. aGrant at: 3. (aGrant at: 4) // 1000 }.
	^ self signedOnce: 13 about: (aGrant at: 3) body: body do: [
		self statementOfType: 13 subject: { nil. nil. aGrant at: 2 } fence: { 7. servingEpoch } body: body ]
]

{ #category : #trust }
TesseraAuthority >> statementOfType: aType subject: aSubject fence: aFence body: aBody [
	"A statement I sign as the authority (R9.3), with my machine's key and not the issuer's: subject [timelineId, homeId, group]."
	^ suite
		signRecord: (TesseraTrustRecords statementSuite: suite suiteNumber deployment: deployment lineage: lineage type: aType signer: self credential identity subject: aSubject fence: aFence body: aBody)
		key: self keyName
]

{ #category : #leases }
TesseraAuthority >> leaseGuard [
	"Δ_guard for my leases (TesseraProfile leaseGuardMicrosFor:)."
	^ TesseraProfile leaseGuardMicrosFor: leaseDuration
]

{ #category : #leases }
TesseraAuthority >> lastGrantReading [
	"My clock's reading at my last grant, or nil before the first."
	^ lastGrantReading
]

{ #category : #leases }
TesseraAuthority >> guardEndsAt [
	"The reading on my clock at which Δ_guard after my last grant ends (L1705), before which no restoration may activate; nil before the first grant."
	lastGrantReading isNil ifTrue: [ ^ nil ].
	^ lastGrantReading + self leaseGuard
]

{ #category : #leases }
TesseraAuthority >> lineageMechanisms: aLineage [
	"The restore-fencing mechanisms recorded for aLineage when it was created (§6.4.3; Appendix A, Restore fencing: 2 and 3; L2566)."
	^ (lineages at: aLineage) mechanisms
]

{ #category : #leases }
TesseraAuthority >> waitingCount [
	"How many lease requests wait for a transition."
	^ waiting size
]

{ #category : #journal }
TesseraAuthority >> journal [
	^ journal
]

{ #category : #'crash and restart' }
TesseraAuthority >> crash [
	"My process ends (a simulated world's fault { #authority. #stop }; TM4's slice 4f3): my journal is detached, what it holds staying; the waiting requests and an outstanding proposal, which it never held, are forgotten (L2726: a crash between proposal and commit gives nothing out), and every act is refused until restart (checkAvailable). Stopping a stopped authority does nothing."
	stopped ifTrue: [ ^ self ].
	journal detach.
	waiting := OrderedCollection new.
	outstanding := nil.
	stopped := true
]

{ #category : #'crash and restart' }
TesseraAuthority >> restart [
	"Start again in place after a crash, so that the references to me stay good: on my journal's store under its writer's next incarnation (TesseraAuthorityJournal reopened), my state what replaying it rebuilds (start), my clock from the largest reading it holds. My transitions' tokens go on counting, so that a commit of a transition proposed before the crash is refused as no outstanding one. Restarting a running authority does nothing."
	| next |
	stopped ifFalse: [ ^ self ].
	next := nextToken.
	self setDeployment: deployment machines: machines lease: leaseDuration journal: journal reopened.
	nextToken := next
]

{ #category : #'crash and restart' }
TesseraAuthority >> isStopped [
	"Whether I am down: crashed and not yet restarted."
	^ stopped
]

{ #category : #'crash and restart' }
TesseraAuthority >> checkAvailable [
	"Refuse the act about to run while I am down (§7.2 L2402: while the authority is away, new sessions and ranges are refused); nothing is recorded. Otherwise close the sessions whose lifetime has ended on my clock before the act answers (expireSessions; §1.5 L822; TM6's slice 6b)."
	stopped ifTrue: [ ^ TesseraAuthorityUnavailable new signal: 'unavailable: the identity authority is down' ].
	self expireSessions
]

{ #category : #leases }
TesseraAuthority >> leaseFacts [
	"What a simulated world needs of my genesis to hold my leases (TM4's slice 4f3): { groupNumber. servingEpoch. machines. leaseDuration (microseconds). leaseGuard (microseconds) }."
	^ { groupNumber. servingEpoch. machines. leaseDuration. self leaseGuard } asReadOnlyCopy
]

{ #category : #testing }
TesseraAuthority >> addToOutstanding: aBoolean [
	"The broken variant of §7.6 L2730, its first (tests only): a request that arrives while a transition is outstanding joins it, instead of waiting for the next (L2726), which the run's oracle must catch."
	addsToOutstanding := aBoolean
]

{ #category : #reservations }
TesseraAuthority >> rangesOf: aHome [
	"{ the first OID range. the first effect-ID range } reserved to aHome's current incarnation, each { low. high } or nil while none is (TM4's slice 4f4: the facts a node builds its home's configuration from)."
	| incarnation |
	self checkAvailable.
	incarnation := incarnations at: aHome ifAbsent: [ ^ #(nil nil) ].
	^ (#(#oids #effectIds) collect: [ :kind | | range |
		range := reservations detect: [ :each | (each at: 1) = kind and: [ (each at: 2) = aHome and: [ (each at: 3) = incarnation ] ] ] ifNone: [ nil ].
		range isNil ifTrue: [ nil ] ifFalse: [ { range at: 4. range at: 5 } asReadOnlyCopy ] ]) asArray asReadOnlyCopy
]

{ #category : #homes }
TesseraAuthority >> ensureGenesisHome [
	"The deployment's home, home 1, with its first reservations of OIDs and effect IDs (TM4's slice 4f4): each made only while it is missing, so that an authority process killed in the middle of its genesis completes it when it starts again and never makes a second home or reservation. Answers 1."
	| ranges |
	self checkAvailable.
	(incarnations includesKey: 1) ifFalse: [ self createHome ].
	ranges := self rangesOf: 1.
	ranges first isNil ifTrue: [ self reserveOidsFor: 1 incarnation: (self incarnationOf: 1) ].
	(ranges at: 2) isNil ifTrue: [ self reserveEffectIdsFor: 1 incarnation: (self incarnationOf: 1) ].
	^ 1
]

{ #category : #homes }
TesseraAuthority >> factsOfHome: aHome [
	"What every node of the deployment builds aHome's configuration and its lease holder from (TM4's slice 4f4; TesseraAuthorityWire factsBytes:): { deployment. timeline. aHome. its first OID range. its first effect-ID range. my credential. my floor. groupNumber. servingEpoch. machines. lease in milliseconds }. Refused while aHome lacks either reservation."
	| ranges |
	self checkAvailable.
	ranges := self rangesOf: aHome.
	(ranges first isNil or: [ (ranges at: 2) isNil ]) ifTrue: [ ^ TesseraAuthorityRefused new signal: 'home ' , aHome printString , ' has no reservations' ].
	^ { deployment. timeline. aHome. ranges first. ranges at: 2. self credentialBytes. self floorBytes. groupNumber. servingEpoch. machines. leaseDuration // 1000 } asReadOnlyCopy
]

{ #category : #configuration }
TesseraAuthority class >> machinesOf: aCount [
	"The voters of a group of aCount, by machine ID (TS-STMT-04's form): node-1 to node-<aCount>."
	^ ((1 to: aCount) collect: [ :each | ('node-' , each printString) utf8Encoded ]) asArray asReadOnlyCopy
]

{ #category : #reservations }
TesseraAuthority >> reserve: aKind size: aSize for: aHome incarnation: anIncarnation key: aKeyOrNil [
	"Record the range before answering it (ARNG): [kind, home, incarnation, low, high, requestKey], serials of the home following every range of that kind reserved to it before."
	| low high |
	self checkAvailable.
	(self incarnationOf: aHome) = anIncarnation ifFalse: [ ^ TesseraAuthorityRefused new signal: 'incarnation ' , anIncarnation printString , ' is not the current one of home ' , aHome printString ].
	low := nextSerials at: { aKind. aHome } asReadOnlyCopy ifAbsent: [ 1 ].
	high := low + aSize - 1.
	self record: { 83. #(#oids #effectIds) indexOf: aKind. aHome. anIncarnation. low. high. aKeyOrNil }.
	^ { low. high } asReadOnlyCopy
]

{ #category : #reservations }
TesseraAuthority >> range: aNumber of: aKind for: aHome incarnation: anIncarnation [
	"The range of aKind (#oids or #effectIds) numbered aNumber among those reserved to aHome's incarnation anIncarnation, in the order they were reserved (TM4's slice 4f5; 4f's Q12): the recorded one when it exists, so that a lost answer or a second leader asking for the same range gets that range again; a new one, recorded (ARNG, its number the request key) before it is answered, when aNumber is the next; refused otherwise, and for an incarnation that is not the current one."
	| held |
	self checkAvailable.
	(self incarnationOf: aHome) = anIncarnation ifFalse: [ ^ TesseraAuthorityRefused new signal: 'incarnation ' , anIncarnation printString , ' is not the current one of home ' , aHome printString ].
	held := (reservations select: [ :each | (each at: 1) = aKind and: [ (each at: 2) = aHome and: [ (each at: 3) = anIncarnation ] ] ]) asArray.
	(aNumber between: 1 and: held size) ifTrue: [ ^ { (held at: aNumber) at: 4. (held at: aNumber) at: 5 } asReadOnlyCopy ].
	aNumber = (held size + 1) ifFalse: [ ^ TesseraAuthorityRefused new signal: 'range ' , aNumber printString , ' of ' , aKind printString , ' is not the next of home ' , aHome printString ].
	^ self reserve: aKind size: (self rangeSizeOf: aKind) for: aHome incarnation: anIncarnation key: aNumber
]

{ #category : #reservations }
TesseraAuthority >> rangeSizeOf: aKind [
	"How many serials a range of aKind holds: Appendix A's 2^20 OIDs and 2^16 effect IDs, or a gate run's (rangeSizes:)."
	^ aKind = #oids ifTrue: [ rangeSizes first ] ifFalse: [ rangeSizes at: 2 ]
]

{ #category : #reservations }
TesseraAuthority >> rangeSizes: somePair [
	"A gate run's range sizes { OIDs. effect IDs } for the ranges reserved from now on (Appendix A, Identity reservations: smaller ranges, no smaller than one turn may allocate, reported), recorded (ARSZ). Answers them."
	self checkAvailable.
	(somePair first >= 1 and: [ (somePair at: 2) >= 1 ]) ifFalse: [ ^ TesseraAuthorityRefused new signal: 'a range holds at least one serial' ].
	self record: { 89. somePair first. somePair at: 2 }.
	^ rangeSizes
]

{ #category : #homes }
TesseraAuthority >> ensureGenesisHomes: aCount [
	"The deployment's aCount homes, homes 1 to aCount, each with its first reservations of OIDs and effect IDs (TM4's slice 4f4; several homes in one group across processes, TM5's slice 5i1): as ensureGenesisHome makes home 1, each home and reservation made only while it is missing, in order, so that an authority process killed in the middle of its genesis completes it when it starts again and never makes a home or a reservation twice. Answers aCount."
	self checkAvailable.
	1 to: aCount do: [ :home | | ranges |
		(incarnations includesKey: home) ifFalse: [
			self createHome = home ifFalse: [ ^ TesseraAuthorityRefused new signal: 'home ' , home printString , ' is not the next home to create' ] ].
		ranges := self rangesOf: home.
		ranges first isNil ifTrue: [ self reserveOidsFor: home incarnation: (self incarnationOf: home) ].
		(ranges at: 2) isNil ifTrue: [ self reserveEffectIdsFor: home incarnation: (self incarnationOf: home) ] ].
	^ aCount
]

{ #category : #homes }
TesseraAuthority >> lineageFactsOf: aHome [
	"The deployment's facts for a machine whose trust is of a later recovery lineage (TM9's slice 9g3): the first eleven of deploymentFactsOf:, the twelfth also where the deployment has no further home, and a thirteenth, { my lineage. the restore-fencing mechanisms declared for it. the allocation incarnation of aHome and of each further home. what the group begins from }, the last nil where it began empty, and else { lineage. group. digest } of a registered backup or of the state recovered in its place. A machine that knows them does not begin a restored home empty. Refused where my lineage has several groups: a node runs the one group of its deployment."
	| facts further its |
	its := lineages current groups.
	its size = 1 ifFalse: [ ^ TesseraAuthorityRefused new signal: 'lineage ' , lineage printString , ' has ' , its size printString , ' groups, and a node runs the only one of its deployment' ].
	facts := self deploymentFactsOf: aHome.
	further := facts size = 12 ifTrue: [ facts last ] ifFalse: [ #() asArray asReadOnlyCopy ].
	^ ((facts copyFrom: 1 to: 11) asArray , {
		further.
		{
			lineage.
			mechanisms.
			(({ aHome } , (further collect: [ :each | each first ]) asArray) collect: [ :each | self incarnationOf: each ]) asArray asReadOnlyCopy.
			(its first at: 3) ifNotNil: [ :origin | origin asArray asReadOnlyCopy ] } asReadOnlyCopy }) asReadOnlyCopy
]

{ #category : #homes }
TesseraAuthority >> deploymentFactsOf: aHome [
	"The deployment's facts as its authority's process answers them (TM5's slice 5i1): aHome's facts (factsOfHome:), and where the deployment has further homes with their first reservations (ensureGenesisHomes:), a twelfth field with each of them in ascending order, { home. its first OID range. its first effect-ID range }, from which a node builds the configuration of each further home of its group. A deployment of one home answers the eleven fields alone, as before."
	| facts further |
	facts := self factsOfHome: aHome.
	further := ((incarnations keys reject: [ :each | each = aHome ]) asArray sorted: [ :a :b | a <= b ])
		inject: OrderedCollection new
		into: [ :found :home | | ranges |
			ranges := self rangesOf: home.
			(ranges first notNil and: [ (ranges at: 2) notNil ]) ifTrue: [ found add: { home. ranges first. ranges at: 2 } asReadOnlyCopy ].
			found ].
	further isEmpty ifTrue: [ ^ facts ].
	^ (facts asArray , { further asArray asReadOnlyCopy }) asReadOnlyCopy
]

{ #category : #reservations }
TesseraAuthority >> rangeOfOid: anOid [
	"The record of the reservation whose range holds anOid, { home. low. high } (the serials of that home's OIDs it reserves), or nil when no range reserved to any home holds it: what a lookup answers (§1.2 rule 5, 'The lookup'; §1.1.2: the range reservation record resolves an OID to its home; TESSERA v1.6, slice 5m). A reservation is never withdrawn (§1.1.1), so a record answered once stays true. The port reserves a home's ranges under its key (ADR-T01 B.4): the record names the home whose key the OID carries."
	| home serial found |
	self checkAvailable.
	home := TesseraOids homeOf: anOid.
	serial := TesseraOids serialOf: anOid.
	found := reservations detect: [ :range |
		(range at: 1) = #oids and: [ (range at: 2) = home and: [ serial between: (range at: 4) and: (range at: 5) ] ] ] ifNone: [ ^ nil ].
	^ { home. found at: 4. found at: 5 } asReadOnlyCopy
]

{ #category : #sessions }
TesseraAuthority >> certificationFrom: low to: high [
	"My statement that every session of [low, high] is closed at the authority (type 3, R9.3: body [low, high], fence [2, high], the form of edition 18's TS-STMT-01; §1.5, 'Monotonic IDs, retired ranges, and horizons'; TM6's slices 6a and 6b). I certify a range only where every ID in it is a session I issued and closed: one not yet issued, or one still open, is refused (§1.5 L832; a certification of a range that contains an open session is a broken variant, L3275). It serves whoever presents it to a home, which closes on it the sessions of the range it has not closed and records the range as certified coverage. Signed at each call, whatever part of a run the caller names, so that no request of the wire leads here (certificationOfRun:; TM7's slice 7i)."
	| range |
	self checkAvailable.
	(low <= high and: [ low >= 1001 and: [ high < nextSession ] ]) ifFalse: [
		^ TesseraAuthorityRefused new signal: 'the range ' , low printString , ' to ' , high printString , ' holds an ID not issued' ].
	range := TesseraIdRuns from: low to: high.
	(closedSessions includesAll: range) ifFalse: [
		^ TesseraAuthorityRefused new signal: 'session ' , (range difference: closedSessions) first printString , ' is open at the authority' ].
	^ self statementOfType: 3 fence: { 2. high } body: { low. high }
]

{ #category : #sessions }
TesseraAuthority >> expireSessions [
	"Close every open session whose lifetime has ended on my clock, oldest first, each recorded (ACLS) (§1.5 L822; TM6's slice 6b). The open sessions are kept in the order of their issue (openOrder), and their issue readings only grow with it, as my clock does, and T_session is one for all of them: so the first open session that has not expired ends the walk, and a walk costs what it closes, not a scan of every open session. An ID closed at its caller's request leaves the order when it reaches the front."
	[ openOrder notEmpty and: [ (openSessions includesKey: openOrder first) not ] ] whileTrue: [ openOrder removeFirst ].
	[ openOrder notEmpty and: [ ((openSessions at: openOrder first) at: 2) + sessionLifetime <= clock ] ] whileTrue: [
		self record: { 85. openOrder removeFirst. clock }.
		[ openOrder notEmpty and: [ (openSessions includesKey: openOrder first) not ] ] whileTrue: [ openOrder removeFirst ] ]
]

{ #category : #sessions }
TesseraAuthority >> closedRunsFrom: low limit: aCount [
	"The maximal runs of sessions closed at the authority that end at or above low, in order, at most aCount of them, each my statement that it is closed (type 3, certificationOfRun:): { statements. more }, more true while further runs remain above the last (§1.5, 'Monotonic IDs, retired ranges, and horizons'; TM6's slice 6b). The first is whole though it starts below low: cut at whatever ID a caller names, it would cost a signature for each (TM7's slice 7i), and a home closes and covers what it does not hold yet. A home names the first ID past its horizon and asks again from past the last run while more remain (TM6's slice 6c); a home asks for at most TesseraProfile certifiedRunsPerAnswer. An open session splits the runs: nothing certifies it (L877, L3275)."
	| runs statements |
	self checkAvailable.
	aCount >= 1 ifFalse: [ ^ TesseraAuthorityRefused new signal: 'at least one run is asked for' ].
	runs := closedSessions runs select: [ :each | each last >= low ].
	statements := ((runs first: (runs size min: aCount)) collect: [ :each | self certificationOfRun: each ]) asArray asReadOnlyCopy.
	^ { statements. runs size > aCount } asReadOnlyCopy
]

{ #category : #sessions }
TesseraAuthority >> openSessionsBound: aCount [
	"A gate run's bound on the sessions open at the authority (Appendix A L3361: 100,000, TesseraProfile openSessionsAtTheAuthority; decision T64: the suites scale it, and one gate run holds the profile's count), recorded (ABND), for the requests from now on: the sessions already open stay open. Answers it."
	self checkAvailable.
	aCount >= 1 ifFalse: [ ^ TesseraAuthorityRefused new signal: 'the bound lets at least one session be open' ].
	self record: { 90. aCount }.
	^ openSessionsBound
]

{ #category : #sessions }
TesseraAuthority >> sessionRate [
	"The most sessions I issue to one caller in any minute (sessionRate:)."
	^ sessionRate
]

{ #category : #sessions }
TesseraAuthority >> sessionRate: aCount [
	"The deployment's session rate (§1.5 L824; TM7's slice 7o): at most aCount sessions to one caller in any minute of my clock, recorded (ARAT), for the requests from now on; TesseraProfile sessionRate until a deployment states its own. It bounds what one caller can make me sign and record. Answers it."
	self checkAvailable.
	aCount >= 1 ifFalse: [ ^ TesseraAuthorityRefused new signal: 'the session rate lets a caller have one session a minute at least' ].
	self record: { 105. aCount }.
	^ sessionRate
]

{ #category : #sessions }
TesseraAuthority >> issuedLatelyTo: aCallerIdentity [
	"How many sessions I issued to aCallerIdentity within the last minute of my clock, closed ones among them. My clock stands still while I am down, so that a restart gives nobody a fresh minute."
	self forgetIssuesPast.
	^ issuedTo at: aCallerIdentity ifAbsent: [ 0 ]
]

{ #category : #sessions }
TesseraAuthority >> forgetIssuesPast [
	"Drop the issues that a minute has passed since, oldest first: what I keep for the session rate is what I issued within one minute, whoever the callers were."
	[ issuedLately notEmpty and: [ issuedLately first last + 60000000 <= clock ] ] whileTrue: [ | caller left |
		caller := issuedLately removeFirst first.
		left := (issuedTo at: caller) - 1.
		left = 0 ifTrue: [ issuedTo removeKey: caller ] ifFalse: [ issuedTo at: caller put: left ] ]
]

{ #category : #sessions }
TesseraAuthority >> openSessionCount [
	"How many sessions are open at the authority now, as the bound counts them (openSessionsBound:); an inspection, answered while I am down too."
	^ openSessions size
]

{ #category : #sessions }
TesseraAuthority >> closedRuns [
	"The sessions closed at the authority, as their runs [[low, high], ...] in order (TesseraIdRuns tce), read-only, so that they cross actors: an inspection, answered while I am down too."
	^ closedSessions tce
]

{ #category : #trust }
TesseraAuthority >> credential [
	"My machine's credential in the role of the identity authority, under which my statements verify."
	^ credential
]

{ #category : #trust }
TesseraAuthority >> keyName [
	"The name of the private key of my credential: my machine's, and not the issuer's (§6.5.3, 'Trust descends in three steps')."
	^ TesseraTrustSuite keyNameOfMachine: self credential machineId
]

{ #category : #trust }
TesseraAuthority >> ownSuite [
	"The trust suite I sign with: TS-0, which signs nothing, on a simulated group and inside one image. The authority of a process has its machine's (TesseraIssuingAuthority)."
	^ TesseraOpenSuite open
]

{ #category : #trust }
TesseraAuthority >> openCredential [
	"The credential my genesis gives me under TS-0: of the machine authority-1, epoch 1."
	^ TesseraCredential fromSigned: (self issueCredentialFor: 'authority-1' utf8Encoded roles: { TesseraTrustRecords identityAuthority } publicKey: 'TS-0 authority' utf8Encoded)
]

{ #category : #trust }
TesseraAuthority >> deployment [
	"The deployment's identifier (bytes)."
	^ deployment
]

{ #category : #trust }
TesseraAuthority >> lineage [
	"The recovery lineage I serve."
	^ lineage
]

{ #category : #sessions }
TesseraAuthority >> attestSession: aSession for: aCallerIdentity [
	"My statement of issuance of aSession once more, under the credential I hold now: for its caller, whose earlier one a home refuses since the floor passed the credential that signed it, or since the home never met it (§6.5.5, 'Re-attestation'). It states what issueSessionTo: stated, and changes nothing. It is signed once under a credential and answered again until the session closes (signedOnce:about:body:do:; TM7's slice 7i). Refused for a session that is not open here, and for another caller's."
	| held |
	self checkAvailable.
	held := openSessions at: aSession ifAbsent: [ ^ TesseraAuthorityRefused new signal: 'no session ' , aSession printString , ' is open at the authority' ].
	held first = aCallerIdentity ifFalse: [ ^ TesseraAuthorityRefused new signal: 'session ' , aSession printString , ' is another caller''s' ].
	^ self signedOnce: 1 about: aSession body: { aSession. aCallerIdentity } do: [ self issuanceOf: aSession to: aCallerIdentity ]
]

{ #category : #sessions }
TesseraAuthority >> issuanceOf: aSession to: aCallerIdentity [
	"The statement of a session's issuance (type 1): body [sessionId, callerIdentity], fence [2, sessionId]."
	^ self statementOfType: 1 fence: { 2. aSession } body: { aSession. aCallerIdentity }
]

{ #category : #sessions }
TesseraAuthority >> certificationOfRun: aRun [
	"My statement that every session of aRun, { low. high }, a maximal run of the sessions closed at the authority, is closed there (type 3, R9.3; certificationFrom:to:'s form): signed once for the run and answered again to whoever asks until the run grows (§1.5 L832; the decision T65; TM7's slice 7i), so that a request about closed sessions is no order to sign."
	^ self signedOnce: 3 about: aRun first body: aRun do: [ self statementOfType: 3 fence: { 2. aRun last } body: { aRun first. aRun last } ]
]

{ #category : #trust }
TesseraAuthority >> signedOnce: aType about: anId body: aBody do: aBlock [
	"The statement of type aType about anId that says aBody: the one I signed before, where I did under the credential I hold now, or what aBlock signs, which I keep. anId is a session (1, an issuance stated anew), the first session of a closed run (3), a lease request (13), a group (15, the registration of the backup it starts from) or 0 (4, my lineage's fences), and has one statement at a time. A statement under another credential than my present one is given to nobody: with the first request after a renewal all are forgotten. They are kept in memory alone, so that after a start each is signed once again."
	| own its held signed |
	own := self credential signed.
	own = keptUnder ifFalse: [
		self forgetSigned.
		keptUnder := own ].
	its := kept at: aType.
	held := its at: anId ifAbsent: [ nil ].
	(held notNil and: [ held first = aBody ]) ifTrue: [ ^ held at: 2 ].
	signed := aBlock value.
	its at: anId put: { aBody. signed } asReadOnlyCopy.
	^ signed
]

{ #category : #trust }
TesseraAuthority >> forgetSigned [
	"No statement is kept (signedOnce:about:body:do:)."
	kept := Dictionary new.
	#(1 3 4 13 15) do: [ :type | kept at: type put: Dictionary new ]
]

{ #category : #leases }
TesseraAuthority >> forgetOldGrants [
	"Forget the statements of grants older than Δ_guard, whose repeats are refused (requestLease:at:)."
	| its |
	its := kept at: 13.
	its keys do: [ :each | clock - ((grants at: each) at: 5) > self leaseGuard ifTrue: [ its removeKey: each ] ]
]

{ #category : #restoring }
TesseraAuthority >> restores: aBoolean [
	"Whether I carry out a restoration at all. The profile says no (TesseraProfile restoreActivation), and switching it on is a decision of its own; the tests switch it on for an authority of theirs, and no request of the wire or of an operator leads here."
	restores := aBoolean
]

{ #category : #restoring }
TesseraAuthority >> restoredBy: someCallers bodiesGivenUpBy: moreCallers [
	"restoredBy:bodiesGivenUpBy:lossesDecidedBy:oneHolder: where nobody decides about lost changes."
	self restoredBy: someCallers bodiesGivenUpBy: moreCallers lossesDecidedBy: #() oneHolder: false
]

{ #category : #restoring }
TesseraAuthority >> restoredBy: someCallers bodiesGivenUpBy: moreCallers lossesDecidedBy: otherCallers oneHolder: aBoolean [
	"The callers whom the deployment authorizes for what a restoration needs, each act by a right of its own (§6.3; finding 54): someCallers order a restoration, whose fence ends the old lineage for good, and have the homes commit what the old voters show; moreCallers give up what the old lineage's voters retained; otherCallers decide about a request whose change the restored state lacks. Whoever had a part in the restoration does not decide about what it lost, though named in both, or one person could bring back an old state and settle alone what it lost; aBoolean is the deployment's declaration that one person holds both rights, for one that a single person runs. No right includes another, nor does an administrator's; nobody has one unless told. Whoever has any of the three may look (checkLooker:)."
	restorers := (someCallers collect: [ :each | each utf8Encoded ]) asArray.
	relinquishers := (moreCallers collect: [ :each | each utf8Encoded ]) asArray.
	deciders := (otherCallers collect: [ :each | each utf8Encoded ]) asArray.
	oneHolder := aBoolean
]

{ #category : #restoring }
TesseraAuthority >> checkRestorer: aCallerIdentity [
	"Refused unless I restore (checkRestores) and that caller may order it."
	self checkAvailable.
	self checkRestores.
	((restorers ifNil: [ #() ]) includes: aCallerIdentity) ifFalse: [ ^ TesseraAuthorityRefused new signal: 'this caller is not authorized to order a restoration' ]
]

{ #category : #restoring }
TesseraAuthority >> checkRestores [
	(restores ifNil: [ TesseraProfile restoreActivation ]) ifFalse: [ ^ TesseraAuthorityRefused new signal: 'restoring is disabled in profile ' , TesseraProfile channelProfile ]
]

{ #category : #restoring }
TesseraAuthority >> registerBackup: someBytes statement: signedStatement credential: signedCredential [
	"Register the backup that someBytes describe (BKUP, TesseraBackupRecord) when it is made (§6.5.5, 'Artifacts that outlive their group'), recorded before I answer its digest, whether I restore or not, since one that was not registered can never be restored; a repeat is answered so too. signedStatement is the word of a replica of its group about it, of type 11: subject [null, null, group], fence [7, servingEpoch], body the digest, all in the lineage backed up. It is verified now, against the credential that the replica shows and the floor of that lineage, and never again. Refused where the two do not speak of one deployment, lineage and group, for homes I never issued, and as TesseraLineages registrationOf:by:at: says."
	| backup statement signer its record |
	self checkAvailable.
	backup := TesseraBackupRecord fromBytes: someBytes.
	(backup deployment = deployment and: [ backup suiteNumber = suite suiteNumber ]) ifFalse: [ ^ TesseraAuthorityRefused new signal: 'a backup of another deployment or suite' ].
	its := lineages at: backup lineage.
	signer := self replicaOf: signedCredential lineage: its number.
	statement := TesseraStatement fromSigned: signedStatement.
	statement verifiedWith: suite signer: signer floor: (TesseraFloor fromSigned: (self floorBytesOf: its number)) roleKind: 1.
	(statement statementType = 11
		and: [ statement subject = { nil. nil. backup group }
		and: [ statement fence = { 7. its epoch }
		and: [ statement body = backup digest ] ] ]) ifFalse: [ ^ TesseraAuthorityRefused new signal: 'that statement does not speak of this backup' ].
	backup homes do: [ :each | ((each at: 2) = timeline and: [ incarnations includesKey: each first ]) ifFalse: [
		^ TesseraAuthorityRefused new signal: 'no home ' , each first printString , ' in timeline ' , (each at: 2) printString ] ].
	record := lineages registrationOf: backup by: signer machineId at: clock.
	record notNil ifTrue: [ self record: record ].
	^ backup digest
]

{ #category : #restoring }
TesseraAuthority >> replicaOf: signedCredential lineage: aLineage [
	"The machine credential that signedCredential is, once the issuer's key of aLineage verifies it."
	^ (TesseraCredential fromSigned: signedCredential) verifiedBy: suite issuerKey: issuerKey
]

{ #category : #restoring }
TesseraAuthority >> destroyBackup: aDigest caller: aCallerIdentity key: aKey [
	"The deployment says that the backup of that digest was destroyed: no lineage starts from it any more (TesseraLineages destructionOf:caller:key:at:). Answers the digest."
	self checkRestorer: aCallerIdentity.
	(lineages destructionOf: aDigest caller: aCallerIdentity key: aKey at: clock) ifNotNil: [ :record | self record: record ].
	^ aDigest
]

{ #category : #restoring }
TesseraAuthority >> destroyBackupsReplacedBy: aDigest caller: aCallerIdentity key: aKey [
	"destroyBackup:caller:key: of every backup that the one of aDigest can stand in for (TesseraLineages backupsReplacedBy:), one record each, under keys of their own made from aKey. Sixty-four at most, so that whoever else asks me does not wait long, and asked again with another key I go on. Answers { how many it were. how many are left. how many others it cannot stand in for }; a repeat orders none and is told how many it were."
	| found old now keyFor done |
	self checkRestorer: aCallerIdentity.
	found := lineages backupsReplacedBy: aDigest.
	old := found first.
	keyFor := [ :digest | (TesseraSha384 digestOf: (TesseraTce encode: { aKey. digest })) copyFrom: 1 to: 16 ].
	done := lineages destroyedUnder: keyFor by: aCallerIdentity.
	done > 0 ifTrue: [ ^ self readOnly: { done. old size. found last } ].
	now := old copyFrom: 1 to: (old size min: 64).
	now do: [ :each | self destroyBackup: each caller: aCallerIdentity key: (keyFor value: each) ].
	^ self readOnly: { now size. old size - now size. found last }
]

{ #category : #restoring }
TesseraAuthority >> reserveLineageFor: aLineage groups: someGroups caller: aCallerIdentity key: aKey [
	"Reserve a new recovery lineage to take the place of aLineage, the present one (§6.4.3, step 1), someGroups its groups, { number. machines. digest of a registered backup } each (TesseraLineages reservationFor:groups:caller:key:at:). Nothing is given out for it, and nothing changes for the present lineage; a later reservation takes its place. Answers { the new lineage's number. the homes that no backup named holds, which would be lost }."
	self checkRestorer: aCallerIdentity.
	(lineages reservationFor: aLineage groups: someGroups caller: aCallerIdentity key: aKey at: clock) ifNotNil: [ :record | self record: record ].
	^ { lineages lineageOfAct: aKey caller: aCallerIdentity. self homesLostWith: someGroups } asReadOnlyCopy
]

{ #category : #restoring }
TesseraAuthority >> homesLostWith: someGroups [
	"The homes I issued that none of the backups named in someGroups holds, ascending."
	| held |
	held := Set new.
	someGroups do: [ :group | ((lineages backupOf: (group at: 3)) at: 5) do: [ :each | held add: each first ] ].
	^ ((incarnations keys reject: [ :each | held includes: each ]) asArray sorted: [ :a :b | a <= b ]) asReadOnlyCopy
]

{ #category : #restoring }
TesseraAuthority >> fenceLineage: aLineage caller: aCallerIdentity key: aKey [
	"End aLineage, the present one, for good, and begin the one reserved in its place (§6.4.3, step 2), an act that cannot be taken back (§6.3). It is one record: from it on I issue no session and give no lease in aLineage, every session it issued is closed against new execution, and the highest session ID it issued is its fence S_fence. Refused where a home was created, or registered in a backup, since the reservation, whose answer did not name it among the lost ones. Answers my statement of the fences (fenceStatement)."
	self checkRestorer: aCallerIdentity.
	(lineages fenceOf: aLineage at: nextSession - 1 caller: aCallerIdentity key: aKey at: clock) ifNotNil: [ :record |
		self reservationIsCurrent ifFalse: [ ^ TesseraAuthorityRefused new signal: 'home ' , reservedAt printString , ' was created since the reservation, which does not say what becomes of it: reserve again' ].
		self checkSuccessor.
		self record: record.
		self lineageBegan ].
	^ self fenceStatement
]

{ #category : #restoring }
TesseraAuthority >> recoverGroup: aGroup in: aLineage from: someBytes reading: anOldLineage as: aDigest caller: aCallerIdentity key: aKey [
	"Group aGroup of my lineage aLineage begins from the state that someBytes describe (BKUP), which a reconciliation recovered from the kept voters of anOldLineage, those that aDigest stands for (TesseraLineages digestOfRows:), and no longer from the backup named at the reservation (TesseraReconciliation; TesseraLineages recoveryOf:in:from:reading:as:caller:key:at:). It is an act of whoever may order a restoration: what the old voters showed is the deployment's evidence, and nobody signs it. Answers the digest, which my confirmation to each machine names from now on (confirmBackupTo:in:storage:)."
	| backup |
	self checkRestorer: aCallerIdentity.
	backup := TesseraBackupRecord fromBytes: someBytes.
	(backup deployment = deployment and: [ backup suiteNumber = suite suiteNumber ]) ifFalse: [ ^ TesseraAuthorityRefused new signal: 'a backup of another deployment or suite' ].
	backup homes do: [ :each | ((each at: 2) = timeline and: [ incarnations includesKey: each first ]) ifFalse: [
		^ TesseraAuthorityRefused new signal: 'no home ' , each first printString , ' in timeline ' , (each at: 2) printString ] ].
	(lineages recoveryOf: aGroup in: aLineage from: backup reading: anOldLineage as: aDigest caller: aCallerIdentity key: aKey at: clock) ifNotNil: [ :record | self record: record ].
	^ backup digest
]

{ #category : #restoring }
TesseraAuthority >> fenceStatement [
	"My statement of type 4: subject [null, null, null], fence [2, S_fence of the last fenced lineage], body [[[lineage, servingEpoch, S_fence], ...], inService], every fenced lineage ascending, inService 1 once my lineage's baseline is declared. A home learns from it which lineage issued a session; it is cumulative, so that a home refuses one that takes back what it holds. Refused while no lineage is fenced."
	| fences body |
	self checkAvailable.
	fences := lineages fences.
	fences isEmpty ifTrue: [ ^ TesseraAuthorityRefused new signal: 'no lineage is fenced' ].
	body := { fences. lineages current isDeclared ifTrue: [ 1 ] ifFalse: [ 0 ] }.
	^ self signedOnce: 4 about: 0 body: body do: [ self statementOfType: 4 subject: { nil. nil. nil } fence: { 2. fences last last } body: body ]
]

{ #category : #restoring }
TesseraAuthority >> confirmBackupTo: aMachineId in: aGroup storage: aStorage [
	"What a machine asks before it installs the backup of its group on aStorage, the identity it drew for its empty storage and wrote there first: { my statement of type 15. my statement of type 4 }. The first says which backup the group starts from: subject [null, null, group], fence [7, servingEpoch] of my lineage, body [lineage, group, position, digest] of the backup. It is recorded with the storage and given to that one alone, and to none once the lineage is in service (TesseraLineages confirmationFor:on:at:); a repeat from the same storage is answered so too."
	| place origin body |
	self checkAvailable.
	self checkRestores.
	place := { aGroup. aMachineId }.
	(lineages confirmationFor: place on: aStorage at: clock) ifNotNil: [ :record | self record: record ].
	origin := (lineages current groupNumbered: aGroup) at: 3.
	body := { origin first. origin at: 2. (lineages backupOf: (origin at: 3)) at: 4. origin at: 3 }.
	^ {
		self signedOnce: 15 about: aGroup body: body do: [ self statementOfType: 15 subject: { nil. nil. aGroup } fence: { 7. servingEpoch } body: body ].
		self fenceStatement } asReadOnlyCopy
]

{ #category : #restoring }
TesseraAuthority >> showStorage: aStorage of: aMachineId in: aGroup [
	"The machine says that it runs on aStorage, as it does while its lineage waits for its baseline (the approved formats, 7), and is answered with my statement of the fences, from which it learns that the lineage is in service. Nothing is recorded, and nothing restored: an authority that restores no more once the lineage is in service answers too, since a home that was added later has its fence from here. Refused for another storage than the one confirmed for its place."
	| place |
	self checkAvailable.
	place := { aGroup. aMachineId }.
	(aStorage notNil and: [ (lineages storageOf: place) = aStorage ]) ifFalse: [ ^ TesseraAuthorityRefused new signal: 'that storage is not the one confirmed for the place' ].
	lineages show: place at: clock.
	^ self fenceStatement
]

{ #category : #restoring }
TesseraAuthority >> emptyPlaces [
	"What the deployment is told before it returns to service: { group. machine } of each voter of my lineage that has not shown within the last minute that it runs on the storage confirmed for it. It accepts each of them, or starts the restoration again."
	self checkAvailable.
	^ (lineages emptyPlacesAt: clock) asReadOnlyCopy
]

{ #category : #restoring }
TesseraAuthority >> declareBaselineOf: aLineage accepting: somePlaces caller: aCallerIdentity key: aKey [
	"The recovered baseline of my lineage aLineage is declared, and it is in service (§6.4.3, step 6). somePlaces are the empty places that the deployment accepts, { group. machine } each (TesseraLineages baselineOf:accepting:caller:key:at:). Answers my statement of the fences, which says so from now on."
	self checkRestorer: aCallerIdentity.
	(lineages baselineOf: aLineage accepting: somePlaces caller: aCallerIdentity key: aKey at: clock) ifNotNil: [ :record | self record: record ].
	^ self fenceStatement
]

{ #category : #restoring }
TesseraAuthority >> keep: aMachineId of: aGroup in: aLineage as: aKind digest: aDigestOrNil caller: aCallerIdentity key: aKey [
	"The deployment says whether the state of that voter of the fenced lineage aLineage is retained (TesseraLineages keepingOf:in:as:digest:caller:key:at:): only what is recorded so is read by a reconciliation (§6.4.3, 'A record of what was kept'). An act of whoever may order a restoration. Answers aMachineId."
	self checkRestorer: aCallerIdentity.
	(lineages keepingOf: { aGroup. aMachineId } in: aLineage as: aKind digest: aDigestOrNil caller: aCallerIdentity key: aKey at: clock) ifNotNil: [ :record | self record: record ].
	^ aMachineId
]

{ #category : #restoring }
TesseraAuthority >> checkLooker: aCallerIdentity [
	"Refused unless I restore and that caller has one of the three rights (restoredBy:bodiesGivenUpBy:lossesDecidedBy:oneHolder:): each needs to see how the restoration stands and what the homes do not know yet, which changes nothing."
	self checkAvailable.
	self checkRestores.
	({ restorers. relinquishers. deciders } anySatisfy: [ :some | (some ifNil: [ #() ]) includes: aCallerIdentity ]) ifFalse: [ ^ TesseraAuthorityRefused new signal: 'this caller has no right in a restoration' ]
]

{ #category : #restoring }
TesseraAuthority >> decides: aKey of: aHome byWhoRestored: aCallerIdentity [
	"Whether the caller who decides about the lost change of aKey had a part in a restoration since the lineage in which it was admitted, which issued its session (TesseraLineages restored:since:). Refused then, unless the deployment has declared that one person holds both rights; refused too for bytes that are no KEY of my timeline, for one of another home, and for a session that I never issued."
	(aKey notNil and: [ (aKey at: 2) = timeline ]) ifFalse: [ ^ TesseraAuthorityRefused new signal: 'these bytes are no order for a home' ].
	(aKey at: 3) = aHome ifFalse: [ ^ TesseraAuthorityRefused new signal: 'that request is of home ' , (aKey at: 3) printString ].
	(lineages restored: aCallerIdentity since: (self lineageOfSession: (aKey at: 5))) ifFalse: [ ^ false ].
	(oneHolder ifNil: [ false ]) ifFalse: [ ^ TesseraAuthorityRefused new signal: 'this caller had a part in the restoration that lost that change, and somebody else has to decide about it' ].
	^ true
]

{ #category : #restoring }
TesseraAuthority >> wasCarriedOut: aDigest by: aHome in: aGroup [
	"aHome of group aGroup carried the order with that digest out, as a machine of the group says that leads it: where it was a decision, it stands from now on (TesseraLineages decisionAbout:)."
	(lineages confirmationOfOrder: aDigest for: aHome in: aGroup at: clock) ifNotNil: [ :record | self record: record ]
]

{ #category : #restoring }
TesseraAuthority >> wasDecided: someKeyBytes because: aDigest by: aHome [
	"The findings that aHome told say that it decided so about that request (TesseraLineages confirmationOfDecision:because:by:at:)."
	(lineages confirmationOfDecision: someKeyBytes because: aDigest by: aHome at: clock) ifNotNil: [ :record | self record: record ]
]

{ #category : #restoring }
TesseraAuthority >> decisionsAbout: aHome from: aNumber [
	"A page of the decisions about lost changes of aHome that were ordered of me (TesseraLineages decisionsAbout:from:): with the findings that the home tells, the deployment's list (finding 54)."
	self checkAvailable.
	^ self readOnly: (lineages decisionsAbout: aHome from: aNumber)
]

{ #category : #restoring }
TesseraAuthority >> withdrawReservationOf: aLineage caller: aCallerIdentity key: aKey [
	"The reservation of aLineage is withdrawn before any fence, and my present lineage goes on (TesseraLineages withdrawalOf:caller:key:at:). Answers aLineage."
	self checkRestorer: aCallerIdentity.
	(lineages withdrawalOf: aLineage caller: aCallerIdentity key: aKey at: clock) ifNotNil: [ :record | self record: record ].
	^ aLineage
]

{ #category : #restoring }
TesseraAuthority >> take: someBytes for: aHome in: aGroup caller: aCallerIdentity key: aKey [
	"someBytes are an order of that caller for aHome, of group aGroup of my lineage, once that is in service (TesseraHome carryOut:). What a reconciliation settles, whoever may order a restoration orders; that a person decided about a lost change, whoever may decide that; to be told the findings, which changes nothing, whoever may look. The first two are recorded for good before any home is given them, with who ordered them, so that a decision is on the deployment's list as decided whatever the home drops later: a home's log holds the evidence's digest alone, and a report that says falsely that a request never ran has it run twice."
	| order its both |
	self checkLooker: aCallerIdentity.
	order := TesseraLineages orderFrom: someBytes.
	order first = 1 ifTrue: [ self checkRestorer: aCallerIdentity ].
	(order first = 2 and: [ ((deciders ifNil: [ #() ]) includes: aCallerIdentity) not ]) ifTrue: [ ^ TesseraAuthorityRefused new signal: 'this caller is not authorized to decide about lost changes' ].
	its := lineages current groupNumbered: aGroup.
	(its notNil and: [ (its at: 3) notNil ]) ifFalse: [ ^ TesseraAuthorityRefused new signal: 'no group ' , aGroup printString , ' of lineage ' , lineage printString , ' was restored' ].
	(incarnations includesKey: aHome) ifFalse: [ ^ TesseraAuthorityRefused new signal: 'no home ' , aHome printString ].
	lineages current isDeclared ifFalse: [ ^ TesseraAuthorityRefused new signal: 'lineage ' , lineage printString , ' is not in service yet' ].
	both := order first = 2 and: [ self decides: (TesseraRecords keyFrom: (order at: 2)) of: aHome byWhoRestored: aCallerIdentity ].
	(lineages orderOf: order bytes: someBytes for: aHome in: aGroup caller: aCallerIdentity key: aKey byBothRights: both at: clock) ifNotNil: [ :record | self record: record ]
]

{ #category : #restoring }
TesseraAuthority >> giveUpBodyOf: aLineage caller: aCallerIdentity key: aKey [
	"What the voters of the fenced lineage aLineage retained is given up (§6.4.3, 'Giving the body up'), an act that cannot be taken back, by a right of its own (restoredBy:bodiesGivenUpBy:): from now on every one of them counts as not retained. The fence stays. Refused while something of it may still be needed: where a home may learn from it, or a backup that may be restored is not known to hold what was settled, unless the deployment's policy does not wait for backups (TesseraLineages needOf:). Answers what it leaves (TesseraLineages leftBy:), and a repeat what the first one did."
	^ self giveUp: aLineage unasked: false caller: aCallerIdentity key: aKey
]

{ #category : #restoring }
TesseraAuthority >> giveUpUnaskedTheBodyOf: aLineage caller: aCallerIdentity key: aKey [
	"giveUpBodyOf:caller:key: whatever is open still: what the voters could have settled stays open for good. Only a restoration under way holds it up."
	^ self giveUp: aLineage unasked: true caller: aCallerIdentity key: aKey
]

{ #category : #private }
TesseraAuthority >> homeNumbers [
	"Every home's number, ascending."
	^ incarnations keys asArray sorted: [ :a :b | a <= b ]
]

{ #category : #private }
TesseraAuthority >> giveUp: aLineage unasked: aBoolean caller: aCallerIdentity key: aKey [
	self checkAvailable.
	self checkRestores.
	((relinquishers ifNil: [ #() ]) includes: aCallerIdentity) ifFalse: [ ^ TesseraAuthorityRefused new signal: 'this caller is not authorized to give up a lineage''s body' ].
	(lineages surrenderOf: aLineage unasked: aBoolean caller: aCallerIdentity key: aKey at: clock) ifNotNil: [ :record | self record: record ].
	^ self readOnly: (lineages leftBy: aLineage)
]

{ #category : #restoring }
TesseraAuthority >> keepOldData: aSymbol [
	"The deployment's policy on how long it keeps what the machines of an ended lineage retained (finding 53, T109), recorded, and recorded anew with each change: #whileABackupNeedsThem, which holds until a deployment states its own, or #untilSettled (TesseraLineages class retentions). It is stated on my machine (TesseraTrustSetup keepOldData:), and no request of the wire leads here. Answers it."
	self checkAvailable.
	(lineages retentionRecord: aSymbol at: clock) ifNotNil: [ :record | self record: record ].
	^ lineages retention
]

{ #category : #restoring }
TesseraAuthority >> oldDataKept [
	"How long that is: #whileABackupNeedsThem or #untilSettled."
	^ lineages retention
]

{ #category : #restoring }
TesseraAuthority >> isOpen: someRuns at: aHome in: aGroup through: anIndex [
	"aHome of group aGroup says, as a machine of the group brings it, under which sessions of before it does not know everything, having applied the group's log through anIndex (TesseraHome carryOut:): what that settles of fenced lineages is recorded (TesseraLineages settlementsAt:in:open:through:at:). Whatever has another form is passed over: it comes from another process, and mine has to go on."
	((TesseraRecords arePairs: someRuns first: #isInteger last: #isInteger) and: [ (TesseraTrustRecords isUnsigned: anIndex) and: [ incarnations includesKey: aHome ] ]) ifFalse: [ ^ self ].
	(lineages settlementsAt: aHome in: aGroup open: someRuns through: anIndex at: clock) do: [ :each | self record: each ]
]

{ #category : #restoring }
TesseraAuthority >> lineageOfSession: aSession [
	"The number of the lineage that issued aSession (§6.4.4: which proof a session needs); refused for an ID never issued."
	self checkAvailable.
	(aSession between: 1001 and: nextSession - 1) ifFalse: [ ^ TesseraAuthorityRefused new signal: 'no session ' , aSession printString ].
	^ lineages lineageOfSession: aSession
]

{ #category : #restoring }
TesseraAuthority >> lineages [
	"The lineages and backups I record (TesseraLineages)."
	^ lineages
]

{ #category : #journal }
TesseraAuthority >> applyLineage: aRecord [
	"A record of the lineages, 120 to 133, is theirs to apply; with 123 my own state passes from the lineage it fences to the one that takes its place."
	| guard |
	guard := self guardEndsAt.
	self observe: (aRecord at: 2).
	lineages apply: aRecord guardEndsAt: guard.
	aRecord first = 122 ifTrue: [ reservedAt := nextHome ].
	aRecord first = 123 ifTrue: [ self passTo: lineages current fencing: (aRecord at: 7) ]
]

{ #category : #journal }
TesseraAuthority >> passTo: aLineage fencing: aSession [
	"I serve aLineage from now on: every session up to aSession is closed; no lease, asked for or given, is left of the lineage before; and every home has a new allocation incarnation, so that what the old one did not use of its ranges stays spent."
	closedSessions := closedSessions union: (TesseraIdRuns from: 1001 to: aSession).
	openSessions := Dictionary new.
	openOrder := OrderedCollection new.
	waiting := OrderedCollection new.
	outstanding := nil.
	grants := Dictionary new.
	lastGrantReading := nil.
	incarnations keys do: [ :home | incarnations at: home put: (incarnations at: home) + 1 ].
	lineage := aLineage number.
	mechanisms := aLineage mechanisms.
	servingEpoch := aLineage epoch.
	groupNumber := aLineage groups first first.
	machines := aLineage groups first at: 2.
	leaseDuration := aLineage lease.
	credential := self openCredential.
	self forgetSigned
]

{ #category : #restoring }
TesseraAuthority >> checkSuccessor [
	"Refuse to fence my lineage while nobody could sign for the one reserved. Under TS-0 nothing is needed; an authority with keys needs an issuer that the trust root certified (TesseraIssuingAuthority)."
	^ self
]

{ #category : #restoring }
TesseraAuthority >> lineageBegan [
	"The fence is recorded, and I serve the lineage that takes the place of the fenced one: whatever I need to sign in it. Under TS-0, nothing."
	^ self
]

{ #category : #restoring }
TesseraAuthority >> standingOfLineages [
	"What an operator is told before and between the steps of a restoration: { my lineage. the one reserved, or nil. every lineage { number. serving epoch. fence or nil. whether its baseline is declared. whether its body is kept. its groups { number. machines. digest of the backup it starts from, or nil } each }. the usable backups, the newest at most that number (TesseraLineages usableBackups). how many there are. the empty places of my lineage, { group. machine } each. the homes that no usable backup holds. how many microseconds it takes until nothing of a fenced lineage can hold a lease. whether a fence for the reserved lineage would not be refused for a home created since the reservation. of each fenced lineage, ascending, { number. what is kept of its voters (TesseraLineages keptOf:). { group. the index after which its log began. what it began from, { lineage. group. digest }, or nil } each }. of each group of my lineage { number. what it began from, or nil. why no machine of it may begin yet, in words, or nil. the lineages from whose voters it could go on and of which one at least is kept, { number. whether they were read since } each. the index at which what it began from ends, or nil. the voters it could go on from of which nobody said what became of them, in words }. every home's number. the orders that homes were given (TesseraLineages orders), the newest 64, oldest first. how many there are. whether the deployment has declared that one person holds the rights to restore and to decide about what was lost. whether old data are kept while a backup needs them (oldDataKept) }."
	| usable held orders |
	self checkAvailable.
	usable := lineages usableBackups.
	orders := lineages orders.
	held := Set new.
	usable do: [ :each | held addAll: each last ].
	^ self readOnly: {
		lineage.
		lineages reserved.
		(lineages all collect: [ :each | {
			each number.
			each epoch.
			each fence.
			each isDeclared.
			each hasBody.
			(each groups collect: [ :group | { group first. (group at: 2) asArray. (group at: 3) ifNotNil: [ :origin | origin at: 3 ] } ]) asArray } ]) asArray.
		(usable copyFrom: 1 to: (usable size min: 64)) asArray.
		usable size.
		(lineages emptyPlacesAt: clock) asArray.
		(incarnations keys reject: [ :each | held includes: each ]) asArray sorted: [ :a :b | a <= b ].
		0 max: lineages activationAt - clock.
		lineages reserved notNil and: [ self reservationIsCurrent ].
		(lineages fenced collect: [ :each | { each number. lineages keptOf: each number. (each groups collect: [ :group | { group first. lineages beginningOf: group. group at: 3 } ]) asArray } ]) asArray.
		(lineages current groups collect: [ :each | { each first. each at: 3. ((each at: 3) isNil or: [ lineages current isDeclared ]) ifTrue: [ nil ] ifFalse: [ (lineages obstacleFor: each first) ifNotNil: [ :why | why utf8Encoded ] ]. (each at: 3) isNil ifTrue: [ #() ] ifFalse: [ lineages keptSourcesOf: each first ]. (each at: 3) isNil ifTrue: [ nil ] ifFalse: [ (lineages stateOf: (each at: 3)) at: 3 ]. (each at: 3) isNil ifTrue: [ #() ] ifFalse: [ (lineages unsaidOf: each first) collect: [ :words | words utf8Encoded ] ] } ]) asArray.
		self homeNumbers.
		orders copyFrom: 1 + (0 max: orders size - 64) to: orders size.
		orders size.
		oneHolder ifNil: [ false ].
		lineages retention == #whileABackupNeedsThem.
		(lineages needs collect: [ :each | { each first. each at: 2. (each at: 3) ifNotNil: [ :why | why utf8Encoded ]. each last } ]) asArray.
		((usable copyFrom: 1 to: (usable size min: 64)) collect: [ :each | lineages lostTo: each ]) asArray }
]

{ #category : #private }
TesseraAuthority >> readOnly: aStructure [
	"aStructure read-only at every level, as an answer has to be to leave an actor."
	^ aStructure isArray ifTrue: [ (aStructure collect: [ :each | self readOnly: each ]) asArray asReadOnlyCopy ] ifFalse: [ aStructure ]
]

{ #category : #restoring }
TesseraAuthority >> reservationIsCurrent [
	"Whether no home was created since the last reservation, whose answer named the homes that would be lost."
	^ nextHome <= reservedAt
]
