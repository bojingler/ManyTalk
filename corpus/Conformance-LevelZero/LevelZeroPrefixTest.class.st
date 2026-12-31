"The tests of broader Level 0's irrevocable-prefix rows (spec §34.3, §23.6, §23.7.1–23.7.6;
ADR-028 D, E, N.2; docs/maintain/conformance.md 'Stage 8 plan'): F-34.3-127 to F-34.3-130 and R-23.7.5-01,
each running only under manytalk --level0=broad (the plan's flags level0 and broad; without it —
under --level0 as without the flag — every test skips, saying so) and under both executors, the
reference executor with the value being the deterministic form (A.3, K.4).

The program is §23.7.5's, as D.7 runs it: process A sends a pure method (Level0Fixture slowPure:
1, slot 1: segment 1 opens), reads the shared cell input, writes x, sends a second (slot 2:
segment 2 opens, its rewind point after the write of x), reads anotherInput and writes y :=
r * 100 + s (§23.7.5's combine(r, s)); the observation f + g resolves the chain. Every cell is a
SharedStorage of its own, so that no two of them share an orec (C.3's conservative conflicts stay
out of the legs). Another process B, started before the chain and held at a note of its own that
the script orders after A's checkpoint (see below), writes while A is held at one of the chain's
runtime-internal checkpoints (R.2): #level0Validated (after the whole-chain validation, before the
first slot's resolution) or #level0Published (after a segment's release, before the next slot's
resolution). The legs:

- F-34.3-127, order interferenceAfterValidation —
  testWholeCandidateValidationDoesNotProtectTheSuffix: B writes anotherInput after the chain's
  validation; segment 1 is released, segment 2's release fails at its own validation and the
  segment is recovered (#level0Recovered, cause interference), never released with its stale read
  (D.2, §36: whole-candidate validation does not protect the suffix).
- F-34.3-128, two legs, one test per order — interferenceAfterRelease and dropAfterRelease: after
  segment 1's release of x (written as an increment, so that a repetition would show), an
  interference (a) and a guard's drop of slot 2's callee (b) each recover segment 2; x is written
  once, a watcher that read it after #level0Published keeps reading it after the recovery, and the
  suffix is re-executed (D.4, D.5).
- F-34.3-129, order writeAfterEstablishedRead — testAnEstablishedReadStaysValidDespiteALaterWrite:
  B writes input and anotherInput after segment 1's release; segment 2 is recovered and the
  re-executed suffix combines input's established 4, not B's 99 (D.6, §23.7.4's last paragraph).
- F-34.3-130, four legs (E.2): a released write standing after an ordinary ZeroDivide, its handler
  and its ensure: block seeing it; a cancellation during the resolution (order
  cancellationDuringResolution) delivered after the release, recovering only the unreleased
  segment; the same method inside Transaction atomic: rolled back by the exception; and, unordered,
  a writer of a released location ending with its writes and no OwnershipError — the order 'waits
  for the release, then proceeds' is level0_chain_model's property (N.3), since no checkpoint lies
  inside the one-step release.
- R-23.7.5-01, order normativeTransition — testTheNormativeTransitionExample: D.7's six steps on
  the checkpoint trace in order and the values of D.7's table, under both executors.

Written by WS-D9.1 as skeletons (ADR-028 N.2; ADR-022 K.2's practice): each test's first statement
skips, naming the slice it waits for — WS-L2.1, the chain (B, C, D, E) —, which removes the line
when it merges, adjusting what the mechanism as built asks of a script (as WS-L1.1 and WS-L1.2
adjusted WS-D8.1's). The reference order on the trace recorder's log (K.2) is checked beside these
tests: tools/level0_diff.py trace runs them under the level0-trace binary with --reference
--level0=broad over seeds and checks the log (slice WS-D9.2). The bodies are class-side, so that
no block sent to a boundary operation captures the test case; each issuing process is named for its
role (Level0Case).

Adjusted by WS-L2.1 when it removed the skip lines (the integrator's ruling): under --level0=broad
every process's resolution arrives at the chain's checkpoints — the runner's, an actor's, the
chains a body's own harness sends open before its region —, so another process is started by a
note the script orders after the owner's checkpoint for the owner's role, never by Checkpoint
await: of a Level 0 name, and the order assertions compare the role's passes (passesOf:), never
the global trace's occurrences of a Level 0 name."
Class {
	#name : #LevelZeroPrefixTest,
	#superclass : #Level0Case,
	#category : 'Conformance-LevelZero'
}

{ #category : #bodies }
LevelZeroPrefixTest class >> transitionAs: aRole input: input anotherInput: anotherInput x: x y: y [
	"§23.7.5's process A as D.7 runs it under --level0=broad: two segments, the first reading input
	and writing x, the second reading anotherInput and writing y := r * 100 + s; answers f + g, 3."
	| ending f r g s answer |
	ending := self begin: aRole.
	f := Level0Fixture slowPure: 1.
	r := input at: 1.
	x at: 1 put: r.
	g := Level0Fixture slowPure: 2.
	s := anotherInput at: 1.
	y at: 1 put: r * 100 + s.
	answer := f + g.
	self end: ending.
	^ answer
]

{ #category : #bodies }
LevelZeroPrefixTest class >> incrementAs: aRole input: input anotherInput: anotherInput x: x y: y [
	"F-34.3-128 (a)'s process A: D.7's program with x written as an increment, x := x + r, so that a
	repeated write would leave 2 * r where the reference execution leaves r; answers f + g, 3."
	| ending f r g s answer |
	ending := self begin: aRole.
	f := Level0Fixture slowPure: 1.
	r := input at: 1.
	x at: 1 put: (x at: 1) + r.
	g := Level0Fixture slowPure: 2.
	s := anotherInput at: 1.
	y at: 1 put: r * 100 + s.
	answer := f + g.
	self end: ending.
	^ answer
]

{ #category : #bodies }
LevelZeroPrefixTest class >> droppedSecondAs: aRole input: input anotherInput: anotherInput x: x y: y [
	"F-34.3-128 (b)'s process A: slot 2's callee, Level0Kernels tallyAfterSumTo:, reads the shared
	cell Tally after its loop — a guard inside its attempt (ADR-022 B.2, C.4) —, so slot 2 is
	dropped after segment 1's release and segment 2 recovered; the send then runs inline once and
	the suffix after it again. Answers f + g, 1 + 125257. (Level0Fixture sumTo:thenDatumOf: is no
	candidate under ADR-022 H.2's cost hint — three sends, no loop —, so it never drops.)"
	| ending f r g s answer |
	ending := self begin: aRole.
	f := Level0Fixture slowPure: 1.
	r := input at: 1.
	x at: 1 put: (x at: 1) + r.
	g := Level0Kernels tallyAfterSumTo: 500.
	s := anotherInput at: 1.
	y at: 1 put: r * 100 + s.
	answer := f + g.
	self end: ending.
	^ answer
]

{ #category : #bodies }
LevelZeroPrefixTest class >> write: aStorage value: anInteger afterNoting: aStart noting: aNote [
	"Process B: it notes aStart, which the script orders after A's arrival at one of the chain's
	checkpoints — for A's role, where A is held —, then writes anInteger into aStorage — an
	ordinary write, established at once — and notes aNote, which releases A. Not Checkpoint
	await: of a Level 0 name: under --level0=broad every process's resolution arrives at the
	chain's checkpoints, so an await of one returns on any of them (slice WS-L2.1's adjustment)."
	Checkpoint reach: aStart.
	aStorage at: 1 put: anInteger.
	Checkpoint reach: aNote.
	^ aNote
]

{ #category : #bodies }
LevelZeroPrefixTest class >> writeInput: input anotherInput: anotherInput afterNoting: aStart noting: aNote [
	"F-34.3-129's process B: after A's first release — aStart, ordered after it by the script — it
	writes input := 99 — a later write to a location whose read is established — and anotherInput
	:= 20, then notes aNote."
	Checkpoint reach: aStart.
	input at: 1 put: 99.
	anotherInput at: 1 put: 20.
	Checkpoint reach: aNote.
	^ aNote
]

{ #category : #bodies }
LevelZeroPrefixTest class >> watch: x starting: aStart noting: aNote again: anAgain [
	"F-34.3-128's watcher: once A has released segment 1 — aStart, which the script orders after
	A's #level0Published — it reads x and notes aNote; once A has recovered segment 2 — anAgain,
	ordered after A's #level0Recovered — it reads x again. Answers both readings as a read-only
	Array."
	| first second |
	Checkpoint reach: aStart.
	first := x at: 1.
	Checkpoint reach: aNote.
	Checkpoint reach: anAgain.
	second := x at: 1.
	^ (Array with: first with: second) asReadOnlyCopy
]

{ #category : #bodies }
LevelZeroPrefixTest class >> exceptionAs: aRole x: x [
	"F-34.3-130 (a)'s process: segment 1 writes x := 7, then the continuation divides by zero — a
	signal, a barrier (ADR-022 E.1 row 9): the chain is released first and the ZeroDivide signalled
	at its position, after the released write. Answers { the handler's reading of x. the ensure:
	block's. x afterwards } as a read-only Array; every block is made before the chain opens. The
	callee's result goes into a temporary of the protected block's own frame: a deferred result
	stored into one of the method's heap Context is a barrier that would resolve the chain before
	the write (slice WS-L2.1's finding 9; slice WS-D9.2's adjustment)."
	| ending var seen var ensured |
	ending := self begin: aRole.
	[ [ | f |
	    f := Level0Fixture slowPure: 1.
	    x at: 1 put: 7.
	    1 / 0 ] ensure: [ ensured := x at: 1 ] ]
		on: ZeroDivide
		do: [ :error |
			seen := x at: 1.
			error return: nil ].
	self end: ending.
	^ (Array with: seen with: ensured with: (x at: 1)) asReadOnlyCopy
]

{ #category : #bodies }
LevelZeroPrefixTest class >> transactionalExceptionAs: aRole x: x [
	"F-34.3-130 (c)'s process: the same writes inside Transaction atomic:, where no Level 0 attempt
	runs (ADR-028 I.4): the ZeroDivide aborts the transaction, which rolls the write of x back.
	Answers { the handler's answer. x afterwards } as a read-only Array."
	| ending outcome var f |
	ending := self begin: aRole.
	outcome := [ Transaction atomic: [
			f := Level0Fixture slowPure: 1.
			x at: 1 put: 7.
			1 / 0 ] ]
		on: ZeroDivide
		do: [ :error | error return: #aborted ].
	self end: ending.
	^ (Array with: outcome with: (x at: 1)) asReadOnlyCopy
]

{ #category : #bodies }
LevelZeroPrefixTest class >> cancellableAs: aRole x: x y: y [
	"F-34.3-130 (b)'s process: two segments, writing x := 7 and y := 8, inside an ensure: made
	before the chain opens, which notes #coord130bUnwinds as a cancellation unwinds it."
	self named: aRole.
	^ [ | f g |
	    f := Level0Fixture slowPure: 1.
	    x at: 1 put: 7.
	    g := Level0Fixture slowPure: 2.
	    y at: 1 put: 8.
	    f + g ] ensure: [ Level0Case note: #coord130bUnwinds ]
]

{ #category : #bodies }
LevelZeroPrefixTest class >> chainWriterAs: aRole x: x [
	"F-34.3-130 (d)'s chain: segment 1 writes x := 7, released at the observation; answers f, 1."
	| f |
	self named: aRole.
	f := Level0Fixture slowPure: 1.
	x at: 1 put: 7.
	^ f + 0
]

{ #category : #bodies }
LevelZeroPrefixTest class >> ordinaryWriterOf: x [
	"F-34.3-130 (d)'s ordinary writer: 200 writes of x, unordered against the chain's release; an
	orec the release holds makes a write wait, never fail (E.2's fourth bullet). Answers #done."
	1 to: 200 do: [ :i | x at: 1 put: 1000 + i ].
	^ #done
]

{ #category : #fixtures }
LevelZeroPrefixTest >> cell: anInteger [
	"A shared cell of its own holding anInteger: one SharedStorage per location, so that no two
	locations of a leg share an orec (ADR-028 C.3)."
	^ SharedStorage size: 1 initial: anInteger
]

{ #category : #tests }
LevelZeroPrefixTest >> testWholeCandidateValidationDoesNotProtectTheSuffix [
	<conforms: 'F-34.3-127'>
	| input anotherInput x y before script var answer var written after passes |
	"§34.3 F-34.3-127, order interferenceAfterValidation (§23.7.1, §36; ADR-028 D.1, D.2): A's chain
	of two segments is validated whole (#level0Validated); B writes anotherInput := 20, the
	location segment 2 read, after that validation and before segment 2's release — started by a
	note the script orders after A's validation, A held after segment 1's release until B's write.
	Validation is not publication: segment 1 is released (#level0Published; its read of input
	preceded the chain's first buffered write and stands where it was made, D.3 step 2), and segment
	2's release validates its read again, finds it stale and fails, so the segment is recovered
	(#level0Recovered, cause interference) and never released with its read of 10; the suffix
	re-executes, reads 20 and writes y := 420. The final state is the one D.7's order explains — x
	4, y 420, never 410."
	self requireBroadLevelZero.
	self forgetPredictions.
	input := self cell: 4.
	anotherInput := self cell: 10.
	x := self cell: 0.
	y := self cell: 0.
	before := RuntimeDiagnostics levelZero.
	script := ScheduleScript named: #interferenceAfterValidation.
	script checkpoint: #level0Validated for: 'prefix127' occurrence: 1.
	script checkpoint: #write127.
	script order: #level0Validated before: #write127.
	script checkpoint: #level0Published for: 'prefix127' occurrence: 1.
	script checkpoint: #interfered127.
	script order: #interfered127 before: #level0Published.
	script checkpoint: #level0Recovered for: 'prefix127' occurrence: 1.
	self runSchedule: script during: [
		| writer chain |
		writer := Task execute: [ LevelZeroPrefixTest write: anotherInput value: 20 afterNoting: #write127 noting: #interfered127 ].
		chain := Task execute: [ LevelZeroPrefixTest transitionAs: 'prefix127' input: input anotherInput: anotherInput x: x y: y ].
		answer := chain observation value.
		written := writer observation value ].
	after := RuntimeDiagnostics levelZero.
	self assert: 3 equals: answer.
	self assert: #interfered127 equals: written.
	self assert: 4 equals: (x at: 1).
	self assert: 420 equals: (y at: 1).
	passes := self passesOf: 'prefix127'.
	self assert: #level0Validated before: #interfered127 in: passes.
	self assert: #interfered127 before: #level0Recovered in: passes.
	self assert: #level0Published before: #level0Recovered in: passes.
	self assert: (self delta: #segments from: before to: after) >= 2.
	self assert: (self delta: #released from: before to: after) >= 1.
	self assert: (self delta: #recoveredByInterference from: before to: after) >= 1
]

{ #category : #tests }
LevelZeroPrefixTest >> testRecoveryPreservesThePublishedPrefixAfterAnInterference [
	<conforms: 'F-34.3-128'>
	| input anotherInput x y before script var answer var readings after passes |
	"§34.3 F-34.3-128, leg (a), order interferenceAfterRelease (§23.7.3; ADR-028 D.4, D.5): segment
	1 writes x := x + 4 and is released (#level0Published); A is held there while a watcher reads x
	(4) and then B writes anotherInput := 20. Segment 2's release fails and the segment is recovered
	(#level0Recovered, interference) from slot 2's rewind point, after the write of x: x is written
	once — 4, where a repetition of the increment would leave 8 —, never retracted — the watcher's
	reading after the recovery is still 4 —, and the suffix re-executed, y := 420."
	self requireBroadLevelZero.
	self forgetPredictions.
	input := self cell: 4.
	anotherInput := self cell: 10.
	x := self cell: 0.
	y := self cell: 0.
	before := RuntimeDiagnostics levelZero.
	script := ScheduleScript named: #interferenceAfterRelease.
	script checkpoint: #level0Published for: 'prefix128a' occurrence: 1.
	script checkpoint: #watch128a.
	script order: #level0Published before: #watch128a.
	script checkpoint: #xWatched128a.
	script checkpoint: #write128a.
	script order: #xWatched128a before: #write128a.
	script checkpoint: #interfered128a.
	script order: #interfered128a before: #level0Published.
	script checkpoint: #level0Recovered for: 'prefix128a' occurrence: 1.
	script checkpoint: #rewatch128a.
	script order: #level0Recovered before: #rewatch128a.
	self runSchedule: script during: [
		| watcher writer chain |
		watcher := Task execute: [ LevelZeroPrefixTest watch: x starting: #watch128a noting: #xWatched128a again: #rewatch128a ].
		writer := Task execute: [ LevelZeroPrefixTest write: anotherInput value: 20 afterNoting: #write128a noting: #interfered128a ].
		chain := Task execute: [ LevelZeroPrefixTest incrementAs: 'prefix128a' input: input anotherInput: anotherInput x: x y: y ].
		answer := chain observation value.
		writer observation value.
		readings := watcher observation value ].
	after := RuntimeDiagnostics levelZero.
	self assert: 3 equals: answer.
	self assert: #(4 4) asArray equals: readings asArray.
	self assert: 4 equals: (x at: 1).
	self assert: 420 equals: (y at: 1).
	passes := self passesOf: 'prefix128a'.
	self assert: #level0Accepted before: #write128a in: passes.
	self assert: #interfered128a before: #level0Published in: passes.
	self assert: #interfered128a before: #level0Recovered in: passes.
	self assert: (self delta: #released from: before to: after) >= 1.
	self assert: (self delta: #recoveredByInterference from: before to: after) >= 1
]

{ #category : #tests }
LevelZeroPrefixTest >> testRecoveryPreservesThePublishedPrefixAfterADrop [
	<conforms: 'F-34.3-128'>
	| input anotherInput x y before script var answer var readings after |
	"§34.3 F-34.3-128, leg (b), order dropAfterRelease (§23.6, §23.7.3; ADR-028 D.1 step 2, D.4 step
	5): segment 1 writes x := x + 4 and is released (#level0Published), A held there until a watcher
	has read x; slot 2's callee, Level0Kernels tallyAfterSumTo:, meets a guard — its read of a var
	class variable — and is dropped, so segment 2 is recovered (#level0Recovered, the drop's cause),
	the frame rewound to slot 2's send (#level0Rewound), which runs inline once, and the suffix
	re-executed — with no interference it reads anotherInput's 10 again, y := 410. x is written once
	(4, not 8) and the watcher's second reading is 4."
	self requireBroadLevelZero.
	self forgetPredictions.
	input := self cell: 4.
	anotherInput := self cell: 10.
	x := self cell: 0.
	y := self cell: 0.
	before := RuntimeDiagnostics levelZero.
	script := ScheduleScript named: #dropAfterRelease.
	script checkpoint: #level0Published for: 'prefix128b' occurrence: 1.
	script checkpoint: #watch128b.
	script order: #level0Published before: #watch128b.
	script checkpoint: #xWatched128b.
	script order: #xWatched128b before: #level0Published.
	script checkpoint: #level0Recovered for: 'prefix128b' occurrence: 1.
	script checkpoint: #level0Rewound for: 'prefix128b' occurrence: 1.
	script checkpoint: #rewatch128b.
	script order: #level0Recovered before: #rewatch128b.
	self runSchedule: script during: [
		| watcher chain |
		watcher := Task execute: [ LevelZeroPrefixTest watch: x starting: #watch128b noting: #xWatched128b again: #rewatch128b ].
		chain := Task execute: [ LevelZeroPrefixTest droppedSecondAs: 'prefix128b' input: input anotherInput: anotherInput x: x y: y ].
		answer := chain observation value.
		readings := watcher observation value ].
	after := RuntimeDiagnostics levelZero.
	self assert: 1 + 125257 equals: answer.
	self assert: #(4 4) asArray equals: readings asArray.
	self assert: 4 equals: (x at: 1).
	self assert: 410 equals: (y at: 1).
	self assert: #level0Published before: #level0Recovered in: (self passesOf: 'prefix128b').
	self assert: #level0Published before: #level0Rewound in: (self passesOf: 'prefix128b').
	self assert: (self delta: #recoveredByDrop from: before to: after) >= 1.
	self assert: (self delta: #rewinds from: before to: after) >= 1
]

{ #category : #tests }
LevelZeroPrefixTest >> testAnEstablishedReadStaysValidDespiteALaterWrite [
	<conforms: 'F-34.3-129'>
	| input anotherInput x y before script var answer after |
	"§34.3 F-34.3-129, order writeAfterEstablishedRead (§23.7.4's last paragraph; ADR-028 D.6): segment
	1 reads input (4) — before the chain's first buffered write, so placed where it was made — and is
	released (#level0Published); held there, A lets B write input := 99 and anotherInput := 20.
	Segment 2's release fails on anotherInput and the segment is recovered; the re-executed suffix
	reads anotherInput's 20 and combines it with r = 4 from the rewind point: y := 420, not 9920. The
	established read is kept, not re-read, although a later write changed its location."
	self requireBroadLevelZero.
	self forgetPredictions.
	input := self cell: 4.
	anotherInput := self cell: 10.
	x := self cell: 0.
	y := self cell: 0.
	before := RuntimeDiagnostics levelZero.
	script := ScheduleScript named: #writeAfterEstablishedRead.
	script checkpoint: #level0Published for: 'prefix129' occurrence: 1.
	script checkpoint: #write129.
	script order: #level0Published before: #write129.
	script checkpoint: #interfered129.
	script order: #interfered129 before: #level0Published.
	script checkpoint: #level0Recovered for: 'prefix129' occurrence: 1.
	self runSchedule: script during: [
		| writer chain |
		writer := Task execute: [ LevelZeroPrefixTest writeInput: input anotherInput: anotherInput afterNoting: #write129 noting: #interfered129 ].
		chain := Task execute: [ LevelZeroPrefixTest transitionAs: 'prefix129' input: input anotherInput: anotherInput x: x y: y ].
		answer := chain observation value.
		writer observation value ].
	after := RuntimeDiagnostics levelZero.
	self assert: 3 equals: answer.
	self assert: 99 equals: (input at: 1).
	self assert: 4 equals: (x at: 1).
	self assert: 420 equals: (y at: 1).
	self assert: #interfered129 before: #level0Recovered in: (self passesOf: 'prefix129').
	self assert: (self delta: #recoveredByInterference from: before to: after) >= 1
]

{ #category : #tests }
LevelZeroPrefixTest >> testAReleasedWriteStandsAfterAnOrdinaryException [
	<conforms: 'F-34.3-130'>
	| x before answer after passes |
	"§34.3 F-34.3-130, leg (a) (§23.7.6's last sentence; ADR-028 E.2's second bullet): segment 1
	writes x := 7, then the continuation divides by zero. The signal is a barrier: the chain is
	released first (#level0Published before the handler's reading) and the ZeroDivide signalled at
	its own position, so its handler reads 7, the ensure: block made before the chain reads 7 as the
	reference execution's does, and x stays 7 — an ordinary exception after the first published write
	does not undo that write, although the release was coordinated."
	self requireBroadLevelZero.
	self forgetPredictions.
	x := self cell: 0.
	before := RuntimeDiagnostics levelZero.
	answer := (Task execute: [ LevelZeroPrefixTest exceptionAs: 'coord130a' x: x ]) observation value.
	after := RuntimeDiagnostics levelZero.
	passes := self passesOf: 'coord130a'.
	self assert: #(7 7 7) asArray equals: answer asArray.
	self assert: 7 equals: (x at: 1).
	self assert: (passes includes: #level0Published).
	self deny: (passes includes: #level0Recovered).
	self assert: (self delta: #released from: before to: after) >= 1.
	self assert: (self delta: #writesReleased from: before to: after) >= 1
]

{ #category : #tests }
LevelZeroPrefixTest >> testACancellationDuringTheResolutionIsDeliveredAfterTheRelease [
	<conforms: 'F-34.3-130'>
	| x y before script var outcome after |
	"§34.3 F-34.3-130, leg (b), order cancellationDuringResolution (§8.3, §23.7.6; ADR-028 D.8, E.2's
	second bullet): A's chain of two segments is resolved and held after segment 1's release of x :=
	7 (#level0Published) while the test process cancels A's task. The release is one step without a
	safepoint, so nothing is delivered inside it; the request is accepted at the hold, a cancellation
	point inside the resolution, and recovers only the unreleased segment 2 (#level0Recovered, cause
	cancellation) before the cancellation unwinds A at slot 2's send — its ensure: block, made before
	the chain, noted once and after the recovery. x stays 7, y is never written, the task's outcome is
	cancelled."
	self requireBroadLevelZero.
	self forgetPredictions.
	x := self cell: 0.
	y := self cell: 0.
	before := RuntimeDiagnostics levelZero.
	script := ScheduleScript named: #cancellationDuringResolution.
	script checkpoint: #level0Published for: 'coord130b' occurrence: 1.
	script checkpoint: #cancel130b.
	script order: #level0Published before: #cancel130b.
	script checkpoint: #cancelled130b.
	script order: #cancelled130b before: #level0Published.
	script checkpoint: #level0Recovered for: 'coord130b' occurrence: 1.
	script checkpoint: #coord130bUnwinds.
	script order: #level0Recovered before: #coord130bUnwinds.
	self runSchedule: script during: [
		| task |
		task := Task execute: [ LevelZeroPrefixTest cancellableAs: 'coord130b' x: x y: y ].
		Checkpoint reach: #cancel130b.
		task cancel.
		Checkpoint reach: #cancelled130b.
		outcome := task awaitOutcome ].
	after := RuntimeDiagnostics levelZero.
	self assert: outcome isCancelled.
	self assert: 7 equals: (x at: 1).
	self assert: 0 equals: (y at: 1).
	self assert: 1 equals: (self arrivalsAt: #coord130bUnwinds).
	self assert: (self delta: #released from: before to: after) >= 1.
	self assert: (self delta: #recoveredByCancellation from: before to: after) >= 1
]

{ #category : #tests }
LevelZeroPrefixTest >> testTheSameMethodInsideATransactionRollsBack [
	<conforms: 'F-34.3-130'>
	| x answer passes |
	"§34.3 F-34.3-130, leg (c) (§23.7.6's fifth bullet, §22.5; ADR-028 E.2's last bullet, I.4): leg
	(a)'s writes inside Transaction atomic:, where no Level 0 attempt runs and no chain opens —
	atomicRun is a barrier, the InAttempt mode issues nothing —: the ZeroDivide aborts the
	transaction and its write of x is rolled back, x 0 afterwards, where outside a transaction the
	released write stood. The distinction between ordinary execution and explicit transaction rollback
	is the reference language's, kept under the coordinated release."
	self requireBroadLevelZero.
	self forgetPredictions.
	x := self cell: 0.
	answer := (Task execute: [ LevelZeroPrefixTest transactionalExceptionAs: 'coord130c' x: x ]) observation value.
	passes := self passesOf: 'coord130c'.
	self assert: #(#aborted 0) asArray equals: answer asArray.
	self assert: 0 equals: (x at: 1).
	self deny: (passes includes: #level0Issued).
	self deny: (passes includes: #level0Published)
]

{ #category : #tests }
LevelZeroPrefixTest >> testAWriterOfAReleasedLocationEndsWithItsWrites [
	<conforms: 'F-34.3-130'>
	| x chain writer |
	"§34.3 F-34.3-130, leg (d), unordered (§23.7.6's fourth bullet; ADR-028 E.2's 'mandatory progress
	and service'): a chain releasing x := 7 and an ordinary writer of x running beside it, under
	either executor and over seeds: the writer's 200 writes all complete — an orec the release holds
	makes an ordinary write wait as a commit's does, never fail with OwnershipError — and x ends with
	one of the two legal last writes. That the writer waits for the release and then proceeds is
	level0_chain_model's property (N.3): no checkpoint lies inside the one-step release, and the
	reference executor has one worker (the review's finding 14)."
	self requireBroadLevelZero.
	self forgetPredictions.
	x := self cell: 0.
	writer := Task execute: [ LevelZeroPrefixTest ordinaryWriterOf: x ].
	chain := Task execute: [ LevelZeroPrefixTest chainWriterAs: 'coord130d' x: x ].
	self assert: 1 equals: chain observation value.
	self assert: #done equals: writer observation value.
	self assert: (#(7 1200) includes: (x at: 1))
]

{ #category : #tests }
LevelZeroPrefixTest >> testTheNormativeTransitionExample [
	<conforms: 'R-23.7.5-01'>
	| input anotherInput x y before script var answer after passes later |
	"§23.7.5's normative transition example, R-23.7.5-01, order normativeTransition, under both
	executors (ADR-028 D.7; the owner's decision D74 item 8: the example's internal candidate realised
	as two segments with a candidate send between x := r and s := read anotherInput, the row testing
	the transition sequence and its outcome). With input 4 and anotherInput 10 the six steps arrive on
	the checkpoint trace in order: (1) the whole chain validated (#level0Validated), publishing
	nothing; (2) slot 1 accepted and segment 1 released, x := 4 (#level0Accepted, #level0Published),
	A held there; (3) B writes anotherInput := 20 (#anotherInputWritten), ordered before A's still
	unestablished second read; (4) slot 2 accepted and segment 2's release failing at its validation;
	(5) segment 2 recovered (#level0Recovered, cause interference) to slot 2's rewind point, r still 4,
	neither the first read nor the write of x repeated; (6) the suffix re-executed with no live slot:
	anotherInput read as 20 and y := 420 written. The resulting order is the example's — A reads
	input 4, writes x 4; B writes anotherInput 20; A reads 20 and writes y —, which the trace check
	verifies on the recorder's log (K.2, WS-D9.2's)."
	self requireBroadLevelZero.
	self forgetPredictions.
	input := self cell: 4.
	anotherInput := self cell: 10.
	x := self cell: 0.
	y := self cell: 0.
	before := RuntimeDiagnostics levelZero.
	script := ScheduleScript named: #normativeTransition.
	script checkpoint: #level0Validated for: 'prefixA' occurrence: 1.
	script checkpoint: #level0Published for: 'prefixA' occurrence: 1.
	script checkpoint: #writeA.
	script order: #level0Published before: #writeA.
	script checkpoint: #anotherInputWritten.
	script order: #anotherInputWritten before: #level0Published.
	script checkpoint: #level0Recovered for: 'prefixA' occurrence: 1.
	self runSchedule: script during: [
		| writer chain |
		writer := Task execute: [ LevelZeroPrefixTest write: anotherInput value: 20 afterNoting: #writeA noting: #anotherInputWritten ].
		chain := Task execute: [ LevelZeroPrefixTest transitionAs: 'prefixA' input: input anotherInput: anotherInput x: x y: y ].
		answer := chain observation value.
		writer observation value ].
	after := RuntimeDiagnostics levelZero.
	self assert: 3 equals: answer.
	self assert: 4 equals: (input at: 1).
	self assert: 20 equals: (anotherInput at: 1).
	self assert: 4 equals: (x at: 1).
	self assert: 420 equals: (y at: 1).
	passes := self passesOf: 'prefixA'.
	self assert: #level0Validated before: #level0Accepted in: passes.
	self assert: #level0Accepted before: #writeA in: passes.
	self assert: #anotherInputWritten before: #level0Published in: passes.
	later := passes copyFrom: (passes indexOf: #level0Published) + 1 to: passes size.
	self assert: #level0Accepted before: #level0Recovered in: later.
	self assert: 1 equals: (passes select: [ :each | each = #level0Published ]) size.
	self assert: (self delta: #released from: before to: after) >= 1.
	self assert: (self delta: #writesReleased from: before to: after) >= 1.
	self assert: (self delta: #recoveredByInterference from: before to: after) >= 1
]
