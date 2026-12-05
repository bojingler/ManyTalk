"TesseraAuthority, the Phase 0 identity authority as an actor, against TESSERA §1.1.1 and §6.4.1; each test spawns its own authority and asks it through requests."
Class {
	#name : #TesseraAuthorityTest,
	#superclass : #TestCase,
	#category : 'Tessera-Authority-Tests'
}

{ #category : #fixtures }
TesseraAuthorityTest >> ask: anAuthority to: aSelector with: someArguments [
	^ (anAuthority request: aSelector withArguments: someArguments) observation value
]

{ #category : #fixtures }
TesseraAuthorityTest >> newAuthority [
	^ (Actor spawn: TesseraAuthority with: (ActorSpec build: [ :spec | spec name: 'tessera authority'; arguments: 'deployment-1' utf8Encoded ])) reference
]

{ #category : #tests }
TesseraAuthorityTest >> testAnAbandonedIncarnationReservesNoMore [
	| authority home first next |
	authority := self newAuthority.
	home := self ask: authority to: #createHome with: #().
	first := self ask: authority to: #reserveOidsFor:incarnation: with: { home. 1 }.
	self assert: (self ask: authority to: #abandonIncarnationOf: with: { home }) equals: 2.
	self should: [ self ask: authority to: #reserveOidsFor:incarnation: with: { home. 1 } ] raise: TesseraAuthorityRefused.
	next := self ask: authority to: #reserveOidsFor:incarnation: with: { home. 2 }.
	self assert: next first > first last description: 'the abandoned range stays burned'
]

{ #category : #tests }
TesseraAuthorityTest >> testAnOidNamesItsHomeOnlyWhenReserved [
	| authority home |
	authority := self newAuthority.
	home := self ask: authority to: #createHome with: #().
	self assert: (self ask: authority to: #homeOfOid: with: { TesseraOids oidOfHome: home serial: 5 }) isNil description: 'nothing reserved yet'.
	self ask: authority to: #reserveOidsFor:incarnation: with: { home. 1 }.
	self assert: (self ask: authority to: #homeOfOid: with: { TesseraOids oidOfHome: home serial: 5 }) equals: home.
	self assert: (self ask: authority to: #homeOfOid: with: { TesseraOids oidOfHome: home serial: 1048577 }) isNil.
	self assert: (self ask: authority to: #homeOfOid: with: { TesseraOids oidOfHome: home + 1 serial: 5 }) isNil
]

{ #category : #tests }
TesseraAuthorityTest >> testHomesAreNeverReused [
	| authority homes |
	authority := self newAuthority.
	homes := (1 to: 3) collect: [ :i | self ask: authority to: #createHome with: #() ].
	self assert: homes asArray equals: #(1 2 3)
]

{ #category : #tests }
TesseraAuthorityTest >> testReservationsAreMonotone [
	| authority home other first second effects foreign |
	authority := self newAuthority.
	home := self ask: authority to: #createHome with: #().
	other := self ask: authority to: #createHome with: #().
	first := self ask: authority to: #reserveOidsFor:incarnation: with: { home. 1 }.
	second := self ask: authority to: #reserveOidsFor:incarnation: with: { home. 1 }.
	effects := self ask: authority to: #reserveEffectIdsFor:incarnation: with: { home. 1 }.
	foreign := self ask: authority to: #reserveOidsFor:incarnation: with: { other. 1 }.
	self assert: first equals: #(1 1048576).
	self assert: second first = (first last + 1) description: 'the next range follows, never overlapping'.
	self assert: effects = #(1 65536) description: 'effect IDs are a series of their own'.
	self assert: foreign = #(1 1048576) description: 'another home''s serials are its own'.
	self assert: (self ask: authority to: #reservationCount with: #()) equals: 4
]

{ #category : #tests }
TesseraAuthorityTest >> testSessionsAreIssuedAndClosedByTheirCaller [
	| authority suite signer floor issued session closed |
	authority := self newAuthority.
	suite := TesseraOpenSuite open.
	signer := TesseraCredential fromSigned: (self ask: authority to: #credentialBytes with: #()).
	floor := TesseraFloor fromSigned: (self ask: authority to: #floorBytes with: #()).
	issued := TesseraStatement fromSigned: (self ask: authority to: #issueSessionTo: with: { 'caller-A' utf8Encoded }).
	self assert: issued statementType equals: 1.
	session := issued body first.
	self assert: (issued body at: 2) equals: 'caller-A' utf8Encoded.
	self assert: (issued verifiedWith: suite signer: signer floor: floor roleKind: 2) position equals: session.
	self should: [ self ask: authority to: #closeSession:requestedBy: with: { session. 'caller-B' utf8Encoded } ] raise: TesseraAuthorityRefused.
	self assert: (self ask: authority to: #stateOfSession: with: { session }) equals: #open.
	closed := TesseraStatement fromSigned: (self ask: authority to: #closeSession:requestedBy: with: { session. 'caller-A' utf8Encoded }).
	self assert: closed statementType equals: 2.
	self assert: (self ask: authority to: #stateOfSession: with: { session }) equals: #closed
]

{ #category : #tests }
TesseraAuthorityTest >> testSessionsCloseWhenTheirLifetimeEndsOnTheAuthoritysClock [
	"§1.5 'Session lifetime': every session is issued with T_session (Appendix A: 7 days; scaled here to 60 s, no less) measured on the authority's own clock from its issuance; the authority closes it when that lifetime ends and not before, and certifies the closure (type 2) — which it refuses while the session is open —; a clock reading earlier than one already read changes nothing."
	| authority first second none expired again |
	authority := self newAuthority.
	self should: [ self ask: authority to: #sessionLifetime: with: { 59999999 } ] raise: TesseraAuthorityRefused.
	self ask: authority to: #sessionLifetime: with: { 60000000 }.
	self ask: authority to: #closeExpiredAt: with: { 1000000 }.
	first := (TesseraStatement fromSigned: (self ask: authority to: #issueSessionTo: with: { 'caller-A' utf8Encoded })) body first.
	self ask: authority to: #closeExpiredAt: with: { 31000000 }.
	second := (TesseraStatement fromSigned: (self ask: authority to: #issueSessionTo: with: { 'caller-B' utf8Encoded })) body first.
	self should: [ self ask: authority to: #certificationOf: with: { first } ] raise: TesseraAuthorityRefused.
	none := self ask: authority to: #closeExpiredAt: with: { 60999999 }.
	self assert: none isEmpty.
	expired := self ask: authority to: #closeExpiredAt: with: { 61000000 }.
	self assert: (expired collect: [ :each | (TesseraStatement fromSigned: each) body first ]) asArray equals: { first }.
	self assert: (TesseraStatement fromSigned: expired first) statementType equals: 2.
	self assert: (self ask: authority to: #stateOfSession: with: { first }) equals: #closed.
	self assert: (self ask: authority to: #stateOfSession: with: { second }) equals: #open.
	self assert: (self ask: authority to: #certificationOf: with: { first }) equals: expired first.
	again := self ask: authority to: #closeExpiredAt: with: { 50000000 }.
	self assert: again isEmpty.
	self assert: (self ask: authority to: #closeExpiredAt: with: { 91000000 }) size equals: 1
]

{ #category : #fixtures }
TesseraAuthorityTest >> memoryStore [
	"A store for an authority's journal, which a test keeps across the authority's crash as a world keeps a voter's."
	^ TesseraMemoryStore node: 0 quota: 1000000
]

{ #category : #fixtures }
TesseraAuthorityTest >> authorityOn: aStore incarnation: anIncarnation machines: aCount [
	"A plain authority (no actor) of deployment-1 whose group has aCount voters, started on its journal in aStore, written by anIncarnation."
	^ TesseraAuthority new
		setDeployment: 'deployment-1' utf8Encoded
		machines: ((1 to: aCount) collect: [ :each | self machine: each ]) asArray
		lease: TesseraProfile leaseDurationMicros
		journal: (TesseraAuthorityJournal on: aStore incarnation: anIncarnation)
]

{ #category : #fixtures }
TesseraAuthorityTest >> machine: anIndex [
	^ ('node-' , anIndex printString) utf8Encoded
]

{ #category : #fixtures }
TesseraAuthorityTest >> request: aMachineIndex id: aByte [
	"A lease request of node-aMachineIndex in group 1, its 16-byte request ID ending in aByte."
	^ { self machine: aMachineIndex. 1. self requestId: aByte }
]

{ #category : #fixtures }
TesseraAuthorityTest >> requestId: aByte [
	^ ByteArray withAll: ((1 to: 16) collect: [ :i | i = 16 ifTrue: [ aByte ] ifFalse: [ 0 ] ])
]

{ #category : #fixtures }
TesseraAuthorityTest >> grantedOf: anAuthority at: aReading [
	"The last bytes of the request IDs anAuthority's next transition grants, proposed and committed at aReading."
	^ ((anAuthority commitGrants: (anAuthority proposeGrantsAt: aReading) at: aReading) collect: [ :each | (each at: 2) last ]) asArray
]

{ #category : #tests }
TesseraAuthorityTest >> testATransitionGrantsAtMostThreeOnePerScope [
	"§6.4.3 L1687, L1689; Appendix A: at most 3 grants in one transition; §7.6 L2691: a second request for a scope waits for the next transition."
	| authority |
	authority := self authorityOn: self memoryStore incarnation: 1 machines: 5.
	#(#(1 1) #(2 2) #(1 3) #(3 4) #(4 5)) do: [ :each | self assert: (authority requestLease: (self request: each first id: each last) at: 0) equals: #waiting ].
	self assert: (self grantedOf: authority at: 10) equals: #(1 2 4).
	self assert: (self grantedOf: authority at: 20) equals: #(3 5).
	self assert: authority waitingCount equals: 0.
	self assert: (authority proposeGrantsAt: 30) isNil
]

{ #category : #tests }
TesseraAuthorityTest >> testARequestDuringAnOutstandingTransitionWaitsForTheNext [
	"§6.4.3 L1689, L1703; §7.6 L2690: the grants of a transition are fixed when it is proposed; a request arriving meanwhile, and a repeat of a waiting one, wait in one queue in arrival order."
	| authority token granted |
	authority := self authorityOn: self memoryStore incarnation: 1 machines: 3.
	authority requestLease: (self request: 1 id: 1) at: 0.
	token := authority proposeGrantsAt: 10.
	authority requestLease: (self request: 2 id: 2) at: 11.
	authority requestLease: (self request: 3 id: 3) at: 11.
	authority requestLease: (self request: 2 id: 2) at: 12.
	self assert: (authority proposeGrantsAt: 12) isNil description: 'one transition outstanding at a time'.
	granted := authority commitGrants: token at: 13.
	self assert: (granted collect: [ :each | (each at: 2) last ]) asArray equals: #(1).
	self assert: authority waitingCount equals: 2.
	self assert: (self grantedOf: authority at: 14) equals: #(2 3)
]

{ #category : #tests }
TesseraAuthorityTest >> testACrashBetweenProposalAndCommitGivesNothingOut [
	"§7.6 L2690: a transition's grants are given whole or not at all; a crash between its proposal and its commit records nothing and gives nothing, and the voter asks again."
	| store authority token again |
	store := self memoryStore.
	authority := self authorityOn: store incarnation: 1 machines: 3.
	authority requestLease: (self request: 1 id: 1) at: 0.
	token := authority proposeGrantsAt: 10.
	authority journal detach.
	again := self authorityOn: store incarnation: 2 machines: 3.
	self assert: again journal size = 1 description: 'the genesis alone'.
	self assert: again lastGrantReading isNil.
	self should: [ again commitGrants: token at: 20 ] raise: TesseraAuthorityRefused.
	self assert: again waitingCount equals: 0.
	self assert: (again requestLease: (self request: 1 id: 1) at: 30) equals: #waiting.
	self assert: (self grantedOf: again at: 40) equals: #(1)
]

{ #category : #tests }
TesseraAuthorityTest >> testARepeatIsAnsweredWithTheRecordedGrantUntilTheGuardEnds [
	"§6.4.3 L1690: a request already granted is answered with the recorded grant, whose duration the holder measures from its first sending; the TESSERA session's decision on 4f's Q1: a repeat after Δ_guard on the authority's clock is refused, since request IDs are unique for a holder's life."
	| authority statement |
	authority := self authorityOn: self memoryStore incarnation: 1 machines: 3.
	authority requestLease: (self request: 1 id: 1) at: 0.
	statement := (authority commitGrants: (authority proposeGrantsAt: 1000) at: 1000) first at: 3.
	self assert: (authority requestLease: (self request: 1 id: 1) at: 2000) equals: statement.
	self assert: (authority requestLease: (self request: 1 id: 1) at: 1000 + authority leaseGuard) equals: statement.
	self should: [ authority requestLease: (self request: 1 id: 1) at: 1001 + authority leaseGuard ] raise: TesseraAuthorityRefused.
	self should: [ authority requestLease: (self request: 2 id: 1) at: 1001 + authority leaseGuard ] raise: TesseraAuthorityRefused.
	self assert: authority waitingCount equals: 0
]

{ #category : #tests }
TesseraAuthorityTest >> testALeaseIsAStatementOfTypeThirteenForOneHolder [
	"Edition 16 R9.3, type 13 (TS-STMT-04's shape): subject [null, null, group], fence [7, servingEpoch], body [holder, request, duration in milliseconds], signed by the authority as role 2; one statement per holder, never a batch (L1993)."
	| authority granted statement |
	authority := self authorityOn: self memoryStore incarnation: 1 machines: 3.
	authority requestLease: (self request: 1 id: 7) at: 0.
	authority requestLease: (self request: 2 id: 8) at: 0.
	granted := authority commitGrants: (authority proposeGrantsAt: 5) at: 5.
	self assert: granted size equals: 2.
	statement := TesseraStatement fromSigned: (granted first at: 3).
	self assert: (granted first at: 1) equals: (self machine: 1).
	self assert: (statement record at: 5) equals: 13.
	self assert: statement subject equals: { nil. nil. 1 }.
	self assert: statement fence equals: { 7. 1 }.
	self assert: statement body equals: { self machine: 1. self requestId: 7. 3600000 }.
	self assert: ((TesseraStatement fromSigned: (granted last at: 3)) body at: 1) equals: (self machine: 2).
	self
		shouldnt: [ statement verifiedWith: TesseraOpenSuite open signer: (TesseraCredential fromSigned: authority credentialBytes) floor: (TesseraFloor fromSigned: authority floorBytes) roleKind: 2 ]
		raise: TesseraTrustRefused
]

{ #category : #tests }
TesseraAuthorityTest >> testLeaseRequestsAreRefusedOutsideTheGroup [
	"§6.4.3 L1687: a lease names one group of the lineage and its holder a voter of it (the port believes the claimed machine ID until TM7, 4f's Q8); R9.3: the request ID is 16 bytes; Appendix A, Restore fencing: the lineage records mechanisms 2 and 3 (L2533)."
	| authority |
	authority := self authorityOn: self memoryStore incarnation: 1 machines: 3.
	self should: [ authority requestLease: (self request: 4 id: 1) at: 0 ] raise: TesseraAuthorityRefused.
	self should: [ authority requestLease: { self machine: 1. 2. self requestId: 1 } at: 0 ] raise: TesseraAuthorityRefused.
	self should: [ authority requestLease: { self machine: 1. 1. ByteArray new: 15 } at: 0 ] raise: TesseraAuthorityRefused.
	self assert: authority waitingCount equals: 0.
	self assert: (authority lineageMechanisms: 1) equals: #(2 3).
	self should: [ authority lineageMechanisms: 2 ] raise: TesseraAuthorityRefused
]

{ #category : #tests }
TesseraAuthorityTest >> testAReplayRestoresEveryAct [
	"§7.2 L2365; L1553, L3304: every act is recorded before it is answered, so an authority restarted on its journal knows its homes, incarnations, ranges, sessions and their closures, a scaled T_session, its grants and its clock, and goes on from them; its genesis's voters and lease hold, whatever the restart passes."
	| store authority home oids alice bob again |
	store := self memoryStore.
	authority := self authorityOn: store incarnation: 1 machines: 3.
	home := authority createHome.
	authority abandonIncarnationOf: home.
	oids := authority reserveOidsFor: home incarnation: 2.
	authority reserveEffectIdsFor: home incarnation: 2.
	alice := (TesseraStatement fromSigned: (authority issueSessionTo: 'alice' utf8Encoded)) body first.
	authority closeExpiredAt: 1000000.
	bob := (TesseraStatement fromSigned: (authority issueSessionTo: 'bob' utf8Encoded)) body first.
	authority closeSession: alice requestedBy: 'alice' utf8Encoded.
	authority sessionLifetime: 60000000.
	authority requestLease: (self request: 1 id: 1) at: 5000000.
	authority commitGrants: (authority proposeGrantsAt: 6000000) at: 6000000.
	authority journal detach.
	again := self authorityOn: store incarnation: 2 machines: 0.
	self assert: (again incarnationOf: home) equals: 2.
	self assert: again reservationCount equals: 2.
	self assert: (again reserveOidsFor: home incarnation: 2) first equals: oids last + 1.
	self assert: (again stateOfSession: alice) equals: #closed.
	self assert: (again stateOfSession: bob) equals: #open.
	self assert: again clock equals: 6000000.
	self assert: again lastGrantReading equals: 6000000.
	self assert: ((again requestLease: (self request: 1 id: 1) at: 7000000) = #waiting) not description: 'the grant survives: its repeat is answered with the statement'.
	self should: [ again requestLease: (self request: 4 id: 2) at: 7000000 ] raise: TesseraAuthorityRefused.
	self assert: (again closeExpiredAt: 61000000) size = 1 description: 'bob''s T_session was scaled to 60 seconds'.
	self assert: again createHome equals: home + 1.
	self assert: (TesseraStatement fromSigned: (again issueSessionTo: 'carol' utf8Encoded)) body first equals: bob + 1
]

{ #category : #tests }
TesseraAuthorityTest >> testTheClockIsRecordedOnceAMinuteAndSurvivesARestart [
	"4f's Q7: the authority's clock is a durable lower bound: a reading a minute past the last recorded one is recorded (ACLK), so that a restart loses at most a minute; time stands still while it is down."
	| store authority again |
	store := self memoryStore.
	authority := self authorityOn: store incarnation: 1 machines: 3.
	authority closeExpiredAt: 30000000.
	self assert: authority journal size equals: 1.
	authority closeExpiredAt: 61000000.
	self assert: authority journal size equals: 2.
	authority closeExpiredAt: 90000000.
	self assert: authority journal size equals: 2.
	self assert: authority clock equals: 90000000.
	authority journal detach.
	again := self authorityOn: store incarnation: 2 machines: 3.
	self assert: again clock equals: 61000000.
	again closeExpiredAt: 50000000.
	self assert: again clock = 61000000 description: 'an earlier reading is ignored'
]

{ #category : #tests }
TesseraAuthorityTest >> testAJournalOfAnotherDeploymentIsRefused [
	"Item 7, L1570: the genesis fixes the deployment; an authority started for another on that journal refuses to start."
	| store authority |
	store := self memoryStore.
	authority := self authorityOn: store incarnation: 1 machines: 3.
	authority journal detach.
	self
		should: [ TesseraAuthority new setDeployment: 'deployment-2' utf8Encoded machines: #() lease: TesseraProfile leaseDurationMicros journal: (TesseraAuthorityJournal on: store incarnation: 2) ]
		raise: TesseraAuthorityRefused
]

{ #category : #tests }
TesseraAuthorityTest >> testAFileJournalCutsATornLastRecord [
	"L1555, §7.3: the journal in files (TesseraFileStore under the prefix authority) syncs each record before the act is answered; a crash during an append leaves a torn last record, which opening cuts, and the authority goes on from the records before it."
	| disk authority path again |
	disk := TesseraMemoryDisk empty.
	authority := TesseraAuthority new
		setDeployment: 'deployment-1' utf8Encoded
		machines: TesseraAuthority defaultMachines
		lease: TesseraProfile leaseDurationMicros
		journal: (TesseraAuthorityJournal on: (TesseraFileStore node: 0 disk: disk prefix: 'authority' segmentBytes: 1048576 quota: 1000000) incarnation: 1).
	self assert: authority createHome equals: 1.
	self assert: authority createHome equals: 2.
	path := authority journal store segmentPaths last.
	self assert: (path beginsWith: 'authority/').
	disk cut: path by: 5.
	again := TesseraAuthority new
		setDeployment: 'deployment-1' utf8Encoded
		machines: #()
		lease: TesseraProfile leaseDurationMicros
		journal: (TesseraAuthorityJournal on: (TesseraFileStore node: 0 disk: disk prefix: 'authority' segmentBytes: 1048576 quota: 1000000) incarnation: 1).
	self assert: again journal size = 2 description: 'the genesis and the first home'.
	self assert: again createHome equals: 2.
	self assert: (again incarnationOf: 1) equals: 1
]

{ #category : #tests }
TesseraAuthorityTest >> testTheLeaseValuesOfAppendixA [
	"Appendix A, Leases (mechanism 3): 60-minute leases, a margin M of 30 minutes, ε = 0.01 and Δ_guard 62 minutes, above §6.4.3's LeaseDuration × (1 + ε) / (1 - ε); H = 3; at most 3 grants a transition. A scaled lease (T39) waits the least whole microsecond above the bound and asks again at half its duration."
	| duration |
	duration := TesseraProfile leaseDurationMicros.
	self assert: duration equals: 60 * 60 * 1000000.
	self assert: TesseraProfile leaseMarginMicros equals: 30 * 60 * 1000000.
	self assert: TesseraProfile leaseEpsilon equals: 1 / 100.
	self assert: (TesseraProfile leaseGuardMicrosFor: duration) equals: 62 * 60 * 1000000.
	self assert: (TesseraProfile leaseGuardMicrosFor: duration) > (duration * 101 / 99).
	self assert: (TesseraProfile leaseGuardMicrosFor: 60000000) equals: 61212122.
	self assert: (TesseraProfile leaseGuardMicrosFor: 60000000) > (60000000 * 101 / 99).
	self assert: (TesseraProfile leaseGuardMicrosFor: 60000000) - 1 <= (60000000 * 101 / 99).
	self assert: (TesseraProfile leaseMarginMicrosFor: 60000000) equals: 30000000.
	self assert: TesseraProfile leasesPerGroup equals: 3.
	self assert: TesseraProfile grantsPerTransition equals: 3
]

{ #category : #tests }
TesseraAuthorityTest >> testAStoppedAuthorityRefusesEveryActAndARestartReplays [
	"TM4's slice 4f3; §7.2 L2365, L2371, §7.6 L2690: an authority stopped in place refuses every act (TesseraAuthorityUnavailable) and records nothing; restarted, it replays its journal under the writer's next incarnation and knows what it recorded, has forgotten what waited and what was outstanding, refuses a commit of a transition proposed before the crash, and never gives a token twice."
	| store authority home oids oid alice statement token size |
	store := self memoryStore.
	authority := self authorityOn: store incarnation: 1 machines: 3.
	home := authority createHome.
	oids := authority reserveOidsFor: home incarnation: 1.
	oid := TesseraOids oidOfHome: home serial: oids first.
	alice := (TesseraStatement fromSigned: (authority issueSessionTo: 'alice' utf8Encoded)) body first.
	authority requestLease: (self request: 1 id: 1) at: 1000.
	statement := (authority commitGrants: (authority proposeGrantsAt: 1000) at: 1000) first at: 3.
	authority requestLease: (self request: 2 id: 2) at: 2000.
	token := authority proposeGrantsAt: 2000.
	authority requestLease: (self request: 3 id: 3) at: 2000.
	size := authority journal size.
	authority crash.
	self assert: authority isStopped.
	{ [ authority createHome ]. [ authority incarnationOf: home ]. [ authority abandonIncarnationOf: home ]. [ authority reserveOidsFor: home incarnation: 1 ]. [ authority homeOfOid: oid ]. [ authority issueSessionTo: 'bob' utf8Encoded ]. [ authority closeSession: alice requestedBy: 'alice' utf8Encoded ]. [ authority stateOfSession: alice ]. [ authority certificationOf: alice ]. [ authority closeExpiredAt: 3000 ]. [ authority sessionLifetime: 60000000 ]. [ authority requestLease: (self request: 1 id: 4) at: 3000 ]. [ authority proposeGrantsAt: 3000 ]. [ authority commitGrants: token at: 3000 ] }
		do: [ :each | self should: each raise: TesseraAuthorityUnavailable ].
	self assert: authority journal size equals: size.
	authority restart.
	self deny: authority isStopped.
	self assert: authority journal incarnation equals: 2.
	self assert: authority journal size equals: size.
	self assert: (authority incarnationOf: home) equals: 1.
	self assert: (authority homeOfOid: oid) equals: home.
	self assert: (authority stateOfSession: alice) equals: #open.
	self assert: (authority requestLease: (self request: 1 id: 1) at: 3000) = statement description: 'the grant is answered with its recorded statement (L1690)'.
	self assert: authority waitingCount equals: 0.
	self should: [ authority commitGrants: token at: 3000 ] raise: TesseraAuthorityRefused.
	self assert: (authority requestLease: (self request: 2 id: 2) at: 3000) equals: #waiting.
	self deny: (authority proposeGrantsAt: 3000) = token description: 'a token is never given twice'.
	authority crash.
	authority restart.
	self assert: authority journal incarnation equals: 3
]

{ #category : #tests }
TesseraAuthorityTest >> testLeaseFactsAreTheGenesis [
	"TM4's slice 4f3: what a simulated world asks of the authority to hold its leases is its genesis's — group 1, serving epoch 1, its voters, the lease and Δ_guard — and a restart changes none of it."
	| authority facts again |
	authority := self authorityOn: self memoryStore incarnation: 1 machines: 3.
	facts := authority leaseFacts.
	self assert: facts first equals: 1.
	self assert: (facts at: 2) equals: 1.
	self assert: (facts at: 3) asArray equals: ((1 to: 3) collect: [ :each | self machine: each ]) asArray.
	self assert: (facts at: 4) equals: TesseraProfile leaseDurationMicros.
	self assert: (facts at: 5) equals: authority leaseGuard.
	authority crash; restart.
	again := authority leaseFacts.
	1 to: 5 do: [ :i | self assert: ((again at: i) = (facts at: i) or: [ (again at: i) asArray = (facts at: i) asArray ]) description: 'fact ' , i printString , ' survives the restart' ]
]

{ #category : #tests }
TesseraAuthorityTest >> testAStoppedAuthorityActorRefusesAndServesAgainAfterItsRestart [
	"TM4's slice 4f3: stopped and restarted in place through requests, the authority actor stays the same reference; while down, its refusal reaches the asker as TesseraAuthorityUnavailable, and after its restart it goes on from its journal."
	| authority home |
	authority := self newAuthority.
	home := self ask: authority to: #createHome with: #().
	self ask: authority to: #crash with: #().
	self should: [ self ask: authority to: #createHome with: #() ] raise: TesseraAuthorityUnavailable.
	self ask: authority to: #restart with: #().
	self assert: (self ask: authority to: #createHome with: #()) equals: home + 1
]

{ #category : #tests }
TesseraAuthorityTest >> testTheDeploymentsHomeIsMadeOnceAcrossAPartialGenesis [
	"TM4's slice 4f4: an authority process makes the deployment's home and its first reservations at its first start (ensureGenesisHome), each only while it is missing; one killed between them completes them when it starts again over the same journal, and never makes a second home or reservation. factsOfHome: answers what every node builds its home's configuration from, and is refused for a home without its reservations."
	| disk var authority |
	disk := TesseraMemoryDisk empty.
	authority := self authorityOnDisk: disk.
	self assert: authority createHome equals: 1.
	authority reserveOidsFor: 1 incarnation: 1.
	authority := self authorityOnDisk: disk.
	self assert: (authority rangesOf: 1) last isNil description: 'the process was killed before the effect IDs were reserved'.
	self assert: authority ensureGenesisHome equals: 1.
	self assert: authority reservationCount equals: 2.
	self assert: (authority rangesOf: 1) first equals: { 1. TesseraProfile oidReservation }.
	self assert: (authority rangesOf: 1) last equals: { 1. TesseraProfile effectIdReservation }.
	authority := self authorityOnDisk: disk.
	authority ensureGenesisHome.
	self assert: authority reservationCount equals: 2.
	self assert: ((authority factsOfHome: 1) at: 4) equals: { 1. TesseraProfile oidReservation }.
	self assert: ((authority factsOfHome: 1) at: 11) equals: 4000.
	self assert: authority createHome equals: 2.
	self should: [ authority factsOfHome: 2 ] raise: TesseraAuthorityRefused
]

{ #category : #helpers }
TesseraAuthorityTest >> authorityOnDisk: aDisk [
	"An authority whose journal is in files under aDisk's directory authority, as a process's is (a new store each time, as a restarted process opens it), voters node-1 to node-3, leases of 4 s."
	^ TesseraAuthority new
		setDeployment: 'deployment-1' utf8Encoded
		machines: (TesseraAuthority machinesOf: 3)
		lease: 4000000
		journal: (TesseraAuthorityJournal on: (TesseraFileStore node: 0 disk: aDisk prefix: 'authority' segmentBytes: 1048576 quota: 1000000) incarnation: 1)
]

{ #category : #tests }
TesseraAuthorityTest >> testFurtherRangesAreKeyedByTheirNumber [
	"TM4's slice 4f5 (§1.1.1; 4f's Q12): a home's ranges of a kind are numbered in the order they were reserved, its first the one its configuration holds; asking for the next reserves it, asking again for one that exists answers the recorded range — a lost answer, or a second leader asking for the same range, reserves nothing more —, a number past the next is refused, and so is an incarnation that is not the current one. A gate run's range sizes are recorded and replayed."
	| authority home first second |
	authority := TesseraAuthority new setDeployment: 'deployment-1' utf8Encoded.
	authority rangeSizes: #(100 10).
	home := authority createHome.
	first := authority reserveOidsFor: home incarnation: 1.
	self assert: first equals: #(1 100).
	self assert: (authority range: 1 of: #oids for: home incarnation: 1) equals: first.
	second := authority range: 2 of: #oids for: home incarnation: 1.
	self assert: second equals: #(101 200).
	self assert: (authority range: 2 of: #oids for: home incarnation: 1) equals: second.
	self assert: authority reservationCount equals: 2.
	self should: [ authority range: 4 of: #oids for: home incarnation: 1 ] raise: TesseraAuthorityRefused.
	self assert: (authority range: 1 of: #effectIds for: home incarnation: 1) equals: #(1 10).
	self should: [ authority range: 1 of: #oids for: home incarnation: 2 ] raise: TesseraAuthorityRefused.
	authority crash.
	authority restart.
	self assert: (authority range: 2 of: #oids for: home incarnation: 1) equals: second.
	self assert: (authority range: 3 of: #oids for: home incarnation: 1) equals: #(201 300).
	self assert: (authority homeOfOid: (TesseraOids oidOfHome: home serial: 250)) equals: home
]

{ #category : #tests }
TesseraAuthorityTest >> testTheDeploymentsHomesAreMadeOnceAndTravelInItsFacts [
	"TM5's slice 5i1: an authority process of a deployment of two homes makes both and their first reservations at its first start (ensureGenesisHomes:), each only while it is missing, across a partial genesis; its facts are home 1's with a twelfth field naming home 2 and its first ranges (serials of home 2, which its OIDs name), which the wire carries (TesseraAuthorityWire factsBytes:, answerFrom:), while a deployment of one home answers the eleven fields alone."
	| disk var authority facts answer |
	disk := TesseraMemoryDisk empty.
	authority := self authorityOnDisk: disk.
	authority ensureGenesisHomes: 1.
	self assert: (authority deploymentFactsOf: 1) size equals: 11.
	self assert: authority createHome equals: 2.
	authority := self authorityOnDisk: disk.
	self assert: (authority ensureGenesisHomes: 2) equals: 2.
	self assert: authority reservationCount equals: 4.
	authority := self authorityOnDisk: disk.
	authority ensureGenesisHomes: 2.
	self assert: authority reservationCount equals: 4.
	facts := authority deploymentFactsOf: 1.
	self assert: 12 equals: facts size.
	self assert: { { 2. authority rangesOf: 2 } } equals: ((facts at: 12) collect: [ :each | { each first. { each at: 2. each at: 3 } } ]).
	answer := TesseraAuthorityWire answerFrom: (TesseraAuthorityWire factsBytes: facts).
	self assert: #facts equals: answer first.
	self assert: facts equals: answer last
]
