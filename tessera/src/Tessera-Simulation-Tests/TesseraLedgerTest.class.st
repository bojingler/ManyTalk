"The ledger of elapsed time (TESSERA §1.5, 'Elapsed time across a change of leader'; TM4's slice 4a) on a simulated group of three: the leader's voter commits ticks — its committed position, then its timer's reading — at offsets that double from the moment waiting begins; every replica credits the readings of one term divided by the rate bound, the first tick of a term adding nothing; a deposed leader's ticks never commit. The runs probe the ledger alone (probe:), since nothing waits on elapsed time before retirement (4c). The tick interval is scaled to 6.4 seconds, so that its sixty-fourth is a tenth of a second (a gate run scales it with T_retire and reports it, Appendix A)."
Class {
	#name : #TesseraLedgerTest,
	#superclass : #TesseraGroupCase,
	#category : 'Tessera-Simulation-Tests'
}

{ #category : #running }
TesseraLedgerTest >> configure: aConfiguration [
	^ aConfiguration withTicksOf: 6400000 rateBound: 101 / 100
]

{ #category : #helpers }
TesseraLedgerTest >> credited: someTicks [
	"What the ledger credits for someTicks, { index. term. committedPosition. reading } each in log order: the differences of readings of one term, each divided by the rate bound and rounded down."
	^ (2 to: someTicks size) inject: 0 into: [ :sum :i | | before after |
		before := someTicks at: i - 1.
		after := someTicks at: i.
		(before at: 2) = (after at: 2)
			ifTrue: [ sum + (((after at: 4) - (before at: 4)) * 100 // 101) ]
			ifFalse: [ sum ] ]
]

{ #category : #tests }
TesseraLedgerTest >> testANewTermCreditsNothingForItsFirstTick [
	| first ticks start credited across |
	self probe: true.
	start := self now.
	self runFor: 7000.
	first := self leader.
	self fault: { #crash. first } asReadOnlyCopy.
	self runFor: 15000.
	self fault: { #restart. first } asReadOnlyCopy.
	self runFor: 5000.
	ticks := self ticks.
	self assert: (ticks collect: [ :each | each at: 2 ]) asSet size equals: 2.
	credited := self credited: ticks.
	self assert: (self ledgers allSatisfy: [ :each | (each at: 2) = credited ]).
	"The voters' timers all started at 0, so the readings of the two terms happen to be comparable here: the time between the old term's last tick and the new term's first is not credited."
	across := ((ticks last at: 4) - (ticks first at: 4)) * 100 // 101.
	self assert: credited < across.
	self assert: credited < ((self now - start) * 1000 * 100 // 101)
]

{ #category : #tests }
TesseraLedgerTest >> testASlowTimerCreditsLess [
	| leader |
	leader := self leader.
	self timerRate: 1 / 2 at: leader.
	self probe: true.
	self runFor: 13000.
	self assert: (self ledgers first at: 2) <= (13000 * 1000 // 2).
	self assert: (self ledgers first at: 2) > (12000 * 1000 // 2 * 100 // 101)
]

{ #category : #tests }
TesseraLedgerTest >> testEveryReplicaCreditsTheSame [
	| ledgers expected |
	self probe: true.
	self runFor: 20000.
	self probe: false.
	self runFor: 10000.
	expected := self credited: self ticks.
	ledgers := self ledgers.
	self assert: ledgers size equals: 3.
	self assert: (ledgers collect: [ :each | each allButFirst ]) asSet size equals: 1.
	self assert: (ledgers first at: 2) equals: expected.
	self assert: expected > (19000 * 1000 * 100 // 101).
	self assert: expected <= (20000 * 1000 * 100 // 101).
	self assert: self digests asSet size equals: 1
]

{ #category : #tests }
TesseraLedgerTest >> testNothingTicksWhileNothingWaits [
	self runFor: 20000.
	self assert: (self countOf: #tick) equals: 0.
	self assert: (self ledgers allSatisfy: [ :each | (each at: 2) = 0 and: [ (each at: 3) isNil ] ])
]

{ #category : #tests }
TesseraLedgerTest >> testTicksDoubleFromWhenWaitingBegins [
	| ticks gaps |
	self probe: true.
	self runFor: 7000.
	ticks := self ticks.
	self assert: ticks size equals: 8.
	self assert: (ticks collect: [ :each | each at: 2 ]) asSet size equals: 1.
	gaps := (2 to: ticks size) collect: [ :i | ((ticks at: i) at: 4) - ((ticks at: i - 1) at: 4) ].
	self assert: gaps asArray equals: #(100000 100000 200000 400000 800000 1600000 3200000) asArray.
	self assert: (ticks allSatisfy: [ :each | (each at: 3) < (each at: 1) ])
]

{ #category : #tests }
TesseraLedgerTest >> testADeposedLeadersTicksNeverCommit [
	"A leader cut off from the others goes on proposing ticks in its term, which never commit; once the partition heals they are replaced by the new leader's entries and never credited (§1.5: 'A tick that a deposed leader proposes after the next term began never commits')."
	| first others cut ticks oldTerm credited role |
	self probe: true.
	self runFor: 3000.
	first := self leader.
	others := (#(1 2 3) reject: [ :each | each = first ]) asReadOnlyCopy.
	oldTerm := self ticks first at: 2.
	cut := self now.
	self fault: { #partition. { { first } asReadOnlyCopy. others } asReadOnlyCopy } asReadOnlyCopy.
	self runFor: 15000.
	"{ node. role. term. commitIndex. lastIndex }: the cut-off voter holds entries it could not commit."
	role := (self ask: #roles) detect: [ :each | each first = first ].
	self assert: (role at: 5) > (role at: 4).
	self fault: { #heal } asReadOnlyCopy.
	self runFor: 10000.
	ticks := self ticks.
	"The deposed leader's timer started at 0 at rate 1: its readings are simulated milliseconds times 1000."
	self assert: ((ticks select: [ :each | (each at: 2) = oldTerm ]) allSatisfy: [ :each | (each at: 4) <= (cut * 1000) ]).
	self assert: (ticks anySatisfy: [ :each | (each at: 2) > oldTerm ]).
	credited := self credited: ticks.
	self assert: (self ledgers allSatisfy: [ :each | (each at: 2) = credited ]).
	self assert: self digests asSet size equals: 1
]
