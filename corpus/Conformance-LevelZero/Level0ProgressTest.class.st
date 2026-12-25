"Progress of restricted Level 0 (spec §26, §27.3–27.5; ADR-022 F.6, H.1–H.3, K.3): a workload
whose every attempt a guard drops completes, the predictor suppressing the method after its first
drop (§26.3: suppression; §27.5: disable unsuccessful speculation), with fewer attempts than sends
— thrashing cannot starve the continuation, which re-executes each dropped send inline (H.3); a
workload that observes every result at once never waits for an entry nobody runs — the
continuation helps, running an attempt no helper took itself (H.1, §27.3); and Level0Workload under
one worker (the gate runs the test under manytalk test --parallel --workers 1 --level0, every
attempt helped) answers the oracle's digest. These are the stage-7 gate's checks beside the matrix
(K.3), no rows; the thrash workload's time against the flag off is level0_costs' thrash row (G.1,
G.5 (iii)), not a test's. And a loop that observes nothing does not keep a send before it from
signalling: a live attempt is resolved within a bound of its owner's steps (§26.3; ADR-022 H.3 as
amended). Written by WS-D8.1 as skeletons with their assertions sketched, each
skipping until the slices it named had merged — WS-L1.1's attempts and helping path, WS-L1.2's
predictor and withoutLevelZeroDo:, WS-D8.2's workloads (round 2) —: all three run.

Broader Level 0's legs (spec §26, §35 item 20; ADR-028 B.7, J, K.5), each running only under
manytalk --level0=broad: a chain whose every segment a busy writer invalidates completes, the
issuing site suppressed after its recovery lessons (J.4 item 2) — fallback by inline execution,
never displaced (J.3) —; B.7's handshake, a buffered write reaching a peer that polls for it while
the owner polls for the peer's answer, completes under both executors, the chain resolved by its
step bound or at its pick's end (resolvedByStepBound, resolvedAtPickEnd: B.7's two cases apart
since slice WS-K13, ADR-029 K row 10) where the record as first written would deadlock; and one
worker,
every attempt helped, answers the oracle's digest over the workloads' chain kinds (K.3). Written by
WS-D9.1 as skeletons (ADR-028 N.3), each skipping until the slices it names have merged — WS-L2.1's
chain and its bound, WS-L2.3's recovery lessons, WS-D9.2's workloads, which removes the lines. The
busy writer's leg, the last of them, was strengthened by WS-L2.3 to show its lesson: the recoveries
come first, then the site opens no segment and recovers no more, while the same callee sent from
another site, pureSends:, still opens segments. Slice WS-K17 made the second phase a run of 70
sends repeated, up to 5 runs, until one opens no segment: a worker the test process ran on before
the lesson lasted takes it only at its next classification or its own next lesson (J.4 item 3)."
Class {
	#name : #Level0ProgressTest,
	#superclass : #Level0Case,
	#category : 'Conformance-LevelZero'
}

{ #category : #bodies }
Level0ProgressTest class >> thrash: aCount reading: aFixture [
	"aCount sends of a method whose every attempt meets a guard after its loop (Level0Kernels
	sumTo:thenDatumOf:), each result observed by the next addition: answers their total. Since
	slice WS-K18 the callee is Level0Kernels', a candidate by its own loop (H.2's cost hint):
	Level0Fixture's is no candidate — three sends, no loop —, so its sends ran inline and the
	attempts were those of its inner pure sumTo:, whose zero-overlap lessons are counted per worker."
	| var total |
	total := 0.
	1 to: aCount do: [ :i | total := total + (Level0Kernels sumTo: 500 thenDatumOf: aFixture) ].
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

{ #category : #bodies }
Level0ProgressTest class >> refusedBeforeALoopWithoutEnd [
	"A copy past the end, which signals, before a loop that never ends, since its step is 0: the
	handler's answer. Nothing in the loop observes the copy or is a barrier. The Array comes first,
	the task's first allocation: a process issues an attempt only once its home region exists
	(ADR-022 C.1 item 3)."
	Array new: 1.
	^ [ | var i |
		i := 0.
		'abc' copyFrom: 5 to: 9.
		[ i = 5 ] whileFalse: [ i := i + 0 ].
		i ] on: SubscriptOutOfBounds do: [ :e | e return: #refused ]
]

{ #category : #tests }
Level0ProgressTest >> testALoopWithoutEndDoesNotKeepASendFromSignalling [
	| before answer after |
	"§26.3, 'if speculation prevents advancement, the runtime eventually suppresses or constrains it
	and supplies a progress-capable path' (ADR-022 H.3 as amended; ADR-028 B.7 under broader Level
	0): the reference execution signals at the copy and never comes to the loop. The process is a
	task, whose loop no step budget ends. Its attempt is resolved after LEVEL0_LIVE_STEPS steps of
	the loop, and the send signals in its place."
	self requireLevelZero.
	self forgetPredictions.
	before := RuntimeDiagnostics levelZero.
	answer := (Task execute: [ Level0ProgressTest refusedBeforeALoopWithoutEnd ]) observation value.
	after := RuntimeDiagnostics levelZero.
	self assert: #refused equals: answer.
	self assert: (self delta: #rewinds from: before to: after) >= 1.
	self assert: 0 equals: (self count: #liveAttempts in: after)
]

{ #category : #tests }
Level0ProgressTest >> testAThrashingWorkloadCompletesWithItsMethodSuppressed [
	| fixture before total after |
	"§26.3, §27.5 (ADR-022 H.2, H.3, F.6 'progress'): 100 sends of Level0Kernels
	sumTo:thenDatumOf:, whose attempts a guard drops after 500 steps of pure work — the read of an
	ordinary object's datum —, complete with the reference execution's total. The predictor
	suppresses the method after its first drop, so the session tried fewer attempts than there were
	sends, counted at least one guard drop and at least one suppression, and every dropped send was
	re-executed inline at its position. A drop's lesson goes to the table the workers share (ADR-028
	J.4 item 3), so a worker builds on the others' drops wherever the test process runs. Until
	slice WS-K18 the sends were Level0Fixture's, no candidate, and the count of attempts rested on
	the inner pure send's zero-overlap run, which is per worker: in a debug build whose owner waited
	for every attempt, moving to the helper's worker each time, it was tried about 100 times
	(check.sh on the owner's Windows machine, about 1 session in 20)."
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
	self requireLevelZero.
	self forgetPredictions.
	oracle := RuntimeDiagnostics withoutLevelZeroDo: [ (Level0Workload seed: 1) digest ].
	before := RuntimeDiagnostics levelZero.
	flagged := (Level0Workload seed: 1) digest.
	after := RuntimeDiagnostics levelZero.
	self assert: oracle equals: flagged.
	self assert: (self delta: #accepted from: before to: after) + (self delta: #dropped from: before to: after) > 0
]

{ #category : #bodies }
Level0ProgressTest class >> invalidated: aCount reading: aCell writing: aSink [
	"aCount candidate sends, each segment writing aSink — the chain's first buffered write — and then
	reading aCell, a read placed at the segment's release and validated there (ADR-028 D.3 step 2),
	which a busy writer keeps changing: answers the sum of the sends' results, aCount."
	| var total |
	total := 0.
	1 to: aCount do: [ :i |
		| f |
		f := Level0Fixture slowPure: 1.
		aSink at: 1 put: i.
		aSink at: 2 put: (aCell at: 1).
		total := total + f ].
	^ total
]

{ #category : #bodies }
Level0ProgressTest class >> busyWriterOf: aCell until: aStop [
	"The busy writer: increments aCell until aStop's flag is set, yielding between its writes."
	[ (aStop at: 1) = 0 ] whileTrue: [
		aCell at: 1 put: (aCell at: 1) + 1.
		Processor yield ].
	^ #stopped
]

{ #category : #bodies }
Level0ProgressTest class >> pureSends: aCount [
	"aCount candidate sends of Level0Fixture slowPure: 1 from this method's own loop — another site
	of the callee that invalidated:reading:writing: sends —, each result observed by the next
	addition: answers their sum, aCount."
	| var total |
	total := 0.
	1 to: aCount do: [ :i | total := total + (Level0Fixture slowPure: 1) ].
	^ total
]

{ #category : #bodies }
Level0ProgressTest class >> handshakeOwnerOf: aFlag ack: anAck [
	"B.7's owner: a candidate send opens a chain, the segment buffers flag := 1, then polls ack in a
	loop with no barrier — every poll a recorded read, the read set's filter keeping the logs from
	growing. Only the chain's step bound resolves it, publishing flag, which the peer waits for
	before it sets ack. Answers f, 1. An Array comes first, the task's first allocation: a process
	issues an attempt only once its home region exists (ADR-022 C.1 item 3)."
	| f |
	Array new: 1.
	f := Level0Fixture slowPure: 1.
	aFlag at: 1 put: 1.
	[ (anAck at: 1) = 1 ] whileFalse: [ ].
	^ f + 0
]

{ #category : #bodies }
Level0ProgressTest class >> handshakePeerOf: aFlag ack: anAck [
	"B.7's peer: waits for flag, then sets ack. Answers #acked."
	[ (aFlag at: 1) = 1 ] whileFalse: [ Processor yield ].
	anAck at: 1 put: 1.
	^ #acked
]

{ #category : #tests }
Level0ProgressTest >> testABusyWriterInvalidatingEverySegmentCompletesWithTheSiteSuppressed [
	| segmentsAt releasedAt interferenceAt cell sink stop writer before first taught var runs var rest
	  var from var after var unexplained elsewhere |
	"§26.1–26.3, §35 item 20 (ADR-028 J.1–J.4, L.5): candidate sends whose segments each read a cell
	a busy writer keeps incrementing, after the chain's first buffered write: a release validates
	the read and fails, the segment is recovered by interference and re-executed inline (J.3:
	fallback never displaced), and each recovery's lesson backs the issuing site off as a drop does
	(J.4 item 2) — suppressed for 2, then 4 candidacies, then until the callee changes —, so after
	its first sends the site is suppressed and the later ones run inline. The workload completes
	with the reference execution's total within the test's limit, L.5's bound on the thrash. The
	order shows the lesson (slice WS-L2.3): the first 30 sends recover by interference, and a run
	of the next 70 recovers no more and opens no segment, each a candidacy the predictor
	suppressed; and the suppression is the site's, not a zero-overlap or drop lesson of the
	method's: the same callee sent from another site, pureSends:, still opens segments.
	Why the 70 may run again (slice WS-K17; J.4 item 3): the view of a lesson is per worker. The
	worker that learnt it holds it at once; another takes the workers' shared lesson only at its
	next classification of the callee or from its own next lesson there (the predictor is advice,
	shared lazily). The test process moves to a helper's worker when it waits for its attempt, so a
	worker it ran on before the lesson lasted may let one later candidacy through: a segment that
	recovers by interference and teaches that worker (0.4.0's Windows gate: about 2 seeds in 10 000
	with another session beside it). So the 70 sends run again, up to 5 runs, until a run opens no
	segment; every segment of a run before it, the documented rule's stale worker, was released —
	nothing wrote the cell during it, and it taught nothing — or recovered by interference,
	teaching that worker: both sound outcomes under J.4 items 2 and 3. The clean run carries J.4
	item 2's assertions. Between the runs the counts are read with at: alone, since a send of
	delta:from:to: there is a candidate itself, whose segments the next run would count; the
	indices are taken before the predictor's reset, so that their indexOf: sends, candidates too,
	leave no lesson and no segment inside the test's records."
	self requireBroadLevelZero.
	segmentsAt := self class fields indexOf: #segments.
	releasedAt := self class fields indexOf: #released.
	interferenceAt := self class fields indexOf: #recoveredByInterference.
	self forgetPredictions.
	cell := SharedStorage size: 1 initial: 0.
	sink := SharedStorage size: 2 initial: 0.
	stop := SharedStorage size: 1 initial: 0.
	writer := Task execute: [ Level0ProgressTest busyWriterOf: cell until: stop ].
	before := RuntimeDiagnostics levelZero.
	first := Level0ProgressTest invalidated: 30 reading: cell writing: sink.
	taught := RuntimeDiagnostics levelZero.
	runs := 0.
	rest := 0.
	unexplained := 0.
	after := taught.
	[ from := after.
	  rest := rest + (Level0ProgressTest invalidated: 70 reading: cell writing: sink).
	  after := RuntimeDiagnostics levelZero.
	  runs := runs + 1.
	  unexplained := unexplained + ((after at: segmentsAt) - (from at: segmentsAt))
		- ((after at: releasedAt) - (from at: releasedAt))
		- ((after at: interferenceAt) - (from at: interferenceAt)).
	  runs < 5 and: [ (after at: segmentsAt) > (from at: segmentsAt) ] ] whileTrue.
	stop at: 1 put: 1.
	self assert: #stopped equals: writer observation value.
	self assert: 30 + (70 * runs) equals: first + rest.
	self assert: 70 equals: (sink at: 1).
	self assert: (self delta: #recoveredByInterference from: before to: taught) >= 1.
	self assert: 0 equals: unexplained.
	self assert: 0 equals: (self delta: #recoveredByInterference from: from to: after).
	self assert: 0 equals: (self delta: #segments from: from to: after).
	self assert: (self delta: #suppressed from: from to: after) >= 70.
	elsewhere := RuntimeDiagnostics levelZero.
	self assert: 10 equals: (Level0ProgressTest pureSends: 10).
	self assert: (self delta: #segments from: elsewhere to: RuntimeDiagnostics levelZero) >= 1
]

{ #category : #tests }
Level0ProgressTest >> testABufferedWriteReachesAPollingPeer [
	| flag ack before peer owner after |
	"B.7 (§26.1, §26.4, §21.4's infinite traces; the review's finding 1), under both executors: the
	owner's segment buffers flag := 1 and then polls ack, which a peer sets only once it sees flag.
	Nothing in the owner's loop is a barrier, so the chain is resolved by its bound — the owner's
	steps since the chain's first buffered write reaching LEVEL0_CHAIN_STEPS, or its worker given up
	with a write buffered —, flag is published, the peer acks and both finish within the test's
	limit, where a chain held for ever would leave both spinning while the reference execution
	finishes."
	self requireBroadLevelZero.
	self forgetPredictions.
	flag := SharedStorage size: 1 initial: 0.
	ack := SharedStorage size: 1 initial: 0.
	before := RuntimeDiagnostics levelZero.
	peer := Task execute: [ Level0ProgressTest handshakePeerOf: flag ack: ack ].
	owner := Task execute: [ Level0ProgressTest handshakeOwnerOf: flag ack: ack ].
	self assert: 1 equals: owner observation value.
	self assert: #acked equals: peer observation value.
	after := RuntimeDiagnostics levelZero.
	self assert: 1 equals: (flag at: 1).
	self assert: 1 equals: (ack at: 1).
	self assert: (self delta: #resolvedByStepBound from: before to: after)
			+ (self delta: #resolvedAtPickEnd from: before to: after) >= 1
]

{ #category : #tests }
Level0ProgressTest >> testOneWorkerAnswersTheOraclesDigestOverTheChainsKinds [
	| kinds oracle before flagged after |
	"ADR-028 K.5 (§35 item 20), J.1: under one worker every attempt is helped, and the workload's
	chain kinds — stores, shared and recovered (K.3; WS-D9.2 adds them to Level0Workload) — answer
	the oracle's digest under --level0=broad, the oracle's run inside withoutLevelZeroDo:, the
	flagged run having opened segments. The stage-8 gate runs this test under --parallel --workers 1
	--level0=broad (N.4 step 3); under more workers it checks the same digests."
	self requireBroadLevelZero.
	self forgetPredictions.
	kinds := #(#stores #shared #recovered).
	oracle := RuntimeDiagnostics withoutLevelZeroDo: [ (Level0Workload seed: 1 kinds: kinds) digest ].
	before := RuntimeDiagnostics levelZero.
	flagged := (Level0Workload seed: 1 kinds: kinds) digest.
	after := RuntimeDiagnostics levelZero.
	self assert: oracle equals: flagged.
	self assert: (self delta: #segments from: before to: after) > 0
]

{ #category : #bodies }
Level0ProgressTest class >> strayInto: aCell until: aStop noting: aSymbol [
	"Until aStop's flag is set: a send that signals ZeroDivide after its loop, and behind it accesses
	of aCell. The signal leaves the block, so the program never makes them; only the continuation that
	runs ahead of the send does, in a segment that the send's failure drops (§26.4). The predictor
	starts afresh each time, since it would suppress the site after the first drop. The first of these
	sends is noted as aSymbol once it is over. Answers the number of sends."
	| var sends |
	sends := 0.
	[ (aStop at: 1) = 0 ] whileTrue: [
		sends := sends + 1.
		RuntimeDiagnostics resetLevelZeroPredictor.
		[ | quotient |
		  quotient := Level0Kernels quotientsTo: 200 by: 0.
		  aCell at: 1 put: -1.
		  aCell at: 2 put: (aCell at: 1).
		  quotient + 0 ] on: ZeroDivide do: [ :error | error return: 0 ].
		sends = 1 ifTrue: [ self note: aSymbol ].
		Processor yield ].
	^ sends
]

{ #category : #waiting }
Level0ProgressTest >> awaitStraysSince: aRecord [
	"Yield until two more segments have been dropped than aRecord counts, and two more speculative
	writes made. Answer false when that has not happened after 200000 looks."
	1 to: 200000 do: [ :i | | now |
		now := RuntimeDiagnostics levelZero.
		((self delta: #recoveredByDrop from: aRecord to: now) >= 2
			and: [ (self delta: #sharedWrites from: aRecord to: now) >= 2 ]) ifTrue: [ ^ true ].
		Processor yield ].
	^ false
]

{ #category : #tests }
Level0ProgressTest >> testSpeculativeAccessesDoNotDiscardATransactionForever [
	<conforms: 'F-34.3-432'>
	"§34.3 'speculative accesses by candidates to the storage of a quiescent transaction not
	discarding it indefinitely' (§16.8.2). Two processes read and write the transaction's cell in
	segments that are always dropped, so in the program nobody but the transaction touches it. It
	begins when both have done so once. Each attempt waits, between its read and its write, until two
	more segments have been dropped and two more writes were speculated. The transaction publishes
	within the bound that the runtime states, 33 attempts, and no speculative value is ever seen."
	| cell stop strays var before var answer var after sends attempts numbers |
	self requireBroadLevelZero.
	self forgetPredictions.
	cell := SharedStorage size: 2 initial: 0.
	stop := SharedStorage size: 1 initial: 0.
	strays := #(#strayedA432 #strayedB432) asArray collect: [ :name |
		Task execute: [ Level0ProgressTest strayInto: cell until: stop noting: name ] ].
	[
		Checkpoint await: #strayedA432.
		Checkpoint await: #strayedB432.
		before := RuntimeDiagnostics levelZero.
		answer := Transaction atomic: [ | old strayed |
			Level0ProgressTest note: #quiescent432.
			old := cell at: 1.
			strayed := self awaitStraysSince: RuntimeDiagnostics levelZero.
			cell at: 1 put: old + 1.
			{ self arrivalsAt: #quiescent432. strayed } ].
		after := RuntimeDiagnostics levelZero ] ensure: [ stop at: 1 put: 1 ].
	attempts := answer at: 1.
	sends := strays collect: [ :each | each observation value ].
	numbers := 'sends, attempts, cells, speculative writes, drops: ' , {
		sends. attempts. cell at: 1. cell at: 2.
		self delta: #sharedWrites from: before to: after.
		self delta: #recoveredByDrop from: before to: after } printString.
	self assert: (answer at: 2) description: 'nobody strayed beside the last attempt; ' , numbers.
	self assert: (sends allSatisfy: [ :each | each > 0 ]) description: 'a process sent nothing; ' , numbers.
	self assert: attempts <= 33 description: 'more than 33 attempts; ' , numbers.
	self assert: (cell at: 1) = 1 description: 'the first cell is not 1; ' , numbers.
	self assert: (cell at: 2) = 0 description: 'a speculative value was seen; ' , numbers
]
