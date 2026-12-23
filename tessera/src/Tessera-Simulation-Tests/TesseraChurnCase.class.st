"The ground of §7.3's 'Leaders that do not stay' (TESSERA L2510 to L2515; §1.5 'Elapsed time across a change of leader'; TM6's slice 6d2b): a simulated group of three whose leader is changed at intervals (depose: the leader cut off alone until the other two elect one, with no leader meanwhile, then the cut healed, so that it learns the new term and steps down), whose voters' timers start far apart and run one fast by the rate bound, one slow by it and one at real time (prepareWorld, timerBases, timerRates), and whose terms are read back from the world's log (tails): each term's waiting tail, from the tick at which its last waiting began — its first tick, or its first after the leader found nothing waiting any more and stopped ticking (the world's line #waitingEnded; TesseraHome endWaiting; TM6's slice 6n) — to the term's end, its length L on the leader's own timer, the longest time c one of its ticks was outstanding — to its commit as the world first saw it, or to the term's end for one that never committed —, and its sampled span, the difference between the readings of its first tick and of its last committed one. assertTails: asserts §1.5's bounds: a span of at least (L − c) / 2 where L − c exceeds a sixty-fourth of the tick interval, and of at least L less one tick interval and c in a tail longer than two intervals; nothing of a shorter tail. T_retire 60 seconds, ticks of 6.4 seconds, an inclusion lag bound of 12.8 seconds, as a gate run may scale them and must report them (Appendix A; decision T64)."
Class {
	#name : #TesseraChurnCase,
	#superclass : #TesseraGroupCase,
	#category : 'Tessera-Simulation-Tests'
}

{ #category : #running }
TesseraChurnCase >> configure: aConfiguration [
	"T_retire 60 seconds, ticks of 6.4 seconds under the rate bound 1.01, an inclusion lag bound of 12.8 seconds (TesseraRetirementTest's)."
	^ (aConfiguration withTicksOf: 6400000 rateBound: 101 / 100) withRetirementAfter: 60000000 inclusionLag: 12800000
]

{ #category : #running }
TesseraChurnCase >> timerBases [
	"Each voter's timer at its boot, in microseconds: node 1 about four months, node 2 ten seconds, node 3 some thirty years, so that each new leader's timer starts far above or far below the last one's (L2510)."
	^ #(10000000000000 10000000 1000000000000000)
]

{ #category : #running }
TesseraChurnCase >> timerRates [
	"Each voter's timer rate against the run's clock: node 1 fast by the rate bound, node 2 slow by it, node 3 at real time (L2513: one leader's timer run fast by the rate bound and another's slow)."
	^ { 101 / 100. 100 / 101. 1 }
]

{ #category : #running }
TesseraChurnCase >> prepareWorld [
	"Before the voters boot: each one's timer base and rate (timerBases, timerRates; TesseraWorld timerBase:node:, setRate:of:)."
	#(1 2 3) do: [ :each |
		self assert: (world request: #timerBase:node: withArguments: { self timerBases at: each. each } asReadOnlyCopy) observation value equals: #set.
		(world request: #setRate:of: withArguments: { self timerRates at: each. each } asReadOnlyCopy) observation value ]
]

{ #category : #helpers }
TesseraChurnCase >> currentLeader [
	"The voter that leads in the highest term, while a cut-off leader may still believe it leads in an earlier one."
	| leaders |
	leaders := self ask: #leaders.
	self assert: leaders notEmpty description: 'a leader'.
	^ (leaders inject: leaders first into: [ :best :each | (each last > best last) ifTrue: [ each ] ifFalse: [ best ] ]) first
]

{ #category : #helpers }
TesseraChurnCase >> depose [
	"Change the leader with no leader for part of the change: cut the leader off alone until the other two have elected one among them, then heal the cut, so that the old leader learns the new term and steps down. Answers the new leader."
	| old others var looks var elected |
	old := self currentLeader.
	others := (#(1 2 3) reject: [ :each | each = old ]) asArray asReadOnlyCopy.
	self fault: { #partition. { { old } asReadOnlyCopy. others } asReadOnlyCopy } asReadOnlyCopy.
	looks := 0.
	elected := nil.
	[ elected isNil and: [ looks < 400 ] ] whileTrue: [
		self runFor: 50.
		looks := looks + 1.
		elected := (self ask: #leaders) detect: [ :each | others includes: each first ] ifNone: [ nil ] ].
	self assert: elected notNil description: 'the other two elect a leader'.
	self fault: #(#heal).
	self runFor: 100.
	^ elected first
]

{ #category : #terms }
TesseraChurnCase >> commitTimeOf: anIndex after: aTime in: aLog [
	"When the world first saw an entry at anIndex or past it committed by any voter, at aTime or later ({ time. node. #committed. index } lines), or nil."
	^ (aLog detect: [ :each | (each at: 2) isInteger and: [ (each at: 3) = #committed and: [ (each at: 4) >= anIndex and: [ each first >= aTime ] ] ] ] ifNone: [ nil ])
		ifNotNil: [ :line | line first ]
]

{ #category : #terms }
TesseraChurnCase >> tailOf: aLeaderLine at: aPosition in: aLog committed: someTicks [
	"The waiting tail of the term that aLeaderLine ({ time. node. #leader. term }, at aPosition of aLog) begins, from the tick at which its last waiting began — its first tick, or its first after the term's last #waitingEnded line, where its leader found nothing waiting any more and stopped ticking (TesseraHome endWaiting) — to the term's end — the leader's next #reading line, its step down, stop or crash, or now —, or nil for a term that proposed no tick after waiting last ended: §1.5 'What a term credits' measures a waiting tail, 'the part of a term from a tick at which waiting began to the end of the term, in which something waits throughout', and promises nothing of time in which nothing waits (TM6's slice 6n, whose run under churn had a term stop ticking when its last record of a disposition was dropped). Answers { node. term. L. c. span. proposed. committed. end }, L, c and span in microseconds on the leader's own timer. A tick counts as committed when the committed log holds it (someTicks, { index. term. committedPosition. reading } each); c is the longest time one of the tail's ticks was outstanding, to its commit as the world first saw it, or to the term's end for one that never committed, the run's milliseconds taken at the leader's rate, exactly (a Fraction where it falls between microseconds); the span is the difference between the readings of the tail's first tick and the last committed one, 0 when the first never committed. Something waits throughout every tail of a run under a probe (probe:)."
	| node term start var lastEnd proposed ending endTime endReading rate readings first c span |
	node := aLeaderLine at: 2.
	term := aLeaderLine at: 4.
	start := aLeaderLine first.
	lastEnd := 0.
	aLog doWithIndex: [ :each :i |
		((each at: 2) = node and: [ (each at: 3) = #waitingEnded and: [ (each at: 5) = term ] ]) ifTrue: [ lastEnd := i ] ].
	proposed := ((aLog copyFrom: lastEnd + 1 to: aLog size) select: [ :each | (each at: 2) = node and: [ (each at: 3) = #tickProposed and: [ (each at: 6) = term ] ] ]) asArray.
	proposed isEmpty ifTrue: [ ^ nil ].
	ending := (aLog copyFrom: aPosition + 1 to: aLog size) detect: [ :each | (each at: 2) = node and: [ (each at: 3) = #reading ] ] ifNone: [ nil ].
	endTime := ending ifNil: [ self now ] ifNotNil: [ ending first ].
	endReading := ending ifNil: [ (world request: #readingOf: with: node) observation value ] ifNotNil: [ ending at: 4 ].
	rate := self timerRates at: node.
	readings := ((someTicks select: [ :each | (each at: 2) = term ]) collect: [ :each | each at: 4 ]) asArray.
	first := (proposed first) at: 7.
	c := proposed inject: 0 into: [ :most :each | | done |
		done := (readings includes: (each at: 7))
			ifTrue: [ (self commitTimeOf: (each at: 5) after: each first in: aLog) ifNil: [ endTime ] ]
			ifFalse: [ endTime ].
		most max: done - each first ].
	span := (readings includes: first)
		ifTrue: [ (readings inject: first into: [ :most :each | most max: each ]) - first ]
		ifFalse: [ 0 ].
	^ { node. term. endReading - first. c * 1000 * rate. span. proposed size. (proposed select: [ :each | readings includes: (each at: 7) ]) size. endTime } asReadOnlyCopy
]

{ #category : #terms }
TesseraChurnCase >> tails [
	"The waiting tail of every term that proposed a tick, in the order the terms began (tailOf:at:in:committed:): the run's report of each term, its length on its own timer, its sampled span, and how many of its ticks committed (L2510)."
	| log committed var out |
	log := self ask: #log.
	committed := self ticks.
	out := OrderedCollection new.
	log doWithIndex: [ :each :i |
		((each at: 2) isInteger and: [ (each at: 3) = #leader ]) ifTrue: [
			(self tailOf: each at: i in: log committed: committed) ifNotNil: [ :tail | out add: tail ] ] ].
	^ out asArray
]

{ #category : #terms }
TesseraChurnCase >> assertTails: someTails [
	"§7.3 L2512 'What each term credited', of every waiting tail (tails): where L − c exceeds a sixty-fourth of the tick interval, a sampled span of at least (L − c) / 2; in a tail longer than twice the tick interval, at least L less one tick interval and c. Nothing is asserted of a shorter tail. The world's events fall on whole milliseconds, so a leader proposes a tick up to a millisecond after its offset and the bound is exact only to that: each is asserted less one millisecond on the leader's timer. Answers how many tails each bound was asserted of, { half. lessOneInterval }."
	| interval var halves var longs |
	interval := configuration tickInterval.
	halves := 0.
	longs := 0.
	someTails do: [ :each | | length c span slack |
		length := each at: 3.
		c := each at: 4.
		span := each at: 5.
		slack := (1000 * (self timerRates at: each first)) ceiling.
		length - c > (interval // 64) ifTrue: [
			halves := halves + 1.
			self assert: span + slack >= ((length - c) / 2) description: 'term ' , (each at: 2) printString , ' sampled at least (L - c) / 2' ].
		length > (2 * interval) ifTrue: [
			longs := longs + 1.
			self assert: span + slack >= (length - interval - c) description: 'term ' , (each at: 2) printString , ' sampled at least L less one interval and c' ] ].
	^ { halves. longs }
]

{ #category : #terms }
TesseraChurnCase >> assertRealTimeDelays [
	"§7.3 L2513 'Whether each record lived long enough', against the run's clock, which the home does not see: no completion retired and no session compacted before T_retire of real time has passed from the verified inclusion of its event — the commit of the first INC whose cut covers the completion, or the session's SessionClose. Every completion before a retirement is taken as one it may retire, so a case runs one completion at a time; a compaction (SRT) is measured from its session's SessionClose. Answers { retirements. compactions } measured."
	| log entries decoded commitOf includedAt delay var retirements var compactions |
	log := self ask: #log.
	entries := self ask: #committedLog.
	decoded := entries collect: [ :each | { each index. each type. [ TesseraTce decode: each payload ] on: Error do: [ :e | e return: #(0) ] } ].
	commitOf := [ :anIndex | (self commitTimeOf: anIndex after: 0 in: log) ifNil: [ self now ] ].
	includedAt := [ :anIndex | | inc |
		inc := decoded detect: [ :each | (each at: 3) first = 73 and: [ ((each at: 3) at: 3) >= anIndex ] ] ifNone: [ nil ].
		inc ifNil: [ nil ] ifNotNil: [ commitOf value: inc first ] ].
	delay := configuration retireAfter // 1000.
	retirements := 0.
	compactions := 0.
	decoded do: [ :each |
		(each at: 2) = #retirement ifTrue: [
			(decoded select: [ :other | (other at: 2) = #mutationCompletion and: [ other first < each first ] ]) do: [ :completion | | included |
				included := includedAt value: completion first.
				self assert: included notNil description: 'a retired completion was included'.
				self assert: (commitOf value: each first) - included >= delay description: 'retired no sooner than T_retire of real time after its inclusion'.
				retirements := retirements + 1 ] ].
		(each at: 3) first = 76 ifTrue: [ | close included |
			close := decoded detect: [ :other | (other at: 3) first = 75 and: [ ((other at: 3) at: 3) = ((each at: 3) at: 3) ] ] ifNone: [ nil ].
			self assert: close notNil description: 'a compacted session was closed'.
			included := includedAt value: close first.
			self assert: included notNil description: 'a compacted session''s close was included'.
			self assert: (commitOf value: each first) - included >= delay description: 'compacted no sooner than T_retire of real time after the inclusion of its close'.
			compactions := compactions + 1 ] ].
	^ { retirements. compactions }
]

{ #category : #helpers }
TesseraChurnCase >> compactions [
	"How many sessions the committed log compacts alone (SRT, [76, …])."
	^ ((self ask: #committedLog) select: [ :each | each type = #sessionControl and: [ ([ TesseraTce decode: each payload ] on: Error do: [ :e | e return: #(0) ]) first = 76 ] ]) size
]

{ #category : #helpers }
TesseraChurnCase >> tailCutAt: aCutOffset endingAt: anEndOffset [
	"A scripted waiting tail (§1.5's examples): under a probe, a new leader's term begins (depose), waiting from its start; the leader is cut off alone 0.1 second before its timer reaches aCutOffset microseconds past its first tick, so that the tick due there never commits, and the cut heals once its timer reaches anEndOffset, where it learns the new term and steps down. Answers the term's tail (tails)."
	| leader term first rate var tail |
	self probe: true.
	leader := self depose.
	term := ((self ask: #leaders) detect: [ :each | each first = leader ]) last.
	self runFor: 200.
	first := (self ask: #log) detect: [ :each | (each at: 2) = leader and: [ (each at: 3) = #tickProposed and: [ (each at: 6) = term ] ] ].
	rate := self timerRates at: leader.
	self runFor: first first + (aCutOffset / 1000 / rate) floor - 100 - self now.
	self fault: { #partition. { { leader } asReadOnlyCopy. (#(1 2 3) reject: [ :each | each = leader ]) asArray asReadOnlyCopy } asReadOnlyCopy } asReadOnlyCopy.
	self runFor: first first + (anEndOffset / 1000 / rate) ceiling - self now.
	self fault: #(#heal).
	self runFor: 1000.
	self probe: false.
	tail := self tails detect: [ :each | each first = leader and: [ (each at: 2) = term ] ].
	^ tail
]

{ #category : #terms }
TesseraChurnCase >> tailOf: aNode term: aTerm since: aReading [
	"The waiting tail of aNode's term aTerm from the moment waiting began, aReading on its timer (§1.5: 'from a tick at which waiting began to the end of the term'), however the leader ticked before: { L. c. span. offsets }, L from aReading to the term's end, c and the span over the ticks proposed from aReading on — the span from the first of them, which should have been proposed as waiting began, to the last committed one, 0 when none of them committed —, and offsets the readings of those ticks less aReading. A leader that proposed no tick since aReading sampled nothing of the tail."
	| log committed position ending endTime endReading rate readings proposed c span |
	log := self ask: #log.
	committed := self ticks.
	position := (1 to: log size) detect: [ :i | | line | line := log at: i. (line at: 2) = aNode and: [ (line at: 3) = #leader and: [ (line at: 4) = aTerm ] ] ].
	ending := (log copyFrom: position + 1 to: log size) detect: [ :each | (each at: 2) = aNode and: [ (each at: 3) = #reading ] ] ifNone: [ nil ].
	endTime := ending ifNil: [ self now ] ifNotNil: [ ending first ].
	endReading := ending ifNil: [ (world request: #readingOf: with: aNode) observation value ] ifNotNil: [ ending at: 4 ].
	rate := self timerRates at: aNode.
	readings := ((committed select: [ :each | (each at: 2) = aTerm ]) collect: [ :each | each at: 4 ]) asArray.
	proposed := (log select: [ :each | (each at: 2) = aNode and: [ (each at: 3) = #tickProposed and: [ (each at: 6) = aTerm and: [ (each at: 7) >= aReading ] ] ] ]) asArray.
	c := proposed inject: 0 into: [ :most :each | | done |
		done := (readings includes: (each at: 7))
			ifTrue: [ (self commitTimeOf: (each at: 5) after: each first in: log) ifNil: [ endTime ] ]
			ifFalse: [ endTime ].
		most max: done - each first ].
	span := (proposed notEmpty and: [ readings includes: (proposed first at: 7) ])
		ifTrue: [ ((proposed select: [ :each | readings includes: (each at: 7) ]) inject: 0 into: [ :most :each | most max: (each at: 7) ]) - (proposed first at: 7) ]
		ifFalse: [ 0 ].
	^ { endReading - aReading. c * 1000 * rate. span. (proposed collect: [ :each | (each at: 7) - aReading ]) asArray } asReadOnlyCopy
]

{ #category : #helpers }
TesseraChurnCase >> lateWaitingTail [
	"§7.3 L2514: a term that begins with nothing waiting (depose), waiting that begins more than a tick interval later (a probe, 8 seconds in at a tick interval of 6.4), and the term deposed 2 seconds after, within one interval. Answers { the term's ticks before waiting began. the tail since waiting began (tailOf:term:since:) }."
	| leader term before since |
	self probe: false.
	leader := self depose.
	term := ((self ask: #leaders) detect: [ :each | each first = leader ]) last.
	self runFor: 8000.
	since := (world request: #readingOf: with: leader) observation value.
	before := ((self ask: #log) select: [ :each | (each at: 2) = leader and: [ (each at: 3) = #tickProposed and: [ (each at: 6) = term ] ] ]) size.
	self probe: true.
	self runFor: 2000.
	self depose.
	self probe: false.
	^ { before. self tailOf: leader term: term since: since }
]

{ #category : #terms }
TesseraChurnCase >> assertEveryLeaderAskedForCertificationSince: aTime [
	"§7.3 L2510 (v1.6's fifth draft): 'each new leader must ask for certification once its term begins, whether or not work has made it ready (§1.5)'. Every leader elected at aTime or later — a #leader line { time. node. #leader. term } of the run's log — has a request for certification of its node and term ({ time. node. #certificationAsked. home. term }, TesseraWorld wantCertification:replica:incarnation:). Answers { leaders. the longest time from an election to its request, in milliseconds }."
	| log asked leaders var most |
	log := self ask: #log.
	asked := log select: [ :each | each size >= 5 and: [ (each at: 3) = #certificationAsked ] ].
	leaders := log select: [ :each | each size >= 4 and: [ (each at: 2) isInteger and: [ (each at: 3) = #leader and: [ each first >= aTime ] ] ] ].
	most := 0.
	leaders do: [ :line | | request |
		request := asked detect: [ :each | (each at: 2) = (line at: 2) and: [ (each at: 5) = (line at: 4) ] ] ifNone: [ nil ].
		self assert: request notNil description: 'the leader of term ' , (line at: 4) printString , ' asks for certification once its term begins'.
		most := most max: request first - line first ].
	^ { leaders size. most }
]
