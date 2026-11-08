"The common harness of Conformance-LevelZero's tests (ADR-022 F, K.2, K.3); it declares no test of
its own. It keeps the habits of the earlier conformance packages — one test method per scripted
order, processes named for their roles, class-side bodies so that no block sent to a boundary
operation captures the test case — and adds what speculation needs:

- The flag (ADR-022 A.1, K.1's flag level0): requireLevelZero skips a test unless the session runs
  restricted Level 0 (RuntimeDiagnostics levelZeroMode #restricted) or, since slice M9.0, broader
  Level 0 (#broad, manytalk --level0=broad; ADR-028 A.2: restricted Level 0 with the chain, under
  which the stage-7 rows pass as under restricted), so the package passes or skips in the
  oracle's run without the flag, as a test flagged level0 may (K.4). requireBroadLevelZero
  (slice WS-D9.1; ADR-028 N.1's flag broad) skips a test unless the session runs broader Level 0
  (#broad): the stage-8 rows and their not-rows run only under --level0=broad, and without it —
  under --level0 as without the flag — each skips, saying so.
- The predictor forgotten (H.2): forgetPredictions moves the code-modification epoch — a method
  installed into Level0Fixture and removed again —, with which every worker's method cache entry,
  and the predictor's record of the method beside its summary, is reset; a test that needs an
  attempt then does not depend on what an earlier test or seed taught the predictor (a drop
  suppresses the method for the next candidacies, four zero-overlap observations too). It then
  waits until every actor is idle (waitForIdleActors), so that the SystemChangeNotifier's turns
  the two changes start — which speculate under the flag too — have ended before the test goes
  on: their arrivals would otherwise lie among a region's passes (WS-L1.2 and WS-D8.2's gate
  rehearsal each met it).
- The counts (N.1): the record RuntimeDiagnostics levelZero is read directly — a Diagnostics
  primitive, a barrier that resolves the reader's live attempts first (E.1 row 12) — around the
  operation a test measures, and delta:from:to: tells a count's growth by its field's name
  (fields: N.1's order). The counts are the session's: a test asserts a count grew, or that one
  did not where nothing could have made it, never an exact total.
- The issuing process isolated: an attempt's checkpoints are bound by the role of the process that
  issued it (checkpoint:for:occurrence:), the helper's as well — a shell runs in its owner's name
  (ADR-022 C.2: its pid is the owner's) —, because under the flag any process may issue attempts,
  the test process included, and the trace records names, not processes. run:as: runs a test
  class's class-side body in a task whose process is named for the role, the test process waiting
  meanwhile; begin: and end: bracket the body's region with two notes named after the role —
  begin: makes both names before the region and answers the end note, so that no send of the
  harness lies inside it —, and passesOf: answers the passes between them, the issuing process's
  own.
- Orders as assertions: two checkpoints one process arrives at are ordered in a script where a
  test asserts their order — a wrong order then holds the process for ever, a deadlock the runner
  reports —, while an order across processes holds the later one, as a hold keeps an attempt in
  flight; isProcessNamed:waitingOn: #level0 tells that a process waits on its own attempt.
- Results across boundaries: a task's result is a value or a read-only Array (asReadOnlyCopy), so
  a body answers one, and a leg whose structures must stay identity objects issues its send in the
  test process itself, a watcher task acting meanwhile.
- Notes are checkpoint arrivals (note:), recorded at once and never rolled back; a note is also a
  barrier (E.1 row 4), so a body notes only where a resolution there does not blur what it shows.

WS-D8.1 wrote it with the tests (ADR-022 K.2, round 1); WS-D9.1 added requireBroadLevelZero with
the stage-8 skeletons (ADR-028 N.2, N.3)."
Class {
	#name : #Level0Case,
	#superclass : #TestCase,
	#category : 'Conformance-LevelZero'
}

{ #category : #counts }
Level0Case class >> fields [
	"The fields of RuntimeDiagnostics levelZero, in the record's order (ADR-022 N.1; since slice
	M9.0 with ADR-028 R.1's chain counts after them)."
	^ #(#mode #candidates #attempts #accepted #dropped #droppedByGuard #droppedByException #droppedByEpoch #droppedByCancellation #droppedByPressure #helped #waited #rewinds #suppressed #liveAttempts #segments #released #recovered #recoveredByInterference #recoveredByDrop #recoveredByEpoch #recoveredByAuthority #recoveredByCancellation #recoveredByExhaustion #storesLogged #sharedReads #sharedWrites #writesReleased #resolvedByBound)
]

{ #category : #roles }
Level0Case class >> named: aString [
	"Name the active process aString, the role a script binds its checkpoints to."
	Processor activeProcess name: aString
]

{ #category : #notes }
Level0Case class >> note: aStringOrSymbol [
	"Arrive at the checkpoint named aStringOrSymbol: a mark that is never rolled back, and a
	barrier (ADR-022 E.1 row 4)."
	Checkpoint reach: aStringOrSymbol asSymbol
]

{ #category : #notes }
Level0Case class >> begin: aRole [
	"Name the active process aRole and note '<role> begins', the start of the region whose passes
	passesOf: answers, and answer the region's end note, '<role> ends', for end:. Both names are
	made before the process takes its role and the region begins, so that no send of the harness
	can issue an attempt inside the region: one there — a concatenation is a send — would show an
	issue and a resolution of its own, which assertResolvedIn: would count as the body's."
	| first last |
	first := (aRole , ' begins') asSymbol.
	last := (aRole , ' ends') asSymbol.
	self named: aRole.
	self note: first.
	^ last
]

{ #category : #notes }
Level0Case class >> end: aSymbol [
	"Note aSymbol, the end note begin: answered: the end of the region whose passes passesOf:
	answers."
	self note: aSymbol
]

{ #category : #flag }
Level0Case >> requireLevelZero [
	"Skip the test unless the session runs restricted Level 0, manytalk --level0 (ADR-022 A.1):
	the row runs only under the flag (K.1's flag level0), and the oracle's run without it skips
	it (K.4). Broader Level 0, --level0=broad, is restricted Level 0 with the chain (ADR-028 A.2),
	so a test of restricted Level 0 runs under it too (slice M9.0)."
	(#(#restricted #broad) includes: RuntimeDiagnostics levelZeroMode) ifFalse: [
		self skip: 'needs manytalk --level0 (ADR-022 A.1, K.1: a level0 test runs under the flag only)' ]
]

{ #category : #flag }
Level0Case >> requireBroadLevelZero [
	"Skip the test unless the session runs broader Level 0, manytalk --level0=broad (ADR-028 A.2):
	a stage-8 row and its not-rows run only under that value (N.1's flag broad), and every other
	session — restricted Level 0's, manytalk --level0, and the oracle's without the flag — skips
	them, saying so, as a row the plan flags broad may (slice WS-D9.1)."
	RuntimeDiagnostics levelZeroMode == #broad ifFalse: [
		self skip: 'needs manytalk --level0=broad (ADR-028 A.2, N.1: a broad test runs under --level0=broad only)' ]
]

{ #category : #predictor }
Level0Case >> forgetPredictions [
	"Move the code-modification epoch — a method installed into Level0Fixture and removed again —
	so that every worker's method cache entries, and with them the predictor's records of the
	methods beside their summaries, start over (ADR-022 H.2: reset with the entry and the epoch):
	a send the test needs as an attempt is not suppressed by what an earlier test or seed taught
	the predictor."
	| method |
	method := Compiler
		compile: 'level0EpochProbe
	"Installed and removed by Level0Case >> forgetPredictions: the epoch moves twice."
	^ nil'
		in: Level0Fixture
		classified: #probing.
	Level0Fixture addSelector: #level0EpochProbe withMethod: method.
	Level0Fixture removeSelector: #level0EpochProbe.
	"The turns the two code modifications start — the SystemChangeNotifier's publication — run
	beside the test and may issue attempts of their own, whose arrivals would then lie among the
	test's in the trace (slice WS-L1.2: such passes made the region a test reads begin with
	another process's #level0Started, at some seeds): the test goes on once they are over."
	self waitForIdleActors
]

{ #category : #counts }
Level0Case >> count: aSymbol in: aRecord [
	"The field aSymbol of aRecord, a RuntimeDiagnostics levelZero record (ADR-022 N.1)."
	^ aRecord at: (self class fields indexOf: aSymbol)
]

{ #category : #counts }
Level0Case >> delta: aSymbol from: before to: after [
	"How much the count aSymbol grew from the record before to the record after."
	^ (self count: aSymbol in: after) - (self count: aSymbol in: before)
]

{ #category : #roles }
Level0Case >> run: aSelector as: aRole [
	"Run the class-side body aSelector of the test's class — a one-argument selector taking the
	role — in a task, the issuing process, and answer its value. The block names no test case:
	the class, the selector and the role are what it captures."
	| class |
	class := self class.
	^ (Task execute: [ class perform: aSelector with: aRole ]) observation value
]

{ #category : #notes }
Level0Case >> trace [
	"The checkpoint names passed since the test began or its script was installed, in pass order:
	runtime-internal checkpoints and notes alike."
	^ RuntimeDiagnostics checkpointTrace
]

{ #category : #notes }
Level0Case >> arrivalsAt: aSymbol [
	"How many times the checkpoint aSymbol was passed, by any process."
	^ self trace count: [ :each | each == aSymbol ]
]

{ #category : #notes }
Level0Case >> indexOf: aSymbol occurrence: anInteger [
	"The position in the trace of the anInteger-th pass of aSymbol, or 0 when it was passed fewer
	times."
	| var seen |
	seen := 0.
	self trace doWithIndex: [ :each :index |
		each == aSymbol ifTrue: [
			seen := seen + 1.
			seen = anInteger ifTrue: [ ^ index ] ] ].
	^ 0
]

{ #category : #notes }
Level0Case >> assertPassOf: firstSymbol occurrence: first before: thenSymbol occurrence: then [
	"Fail unless both passes happened and the first one came first."
	| a b |
	a := self indexOf: firstSymbol occurrence: first.
	b := self indexOf: thenSymbol occurrence: then.
	self
		assert: (a > 0 and: [ b > 0 and: [ a < b ] ])
		description: firstSymbol printString , ' (' , first printString , ') before ' , thenSymbol printString , ' (' , then printString , ')'
]

{ #category : #notes }
Level0Case >> passesOf: aRole [
	"The checkpoint names passed between the notes '<role> begins' and '<role> ends' (Level0Case
	class >> begin:, end:), in pass order: the issuing process's region, while the test process
	waits for its task."
	| trace first last |
	trace := self trace.
	first := trace indexOf: (aRole , ' begins') asSymbol.
	last := trace indexOf: (aRole , ' ends') asSymbol.
	self assert: (first > 0 and: [ last > first ]) description: 'the region of ' , aRole , ' was not traced'.
	^ (trace copyFrom: first + 1 to: last - 1) asArray
]

{ #category : #notes }
Level0Case >> assert: firstSymbol before: thenSymbol in: passes [
	"Fail unless passes holds both names and the first pass of firstSymbol comes before the first
	pass of thenSymbol."
	| a b |
	a := passes indexOf: firstSymbol.
	b := passes indexOf: thenSymbol.
	self
		assert: (a > 0 and: [ b > 0 and: [ a < b ] ])
		description: firstSymbol printString , ' before ' , thenSymbol printString , ' in ' , passes printString
]

{ #category : #notes }
Level0Case >> assertResolvedIn: passes [
	"Fail unless the region's passes show an attempt issued and then resolved — #level0Issued
	before #level0Resolving — and the resolution ended in an acceptance or a drop (ADR-022 N.2)."
	self assert: #level0Issued before: #level0Resolving in: passes.
	self assert: ((passes includes: #level0Accepted) or: [ passes includes: #level0Dropped ])
]

{ #category : #diagnostics }
Level0Case >> isProcessNamed: aString waitingOn: aKind [
	"Whether a live process named aString is parked on a wait of aKind — #level0 for a process
	waiting on its own attempt (ADR-022 N.1: processesSnapshot marks it) —, read from
	RuntimeDiagnostics processes rows { pid. name. band. state. waitKind. steps. pool.
	inTransaction }: a test waits for the issuing process by its role, which a bare Checkpoint
	await: cannot tell from another process."
	^ RuntimeDiagnostics processes anySatisfy: [ :row |
		(row at: 2) = aString and: [ (row at: 4) == #waiting and: [ (row at: 5) == aKind ] ] ]
]

{ #category : #diagnostics }
Level0Case >> liveLeases [
	"The live leases (RuntimeDiagnostics ledgerCounts element 11, ADR-018 J)."
	^ RuntimeDiagnostics ledgerCounts at: 11
]

{ #category : #waiting }
Level0Case >> waitForIdleActors [
	"Yield until every actor the image runs is idle — no turn active, nothing queued (the actors
	record's activeTurn and queued). The turns a code modification starts — the
	SystemChangeNotifier's publication after forgetPredictions — consider candidate sends of their
	own, which the session's counts show; a test that asserts a count did not grow reads them only
	once those turns are over (slice WS-L1.2)."
	self waitUntil: [
		RuntimeDiagnostics actors allSatisfy: [ :each | (each at: 3) isNil and: [ (each at: 4) = 0 ] ] ]
]

{ #category : #waiting }
Level0Case >> waitUntil: aBlock [
	"Yield until aBlock answers true; other processes make progress meanwhile."
	1 to: 2000000 do: [ :i |
		aBlock value ifTrue: [ ^ self ].
		Processor yield ].
	self fail: 'the awaited condition never held'
]

{ #category : #fixtures }
Level0Case >> assertKeys: keys hashes: hashes set: set dictionary: dictionary [
	"F-34.3-191's checks of an answer of Level0Fixture hashedStructuresOf: (spec §2.2, §2.4): every
	key found in both structures and the dictionary answering its element, each key's identityHash
	the hash observed while the structures were built, and the structures holding exactly the keys —
	every hash-dependent decision the computation took stands."
	self assert: keys size equals: hashes size.
	self assert: keys size equals: set size.
	self assert: keys size equals: dictionary size.
	keys with: hashes do: [ :key :hash |
		self assert: (set includes: key).
		self assert: key first equals: (dictionary at: key).
		self assert: hash equals: key identityHash ].
	set do: [ :each | self assert: (keys anySatisfy: [ :key | key == each ]) ]
]
