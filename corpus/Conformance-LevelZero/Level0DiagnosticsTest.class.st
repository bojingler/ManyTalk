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
attempt, withoutLevelZeroDo:) have merged."
Class {
	#name : #Level0DiagnosticsTest,
	#superclass : #Level0Case,
	#category : 'Conformance-LevelZero'
}

{ #category : #bodies }
Level0DiagnosticsTest class >> heldAs: aRole [
	"The issuing process of the attempts leg: named for its role, it issues a pure send whose result
	it returns, waiting on the attempt the script holds."
	self named: aRole.
	^ Level0Fixture sumTo: 1000
]

{ #category : #tests }
Level0DiagnosticsTest >> testTheRecordCountsAnAcceptedAttempt [
	| before sum after |
	"ADR-022 N.1, N.3: the record's shape — fifteen fields, the mode #restricted first, then counts,
	each a non-negative Integer; the drops by cause sum to the drops, accepted and dropped attempts
	are attempts, attempts are candidates — and a pure send accepted: candidates, attempts and
	accepted grew."
	self skip: 'needs WS-L1.1 (ADR-022 L)'.
	self requireLevelZero.
	self forgetPredictions.
	before := RuntimeDiagnostics levelZero.
	sum := Level0Fixture sumTo: 1000.
	after := RuntimeDiagnostics levelZero.
	self assert: 500500 equals: sum.
	self assert: 15 equals: after size.
	self assert: #restricted equals: (self count: #mode in: after).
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
	#sumTo:. The listing reads counts and names, never the attempt's result."
	self skip: 'needs WS-L1.1, WS-L1.2 (ADR-022 L)'.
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
		listed := RuntimeDiagnostics attempts select: [ :row | row includes: #level0 ].
		Checkpoint reach: #listed0.
		answer := task observation value ].
	self assert: 500500 equals: answer.
	self assert: (listed anySatisfy: [ :row | row includes: #sumTo: ])
]

{ #category : #tests }
Level0DiagnosticsTest >> testWithoutLevelZeroDoTurnsCandidacyOffForItsExtent [
	| before answer after |
	"ADR-022 N.1, F.2: RuntimeDiagnostics withoutLevelZeroDo: aBlock answers the block's value with
	candidacy off for its extent in this process — no candidate send is considered inside it, both
	runs being reference executions — and refuses a block that takes an argument with
	InvalidArgument before effect."
	self skip: 'needs WS-L1.1, WS-L1.2 (ADR-022 L)'.
	self requireLevelZero.
	self forgetPredictions.
	before := RuntimeDiagnostics levelZero.
	answer := RuntimeDiagnostics withoutLevelZeroDo: [ Level0Fixture sumTo: 1000 ].
	after := RuntimeDiagnostics levelZero.
	self assert: 500500 equals: answer.
	self assert: 0 equals: (self delta: #candidates from: before to: after).
	self should: [ RuntimeDiagnostics withoutLevelZeroDo: [ :x | x ] ] raise: InvalidArgument
]
