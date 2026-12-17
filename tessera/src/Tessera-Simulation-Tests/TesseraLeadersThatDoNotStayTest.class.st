"§7.3 'Leaders that do not stay' (TESSERA L2506 to L2509; TM6's slice 6d2b; the ground is TesseraChurnCase's): a completion and a session closed at the home under a leader changed at intervals shorter than T_retire, with no leader for part of each change and each new leader's timer far above or below the last one's, one fast by the rate bound and one slow; run twice, with terms longer than the tick interval and with terms shorter than it and longer than a sixty-fourth of it and a tick's commit. In both the completion is retired and the session compacted; every waiting tail sampled what §1.5 bounds (assertTails:); and against the run's clock nothing was retired or compacted before T_retire of real time from its inclusion (assertRealTimeDelays). Raft runs elections after 0.5 to 1 second and heartbeats every 0.2 seconds, so that a run of minutes stays within a test's step budget."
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
	"A completion and a session closed at the home, then the leader changed after each term (depose) whose length in ticks aBlock answers for the term's number, until the completion is retired and the session compacted, at most 200 terms; then the run's assertions (L2506 to L2509). Answers the report: { terms. tails. bounds asserted. delays measured }."
	| carol var terms tails bounds delays late |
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
	tails := self tails.
	bounds := self assertTails: tails.
	self assert: bounds first >= 3 description: 'the bound asserted of several tails'.
	delays := self assertRealTimeDelays.
	self assert: delays equals: #(1 1).
	self assert: self digests asSet size equals: 1.
	^ { terms. tails. bounds. delays }
]

{ #category : #tests }
TesseraLeadersThatDoNotStayTest >> testTermsLongerThanTheTickInterval [
	"L2506, the first run: terms of 15 to 25 seconds, longer than the tick interval (6.4 s) and shorter than T_retire (60 s)."
	self runUnderTerms: [ :n | 15000 + (n * 7 \\ 11 * 1000) ]
]

{ #category : #tests }
TesseraLeadersThatDoNotStayTest >> testTermsShorterThanTheTickInterval [
	"L2506, the second run: terms of 1 to 4 seconds, shorter than the tick interval (6.4 s) and longer than a sixty-fourth of it (0.1 s) and than a tick's commit (some tens of milliseconds here)."
	self runUnderTerms: [ :n | 1000 + (n * 7 \\ 31 * 100) ]
]
