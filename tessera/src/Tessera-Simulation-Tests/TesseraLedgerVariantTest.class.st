"The rest of §7.3 'Leaders that do not stay' (TESSERA L2505; TM6's slice 6d2b; the ground is TesseraChurnCase's): waiting that begins more than a tick interval into a term, after which the leader ticks at the doubling offsets from the tick at which waiting began, and a term deposed soon after samples at least (L − c) / 2 of the time since; and the broken ledgers the case must catch, each a home configured with its variant (TesseraHomeConfiguration withLedgerVariant:, ledgerVariant): a leader that doubles its offsets only from its term's first tick — a tick only once in each interval, and nothing sampled from a term deposed within one; a ledger that credits the difference between two leaders' readings — a retirement before T_retire of real time, with a new leader's timer started high; a leader that ticks only once in each tick interval — under terms shorter than the interval, credited time that stands still, and nothing retired. Raft as TesseraLeadersThatDoNotStayTest's."
Class {
	#name : #TesseraLedgerVariantTest,
	#superclass : #TesseraChurnCase,
	#category : 'Tessera-Simulation-Tests'
}

{ #category : #running }
TesseraLedgerVariantTest >> configure: aConfiguration [
	"TesseraChurnCase's values, and the broken ledger a case runs (ledgerVariant), if any."
	| base |
	base := super configure: aConfiguration.
	^ self ledgerVariant
		ifNil: [ base ]
		ifNotNil: [ :variant | base withLedgerVariant: variant ]
]

{ #category : #running }
TesseraLedgerVariantTest >> ledgerVariant [
	"The broken ledger of the case that names it, nil for the ledger as §1.5 states it."
	self selector = #testALeaderThatDoublesFromItsTermsStartIsCaught ifTrue: [ ^ #doublesFromTheTermsStart ].
	self selector = #testALedgerThatCreditsAcrossLeadersIsCaught ifTrue: [ ^ #creditsAcrossLeaders ].
	self selector = #testALeaderThatTicksOncePerIntervalIsCaught ifTrue: [ ^ #ticksOncePerInterval ].
	^ nil
]

{ #category : #running }
TesseraLedgerVariantTest >> timing [
	"Elections after 0.5 to 1 second, heartbeats every 0.2 seconds (TesseraLeadersThatDoNotStayTest's)."
	^ #(500 1000 200 64)
]

{ #category : #running }
TesseraLedgerVariantTest >> electionTicks [
	"Long enough for a leader under the slower timing."
	^ 6000
]

{ #category : #tests }
TesseraLedgerVariantTest >> testWaitingThatBeginsLateTicksFromWhereItBegan [
	"L2505: a term begins with nothing waiting, and no tick (a leader MAY tick at its start, and then starts no offsets; this one does not); something comes to wait 8 seconds in, more than a tick interval later. The leader ticks as waiting begins — within a few milliseconds, as the probe reaches it — and at the doubling offsets from that tick: 0.1, 0.2, 0.4, 0.8 and 1.6 seconds on its own timer, each wake up to a millisecond late on the one before. The term deposed 2 seconds after samples at least (L − c) / 2 of the time since."
	| result tail offsets interval |
	result := self lateWaitingTail.
	tail := result last.
	offsets := (tail at: 4) first: 6.
	interval := configuration tickInterval.
	self assert: result first equals: 0.
	self assert: (offsets first between: 0 and: 20000) description: 'a tick as waiting begins'.
	((offsets collect: [ :each | each - offsets first ]) with: #(0 100000 200000 400000 800000 1600000) collect: [ :offset :due | offset - due ]) withIndexDo: [ :late :i |
		self assert: (late between: 0 and: i - 1 * 1100) description: 'tick ' , i printString , ' at its offset from the tick where waiting began' ].
	self assert: (tail first - (tail at: 2)) > (interval // 64).
	self assert: (tail at: 3) + 2000 >= ((tail first - (tail at: 2)) / 2) description: 'at least (L - c) / 2 sampled since waiting began'
]

{ #category : #tests }
TesseraLedgerVariantTest >> testALeaderThatDoublesFromItsTermsStartIsCaught [
	"L2505: 'A leader that doubles the offsets only from the first tick of the term must yield the counterexample: a tick only once in each interval, and nothing credited from a term deposed within one.' The broken ledger ticks at its term's start while nothing waits and doubles from there; when waiting begins 8 seconds in, past the interval, it starts no offsets, and the term deposed 2 seconds later sampled nothing since: the bound of testWaitingThatBeginsLateTicksFromWhereItBegan fails."
	| result tail interval |
	result := self lateWaitingTail.
	tail := result last.
	interval := configuration tickInterval.
	self assert: result first > 0 description: 'ticks before waiting began'.
	self assert: (tail at: 4) isEmpty description: 'no tick since waiting began'.
	self assert: (tail at: 3) equals: 0.
	self assert: (tail first - (tail at: 2)) > (interval // 64).
	self deny: (tail at: 3) * 2 >= (tail first - (tail at: 2)) description: 'the counterexample: (L - c) / 2 not sampled'
]

{ #category : #tests }
TesseraLedgerVariantTest >> testALedgerThatCreditsAcrossLeadersIsCaught [
	"L2505: 'A ledger that credits the difference between readings of two leaders, or the time between two terms, must yield the counterexample: a retirement before T_retire of real time, with the new leader's timer started high.' A completion under terms of 15 to 25 seconds, the voters' timers months and decades apart: a term whose leader's timer reads higher than the last one's credits the gap at its first tick, and the completion is retired before T_retire of the run's clock has passed from its inclusion."
	| carol var terms |
	carol := TesseraSession issuedBy: authority to: 'carol' utf8Encoded.
	self assert: (self submit: (self attempt: #replenish: with: #(5) token: 'c1' session: carol attempt: 1) at: self currentLeader) isCommitted.
	terms := 0.
	[ (self countOf: #retirement) >= 1 ] whileFalse: [
		self assert: terms < 12 description: 'retired under churn'.
		terms := terms + 1.
		self runFor: 15000 + (terms * 7 \\ 11 * 1000).
		self depose ].
	self should: [ self assertRealTimeDelays ] raise: TestFailure
]

{ #category : #tests }
TesseraLedgerVariantTest >> testALeaderThatTicksOncePerIntervalIsCaught [
	"L2505: 'A leader that ticks only once in each tick interval must yield the counterexample in the second run: credited time that stands still, and nothing retired.' A completion under 40 terms of 1 to 4 seconds — the schedule under which TesseraLeadersThatDoNotStayTest's second run retires it in some 32 —: each term's first tick credits nothing and its next, an interval later, never comes; only an inclusion record within a term credits a little. Nothing is retired, and the credited time stays far below T_retire."
	| carol |
	carol := TesseraSession issuedBy: authority to: 'carol' utf8Encoded.
	self assert: (self submit: (self attempt: #replenish: with: #(5) token: 'c1' session: carol attempt: 1) at: self currentLeader) isCommitted.
	1 to: 40 do: [ :n |
		self runFor: 1000 + (n * 7 \\ 31 * 100).
		self depose ].
	self assert: (self countOf: #retirement) equals: 0.
	self assert: (self ledgers allSatisfy: [ :each | (each at: 2) < (configuration retireAfter // 4) ]) description: 'credited time that stands still'
]

{ #category : #running }
TesseraLedgerVariantTest >> isCounterexample [
	"A case that runs a broken ledger (ledgerVariant) runs a counterexample."
	^ self ledgerVariant notNil
]
