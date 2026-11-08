"The differential form (spec §21.4, §21.5, §34.2; ADR-022 F.2, F.3, K.1's form differential, K.3):
in one process, a seeded Level0Workload — or one family of its run — runs twice, once under the
session's flag and once inside RuntimeDiagnostics withoutLevelZeroDo:, which turns candidacy off
for the block's extent in this process, both runs reference-equivalent, and the two digests are
equal: the committed projection's visible content of a pure workload (its results' printStrings,
the hash facts of the pairs it compares, never a hash value, which the two runs draw differently,
and the classes of the exceptions it handled; F.1, F.3). The counters show that the flagged run
attempted (accepted + dropped > 0), so the comparison is never vacuous, and each family's test
shows what the family is for: the thrash workload's method suppressed after its guard's drop
(H.2), the signalling kernels dropped with the cause exception and their handlers run in the
issuing frame (§25.4), the guarded kernels' drops rewinding the long prefix (C.7), the corpus's
own methods answering as without the flag. Both executors, over seeds, under MANYTALK_GC_STRESS
(the stage-7 gate, scripts/stage7-gate.sh); the second level of the comparison — every test's
outcome across sessions with and without the flag, and every workload's digest under manytalk run
— is tools/level0_diff.py's. These are the stage-7 gate's checks beside the matrix (K.3), no
rows. WS-D8.1 wrote the first two as skeletons with the form's shape (round 1); WS-D8.2 filled
F.3's workloads and wrote the four family tests (round 2), and every one runs since WS-L1.2's
withoutLevelZeroDo: merged.

Broader Level 0's kinds (ADR-028 K.3, N.3), each test running only under manytalk --level0=broad:
stores (independent pure sends separated by owned stores — instance variables, var cells, an Array
the method made —, so that segments open and are released), shared (sends separated by shared
reads and writes of the process's own cells, single-process: no interference, every release
succeeding) and recovered (a callee a guard drops after its segment stored owned and buffered
shared state, so that the recovery's undo and truncation run), each digest compared in one process
with withoutLevelZeroDo: as above; and the interfering workload, Level0InterferenceWorkload seed:
(corpus choice), writer processes and chains over a few shared cells checked by the invariants it
checks itself under --parallel (every value read was written, a process's successive reads of one
location never go back in its writer's sequence, each written value published once, every
location's final value its last writer's last), the trace check over its recorder's log being
tools/level0_diff.py trace's (K.2). Written by WS-D9.1 as skeletons; WS-D9.2 added the kinds
(Level0Workload seed:kinds:) and the interfering workload (Level0InterferenceWorkload seed:, over
the seeds 1 to 4 in its leg) and removed the lines."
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

{ #category : #running }
Level0WorkloadTest >> deltasOf: aFamily seed: anInteger [
	"The differential comparison of one family of seed anInteger's run (F.2): the family's result
	inside withoutLevelZeroDo: and under the flag are equal by their printStrings, and the flagged
	run attempted; answers the counts' growth over the flagged run as { before. after }."
	| workload oracle before flagged after |
	workload := Level0Workload seed: anInteger.
	oracle := RuntimeDiagnostics withoutLevelZeroDo: [ (Level0WorkloadRun on: workload) perform: aFamily ].
	before := RuntimeDiagnostics levelZero.
	flagged := (Level0WorkloadRun on: workload) perform: aFamily.
	after := RuntimeDiagnostics levelZero.
	self assert: oracle printString equals: flagged printString.
	self assert: (self delta: #accepted from: before to: after) + (self delta: #dropped from: before to: after) > 0.
	^ Array with: before with: after
]

{ #category : #tests }
Level0WorkloadTest >> testEverySeedsDigestUnderTheFlagIsTheOraclesDigest [
	"ADR-022 F.2's first level over the workload's own seeds 1 to 8 (the runner's seeds vary the
	schedule): every seed's digest under the flag is the oracle's, and every flagged run attempted."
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
	self requireLevelZero.
	self forgetPredictions.
	self assert: ((Level0Workload seed: 191) run size) >= 2.
	self assertDigestOfSeed: 191
]

{ #category : #tests }
Level0WorkloadTest >> testTheThrashWorkloadIsSuppressedAndAnswersTheOraclesResult [
	"ADR-022 F.6 'progress', H.2 (§26.3, §27.5): the thrash family — twelve sends whose every
	attempt a guard drops, each observed at once — answers the oracle's total under the flag; the
	predictor suppressed the method after a guard's drop, so the flagged run counted a guard's drop
	and a suppression."
	self requireLevelZero.
	1 to: 4 do: [ :seed |
		| counts |
		self forgetPredictions.
		counts := self deltasOf: #thrash seed: seed.
		self assert: (self delta: #droppedByGuard from: counts first to: counts last) >= 1.
		self assert: (self delta: #suppressed from: counts first to: counts last) >= 1 ]
]

{ #category : #tests }
Level0WorkloadTest >> testTheSignallingKernelsDropAndTheirHandlersAnswer [
	"ADR-022 F.3, C.4, C.7 (§25.4): the signals family's kernels signal ZeroDivide,
	SubscriptOutOfBounds and MessageNotUnderstood after their loops; under the flag each attempt
	that met its signal was dropped with the cause exception and the send re-executed inline,
	where the issuing frame's handler answered the exception's class name — the oracle's result."
	self requireLevelZero.
	1 to: 4 do: [ :seed |
		| counts |
		self forgetPredictions.
		counts := self deltasOf: #signals seed: seed.
		self assert: (self delta: #droppedByException from: counts first to: counts last) >= 1 ]
]

{ #category : #tests }
Level0WorkloadTest >> testTheGuardedKernelsRewindTheLongPrefix [
	"ADR-022 C.7 (§23.7.4): the prefix family issues two sends whose attempts a guard drops after
	their loops, then reads an ordinary object's datum and a shared cell and computes before its
	observation; under the flag the drops rewound the frame to the send — the prefix's reads
	discarded and read again by the replay — and the family answers the oracle's result."
	self requireLevelZero.
	1 to: 4 do: [ :seed |
		| counts |
		self forgetPredictions.
		counts := self deltasOf: #prefix seed: seed.
		self assert: (self delta: #droppedByGuard from: counts first to: counts last) >= 1.
		self assert: (self delta: #rewinds from: counts first to: counts last) >= 1 ]
]

{ #category : #tests }
Level0WorkloadTest >> testTheCorpusMethodsAnswerTheOraclesResult [
	"ADR-022 F.3: the corpus family sends the corpus's own pure methods sampled by their selectors
	— each of the four pairs of sites drawn over the seeds 1 to 8 — and answers the oracle's result
	under the flag, its flagged runs attempting."
	self requireLevelZero.
	1 to: 8 do: [ :seed |
		self forgetPredictions.
		self deltasOf: #corpus seed: seed ]
]

{ #category : #running }
Level0WorkloadTest >> assertDigestOfKind: aSymbol seed: anInteger [
	"The differential comparison of one chain kind and seed (ADR-028 K.3; F.2's first level): the
	oracle's digest, inside withoutLevelZeroDo:, and the flagged run's are equal, and the flagged run
	opened segments. Answers the records before and after the flagged run, { before. after }."
	| oracle before flagged after |
	oracle := RuntimeDiagnostics withoutLevelZeroDo: [ (Level0Workload seed: anInteger kinds: (Array with: aSymbol)) digest ].
	before := RuntimeDiagnostics levelZero.
	flagged := (Level0Workload seed: anInteger kinds: (Array with: aSymbol)) digest.
	after := RuntimeDiagnostics levelZero.
	self assert: oracle equals: flagged.
	self assert: (self delta: #segments from: before to: after) > 0.
	^ Array with: before with: after
]

{ #category : #tests }
Level0WorkloadTest >> testTheStoresKindAnswersTheOraclesDigest [
	| records |
	"K.3's stores kind (ADR-028 C.1): owned stores between independent pure sends open segments,
	whose stores are logged, and with no recovery every segment is released; the digest is the
	oracle's."
	self requireBroadLevelZero.
	self forgetPredictions.
	records := self assertDigestOfKind: #stores seed: 1.
	self assert: (self delta: #storesLogged from: (records at: 1) to: (records at: 2)) >= 1.
	self assert: (self delta: #released from: (records at: 1) to: (records at: 2)) >= 1
]

{ #category : #tests }
Level0WorkloadTest >> testTheSharedKindAnswersTheOraclesDigest [
	| records |
	"K.3's shared kind (ADR-028 C.2, D.3): shared reads and writes of the process's own cells between
	the sends, single-process, so every release succeeds — writes released, none recovered by
	interference —, and the digest is the oracle's."
	self requireBroadLevelZero.
	self forgetPredictions.
	records := self assertDigestOfKind: #shared seed: 1.
	self assert: (self delta: #writesReleased from: (records at: 1) to: (records at: 2)) >= 1.
	self assert: 0 equals: (self delta: #recoveredByInterference from: (records at: 1) to: (records at: 2))
]

{ #category : #tests }
Level0WorkloadTest >> testTheRecoveredKindAnswersTheOraclesDigest [
	| records |
	"K.3's recovered kind (ADR-028 D.4): a callee a guard drops after its segment stored owned and
	buffered shared state — the recovery replays the undo log and truncates the redo buffer —, and
	the digest is still the oracle's."
	self requireBroadLevelZero.
	self forgetPredictions.
	records := self assertDigestOfKind: #recovered seed: 1.
	self assert: (self delta: #recoveredByDrop from: (records at: 1) to: (records at: 2)) >= 1
]

{ #category : #tests }
Level0WorkloadTest >> testTheInterferingWorkloadKeepsItsInvariants [
	"K.3's interfering workloads (§21.5: their outcomes differ legally from run to run, so no digest):
	Level0InterferenceWorkload seed: 1's writers and chains over a few shared cells, every value a
	unique SmallInteger, checked by the invariants the workload checks itself — every value read was
	written, successive reads never go back, each value published once, every final value the last
	writer's last —, under either executor and over seeds; no violation. The seeds 1 to 4 draw
	different cells, processes and iterations; the runner's seeds vary the schedule. The trace check
	of the same run's level0-trace log is tools/level0_diff.py trace's (K.2)."
	| before after |
	self requireBroadLevelZero.
	before := RuntimeDiagnostics levelZero.
	1 to: 4 do: [ :seed |
		| workload violations |
		self forgetPredictions.
		workload := Level0InterferenceWorkload seed: seed.
		violations := workload violations.
		self assert: violations isEmpty description: 'seed ' , seed printString , ': ' , violations printString ].
	after := RuntimeDiagnostics levelZero.
	self assert: (self delta: #segments from: before to: after) > 0.
	self assert: (self delta: #writesReleased from: before to: after) > 0
]
