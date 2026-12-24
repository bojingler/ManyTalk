"The opacity of closed-child families in the image (spec §16.3, §16.7.2; ADR-020 C.3–C.5,
E.1–E.3, R.4's exit test 'Family opacity', beside crates/mt-conformance/tests/tx_families.rs's
members_never_see_an_inconsistent_view at the tm level): a member of a family never runs on a view
that no serialization explains, whether it runs as the head or ahead of its turn as a candidate.

- Scripted, the head (testNoMemberRunsOnAnInconsistentView, R.4): a family's one member reads x
  and is held while another transaction commits x + 1 and y - 1; released, it reads y, a version
  past its read version, and its extension finds its own read of x stale (C.4): the member
  discards its execution and re-executes (E.1–E.2) before the code that would observe
  x + y ~= 0 runs, and its second execution sees the sum 0. The transaction is not retried.
- Scripted, a candidate (testNoCandidateRunsOnAnInconsistentView, M6b; J.2–J.3): C1 runs ahead of
  a held C0, reads x and is held while the pair moves; released, it meets the same extension and
  re-executes; skipped under a speculation window of 0, which runs no member ahead.
- Unscripted (testMembersNeverSeeAnInconsistentView), for the soak: two writers keep
  x + y = 0 by transactions while two readers run transactions of four members that read x,
  yield and read y. A member that finds another sum notes #familyZombie — a checkpoint arrival,
  recorded even when its execution is discarded afterwards (ADR-019 B.8, P) — and signals an
  Error, which would cross as the operation's CollectionFailure and be counted. None does; the
  sum stays 0 and every writer's move lands.

The callbacks are class-side methods, so that no block sent to a boundary operation captures the
test case; a scripted transaction runs in a task named after its role, so that the test process
stays free to commit and release. Written by WS-D6.2 (ADR-020 notes 'WS-D6.2'): S gives
FamilyLitmusTest to WS-T4, whose slices verified the family's opacity at the tm level and left the
image's suite unwritten; the stage-6 gate's soak (scripts/stage6-gate.sh, R.6) runs it."
Class {
	#name : #FamilyLitmusTest,
	#superclass : #TestCase,
	#category : 'Kernel-Tests'
}

{ #category : #notes }
FamilyLitmusTest class >> note: aString [
	"Arrive at the checkpoint named aString: a note that survives every rollback, a member's
	discard and a doom included."
	Checkpoint reach: aString asSymbol
]

{ #category : #callbacks }
FamilyLitmusTest class >> checkPairAt: anInteger cells: cells [
	"A member at logical position anInteger: name itself for it ('C0', 'C1', ...), arrive at
	'start <position>', read x (cell 1), arrive at 'readX <position>', read y (cell 2), arrive at
	'sawY <position>', and answer the sum, after noting #familyZombie and signalling an Error when
	it is not 0. A script holds an execution at 'start' or at 'readX' by role and occurrence."
	| x y |
	Processor activeProcess name: 'C' , anInteger printString.
	self note: 'start ' , anInteger printString.
	x := cells at: 1.
	self note: 'readX ' , anInteger printString.
	y := cells at: 2.
	self note: 'sawY ' , anInteger printString.
	x + y = 0 ifFalse: [
		self note: #familyZombie.
		Error signal: 'a member saw x + y = ' , (x + y) printString ].
	^ x + y
]

{ #category : #callbacks }
FamilyLitmusTest class >> checkPairIn: cells [
	"The unscripted member: read x, yield — a preemption point between the two reads —, read y;
	answer the sum, after noting #familyZombie and signalling an Error when it is not 0."
	| x y |
	x := cells at: 1.
	Processor yield.
	y := cells at: 2.
	x + y = 0 ifFalse: [
		self note: #familyZombie.
		Error signal: 'a member saw x + y = ' , (x + y) printString ].
	^ x + y
]

{ #category : #tasks }
FamilyLitmusTest class >> transactionIn: aRole over: positions cells: cells log: aLog [
	"In a task named aRole: inside Transaction atomic:, which notes each attempt's start
	('attempt <aRole>'), a parallelCollect: of checkPairAt:cells: over positions; a member's Error
	would cross as the operation's CollectionFailure. The task logs the transaction's answer in
	aLog, one cell per position: the members' sums, or #zombieCrossed in cell 1."
	| answer |
	Processor activeProcess name: aRole.
	answer := [ Transaction atomic: [
			FamilyLitmusTest note: 'attempt ' , aRole.
			(positions parallelCollect: [ :i | FamilyLitmusTest checkPairAt: i cells: cells ]) asArray ] ]
		on: CollectionFailure
		do: [ :failure | failure return: #zombieCrossed ].
	answer == #zombieCrossed
		ifTrue: [ aLog at: 1 put: answer ]
		ifFalse: [ answer doWithIndex: [ :each :index | aLog at: index put: each ] ].
	^ #done
]

{ #category : #notes }
FamilyLitmusTest >> arrivalsAt: aSymbol [
	"How many times the checkpoint aSymbol was passed since the test began, by any process."
	^ RuntimeDiagnostics checkpointTrace count: [ :each | each == aSymbol ]
]

{ #category : #moves }
FamilyLitmusTest >> movePair: cells [
	"Commit x + 1 and y - 1 in one transaction: the sum stays 0 in every committed state."
	Transaction atomic: [
		cells at: 1 put: (cells at: 1) + 1.
		cells at: 2 put: (cells at: 2) - 1 ]
]

{ #category : #shapes }
FamilyLitmusTest >> opacityOn: cells writers: writerCount moves: moveCount readers: readerCount transactions: transactionCount [
	"Writers move one unit from y (cell 2) to x (cell 1) by a transaction, moveCount times each;
	readers run transactionCount transactions each of a parallelCollect: of four members that
	check the sum (checkPairIn:), counting the CollectionFailures that cross. Every future spins on
	the start flag (cell 3), which the test sets last. Answers { the failures counted. x + y. x }."
	| writers readers var violations |
	writers := (1 to: writerCount) collect: [ :w |
		[ [ (cells at: 3) = 0 ] whileTrue: [ ].
		  1 to: moveCount do: [ :k |
			Transaction atomic: [
				cells at: 1 put: (cells at: 1) + 1.
				cells at: 2 put: (cells at: 2) - 1 ] ].
		  0 ] future ].
	readers := (1 to: readerCount) collect: [ :r |
		[ | var count |
		  count := 0.
		  [ (cells at: 3) = 0 ] whileTrue: [ ].
		  1 to: transactionCount do: [ :k |
			[ Transaction atomic: [
				#(1 2 3 4) parallelCollect: [ :i | FamilyLitmusTest checkPairIn: cells ] ] ]
				on: CollectionFailure
				do: [ :failure | count := count + 1. failure return: nil ] ].
		  count ] future ].
	cells at: 3 put: 1.
	violations := 0.
	writers do: [ :each | each value ].
	readers do: [ :each | violations := violations + each value ].
	^ Array with: violations with: (cells at: 1) + (cells at: 2) with: (cells at: 1)
]

{ #category : #tests }
FamilyLitmusTest >> testNoMemberRunsOnAnInconsistentView [
	"ADR-020 R.4 (family opacity, scripted), C.4, E.1–E.2 (§16.3; TransactionLitmusTest
	testZombieNeverRuns's shape for a family's head): the one member reads x and is held at
	'readX 0' while the test commits x + 1 and y - 1; released, it reads y, whose version exceeds
	its read version, and its extension finds its own read of x stale, so it re-executes before
	it could observe x + y = 1: its first execution never arrives at 'sawY 0', its second reads the
	moved pair and answers 0, and no member noted #familyZombie. The member's own stale read
	re-executes the member, not the transaction, which commits in its first attempt."
	| cells log script |
	cells := SharedStorage size: 2 initial: 0.
	log := SharedStorage size: 1 initial: nil.
	script := ScheduleScript named: #noMemberRunsOnAnInconsistentView.
	script checkpoint: #'readX 0' for: 'C0' occurrence: 1.
	script checkpoint: #pairMovedFL1.
	script order: #pairMovedFL1 before: #'readX 0'.
	self runSchedule: script during: [
		| task |
		task := Task execute: [ FamilyLitmusTest transactionIn: 'ownerFL1' over: #(0) cells: cells log: log ].
		Checkpoint await: #'readX 0'.
		self movePair: cells.
		Checkpoint reach: #pairMovedFL1.
		self assert: #done equals: task observation value ].
	self assert: 0 equals: (log at: 1).
	self assert: 2 equals: (self arrivalsAt: #'readX 0').
	self assert: 1 equals: (self arrivalsAt: #'sawY 0').
	self assert: 0 equals: (self arrivalsAt: #familyZombie).
	self assert: 1 equals: (self arrivalsAt: #'attempt ownerFL1').
	self assert: 1 equals: (cells at: 1).
	self assert: -1 equals: (cells at: 2)
]

{ #category : #tests }
FamilyLitmusTest >> testNoCandidateRunsOnAnInconsistentView [
	"ADR-020 R.4, C.3–C.4, E.1–E.2, J.2–J.3 (M6b; slice WS-F4.2): C0 is held at 'start 0' before
	its reads; C1 runs ahead of it as a candidate, reads x and is held at 'readX 1' while the test
	commits x + 1 and y - 1; released once the pair moved, C1 reads y, whose version exceeds its
	private read version, so its extension finds its own read of x stale and it re-executes before
	it could observe x + y = 1 — its first execution never arrives at 'sawY 1' —; C0 is released
	only at C1's second 'start 1', its re-execution's, and both members read the moved pair: the
	answer is #(0 0), no member noted #familyZombie, and the transaction commits in its first
	attempt. C0 waits for C1's re-execution since slice WS-J6b: released together with C1, C0
	could establish before C1 resumed past 'readX 1', and C1's turn would find its read of x stale
	and re-execute it before it passed the note (E.2) — the same opacity, one arrival fewer to
	count; ordering C0 after 'readX 1' alone is not enough, a held note counting as passed at its
	release. Were C1's first execution to read y without being invalidated, the test fails as a
	hang, not a named assertion: C1 notes #familyZombie and C0 waits for a second 'start 1' that
	never comes — a deadlock under the reference executor, the wall-clock timeout under the
	parallel one. Skipped under a speculation window of 0 (M6a's serial readiness), where C1
	cannot start before C0's establishment."
	| cells log script |
	RuntimeDiagnostics speculationWindow = 0 ifTrue: [
		^ self skip: 'needs a speculation window of at least 1 (ADR-020 J.2)' ].
	cells := SharedStorage size: 2 initial: 0.
	log := SharedStorage size: 2 initial: nil.
	script := ScheduleScript named: #noCandidateRunsOnAnInconsistentView.
	script checkpoint: #'start 0' for: 'C0' occurrence: 1.
	script checkpoint: #'readX 1' for: 'C1' occurrence: 1.
	script checkpoint: #pairMovedFL2.
	script order: #pairMovedFL2 before: #'start 0'.
	script order: #pairMovedFL2 before: #'readX 1'.
	script checkpoint: #'start 1' for: 'C1' occurrence: 2.
	script order: #'start 1' before: #'start 0'.
	self runSchedule: script during: [
		| task |
		task := Task execute: [ FamilyLitmusTest transactionIn: 'ownerFL2' over: #(0 1) cells: cells log: log ].
		Checkpoint await: #'readX 1'.
		self movePair: cells.
		Checkpoint reach: #pairMovedFL2.
		self assert: #done equals: task observation value ].
	self assert: #(0 0) asArray equals: { log at: 1. log at: 2 }.
	self assert: 2 equals: (self arrivalsAt: #'readX 1').
	self assert: 1 equals: (self arrivalsAt: #'sawY 1').
	self assert: 1 equals: (self arrivalsAt: #'sawY 0').
	self assert: 0 equals: (self arrivalsAt: #familyZombie).
	self assert: 1 equals: (self arrivalsAt: #'attempt ownerFL2').
	self assert: 1 equals: (cells at: 1).
	self assert: -1 equals: (cells at: 2)
]

{ #category : #tests }
FamilyLitmusTest >> testMembersNeverSeeAnInconsistentView [
	"ADR-020 R.4 (family opacity, unscripted, for the soak), C.3–C.5, E.1–E.3: two writers move
	the pair 20 times each by transactions while two readers run five transactions each of four
	members that check x + y = 0 between reads a yield apart — heads and, under the default
	window, candidates. No member saw another sum: no #familyZombie note, no failure crossed;
	the sum stays 0 and every move landed. The trace keeps its last 4 096 passes (ADR-019 P), and
	the run passes about 550, so the note #familyLitmusStarted, passed first, proves the count of
	#familyZombie covers the whole run."
	| cells seen |
	cells := SharedStorage size: 3 initial: 0.
	FamilyLitmusTest note: #familyLitmusStarted.
	seen := self opacityOn: cells writers: 2 moves: 20 readers: 2 transactions: 5.
	self assert: 1 equals: (self arrivalsAt: #familyLitmusStarted).
	self assert: 0 equals: (seen at: 1).
	self assert: 0 equals: (self arrivalsAt: #familyZombie).
	self assert: 0 equals: (seen at: 2).
	self assert: 40 equals: (seen at: 3)
]
