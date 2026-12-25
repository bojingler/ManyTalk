"§1.5's two examples of what a waiting tail samples, which §7.3 'Leaders that do not stay' runs (TESSERA L2523; TM6's slice 6d2b; the ground is TesseraChurnCase's), at the default tick interval of 60 seconds: a tail of 10 seconds whose tick at 7.5 seconds stays outstanding to the end of the term samples at least 3.75 seconds, and not half of L; a tail of 240 seconds whose tick at 120 seconds stays outstanding samples at least 60 seconds, and not L less one tick interval. Each tail is scripted (tailCutAt:endingAt:): the leader is cut off just before the tick that must stay outstanding and steps down once its own timer has run the tail's length. T_retire is 10 minutes here, longer than the tick interval; nothing is retired."
Class {
	#name : #TesseraWaitingTailTest,
	#superclass : #TesseraChurnCase,
	#category : 'Tessera-Simulation-Tests'
}

{ #category : #running }
TesseraWaitingTailTest >> configure: aConfiguration [
	"The default tick interval, 60 seconds, under the rate bound 1.01; T_retire 10 minutes and an inclusion lag bound of 2 minutes, which nothing here waits on."
	^ (aConfiguration withTicksOf: 60000000 rateBound: 101 / 100) withRetirementAfter: 600000000 inclusionLag: 120000000
]

{ #category : #running }
TesseraWaitingTailTest >> timing [
	"Elections after 0.5 to 1 second, heartbeats every 0.2 seconds (TesseraLeadersThatDoNotStayTest's); a leader stays for 400 seconds without an answer, since a tail of minutes is a term in which none arrives (TesseraRaftNode quorumRounds; slice 7m)."
	^ #(500 1000 200 64 2000)
]

{ #category : #running }
TesseraWaitingTailTest >> electionTicks [
	"Long enough for a leader under the slower timing."
	^ 6000
]

{ #category : #tests }
TesseraWaitingTailTest >> testATailOfTenSecondsWhoseTickAtSevenAndAHalfStaysOutstanding [
	"§1.5 'What sampling loses', L2523: a tail of 10 seconds, its ticks through 3.75 seconds committed at once, its tick at 7.5 seconds outstanding to the end of the term: c is about 2.5 seconds, and the sampled span, at least 3.75 seconds — a few milliseconds more, since each wake falls on a whole millisecond after the one before —, meets (L − c) / 2 and not half of L."
	| tail length c span |
	tail := self tailCutAt: 7500000 endingAt: 10000000.
	length := tail at: 3.
	c := tail at: 4.
	span := tail at: 5.
	self assert: (length between: 10000000 and: 10500000) description: 'a tail of about 10 seconds'.
	self assert: (span between: 3750000 and: 3760000) description: 'it samples at least 3.75 seconds'.
	self assert: (c between: 2400000 and: 3000000) description: 'the tick at 7.5 seconds outstanding to the end'.
	self assert: (self assertTails: { tail }) equals: #(1 0) asArray.
	self assert: span * 2 < length description: 'half of L is not sampled, nor asserted'
]

{ #category : #tests }
TesseraWaitingTailTest >> testATailOfFourMinutesWhoseTickAtTwoMinutesStaysOutstanding [
	"§1.5 'What a change of leader costs', L2523: a tail of 240 seconds at a tick interval of 60 seconds, its ticks committed through second 60, its tick at second 120 outstanding to the end of the term: c is about 120 seconds, and the sampled span, at least 60 seconds (a few milliseconds more, as each wake falls on a whole millisecond), meets L less one tick interval and c, and not L less one tick interval."
	| tail length c span |
	tail := self tailCutAt: 120000000 endingAt: 240000000.
	length := tail at: 3.
	c := tail at: 4.
	span := tail at: 5.
	self assert: (length between: 240000000 and: 240500000) description: 'a tail of about 240 seconds'.
	self assert: (span between: 60000000 and: 60010000) description: 'it samples at least 60 seconds'.
	self assert: (c between: 119900000 and: 121000000) description: 'the tick at 120 seconds outstanding to the end'.
	self assert: (self assertTails: { tail }) equals: #(1 1) asArray.
	self assert: span < (length - 60000000) description: 'L less one tick interval is not sampled, nor asserted'
]
