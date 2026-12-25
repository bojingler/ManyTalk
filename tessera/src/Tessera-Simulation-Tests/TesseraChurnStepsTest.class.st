"§7.3's steps 1 to 12 under leaders that do not stay (TESSERA L2521 to L2526 with L2537 to L2548; decision T66; TM6's slice 6n; the ground is TesseraChurnCase's): the retirement and session test run as one sequence on a simulated group of three while its leader is changed at intervals shorter than T_retire throughout (churnFor:, depose), with no leader for part of each change and each new leader's timer far above or below the last one's, one voter's timer fast by the rate bound and one slow; twice, with terms longer than the tick interval and with terms shorter than it. Session A (alice) is abandoned open and pins the horizon; B (bob) has sparse token gaps, a committed and a rejected token and a committed sale whose effect waits while the test journal is unavailable; sessions the home never sees and D lie between B and C, which has no completion. The steps are asserted as the suites assert them one by one (TesseraSessionCompactionTest, TesseraRetiredRangeTest, TesseraRetirementRecordsTest, TesseraCertificationTest, TesseraSessionLifetimeTest, TesseraDispatchCase's drain), and the dispositions conditionally, as step 12 states it: while the record that retired a session is kept, its tokens answer that record's disposition, and none once it is dropped. At the end, against the run's clock, which the home does not see: every retirement no sooner than T_retire of real time after the verified inclusion of the completion it retires, and every session's compaction, alone or in a range, no sooner than T_retire after the verified inclusion of the closure that first closed it (assertDelaysOfRealTime); every waiting tail sampled what §1.5 bounds (assertTails:). The test asks a replica only once its turn waits for no proposal (leaderHome, leaderContent, digests): a question to a turn that waits would wait behind it while no run goes on. A gate run apart from the suites, past a test's step budget (decision T64): gateRunUnderTermsLongerThanTheTickInterval and gateRunUnderTermsShorterThanTheTickInterval, run in the live image or headless (manytalk run --eval). The run found that a checkpoint's content carried each voter's own allocation cursors, so that under this churn no cut qualified (TesseraHome checkpointContent; TesseraLeadersThatDoNotStayTest's testACutQualifiesOnceEveryVoterHasLed). T_retire 60 seconds, ticks of 6.4 seconds, an inclusion lag bound of 12.8 seconds, a disposition period of 300 seconds and a bound of 64 units, certification every 120 seconds and past 3 sessions, T_session 4,000 seconds, an outbox quota of 1,000 bytes, as a gate run may scale them and must report them (Appendix A)."
Class {
	#name : #TesseraChurnStepsTest,
	#superclass : #TesseraChurnCase,
	#instVars : [ 'termLength', 'nextChange', 'changes' ],
	#category : 'Tessera-Simulation-Tests'
}

{ #category : #helpers }
TesseraChurnStepsTest >> assertToken: aToken of: aSession retiredAs: aDisposition record: aRecordBlock [
	"Step 12's form, at any step: a token of aSession answers SessionRetired with aDisposition while the record aRecordBlock answers is kept, and with no disposition once it is dropped (§1.5)."
	| answer |
	answer := self lookUpSale: aToken session: aSession attempt: 1.
	self assert: answer kind equals: #sessionRetired.
	aRecordBlock value isNil
		ifTrue: [ self assert: answer disposition isNil description: 'no disposition once its record is dropped' ]
		ifFalse: [ self assert: answer disposition equals: aDisposition ]
]

{ #category : #churn }
TesseraChurnStepsTest >> churnFor: someTicks [
	"Run the world for someTicks while the leader is changed whenever its term has lasted the length termLength gives for the term's number (depose: the leader cut off alone until the other two elect one, with no leader meanwhile). The identity authority's clock reads the world's time after every run (closeExpiredAt:, as TesseraSessionLifetimeTest's authorityClock reads it), so that it closes each session whose T_session has ended on its clock (§1.5 'Session lifetime'); the home learns of it only by asking for certification."
	| end |
	end := self now + someTicks.
	[ self now < end ] whileTrue: [
		self runFor: ((nextChange min: end) - self now max: 1).
		(authority request: #closeExpiredAt: with: self now * 1000) observation value.
		self now >= nextChange ifTrue: [
			self depose.
			changes := changes + 1.
			nextChange := self now + (termLength value: changes) ] ]
]

{ #category : #churn }
TesseraChurnStepsTest >> churnUntil: aBlock within: someTicks description: aString [
	"Churn a second at a time until aBlock answers true, at most someTicks; answers the time it became true."
	| end |
	end := self now + someTicks.
	[ aBlock value ] whileFalse: [
		self assert: self now < end description: aString.
		self churnFor: 1000 ].
	^ self now
]

{ #category : #helpers }
TesseraChurnStepsTest >> closeAtTheAuthority: aSession [
	"aSession closed at the identity authority at its caller's request (§1.5)."
	^ (authority request: #closeSession:requestedBy: with: aSession session with: aSession caller) observation value
]

{ #category : #running }
TesseraChurnStepsTest >> configure: aConfiguration [
	"T_retire 60 seconds, ticks of 6.4 seconds under the rate bound 1.01, an inclusion lag bound of 12.8 seconds, a disposition period of 300 seconds and a bound of 64 units, certification every 120 seconds and past 3 sessions closed outside coverage, and the outbox dispatched under a quota of 1,000 bytes (Appendix A, scaled as a gate run may and must report)."
	^ ((((((aConfiguration withTicksOf: 6400000 rateBound: 101 / 100) withRetirementAfter: 60000000 inclusionLag: 12800000) withDispositionsFor: 300000000 bound: 64) withCertificationEvery: 120000000 count: 3) withDispatchMode: #nonProduction) withOutboxQuota: 1000)
]

{ #category : #helpers }
TesseraChurnStepsTest >> contentAt: aNode [
	"The applied state of aNode's replica, as its checkpoint's content (TesseraHome checkpointContent)."
	^ TesseraTce decode: ((self homeOf: aNode) request: #checkpointBytes) observation value
]

{ #category : #running }
TesseraChurnStepsTest >> electionTicks [
	"Long enough for a leader under the slower timing."
	^ 6000
]

{ #category : #helpers }
TesseraChurnStepsTest >> issue: aName [
	"A session the identity authority issues to aName's caller."
	^ TesseraSession issuedBy: authority to: aName utf8Encoded
]

{ #category : #helpers }
TesseraChurnStepsTest >> leader [
	"The voter that leads in the highest term (currentLeader): under churn a cut-off leader may still think it leads in an earlier one, and between terms none leads, when the world runs fifty milliseconds at a time until one does."
	| var looks |
	looks := 0.
	[ (self ask: #leaders) isEmpty ] whileTrue: [
		self assert: looks < 400 description: 'a leader'.
		self runFor: 50.
		looks := looks + 1 ].
	^ self currentLeader
]

{ #category : #helpers }
TesseraChurnStepsTest >> lookUpSale: aToken session: aSession attempt: anInteger [
	^ self lookUp: (self attempt: #sellOneFor: with: { aToken } token: aToken session: aSession attempt: anInteger) at: self leader
]

{ #category : #helpers }
TesseraChurnStepsTest >> recordRetiring: aSession [
	"The leader's kept record of the disposition that retired aSession alone (a SessionRetired marker's record, whose run is the session), or nil once it is dropped."
	^ (self retirement at: 3) detect: [ :each | (each at: 3) = aSession session ] ifNone: [ nil ]
]

{ #category : #helpers }
TesseraChurnStepsTest >> retirement [
	"The leader's retired ranges, markers and records of dispositions (TesseraHome retirementReport)."
	^ (self leaderHome request: #retirementReport) observation value
]

{ #category : #helpers }
TesseraChurnStepsTest >> sell: aToken session: aSession [
	^ self submit: (self attempt: #sellOneFor: with: { aToken } token: aToken session: aSession attempt: 1) at: self leader
]

{ #category : #running }
TesseraChurnStepsTest >> setUp [
	"The ground, and a test journal and an idempotent test recipient in the world (TesseraDispatchCase's)."
	super setUp.
	(world request: #useDispatch:seed: withArguments: { #idempotent. self seed } asReadOnlyCopy) observation value
]

{ #category : #running }
TesseraChurnStepsTest >> timing [
	"Elections after 0.5 to 1 second, heartbeats every 0.2 seconds, as TesseraLeadersThatDoNotStayTest's."
	^ #(500 1000 200 64)
]

{ #category : #terms }
TesseraChurnStepsTest >> assertDelaysOfRealTime [
	"§7.3 L2524 'Whether each record lived long enough', against the run's clock, which the home does not see, for a run of many keys and sessions: each key a retirement (RET, 74) names, by the digest of its KEY, was completed by the completion (64) that holds that key, and the retirement committed no sooner than T_retire of real time after the commit of the first inclusion record (INC, 73) whose cut covers that completion; each session a compaction retires — alone (SRT, 76) or in a retired range (SRR, 92), less the sessions an earlier compaction retired, whose markers the range absorbs — was first closed by its own closure (SCL, 75) or a range's (RSC, 78), whichever committed first, and the compaction committed no sooner than T_retire of real time after the commit of the first INC whose cut covers that closure (§1.5: from verified inclusion of the closure that first closed it). Answers { keys retired. sessions retired } measured."
	| log decoded commitOf includedAt delay keyIndex retired firstClosure var retirements var compactions |
	log := self ask: #log.
	decoded := (self ask: #committedLog) collect: [ :each | { each index. each type. [ TesseraTce decode: each payload ] on: Error do: [ :e | e return: #(0) ] } ].
	commitOf := [ :anIndex | (self commitTimeOf: anIndex after: 0 in: log) ifNil: [ self now ] ].
	includedAt := [ :anIndex | | inc |
		inc := decoded detect: [ :each | (each at: 3) first = 73 and: [ ((each at: 3) at: 3) >= anIndex ] ] ifNone: [ nil ].
		inc ifNil: [ nil ] ifNotNil: [ commitOf value: inc first ] ].
	delay := configuration retireAfter // 1000.
	keyIndex := Dictionary new.
	retired := Set new.
	firstClosure := [ :id | | closes |
		closes := decoded select: [ :each | | r |
			r := each at: 3.
			(r first = 75 and: [ (r at: 3) = id ]) or: [ r first = 78 and: [ id between: (r at: 3) and: (r at: 4) ] ] ].
		closes isEmpty ifTrue: [ nil ] ifFalse: [ closes first first ] ].
	retirements := 0.
	compactions := 0.
	decoded do: [ :each | | r |
		r := each at: 3.
		r first = 64 ifTrue: [ keyIndex at: (TesseraRecords digestOf: (r at: 2)) put: each first ].
		r first = 74 ifTrue: [
			(r at: 4) do: [ :pair | | completion included |
				completion := keyIndex at: pair first ifAbsent: [ nil ].
				self assert: completion notNil description: 'a retired key''s completion is in the log'.
				included := includedAt value: completion.
				self assert: included notNil description: 'a retired completion was included'.
				self assert: (commitOf value: each first) - included >= delay description: 'retired no sooner than T_retire of real time after its inclusion'.
				retirements := retirements + 1 ] ].
		(r first = 76 or: [ r first = 92 ]) ifTrue: [
			((r first = 76 ifTrue: [ { r at: 3 } ] ifFalse: [ ((r at: 3) to: (r at: 4)) asArray ]) reject: [ :id | retired includes: id ]) do: [ :id | | close included |
				close := firstClosure value: id.
				self assert: close notNil description: 'a retired session was closed'.
				included := includedAt value: close.
				self assert: included notNil description: 'a retired session''s closure was included'.
				self assert: (commitOf value: each first) - included >= delay description: 'compacted no sooner than T_retire of real time after the inclusion of its first closure'.
				retired add: id.
				compactions := compactions + 1 ] ] ].
	^ { retirements. compactions }
]

{ #category : #helpers }
TesseraChurnStepsTest >> recordOfRangeHolding: aSession [
	"The leader's kept record of a retired range's compaction whose run holds aSession, or nil."
	^ (self retirement at: 3) detect: [ :each | (each at: 3) isArray and: [ (each at: 3) anySatisfy: [ :sub | aSession session between: sub first and: sub last ] ] ] ifNone: [ nil ]
]

{ #category : #helpers }
TesseraChurnStepsTest >> retirementRecords [
	"The leader's session-retirement records (§1.5 L879; TesseraRetirementRecordsTest's): its closures not yet compacted, its markers, the runs of its retired ranges and of its certified coverage."
	| content |
	content := self leaderContent.
	^ (content at: 19) size + (content at: 26) size + (content at: 21) size + (content at: 28) size + (content at: 27) size
]

{ #category : #helpers }
TesseraChurnStepsTest >> highestRetired [
	"The upper end of the leader's highest retired range, 0 before any."
	| ranges |
	ranges := (self leaderContent) at: 28.
	^ ranges isEmpty ifTrue: [ 0 ] ifFalse: [ ranges last last ]
]

{ #category : #helpers }
TesseraChurnStepsTest >> outboxStates [
	"The states of the leader's outbox items, as its checkpoint holds them."
	^ ((self leaderContent) at: 13) collect: [ :each | (each at: 2) utf8Decoded ]
]

{ #category : #helpers }
TesseraChurnStepsTest >> assertNoTwoRunsOverlap [
	"Step 12 (L2548): the runs of the records the leader keeps, read from its state, are disjoint: a marker's record holds its session, a range's its runs."
	| runs |
	runs := OrderedCollection new.
	(self retirement at: 3) do: [ :each |
		(each at: 3) isArray
			ifTrue: [ runs addAll: (each at: 3) ]
			ifFalse: [ runs add: { each at: 3. each at: 3 } ] ].
	runs doWithIndex: [ :one :i |
		(runs copyFrom: i + 1 to: runs size) do: [ :other |
			self assert: ((one last < other first) or: [ other last < one first ]) description: 'no two runs of records overlap' ] ]
]

{ #category : #running }
TesseraChurnStepsTest >> sessionLifetime [
	"T_session at the identity authority, in microseconds: long enough that A outlasts steps 9 and 10 under either regime of terms, as step 9 requires (L2545)."
	^ 4000000000
]

{ #category : #steps }
TesseraChurnStepsTest >> stepsOneToFive: s [
	"Steps 1 to 5 (L2537 to L2541) under churn. A is alice, open and abandoned; B is bob: a replenishment b1 committed, a sale b2 committed whose effect is enqueued while the test journal is unavailable, a sale b4 rejected (no stock), b3 a gap; u1, D, u2 issued after B, never seen at the home, u1 and u2 closed at the authority, D left open; C issued last, with no completion. B and C are closed at the home by their callers 30 seconds after B's completions, so that the completions are included first and retire before B can be compacted. Keeps in s what later steps need."
	| a b c d u1 u2 sold effect content |
	a := alice.
	b := bob.
	self fault: #(#journal #unavailable).
	self assert: (self submit: (self attempt: #replenish: with: #(1) token: 'b1' session: b attempt: 1) at: self leader) isCommitted.
	sold := self sell: 'b2' session: b.
	self assert: sold isCommitted.
	effect := ((TesseraTce decode: sold receipt) last collect: [ :each | each last ]) asArray first.
	self assert: (self sell: 'b4' session: b) isRejected.
	u1 := self issue: 'u1'.
	d := self issue: 'd'.
	u2 := self issue: 'u2'.
	c := self issue: 'c'.
	self closeAtTheAuthority: u1.
	self closeAtTheAuthority: u2.
	self churnFor: 30000.
	self assert: (self close: b closeRequest at: self leader) kind equals: #closed.
	self assert: (self close: c closeRequest at: self leader) kind equals: #closed.
	s at: #closed put: self now.
	"Step 2"
	self assert: (self lookUpSale: 'b3' session: b attempt: 1) kind equals: #closedSession.
	self assert: (self lookUpSale: 'c1' session: c attempt: 1) kind equals: #closedSession.
	self assert: (self lookUpSale: 'b2' session: b attempt: 2) receipt equals: sold receipt.
	"Step 3: neither compacted before T_retire (and assertDelaysOfRealTime at the end, against the run's clock)."
	self churnFor: 20000.
	self assert: (self retirement at: 2) isEmpty description: 'no session compacted before T_retire'.
	"Step 4"
	self churnUntil: [ (self countOf: #retirement) >= 1 ] within: 600000 description: 'the completions retire'.
	self assert: (self retirement at: 2) isEmpty description: 'B is not compacted before its completions retire'.
	self assert: (self lookUpSale: 'b2' session: b attempt: 3) kind equals: #retiredRequest.
	self assert: (self lookUpSale: 'b2' session: b attempt: 4) disposition equals: #WasCommitted.
	self assert: (self lookUpSale: 'b4' session: b attempt: 2) disposition equals: #WasRejected.
	self assert: self outboxStates asArray = #('pending') asArray description: 'retirement while B''s item is Pending'.
	"Step 5"
	self churnUntil: [ (self retirement at: 2) = { b session. c session } ] within: 600000 description: 'B and C compacted to their markers'.
	#('b1' 'b2' 'b3' 'b4') do: [ :token | self assertToken: token of: b retiredAs: #HadAdmissions record: [ self recordRetiring: b ] ].
	self assertToken: 'c2' of: c retiredAs: #NoAdmissions record: [ self recordRetiring: c ].
	self assert: (self lookUpSale: 'a1' session: a attempt: 1) kind equals: #unrecorded.
	content := self leaderContent.
	self assert: (content at: 17) isEmpty description: 'the retired keys of B are reclaimed'.
	self assert: ((content at: 12) noneSatisfy: [ :each | each first = b session ]) description: 'no session record of B'.
	self assert: ((content at: 20) noneSatisfy: [ :each | each first = b session ]).
	self assert: self outboxStates asArray = #('pending') asArray description: 'compaction while B''s item is Pending'.
	s at: #a put: a; at: #b put: b; at: #c put: c; at: #d put: d; at: #u1 put: u1; at: #u2 put: u2; at: #effect put: effect.
	^ s
]

{ #category : #steps }
TesseraChurnStepsTest >> stepsSixAndSeven: s [
	"Steps 6 and 7 (L2542, L2543) under churn. B and C are closed at the authority as well; with A and D open, the authority refuses a range that holds either, and the home a statement that is no certification. The home asks for certification itself — at its interval, past its count, and as each new leader becomes ready (§1.5 L879) — and the runs on either side of D, [B, u1] and [u2, C], retire as two ranges that absorb B's and C's markers; B's and C's tokens keep the dispositions of their own records while those are kept, an unseen session's token answers NoAdmissions while its range's record is kept, and D's are unrecorded. Once D closes at the authority, after its delay the two ranges join."
	| a b c d u1 u2 |
	a := s at: #a. b := s at: #b. c := s at: #c. d := s at: #d. u1 := s at: #u1. u2 := s at: #u2.
	self closeAtTheAuthority: b.
	self closeAtTheAuthority: c.
	self should: [ (authority request: #certificationFrom:to: with: a session with: u1 session) observation value ] raise: Error.
	self should: [ (authority request: #certificationFrom:to: with: u1 session with: d session) observation value ] raise: Error.
	self assert: (self close: (TesseraSessionClose session: u1 session requester: nil statement: #[1 2 3]) at: self leader) kind equals: #notAdmitted.
	self churnUntil: [ (self retirement at: 1) = { { b session. u1 session }. { u2 session. c session } } ] within: 900000 description: 'the certified runs on either side of D retire as two ranges'.
	self assert: (self retirement at: 2) isEmpty description: 'the ranges absorb the markers'.
	self assertToken: 'b5' of: b retiredAs: #HadAdmissions record: [ self recordRetiring: b ].
	self assertToken: 'c3' of: c retiredAs: #NoAdmissions record: [ self recordRetiring: c ].
	self assertToken: 'u1' of: u1 retiredAs: #NoAdmissions record: [ self recordOfRangeHolding: u1 ].
	self assert: (self lookUpSale: 'd1' session: d attempt: 1) kind equals: #unrecorded.
	self assertNoTwoRunsOverlap.
	"Step 7"
	self closeAtTheAuthority: d.
	self churnUntil: [ (self retirement at: 1) = { { b session. c session } } ] within: 900000 description: 'the two ranges join once D has waited its delay'.
	self assertToken: 'd2' of: d retiredAs: #NoAdmissions record: [ self recordOfRangeHolding: d ].
	self assertToken: 'b6' of: b retiredAs: #HadAdmissions record: [ self recordRetiring: b ].
	self assertNoTwoRunsOverlap.
	s at: #joined put: self now.
	^ s
]

{ #category : #helpers }
TesseraChurnStepsTest >> recordFor: aSession [
	"The leader's kept record of the compaction that retired aSession: its marker's, or the range's whose run holds it (a range's run leaves out a marker it absorbs), or nil once it is dropped."
	^ (self recordRetiring: aSession) ifNil: [ self recordOfRangeHolding: aSession ]
]

{ #category : #steps }
TesseraChurnStepsTest >> stepsEightToTen: s [
	"Steps 8 to 10 (L2544 to L2546; step 7's further sessions with step 9) under churn. Step 8: the journal is restored, and B's item, whose key and session are retired, is registered from the outbox item alone, then dispatched, resolved, acknowledged and compacted. Step 9: an expanding run above A, which still pins the horizon: five rounds of four sessions, 30 seconds apart, each closed at the authority and at the home by its caller, the first and the last after a sale; the home asks for certification past its count and closes the certified runs; from the second round on, the upper end of the retired range advances at every round, and the session-retirement records do not grow with the sessions retired (§1.5 L879): from the second round to the last they grow by less than the upper end of the retired range advances. Their count at each round is reported and not held to a constant: L879 bounds them by a fixed number for each session closed within the last certification interval and delay, which under a leader that stays is a time on the leader's timer, and under churn the credited time that ends a delay grows only within terms, so a closure stays longer in real time (the suites hold the count without churn, TesseraRetirementRecordsTest). Step 10: a run of four sessions closed one by one at the home at their callers' requests, and at the authority, no certification presented: all four retire, each from the verified inclusion of its own closure (assertDelaysOfRealTime), and their tokens answer as the record that retired each says."
	| effect sessions ends counts single |
	effect := s at: #effect.
	"Step 8"
	self fault: #(#journal #available).
	self churnUntil: [ (self journalRecordOf: effect) first ~= #unknown ] within: 300000 description: 'B''s item registered from the outbox item alone'.
	self churnUntil: [ self outboxStates isEmpty ] within: 600000 description: 'B''s item resolved, acknowledged and compacted'.
	self assert: (self journalRecordOf: effect) first equals: #acknowledged.
	"Step 9"
	sessions := OrderedCollection new.
	ends := OrderedCollection new.
	counts := OrderedCollection new.
	1 to: 5 do: [ :round | | batch |
		batch := (1 to: 4) collect: [ :each | self issue: 'r' , round printString , '-' , each printString ].
		batch doWithIndex: [ :each :i |
			self closeAtTheAuthority: each.
			((round = 1 and: [ i = 1 ]) or: [ round = 5 and: [ i = 4 ] ]) ifTrue: [ | sale |
				sale := self sell: 'sale-' , each session printString session: each.
				self assert: (sale isCommitted or: [ sale isRejected ]) ].
			self assert: (self close: each closeRequest at: self leader) kind equals: #closed ].
		sessions addAll: batch.
		self churnFor: 30000.
		counts add: self retirementRecords.
		ends add: self highestRetired ].
	s at: #counts put: counts asArray; at: #ends put: ends asArray.
	self assert: ((2 to: 4) allSatisfy: [ :each | (ends at: each + 1) > (ends at: each) ]) description: 'the upper end of the retired range advances throughout'.
	self assert: counts last - (counts at: 2) < (ends last - (ends at: 2)) description: 'the session-retirement records do not grow with the sessions retired'.
	self churnUntil: [ self highestRetired >= sessions last session ] within: 600000 description: 'the expanding run retires'.
	self assertToken: 'late-1' of: sessions first retiredAs: #HadAdmissions record: [ self recordFor: sessions first ].
	self assertToken: 'late-2' of: (sessions at: 10) retiredAs: #NoAdmissions record: [ self recordFor: (sessions at: 10) ].
	"Step 10"
	single := (1 to: 4) collect: [ :each | self issue: 'one-' , each printString ].
	single do: [ :each |
		self closeAtTheAuthority: each.
		self assert: (self close: each closeRequest at: self leader) kind equals: #closed.
		self churnFor: 2000 ].
	self churnUntil: [ self highestRetired >= single last session and: [ (self retirement at: 2) isEmpty ] ] within: 900000 description: 'the run closed one by one retires'.
	single do: [ :each | self assertToken: 'x' of: each retiredAs: #NoAdmissions record: [ self recordFor: each ] ].
	self assertNoTwoRunsOverlap.
	s at: #sessions put: sessions asArray; at: #single put: single.
	^ s
]

{ #category : #steps }
TesseraChurnStepsTest >> stepsElevenAndTwelve: s [
	"Steps 11 and 12 (L2547, L2548) under churn. Step 11: T_session ends for A at the authority, whose clock reads the world's time (churnFor:) and read 0 at A's issue, which closes it and certifies it as the home asks, not before; after A's delay the horizon advances past every session and absorbs the range, the markers and the coverage, and a token of A looked up for the first time only then answers SessionRetired(NoAdmissions) while the record that retired it is kept. Step 12: the disposition period passes after the commit of A's compaction, by the run's clock: the record is kept until its period of real time has passed, and the home, which drops a record once its period has been credited since its anchor, drops it within the run's allowance — the credited time grows only within terms, so under churn it lags real time, and the run reports how long after the period the record went —; then every token of A and B answers SessionRetired with no disposition, and no token ever read the other disposition. Then the bound: seventeen sessions with an admission each, compacted alone within one period, name more than the bound of 64 units (four each), and the oldest record goes first; then twenty-two sessions with none, three units each, the same; the home goes on committing."
	| a b sessions single retiredA closeA commitA log decoded var dropped period admitted empty |
	a := s at: #a.
	b := s at: #b.
	sessions := s at: #sessions.
	single := s at: #single.
	"Step 11"
	self churnUntil: [ (self retirement at: 1) size = 1 and: [ (self retirement at: 1) first first = a session ] ] within: 4800000 description: 'the horizon advances past A once its T_session and its delay have passed'.
	retiredA := self now.
	log := self ask: #log.
	decoded := (self ask: #committedLog) collect: [ :each | { each index. [ TesseraTce decode: each payload ] on: Error do: [ :e | e return: #(0) ] } ].
	closeA := decoded detect: [ :each | | r | r := each last. (r first = 75 and: [ (r at: 3) = a session ]) or: [ r first = 78 and: [ a session between: (r at: 3) and: (r at: 4) ] ] ].
	self assert: (self commitTimeOf: closeA first after: 0 in: log) >= (self sessionLifetime // 1000) description: 'A closed on the authority''s certification once its T_session ended on the authority''s clock, not before'.
	commitA := self commitTimeOf: (decoded detect: [ :each | each last first = 92 and: [ a session between: (each last at: 3) and: (each last at: 4) ] ]) first after: 0 in: log.
	self assert: (self retirement at: 1) first last >= single last session.
	self assert: (self retirement at: 2) isEmpty description: 'the horizon absorbs the markers'.
	self assert: ((self leaderContent) at: 27) isEmpty description: 'the horizon absorbs the coverage'.
	self assertToken: 'a-first' of: a retiredAs: #NoAdmissions record: [ self recordFor: a ].
	"Step 12"
	period := configuration dispositionPeriod // 1000.
	self churnFor: commitA + period - 2000 - self now.
	self assert: (self recordFor: a) notNil description: 'A''s record kept until its period of real time has passed'.
	self assertNoTwoRunsOverlap.
	dropped := self churnUntil: [ (self recordFor: a) isNil ] within: 3 * period description: 'A''s record dropped within the run''s allowance after its period'.
	s at: #droppedAfterPeriod put: dropped - commitA - period.
	self assertToken: 'a-late' of: a retiredAs: #NoAdmissions record: [ self recordFor: a ].
	self assertToken: 'b-late' of: b retiredAs: #HadAdmissions record: [ self recordFor: b ].
	"The bound: sessions with an admission, then sessions with none, each compacted alone within one period."
	admitted := (1 to: 17) collect: [ :each | self issue: 'adm-' , each printString ].
	admitted do: [ :each | | sale |
		sale := self sell: 'adm-sale' session: each.
		self assert: (sale isCommitted or: [ sale isRejected ]).
		self assert: (self close: each closeRequest at: self leader) kind equals: #closed ].
	self churnUntil: [ (self retirement at: 2) includes: admitted last session ] within: 600000 description: 'the sessions with an admission compacted to their markers'.
	self assert: (self recordFor: admitted first) isNil description: 'the bound drops the oldest record first'.
	self assert: (self recordFor: admitted last) notNil.
	self assertToken: 'adm-late' of: admitted first retiredAs: #HadAdmissions record: [ self recordFor: admitted first ].
	empty := (1 to: 22) collect: [ :each | self issue: 'empty-' , each printString ].
	empty do: [ :each | self assert: (self close: each closeRequest at: self leader) kind equals: #closed ].
	self churnUntil: [ (self retirement at: 2) includes: empty last session ] within: 600000 description: 'the sessions with none compacted to their markers'.
	self assert: (self recordFor: empty last) notNil.
	self assert: ((self retirement at: 3) inject: 0 into: [ :sum :each | sum + ((each at: 3) isArray ifTrue: [ (2 * (each at: 3) size) + 1 + (each at: 4) size ] ifFalse: [ 3 + ((each at: 4) = 2 ifTrue: [ 1 ] ifFalse: [ 0 ]) ]) ]) <= 64 description: 'the records within the disposition bound'.
	self assertNoTwoRunsOverlap.
	self assert: (self submit: (self attempt: #replenish: with: #(1) token: 'after' session: (self issue: 'after') attempt: 1) at: self leader) isCommitted description: 'the home goes on committing'.
	s at: #retiredA put: retiredA; at: #commitA put: commitA.
	^ s
]

{ #category : #steps }
TesseraChurnStepsTest >> runStepsUnderTerms: aBlock [
	"§7.3 steps 1 to 12 (L2537 to L2548) while the leader is changed after each term, whose length aBlock answers for the term's number (L2521), with T_session at the authority set first; then the run's assertions of L2521 to L2524: each new leader asked for certification once its term began, ready or not (assertEveryLeaderAskedForCertificationSince:; v1.6's fifth draft), every waiting tail sampled what §1.5 bounds (assertTails:, of several tails), and nothing was retired or compacted sooner than T_retire of real time after the verified inclusion of its event (assertDelaysOfRealTime); every replica holds the same. Answers the report: { changes of leader. tails. the bounds asserted. { keys. sessions } measured. the simulated milliseconds. how long after its period A's record went. step 9's session-retirement records at each round. step 9's upper end of the retired range at each round. { leaders that asked. the longest time from an election to its request } }."
	| start s tails bounds delays asks |
	start := self now.
	termLength := aBlock.
	changes := 0.
	nextChange := self now + (aBlock value: 0).
	(authority request: #sessionLifetime: with: self sessionLifetime) observation value.
	s := Dictionary new.
	self stepsOneToFive: s.
	self stepsSixAndSeven: s.
	self stepsEightToTen: s.
	self stepsElevenAndTwelve: s.
	self runFor: 2000.
	asks := self assertEveryLeaderAskedForCertificationSince: start.
	self assert: asks first >= changes description: 'every leader of the churn asked'.
	tails := self tails.
	bounds := self assertTails: tails.
	self assert: bounds first >= 3 description: 'the bound asserted of several tails'.
	delays := self assertDelaysOfRealTime.
	self assert: self digests asSet size equals: 1.
	^ { changes. tails size. bounds. delays. self now. s at: #droppedAfterPeriod. s at: #counts. s at: #ends. asks }
]

{ #category : #'gate runs' }
TesseraChurnStepsTest >> gateRunUnderTermsLongerThanTheTickInterval [
	"L2521, the first run: steps 1 to 12 under terms of 15 to 25 seconds, longer than the tick interval (6.4 s) and shorter than T_retire (60 s)."
	^ self runStepsUnderTerms: [ :n | 15000 + (n * 7 \\ 11 * 1000) ]
]

{ #category : #'gate runs' }
TesseraChurnStepsTest >> gateRunUnderTermsShorterThanTheTickInterval [
	"L2521, the second run: steps 1 to 12 under terms of 1 to 4 seconds, shorter than the tick interval (6.4 s) and longer than a sixty-fourth of it (0.1 s) and than a tick's commit (some tens of milliseconds here)."
	^ self runStepsUnderTerms: [ :n | 1000 + (n * 7 \\ 31 * 100) ]
]

{ #category : #helpers }
TesseraChurnStepsTest >> leaderHome [
	"The leader's home, asked once its turn waits for no proposal (TesseraWorld waitsForProposal:): a question to a replica whose turn waits would wait behind that turn until a run answers the proposal, and no run goes on while the test waits for its answer (TesseraLookedUpRangeTest's askSecondGroupHome:selector:). Runs the world five milliseconds at a time until then; under churn the leader may change meanwhile."
	| var node var looks |
	looks := 0.
	node := self leader.
	[ (world request: #waitsForProposal: with: { node. configuration home } asReadOnlyCopy) observation value ] whileTrue: [
		self assert: looks < 4000 description: 'the leader''s turn has its proposal answered'.
		self runFor: 5.
		looks := looks + 1.
		node := self leader ].
	^ self homeOf: node
]

{ #category : #helpers }
TesseraChurnStepsTest >> leaderContent [
	"The applied state of the leader's replica, as its checkpoint's content (TesseraHome checkpointContent), asked once its turn waits for no proposal (leaderHome)."
	^ TesseraTce decode: (self leaderHome request: #checkpointBytes) observation value
]

{ #category : #helpers }
TesseraChurnStepsTest >> digests [
	"Every live replica's state digest (TesseraGroupCase's), asked once no replica's turn waits for its proposal (leaderHome's reason)."
	| var looks |
	looks := 0.
	[ (self ask: #roles) anySatisfy: [ :each | (world request: #waitsForProposal: with: { each first. configuration home } asReadOnlyCopy) observation value ] ] whileTrue: [
		self assert: looks < 4000 description: 'every replica''s turn has its proposal answered'.
		self runFor: 5.
		looks := looks + 1 ].
	^ super digests
]

{ #category : #helpers }
TesseraChurnStepsTest >> journalRecordOf: anEffectId [
	"The test journal's record of the effect, { state. attempts. resolution }, or { #unknown } before its registration (TesseraWorld journalRecordOf:; TesseraDispatchCase's)."
	^ (world request: #journalRecordOf: with: anEffectId) observation value
]
