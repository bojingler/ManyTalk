"The differential form (spec §21.4, §21.5, §34.2; ADR-022 F.2, F.3, K.1's form differential, K.3):
in one process, a seeded Level0Workload runs twice — once under the session's flag, once inside
RuntimeDiagnostics withoutLevelZeroDo:, which turns candidacy off for the block's extent in this
process, both runs reference-equivalent — and the two digests are equal: the committed projection's
visible content of a pure workload (its results' printStrings, the hash facts of the pairs it
compares, never a hash value, which the two runs draw differently, and the classes of the
exceptions it handled; F.1, F.3). The counters show that the flagged run attempted (accepted +
dropped > 0), so the comparison is never vacuous. Both executors, over seeds, under
MANYTALK_GC_STRESS (the stage-7 gate); the second level of the comparison, every test's outcome
across sessions with and without the flag, is tools/level0_diff.py's (WS-D8.2). These are the
stage-7 gate's checks beside the matrix (K.3), no rows. Written by WS-D8.1 as skeletons with the
form's shape; each skips until WS-L1.1 (the attempts), WS-L1.2 (withoutLevelZeroDo:) and WS-D8.2
(F.3's workloads in Level0Workload) have merged."
Class {
	#name : #Level0WorkloadTest,
	#superclass : #Level0Case,
	#category : 'Conformance-LevelZero'
}

{ #category : #running }
Level0WorkloadTest >> assertDigestOfSeed: anInteger [
	"The differential comparison of one seed (F.2): the oracle's digest — the workload inside
	withoutLevelZeroDo: — and the flagged run's are equal, and the flagged run attempted."
	| oracle before flagged after |
	oracle := RuntimeDiagnostics withoutLevelZeroDo: [ (Level0Workload seed: anInteger) digest ].
	before := RuntimeDiagnostics levelZero.
	flagged := (Level0Workload seed: anInteger) digest.
	after := RuntimeDiagnostics levelZero.
	self assert: oracle equals: flagged.
	self assert: (self delta: #accepted from: before to: after) + (self delta: #dropped from: before to: after) > 0
]

{ #category : #tests }
Level0WorkloadTest >> testEverySeedsDigestUnderTheFlagIsTheOraclesDigest [
	"ADR-022 F.2's first level over the workload's own seeds 1 to 8 (the runner's seeds vary the
	schedule): every seed's digest under the flag is the oracle's, and every flagged run attempted."
	self skip: 'needs WS-L1.1, WS-L1.2, WS-D8.2 (ADR-022 L)'.
	self requireLevelZero.
	self forgetPredictions.
	1 to: 8 do: [ :seed | self assertDigestOfSeed: seed ]
]

{ #category : #tests }
Level0WorkloadTest >> testBothReceiverShapesAnswerTheOraclesDigest [
	"ADR-022 F.3, C.1: the workload's kernels run as class-side sends — a class receiver — and as
	instance-side sends of an ordinary object whose methods never read its slots
	(NO_RECEIVER_READ); a seed whose kernels take both shapes answers the oracle's digest, and its
	flagged run attempted."
	self skip: 'needs WS-L1.1, WS-L1.2, WS-D8.2 (ADR-022 L)'.
	self requireLevelZero.
	self forgetPredictions.
	self assert: ((Level0Workload seed: 191) run size) >= 2.
	self assertDigestOfSeed: 191
]
