"Restricted Level 0's diagnostics (spec §21.6, §31; ADR-022 N.1, N.3, F.6, K.3): the record
RuntimeDiagnostics levelZero — the mode first, then the session's counts, every one a non-negative
Integer, the drops by cause summing to the drops and no count beyond the one it refines —
counting an accepted attempt; a Level 0 attempt listed by RuntimeDiagnostics attempts while it is
held in flight (kind #level0, the owner's pid, its state, the method's selector); and
withoutLevelZeroDo:, which turns candidacy off for a block's extent in the calling process and
answers the block's value (F.2), refusing anything but a niladic block. Diagnostics are
implementation observations outside the refinement guarantee (§21.6): these tests read them as a
watcher does, and decide nothing of an application with them. The stage-7 gate's checks beside the
matrix (K.3), no rows. Written by WS-D8.1 as skeletons with their assertions sketched; each skips
until WS-L1.1 (the counters) and, where named, WS-L1.2 (Level 0 attempts in attempts, a held
attempt, withoutLevelZeroDo:) have merged.

Broader Level 0's diagnostics (ADR-028 R.1, R.3, J.4 item 3; N.3): the chain's fourteen counts
after liveAttempts agreeing with each other and counting a segment opened, released and its shared
write released, under manytalk --level0=broad; and RuntimeDiagnostics resetLevelZeroPredictor
(corpus choice; the primitive level0ResetPredictor, built by WS-L2.3), which forgets
every worker's predictor records and the shared table, so that a method a lesson suppressed is a
candidate again — a diagnostic that changes no reference semantics, candidacy being no part of
the reference language (R.3). Written by WS-D9.1 as skeletons, each skipping until the slices it
names have merged — WS-L2.1 and WS-D9.2 for the counts, WS-L2.3 for the reset, which runs since
WS-L2.3. Since slice WS-K21 withoutLevelZeroDo:'s test takes its window again, up to 5 times,
until one counts no candidacy: another process's candidacy may fall inside one."
Class {
	#name : #Level0DiagnosticsTest,
	#superclass : #Level0Case,
	#category : 'Conformance-LevelZero'
}

{ #category : #bodies }
Level0DiagnosticsTest class >> heldAs: aRole [
	"The issuing process of the attempts leg: named for its role, it issues a pure send whose result
	it returns, waiting on the attempt the script holds. An Array comes first, its first
	allocation: a process issues an attempt only once its home region exists (ADR-022 C.1 item 3),
	which a fresh task's first allocation creates — the role, a literal String, is a completed
	value whose copy allocates nothing (slice WS-L1.2's adjustment of the skeleton)."
	Array new: 1.
	self named: aRole.
	^ Level0Fixture sumTo: 1000
]

{ #category : #tests }
Level0DiagnosticsTest >> testTheRecordCountsAnAcceptedAttempt [
	| before sum after |
	"ADR-022 N.1, N.3: the record's shape — fifteen fields, the mode #restricted first, then counts,
	each a non-negative Integer; the drops by cause sum to the drops, accepted and dropped attempts
	are attempts, attempts are candidates — and a pure send accepted: candidates, attempts and
	accepted grew. Since slice M9.0 (ADR-028 R.1) the record has 30 fields (29 until slice WS-K13
	split the bound's count, ADR-029 K row 10), the chain's counts after liveAttempts, and the mode
	is #broad under --level0=broad."
	self requireLevelZero.
	self forgetPredictions.
	before := RuntimeDiagnostics levelZero.
	sum := Level0Fixture sumTo: 1000.
	after := RuntimeDiagnostics levelZero.
	self assert: 500500 equals: sum.
	self assert: self class fields size equals: after size.
	self assert: RuntimeDiagnostics levelZeroMode equals: (self count: #mode in: after).
	self assert: (#(#restricted #broad) includes: (self count: #mode in: after)).
	self assert: (after allButFirst allSatisfy: [ :each | each isInteger and: [ each >= 0 ] ]).
	self
		assert: (self count: #dropped in: after)
		equals: (#(#droppedByGuard #droppedByException #droppedByEpoch #droppedByCancellation #droppedByPressure)
			inject: 0
			into: [ :total :field | total + (self count: field in: after) ]).
	self assert: (self count: #accepted in: after) + (self count: #dropped in: after) <= (self count: #attempts in: after).
	self assert: (self count: #attempts in: after) <= (self count: #candidates in: after).
	self assert: (self delta: #candidates from: before to: after) >= 1.
	self assert: (self delta: #attempts from: before to: after) >= 1.
	self assert: (self delta: #accepted from: before to: after) >= 1
]

{ #category : #tests }
Level0DiagnosticsTest >> testAHeldAttemptIsListedByAttempts [
	| script var listed var answer |
	"ADR-022 N.1: attemptsSnapshot lists Level 0 attempts beside transactions' — kind #level0, the
	owner's pid, the state, the method's class and selector, the slot. The task diag0 issues a pure
	send and waits on it, held at #level0Completed until the test process has read
	RuntimeDiagnostics attempts (#listed0): a record of kind #level0 names the method's selector,
	#sumTo:. The listing reads counts and names, never the attempt's result. The test lists once
	diag0 waits on its attempt: the snapshot reads a process in its slot, and under the parallel
	executor another worker may still run diag0 when the hold arrives (slice WS-L1.2's
	adjustment of the skeleton)."
	self requireLevelZero.
	self forgetPredictions.
	script := ScheduleScript named: #heldAttemptListed.
	script checkpoint: #level0Completed for: 'diag0' occurrence: 1.
	script checkpoint: #listed0.
	script order: #listed0 before: #level0Completed.
	self runSchedule: script during: [
		| task |
		task := Task execute: [ Level0DiagnosticsTest heldAs: 'diag0' ].
		Checkpoint await: #level0Completed.
		self waitUntil: [ self isProcessNamed: 'diag0' waitingOn: #level0 ].
		"Repeated: the parked owner may be awake for nothing during a look (ADR-011 B.2)."
		self waitUntil: [
			listed := RuntimeDiagnostics attempts select: [ :row | row includes: #level0 ].
			listed notEmpty ].
		Checkpoint reach: #listed0.
		answer := task observation value ].
	self assert: 500500 equals: answer.
	self assert: (listed anySatisfy: [ :row | row includes: #sumTo: ])
]

{ #category : #tests }
Level0DiagnosticsTest >> testWithoutLevelZeroDoTurnsCandidacyOffForItsExtent [
	| candidatesAt var runs var before var answer var after |
	"ADR-022 N.1, F.2: RuntimeDiagnostics withoutLevelZeroDo: aBlock answers the block's value with
	candidacy off for its extent in this process — no candidate send is considered inside it, both
	runs being reference executions — and refuses a block that takes an argument with
	InvalidArgument before effect. The counts are the session's: the test reads them once the
	turns its code change started are over (forgetPredictions waits for them, slice WS-L1.2).
	Another process's candidacy can still fall inside the window (slice WS-K21): one an earlier
	test left running, beside this one under the parallel executor, counts in the session's
	candidates as this process's would. So the window around the block is taken again, up to 5
	times, until one counts no candidacy; with candidacy on, the block's own send would count in
	every window, whatever the predictor had learnt (N.1: a suppressed candidacy counts too).
	Between the windows the count is read with at: alone, its index taken before the predictor's
	reset."
	self requireLevelZero.
	candidatesAt := self class fields indexOf: #candidates.
	self forgetPredictions.
	runs := 0.
	[ before := RuntimeDiagnostics levelZero.
	  answer := RuntimeDiagnostics withoutLevelZeroDo: [ Level0Fixture sumTo: 1000 ].
	  after := RuntimeDiagnostics levelZero.
	  runs := runs + 1.
	  runs < 5 and: [ (after at: candidatesAt) > (before at: candidatesAt) ] ] whileTrue.
	self assert: 500500 equals: answer.
	self assert: 0 equals: (self delta: #candidates from: before to: after).
	self should: [ RuntimeDiagnostics withoutLevelZeroDo: [ :x | x ] ] raise: InvalidArgument
]

{ #category : #bodies }
Level0DiagnosticsTest class >> releasedSegmentOn: aCell [
	"A chain of one segment that writes aCell, released at the observation: answers f, 1."
	| f |
	f := Level0Fixture slowPure: 1.
	aCell at: 1 put: 1.
	^ f + 0
]

{ #category : #tests }
Level0DiagnosticsTest >> testTheChainsCountsAgreeAndCountAReleasedSegment [
	| cell before answer after |
	"ADR-028 R.1 (§21.6, §31): the chain's counts after liveAttempts — segments, released, recovered
	and its six causes, storesLogged, sharedReads, sharedWrites, writesReleased, resolvedByStepBound,
	resolvedAtPickEnd — are non-negative Integers that agree: the recoveries by cause sum to at most
	the recoveries — a recovery from the frontier after a barrier inside a storing primitive counts in
	recovered alone,
	R.1 naming no cause for it (slice WS-L2.1's departure 13) —, released and recovered segments are
	segments, released writes were buffered writes. A chain of one segment writing a shared cell,
	released at its observation, makes segments, released, sharedWrites and writesReleased grow."
	self requireBroadLevelZero.
	self forgetPredictions.
	cell := SharedStorage size: 1 initial: 0.
	before := RuntimeDiagnostics levelZero.
	answer := Level0DiagnosticsTest releasedSegmentOn: cell.
	after := RuntimeDiagnostics levelZero.
	self assert: 1 equals: answer.
	self assert: 1 equals: (cell at: 1).
	self assert: #broad equals: (self count: #mode in: after).
	self assert: (#(#recoveredByInterference #recoveredByDrop #recoveredByEpoch #recoveredByAuthority #recoveredByCancellation #recoveredByExhaustion)
			inject: 0
			into: [ :total :field | total + (self count: field in: after) ]) <= (self count: #recovered in: after).
	self assert: (self count: #released in: after) + (self count: #recovered in: after) <= (self count: #segments in: after).
	self assert: (self count: #writesReleased in: after) <= (self count: #sharedWrites in: after).
	#(#segments #released #sharedWrites #writesReleased) do: [ :field |
		self assert: (self delta: field from: before to: after) >= 1 description: field printString ]
]

{ #category : #tests }
Level0DiagnosticsTest >> testResetLevelZeroPredictorMakesASuppressedMethodACandidateAgain [
	| fixture taught answer reset after |
	"ADR-028 J.4 item 3, R.1 (corpus choice): a method whose attempts a guard drops is suppressed
	after its lessons — kept, since WS-L2.3, until the method changes, so moving the code epoch no
	longer forgets them —; RuntimeDiagnostics resetLevelZeroPredictor answers nil and forgets every
	worker's records and the shared table, after which the method is a candidate again: an attempt
	of it is issued. Under either form of the flag."
	self requireLevelZero.
	fixture := Level0Fixture datum: 1.
	RuntimeDiagnostics resetLevelZeroPredictor.
	Level0ProgressTest thrash: 20 reading: fixture.
	taught := RuntimeDiagnostics levelZero.
	Level0ProgressTest thrash: 5 reading: fixture.
	answer := RuntimeDiagnostics resetLevelZeroPredictor.
	reset := RuntimeDiagnostics levelZero.
	Level0ProgressTest thrash: 1 reading: fixture.
	after := RuntimeDiagnostics levelZero.
	self assert: answer isNil.
	self assert: (self count: #suppressed in: taught) >= 1.
	self assert: (self delta: #attempts from: reset to: after) >= 1
]
