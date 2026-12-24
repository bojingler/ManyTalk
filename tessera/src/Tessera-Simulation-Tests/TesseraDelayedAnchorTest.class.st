"§7.3 'A delayed anchor' (TESSERA L2517 to L2522; §1.5 'Anchors', 'A commit'; TM6's slices 6d2b and 6n): with the disposition period scaled to 60 seconds and no pressure on the disposition bound, a session closed by its caller is compacted, and the compaction's commit, or the leader's knowledge of it, comes 65 seconds after its proposal (the world's { #holdOnProposal. 76. kind. 65000 }). A late commit: both followers' validation stalled from the proposal, so that no majority holds the compaction eligible until second 65, while the leader's ticks follow it in the log, each with a committed position that does not cover it; the record must be kept for the period of real time after the commit, and a ledger that anchors the period as the compaction is proposed (the configuration's #anchorsAtTheProposal) must drop it within a second of the commit. Late knowledge: a majority holds it eligible at once and every acknowledgment to the leader is slowed by 65 seconds; the compaction's baseline, read from the home's state, must be the credited time after the first tick that the leader proposes once it knows of the commit, whose committed position covers the compaction, and no tick proposed with the compaction or before the acknowledgment arrived. The late commit across a change of leader (L2522): both followers hold the compaction durably and not eligible from its proposal to second 65 (the hold #eligibility, TesseraRaftNode holdEligibilityFrom:), while they vote; its leader is cut off alone, one of them is elected, and the compaction commits only with the new leader's entries when the holds end; the new leader's first tick, proposed before that, is not the anchor, and a ledger that takes it for one (#anchorsAtTheNewLeadersFirstTick) must drop the record before its period of real time from the commit. T_retire 60 seconds, ticks of 6.4 seconds, an inclusion lag bound of 12.8 seconds; Raft ten times slower than the port's default."
Class {
	#name : #TesseraDelayedAnchorTest,
	#superclass : #TesseraGroupCase,
	#category : 'Tessera-Simulation-Tests'
}

{ #category : #running }
TesseraDelayedAnchorTest >> configure: aConfiguration [
	"T_retire 60 seconds, ticks of 6.4 seconds, an inclusion lag bound of 12.8 seconds, the disposition period scaled to 60 seconds as Appendix A allows, and the profile's disposition bound, so that no record is dropped for it; the broken anchor for each case that must catch one, and a leader that ticks at its start for the case that draws L2522 as the specification does (TesseraHomeConfiguration withLedgerVariant:)."
	| base |
	base := ((aConfiguration withTicksOf: 6400000 rateBound: 101 / 100) withRetirementAfter: 60000000 inclusionLag: 12800000) withDispositionsFor: 60000000 bound: TesseraProfile dispositionBound.
	self selector = #testAnAnchorAtTheProposalIsCaught ifTrue: [ ^ base withLedgerVariant: #anchorsAtTheProposal ].
	self selector = #testAnAnchorAtTheNewLeadersFirstTickIsCaught ifTrue: [ ^ base withLedgerVariant: #anchorsAtTheNewLeadersFirstTick ].
	self selector = #testALateCommitAcrossALeaderThatTicksAtItsStart ifTrue: [ ^ base withLedgerVariant: #ticksAtItsStart ].
	^ base
]

{ #category : #running }
TesseraDelayedAnchorTest >> timing [
	"Raft × 10: elections after 1.5 to 3 seconds, heartbeats every half second; a stalled or slowed follower still hears the leader's heartbeats, so no election follows, and a leader stays for 100 seconds without an answer, since §7.3's cases hold every answer back for 65 (TesseraRaftNode quorumRounds; slice 7m)."
	^ #(1500 3000 500 64 200)
]

{ #category : #running }
TesseraDelayedAnchorTest >> electionTicks [
	"Long enough for a leader under the slower timing."
	^ 20000
]

{ #category : #helpers }
TesseraDelayedAnchorTest >> contentAt: aNode [
	"The applied state of aNode's replica, as its checkpoint's content (TesseraHome checkpointContent)."
	^ TesseraTce decode: ((self homeOf: aNode) request: #checkpointBytes) observation value
]

{ #category : #helpers }
TesseraDelayedAnchorTest >> recordAt: anIndex [
	"The leader's record of the disposition of the compaction at anIndex, { revision. index. session. disposition. baseline }, or nil once it is dropped (the checkpoint's records, its 22nd field)."
	^ ((self contentAt: self leader) at: 22) detect: [ :each | (each at: 2) = anIndex ] ifNone: [ nil ]
]

{ #category : #helpers }
TesseraDelayedAnchorTest >> creditedThrough: anIndex [
	"The credited time once the committed log is applied through anIndex, by §1.5's rule as the home applies it (TesseraHome credit:term:): each tick's reading — a TCK's, the one an INC carries — that follows a tick of the same term adds the difference of their readings divided by the rate bound, rounded down."
	| var credited var last |
	credited := 0.
	last := nil.
	((self ask: #committedLog) select: [ :each | each index <= anIndex ]) do: [ :each | | record reading |
		record := [ TesseraTce decode: each payload ] on: Error do: [ :e | e return: #(0) ].
		reading := record first = 70
			ifTrue: [ record at: 4 ]
			ifFalse: [ record first = 73 ifTrue: [ record at: 7 ] ifFalse: [ nil ] ].
		reading ifNotNil: [
			(last notNil and: [ last first = each term ]) ifTrue: [
				credited := credited + ((reading - last last max: 0) / configuration rateBound) floor ].
			last := { each term. reading } ] ].
	^ credited
]

{ #category : #helpers }
TesseraDelayedAnchorTest >> compactionHeldAs: aKind [
	"A session that had an admission, closed by its caller, then compacted under a hold of kind aKind (#validation, a late commit; #acks, late knowledge) that fires as the leader appends the compaction (SRT, 76) and lasts 65 seconds. Runs until the hold has fired — the world's { time. #fault. #holdOnProposal. code. index. kind } —, and answers { the compaction's index. the time it was proposed }."
	| carol var fired var looks |
	carol := TesseraSession issuedBy: authority to: 'carol' utf8Encoded.
	self assert: (self submit: (self attempt: #replenish: with: #(5) token: 'c1' session: carol attempt: 1) at: self leader) isCommitted.
	self assert: (self close: carol closeRequest at: self leader) kind equals: #closed.
	self fault: { #holdOnProposal. 76. aKind. 65000 } asReadOnlyCopy.
	fired := nil.
	looks := 0.
	[ fired isNil and: [ looks < 300 ] ] whileTrue: [
		self runFor: 1000.
		looks := looks + 1.
		fired := (self ask: #log) detect: [ :each | (each at: 2) = #fault and: [ (each at: 3) = #holdOnProposal and: [ (each at: 5) isInteger ] ] ] ifNone: [ nil ] ].
	self assert: fired notNil description: 'the compaction was proposed'.
	^ { fired at: 5. fired first }
]

{ #category : #helpers }
TesseraDelayedAnchorTest >> anchorOf: anIndex [
	"The anchor §1.5 names for the compaction at anIndex: the first committed tick after it whose committed position covers it, { index. term. committedPosition. reading } (ticks)."
	^ self ticks detect: [ :each | each first > anIndex and: [ (each at: 3) >= anIndex ] ]
]

{ #category : #helpers }
TesseraDelayedAnchorTest >> proposalTimeOf: anIndex [
	"When the leader proposed the tick at anIndex ({ time. node. #tickProposed. home. index. term. reading })."
	^ ((self ask: #log) detect: [ :each | (each at: 2) isInteger and: [ (each at: 3) = #tickProposed and: [ (each at: 5) = anIndex ] ] ]) first
]

{ #category : #tests }
TesseraDelayedAnchorTest >> testALateCommitKeepsTheRecordForThePeriodFromTheCommit [
	"L2519, a late commit: both followers' validation stalled from the compaction's proposal, so that the commit — a majority holding it eligible, which the run's clock records (#eligibleMajority) — comes 65 seconds after it. The ticks the leader proposes meanwhile follow it in the log, each with a committed position that does not cover it; the anchor is the first tick whose position does, proposed once the leader knows, and the baseline read from the home's state is the credited time after it. The record is kept for the period of real time after the commit, and dropped once the period has been credited since the anchor."
	| held index proposed log commit meanwhile anchor |
	held := self compactionHeldAs: #validation.
	index := held first.
	proposed := held last.
	self runFor: 70000.
	log := self ask: #log.
	commit := (log detect: [ :each | (each at: 2) = #eligibleMajority and: [ (each at: 3) >= index ] ]) first.
	self assert: commit - proposed >= 65000 description: 'committed no sooner than second 65'.
	meanwhile := self ticks select: [ :each | each first > index and: [ (each at: 3) < index ] ].
	self assert: meanwhile size >= 3 description: 'ticks proposed meanwhile follow the compaction and commit with it'.
	anchor := self anchorOf: index.
	self assert: (self proposalTimeOf: anchor first) >= commit description: 'the anchor was proposed once the leader knew'.
	self assert: (self recordAt: index) last equals: (self creditedThrough: anchor first).
	self runFor: commit + 59000 - self now.
	self assert: (self recordAt: index) notNil description: 'kept for the period of real time after the commit'.
	self runFor: 30000.
	self assert: (self recordAt: index) isNil description: 'dropped once the period has been credited since the anchor'
]

{ #category : #tests }
TesseraDelayedAnchorTest >> testLateKnowledgeAnchorsAtTheFirstTickProposedOnceTheLeaderKnows [
	"L2520, late knowledge of a commit: a majority holds the compaction eligible at once, and every acknowledgment to the leader is slowed by 65 seconds. The compaction is committed at once, and the ticks the leader proposes meanwhile commit too, each with a committed position that does not cover it, although each was read after the commit. The baseline read from the home's state is the credited time after the first tick the leader proposes once it knows of the commit, whose committed position covers the compaction: no tick proposed with the compaction, or before the acknowledgment arrived, serves."
	| held index proposed leader log commit known meanwhile anchor |
	held := self compactionHeldAs: #acks.
	index := held first.
	proposed := held last.
	leader := self leader.
	self runFor: 70000.
	log := self ask: #log.
	commit := (log detect: [ :each | (each at: 2) = #eligibleMajority and: [ (each at: 3) >= index ] ]) first.
	known := (log detect: [ :each | (each at: 2) = leader and: [ (each at: 3) = #committed and: [ (each at: 4) >= index ] ] ]) first.
	self assert: commit - proposed < 1000 description: 'committed at once'.
	self assert: known - proposed >= 65000 description: 'the leader learned of it 65 seconds later'.
	meanwhile := (self ticks select: [ :each | each first > index and: [ (each at: 3) < index ] ]) select: [ :each | (self proposalTimeOf: each first) > commit ].
	self assert: meanwhile size >= 3 description: 'ticks read after the commit that do not show it'.
	anchor := self anchorOf: index.
	self assert: (self proposalTimeOf: anchor first) >= known description: 'the anchor was proposed once the leader knew'.
	self assert: (self recordAt: index) last equals: (self creditedThrough: anchor first).
	self deny: (meanwhile anySatisfy: [ :each | (self creditedThrough: each first) = (self recordAt: index) last ]) description: 'no tick proposed before the acknowledgment arrived is the anchor'
]

{ #category : #tests }
TesseraDelayedAnchorTest >> testAnAnchorAtTheProposalIsCaught [
	"L2519: 'A ledger that anchors the period at the tick proposed with the compaction must yield the counterexample here: its record dropped within a second of the commit.' The broken anchor (#anchorsAtTheProposal) takes the credited time as the compaction is applied — the reading of the last tick before it, taken before the compaction was proposed — for its baseline; once the commit comes 65 seconds later and the leader's next tick is applied, the period has already been credited, and the record is gone within a second of the commit — where testALateCommitKeepsTheRecordForThePeriodFromTheCommit keeps it for the period."
	| held index proposed commit |
	held := self compactionHeldAs: #validation.
	index := held first.
	proposed := held last.
	self runFor: proposed + 66000 - self now.
	commit := ((self ask: #log) detect: [ :each | (each at: 2) = #eligibleMajority and: [ (each at: 3) >= index ] ]) first.
	self assert: commit - proposed >= 65000 description: 'committed no sooner than second 65'.
	self assert: self now - commit <= 1000.
	self assert: (self recordAt: index) isNil description: 'the counterexample: the record dropped within a second of the commit'
]

{ #category : #running }
TesseraDelayedAnchorTest >> isCounterexample [
	"The cases of the broken anchors run counterexamples."
	^ #(#testAnAnchorAtTheProposalIsCaught #testAnAnchorAtTheNewLeadersFirstTickIsCaught) includes: self selector
]

{ #category : #tests }
TesseraDelayedAnchorTest >> testANewLeaderAnchorsAnEarlierTermsCompactionAsSoonAsItKnows [
	"§1.5 'A commit' across a change of leader: a majority holds the compaction eligible at once, the acknowledgments to its leader are slowed by 65 seconds, and the leader is cut off alone before it hears. The other two elect a leader, whose own entries commit at once too, but which hears of it only when the slowed acknowledgments arrive, at second 65; it then applies the compaction of the earlier term, and so knows it committed, and proposes a tick at once — 'a leader proposes one as soon as it knows that the compaction is committed' —, whose committed position covers the compaction: the anchor, and the baseline in the home's state. The record outlives the period of real time after the commit, as its anchor came 65 seconds after it, and goes once the period has been credited since the anchor."
	| held index proposed old others log commit newLeader known anchor |
	old := self leader.
	held := self compactionHeldAs: #acks.
	index := held first.
	proposed := held last.
	others := (#(1 2 3) reject: [ :each | each = old ]) asArray asReadOnlyCopy.
	self fault: { #partition. { { old } asReadOnlyCopy. others } asReadOnlyCopy } asReadOnlyCopy.
	self runFor: proposed + 70000 - self now.
	log := self ask: #log.
	commit := (log detect: [ :each | (each at: 2) = #eligibleMajority and: [ (each at: 3) >= index ] ]) first.
	newLeader := ((self ask: #leaders) detect: [ :each | others includes: each first ]) first.
	known := (log detect: [ :each | (each at: 2) = newLeader and: [ (each at: 3) = #committed and: [ (each at: 4) >= index ] ] ]) first.
	self assert: commit - proposed < 1000 description: 'committed at once'.
	self assert: known - proposed >= 65000 description: 'the new leader learned of it at second 65'.
	anchor := self anchorOf: index.
	self assert: (self proposalTimeOf: anchor first) - known < 50 description: 'the new leader ticked as soon as it knew'.
	self assert: (self recordAt: index on: newLeader) last equals: (self creditedThrough: anchor first).
	self fault: #(#heal).
	self runFor: 2000.
	self assert: self now - commit > 60000.
	self assert: (self recordAt: index) notNil description: 'kept past the period of real time after the commit'.
	self runFor: known + 61000 + 6400 + 2000 - self now.
	self assert: (self recordAt: index) isNil description: 'dropped once the period has been credited since the anchor'
]

{ #category : #helpers }
TesseraDelayedAnchorTest >> recordAt: anIndex on: aNode [
	"aNode's record of the disposition of the compaction at anIndex, { revision. index. session. disposition. baseline }, or nil once it is dropped (the checkpoint's records, its 22nd field)."
	^ ((self contentAt: aNode) at: 22) detect: [ :each | (each at: 2) = anIndex ] ifNone: [ nil ]
]

{ #category : #helpers }
TesseraDelayedAnchorTest >> lateCommitAcrossAChangeOfLeader [
	"L2522, 'Run the late commit again across a change of leader': a compaction proposed under a hold of the followers' eligibility from its entry on for 65 seconds (the world's { #holdOnProposal. 76. #eligibility. 65000 }): each holds it durably and not eligible, so that no majority holds it eligible in its own term. Its leader is cut off alone at once; the other two, who still vote, elect one of them, whose log holds the compaction, and the cut heals. The new leader's first entry — its readiness entry, and its first tick where it ticks at its start — and every entry after the compaction waits with it: no majority holds them eligible until the holds end at second 65, and that event is the commit (the world's #eligibleMajority). Runs until 5 seconds after the commit, and answers { the compaction's index. when it was proposed. the commit. the new leader. its term. the first tick of its term, { index. term. committedPosition. reading } }."
	| old others held index proposed var elected var looks var commit |
	old := self leader.
	held := self compactionHeldAs: #eligibility.
	index := held first.
	proposed := held last.
	others := (#(1 2 3) reject: [ :each | each = old ]) asArray asReadOnlyCopy.
	self fault: { #partition. { { old } asReadOnlyCopy. others } asReadOnlyCopy } asReadOnlyCopy.
	elected := nil.
	looks := 0.
	[ elected isNil and: [ looks < 400 ] ] whileTrue: [
		self runFor: 50.
		looks := looks + 1.
		elected := (self ask: #leaders) detect: [ :each | others includes: each first ] ifNone: [ nil ] ].
	self assert: elected notNil description: 'the other two elect a leader while the compaction is held'.
	self fault: #(#heal).
	commit := nil.
	[ commit isNil and: [ self now < (proposed + 90000) ] ] whileTrue: [
		self runFor: 1000.
		commit := ((self ask: #log) detect: [ :each | (each at: 2) = #eligibleMajority and: [ (each at: 3) >= index ] ] ifNone: [ nil ]) ifNotNil: [ :line | line first ] ].
	self assert: commit notNil description: 'the compaction committed'.
	self runFor: commit + 5000 - self now.
	^ { index. proposed. commit. elected first. elected last. self ticks detect: [ :each | (each at: 2) = elected last ] ifNone: [ nil ] }
]

{ #category : #tests }
TesseraDelayedAnchorTest >> testALateCommitAcrossAChangeOfLeaderKeepsTheRecordForThePeriodFromTheCommit [
	"L2522: the late commit run again across a change of leader (lateCommitAcrossAChangeOfLeader), as the port runs it: its new leader proposes nothing of its term before its readiness entry, which is its first entry and commits the compaction with it at second 65, when the holds end; its first tick follows, proposed once it knows of the commit, and its committed position covers the compaction: that tick is the anchor (assertKeptAfterTheLateCommit:)."
	| run first |
	run := self lateCommitAcrossAChangeOfLeader.
	first := run at: 6.
	self assert: first notNil description: 'the new leader ticked'.
	self assert: (self proposalTimeOf: first first) >= (run at: 3) description: 'the port''s new leader ticks once it is ready'.
	self assert: (first at: 3) >= run first description: 'its first tick covers the compaction'.
	self assertKeptAfterTheLateCommit: run
]

{ #category : #tests }
TesseraDelayedAnchorTest >> testAnAnchorAtTheNewLeadersFirstTickIsCaught [
	"L2522: 'A ledger that takes the new leader's first tick as the anchor of the compaction must yield the counterexample: a record dropped before its period of real time from the commit.' The broken anchor (#anchorsAtTheNewLeadersFirstTick, a leader that ticks at its start) takes the first tick of the new term, proposed before the commit, for the anchor of the compaction that commits with it; the next tick, proposed once the leader knows, credits the time since that first tick, more than the period, and the record is gone within a second or two of the commit — where testALateCommitAcrossALeaderThatTicksAtItsStart keeps it for the period. The session is compacted to its marker all the same."
	| run first report |
	run := self lateCommitAcrossAChangeOfLeader.
	first := run at: 6.
	self assert: (run at: 3) - (run at: 2) >= 65000 description: 'committed no sooner than second 65'.
	self assert: first notNil description: 'the new leader ticked'.
	self assert: (self proposalTimeOf: first first) < (run at: 3) description: 'its first tick was proposed before the commit'.
	report := ((self homeOf: self leader) request: #retirementReport) observation value.
	self assert: (report at: 2) size = 1 description: 'the session compacted to its marker'.
	self assert: self now - (run at: 3) < 59000.
	self assert: (self recordAt: run first) isNil description: 'the counterexample: the record dropped before its period of real time from the commit'
]

{ #category : #helpers }
TesseraDelayedAnchorTest >> assertKeptAfterTheLateCommit: aRun [
	"What L2522 asserts of the late commit across a change of leader (lateCommitAcrossAChangeOfLeader), whatever the new leader's first tick was: the compaction, of the earlier term, committed no sooner than second 65; its anchor is the first tick of the new term whose committed position covers it, proposed once the leader knew of the commit, and the baseline read from the home's state is the credited time after it; the record is kept for the period of real time after the commit, and dropped once the period has been credited since the anchor."
	| index commit newTerm entry anchor |
	index := aRun first.
	commit := aRun at: 3.
	newTerm := aRun at: 5.
	self assert: commit - (aRun at: 2) >= 65000 description: 'committed no sooner than second 65'.
	entry := (self ask: #committedLog) detect: [ :each | each index = index ].
	self assert: entry term < newTerm description: 'the compaction is of the earlier term'.
	anchor := self anchorOf: index.
	self assert: (anchor at: 2) equals: newTerm.
	self assert: (self proposalTimeOf: anchor first) >= commit description: 'the anchor was proposed once the leader knew'.
	self assert: (self recordAt: index) last equals: (self creditedThrough: anchor first).
	self runFor: commit + 59000 - self now.
	self assert: (self recordAt: index) notNil description: 'kept for the period of real time after the commit'.
	self runFor: 30000.
	self assert: (self recordAt: index) isNil description: 'dropped once the period has been credited since the anchor'
]

{ #category : #tests }
TesseraDelayedAnchorTest >> testALateCommitAcrossALeaderThatTicksAtItsStart [
	"L2522 as the specification draws it: a new leader that ticks at its start (#ticksAtItsStart, as §1.5 allows), so that its first tick is proposed before the commit, with a committed position that does not cover the compaction, and commits with it at second 65. That tick is not the anchor (§1.5 'A commit': 'Nor is a new leader's first tick whose committed position does not cover the compaction'): the leader proposes another once it knows, and the record is kept for the period of real time after the commit (assertKeptAfterTheLateCommit:)."
	| run first |
	run := self lateCommitAcrossAChangeOfLeader.
	first := run at: 6.
	self assert: first notNil description: 'the new leader ticked'.
	self assert: (self proposalTimeOf: first first) < (run at: 3) description: 'its first tick was proposed before the commit'.
	self assert: (first at: 3) < run first description: 'its first tick''s committed position does not cover the compaction'.
	self deny: (self creditedThrough: first first) = (self recordAt: run first) last description: 'the new leader''s first tick is not the anchor'.
	self assertKeptAfterTheLateCommit: run
]
