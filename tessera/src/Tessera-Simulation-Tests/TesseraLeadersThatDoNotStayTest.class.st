"§7.3 'Leaders that do not stay' (TESSERA L2521 to L2524; TM6's slice 6d2b; the ground is TesseraChurnCase's): a completion and a session closed at the home under a leader changed at intervals shorter than T_retire, with no leader for part of each change and each new leader's timer far above or below the last one's, one fast by the rate bound and one slow; run twice, with terms longer than the tick interval and with terms shorter than it and longer than a sixty-fourth of it and a tick's commit. In both the completion is retired and the session compacted; every waiting tail sampled what §1.5 bounds (assertTails:); and against the run's clock nothing was retired or compacted before T_retire of real time from its inclusion (assertRealTimeDelays). Raft runs elections after 0.5 to 1 second and heartbeats every 0.2 seconds, so that a run of minutes stays within a test's step budget."
Class {
	#name : #TesseraLeadersThatDoNotStayTest,
	#superclass : #TesseraChurnCase,
	#category : 'Tessera-Simulation-Tests'
}

{ #category : #running }
TesseraLeadersThatDoNotStayTest >> timing [
	"Elections after 0.5 to 1 second, heartbeats every 0.2 seconds: fewer events than the port's default over minutes, and changes of leader short beside terms of a second."
	^ #(500 1000 200 64)
]

{ #category : #running }
TesseraLeadersThatDoNotStayTest >> electionTicks [
	"Long enough for a leader under the slower timing."
	^ 6000
]

{ #category : #helpers }
TesseraLeadersThatDoNotStayTest >> runUnderTerms: aBlock [
	"A completion and a session closed at the home, then the leader changed after each term (depose) whose length in ticks aBlock answers for the term's number, until the completion is retired and the session compacted, at most 200 terms; then the run's assertions (L2521 to L2524), each new leader's request for certification once its term began among them (v1.6's fifth draft; assertEveryLeaderAskedForCertificationSince:). Answers the report: { terms. tails. bounds asserted. delays measured. { leaders that asked. the longest time from an election to its request } }."
	| start carol var terms tails bounds delays late asks |
	start := self now.
	carol := TesseraSession issuedBy: authority to: 'carol' utf8Encoded.
	self assert: (self submit: (self attempt: #replenish: with: #(5) token: 'c1' session: carol attempt: 1) at: self currentLeader) isCommitted.
	self assert: (self close: carol closeRequest at: self currentLeader) kind equals: #closed.
	terms := 0.
	[ (self countOf: #retirement) >= 1 and: [ self compactions >= 1 ] ] whileFalse: [
		self assert: terms < 200 description: 'retired and compacted under churn'.
		terms := terms + 1.
		self runFor: (aBlock value: terms).
		self depose ].
	self runFor: 2000.
	late := self lookUp: (self attempt: #replenish: with: #(5) token: 'c1' session: carol attempt: 2) at: self currentLeader.
	self assert: late kind equals: #sessionRetired.
	self assert: late disposition equals: #HadAdmissions.
	asks := self assertEveryLeaderAskedForCertificationSince: start.
	self assert: asks first >= terms description: 'every leader of the churn asked'.
	tails := self tails.
	bounds := self assertTails: tails.
	self assert: bounds first >= 3 description: 'the bound asserted of several tails'.
	delays := self assertRealTimeDelays.
	self assert: delays equals: #(1 1) asArray.
	self assert: self digests asSet size equals: 1.
	^ { terms. tails. bounds. delays. asks }
]

{ #category : #tests }
TesseraLeadersThatDoNotStayTest >> testTermsLongerThanTheTickInterval [
	"L2521, the first run: terms of 15 to 25 seconds, longer than the tick interval (6.4 s) and shorter than T_retire (60 s)."
	self runUnderTerms: [ :n | 15000 + (n * 7 \\ 11 * 1000) ]
]

{ #category : #tests }
TesseraLeadersThatDoNotStayTest >> testTermsShorterThanTheTickInterval [
	"L2521, the second run: terms of 1 to 4 seconds, shorter than the tick interval (6.4 s) and longer than a sixty-fourth of it (0.1 s) and than a tick's commit (some tens of milliseconds here)."
	self runUnderTerms: [ :n | 1000 + (n * 7 \\ 31 * 100) ]
]

{ #category : #tests }
TesseraLeadersThatDoNotStayTest >> testACutQualifiesOnceEveryVoterHasLed [
	"L2521, 'Completions must still be retired and sessions compacted in both' (§5.1; Appendix A 'Checkpoints'; TM6's slice 6n, which the steps of §7.3 under churn found): a completion, then the leader changed until every voter has led, at least twice, each new leader serving a status lookup of the key — it commits its block first, its readiness entry, and then an observation, no transition —, then the session closed at the home. Each voter's own allocation cursors now differ — those of the last block it took as leader, leader memory —, and a cut qualifies only where two voters' copies of it agree, so a checkpoint's content must be a function of the applied prefix alone: a qualifying checkpoint whose cut covers the closure is committed within the inclusion lag bound and a few ticks, and once the group has settled every replica holds one state."
	| dave led var changes closure var included var waited |
	dave := TesseraSession issuedBy: authority to: 'dave' utf8Encoded.
	self assert: (self submit: (self attempt: #replenish: with: #(5) token: 'd1' session: dave attempt: 1) at: self currentLeader) isCommitted.
	led := Set with: self currentLeader.
	changes := 0.
	[ led size < 3 or: [ changes < 2 ] ] whileTrue: [ | elected |
		self assert: changes < 40 description: 'every voter leads in turn'.
		self runFor: 2000.
		elected := self depose.
		led add: elected.
		changes := changes + 1.
		self assert: (self lookUp: (self attempt: #replenish: with: #(5) token: 'd1' session: dave attempt: changes + 1) at: elected) isCommitted ].
	self assert: (self close: dave closeRequest at: self currentLeader) kind equals: #closed.
	closure := ((self ask: #committedLog) select: [ :each | each type = #sessionControl ]) last index.
	waited := 0.
	included := false.
	[ included ] whileFalse: [
		self assert: waited < 60000 description: 'a cut that covers the closure qualifies'.
		self runFor: 500.
		waited := waited + 500.
		included := (self ask: #committedLog) anySatisfy: [ :each |
			each type = #checkpointControl and: [ | record |
				record := [ TesseraTce decode: each payload ] on: Error do: [ :e | e return: #(0) ].
				record first = 73 and: [ (record at: 3) >= closure ] ] ] ].
	self runFor: 2000.
	self assert: self digests asSet size equals: 1
]

{ #category : #tests }
TesseraLeadersThatDoNotStayTest >> testAnExpiredSessionIsClosedAtTheHomeUnderIdleLeaders [
	"§1.5 L879 ('A home MUST request this certification at the interval the profile sets'; a new leader does not know when the home last asked, and asks once at the start of its term) under leaders that do not stay (L2521; §7.3 step 11, L2547; TM6's slice 6n, which the steps under churn found): a session the home never saw expires at the authority (T_session scaled to 60 s, the authority's clock reading the world's time), while the leader is changed every two seconds, far within the configuration's certification interval, and nothing at the home waits or needs readiness. Each new leader asks at its election, ready or not, and becomes ready only to commit what the answer certifies: the home closes the session by range on the authority's certification, and a key of it that never ran answers ClosedSession."
	| zed var changes var closed |
	(authority request: #sessionLifetime: with: 60000000) observation value.
	zed := TesseraSession issuedBy: authority to: 'zed' utf8Encoded.
	changes := 0.
	closed := false.
	[ closed ] whileFalse: [
		self assert: changes < 60 description: 'the expired session closed at the home under idle leaders'.
		self runFor: 2000.
		(authority request: #closeExpiredAt: with: self now * 1000) observation value.
		self depose.
		changes := changes + 1.
		closed := (self ask: #committedLog) anySatisfy: [ :each |
			each type = #sessionControl and: [ | record |
				record := [ TesseraTce decode: each payload ] on: Error do: [ :e | e return: #(0) ].
				record first = 78 and: [ zed session between: (record at: 3) and: (record at: 4) ] ] ] ].
	self assert: self now >= 60000 description: 'not before its T_session ended at the authority'.
	self assert: (self lookUp: (self attempt: #replenish: with: #(1) token: 'z-1' session: zed attempt: 1) at: self currentLeader) kind equals: #closedSession
]
