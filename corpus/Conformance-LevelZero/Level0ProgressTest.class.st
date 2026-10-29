"Progress of restricted Level 0 (spec §26, §27.3–27.5; ADR-022 F.6, H.1–H.3, K.3): a workload
whose every attempt a guard drops completes, the predictor suppressing the method after its first
drop (§26.3: suppression; §27.5: disable unsuccessful speculation), with fewer attempts than sends
— thrashing cannot starve the continuation, which re-executes each dropped send inline (H.3); a
workload that observes every result at once never waits for an entry nobody runs — the
continuation helps, running an attempt no helper took itself (H.1, §27.3); and Level0Workload under
one worker (the gate runs the test under manytalk test --parallel --workers 1 --level0, every
attempt helped) answers the oracle's digest. These are the stage-7 gate's checks beside the matrix
(K.3), no rows; the thrash workload's time against the flag off is level0_costs' thrash row (G.1,
G.5 (iii)), not a test's. Written by WS-D8.1 as skeletons with their assertions sketched; each
skips until the slices it names have merged — WS-L1.1's attempts and helping path, WS-L1.2's
predictor and withoutLevelZeroDo:, WS-D8.2's workloads."
Class {
	#name : #Level0ProgressTest,
	#superclass : #Level0Case,
	#category : 'Conformance-LevelZero'
}

{ #category : #bodies }
Level0ProgressTest class >> thrash: aCount reading: aFixture [
	"aCount sends of a method whose every attempt meets a guard after its loop (Level0Fixture
	sumTo:thenDatumOf:), each result observed by the next addition: answers their total."
	| var total |
	total := 0.
	1 to: aCount do: [ :i | total := total + (Level0Fixture sumTo: 500 thenDatumOf: aFixture) ].
	^ total
]

{ #category : #bodies }
Level0ProgressTest class >> observeAtOnce: aCount [
	"aCount pure sends, each result observed at once by the next addition: answers their total."
	| var total |
	total := 0.
	1 to: aCount do: [ :i | total := total + (Level0Fixture sumTo: 100) ].
	^ total
]

{ #category : #tests }
Level0ProgressTest >> testAThrashingWorkloadCompletesWithItsMethodSuppressed [
	| fixture before total after |
	"§26.3, §27.5 (ADR-022 H.2, H.3, F.6 'progress'): 100 sends of Level0Fixture
	sumTo:thenDatumOf:, whose attempts a guard drops after 500 steps of pure work — the read of an
	ordinary object's datum —, complete with the reference execution's total. The predictor
	suppresses the method after its first drop, so the session tried fewer attempts than there were
	sends, counted at least one guard drop and at least one suppression, and every dropped send was
	re-executed inline at its position."
	self skip: 'needs WS-L1.1, WS-L1.2 (ADR-022 L)'.
	self requireLevelZero.
	self forgetPredictions.
	fixture := Level0Fixture datum: 1.
	before := RuntimeDiagnostics levelZero.
	total := Level0ProgressTest thrash: 100 reading: fixture.
	after := RuntimeDiagnostics levelZero.
	self assert: 100 * (125250 + 1) equals: total.
	self assert: (self delta: #droppedByGuard from: before to: after) >= 1.
	self assert: (self delta: #suppressed from: before to: after) >= 1.
	self assert: (self delta: #attempts from: before to: after) < 100.
	self assert: (self delta: #rewinds from: before to: after) >= (self delta: #droppedByGuard from: before to: after)
]

{ #category : #tests }
Level0ProgressTest >> testObservingAtOnceNeverWaitsForAnEntryNobodyRuns [
	| before total after |
	"§27.3 'the waiting worker runs the attempt itself' (ADR-022 H.1, C.5): 50 pure sends, each
	result observed at once, complete with the reference execution's total — an observation finding
	its attempt issued and untaken claims it and runs it on its own worker, so no observation waits
	for an entry nobody runs, under either executor; the counters count observations that helped or
	waited, and no attempt lives afterwards."
	self skip: 'needs WS-L1.1 (ADR-022 L)'.
	self requireLevelZero.
	self forgetPredictions.
	before := RuntimeDiagnostics levelZero.
	total := Level0ProgressTest observeAtOnce: 50.
	after := RuntimeDiagnostics levelZero.
	self assert: 50 * 5050 equals: total.
	self assert: (self delta: #helped from: before to: after) + (self delta: #waited from: before to: after) >= 1.
	self assert: 0 equals: (self count: #liveAttempts in: after)
]

{ #category : #tests }
Level0ProgressTest >> testOneWorkerAnswersTheOraclesDigest [
	| oracle before flagged after |
	"ADR-022 F.6 'progress': under one worker every attempt is helped — no helper exists beside the
	continuation's worker — and Level0Workload's digest under the flag is the oracle's, its run
	inside withoutLevelZeroDo:. The stage-7 gate runs this test under --parallel --workers 1
	--level0; under more workers it checks the same digests."
	self skip: 'needs WS-L1.1, WS-L1.2, WS-D8.2 (ADR-022 L)'.
	self requireLevelZero.
	self forgetPredictions.
	oracle := RuntimeDiagnostics withoutLevelZeroDo: [ (Level0Workload seed: 1) digest ].
	before := RuntimeDiagnostics levelZero.
	flagged := (Level0Workload seed: 1) digest.
	after := RuntimeDiagnostics levelZero.
	self assert: oracle equals: flagged.
	self assert: (self delta: #accepted from: before to: after) + (self delta: #dropped from: before to: after) > 0
]
