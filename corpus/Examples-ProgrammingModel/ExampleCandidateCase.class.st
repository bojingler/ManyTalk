"The common protocol of examples 24 and 25 (Example24FailureAwaitsPredecessor,
Example25ScheduleDependentFailures): transaction-compatible collections whose invocations run
ahead of their predecessors' establishment as candidates (spec §20.2, §20.5, §20.12; ADR-020 J.2,
K.2), under a schedule script that forces the order the example documents. It declares no test of
its own.

- The schedule script is the test's device, not the program's. A program meets these orders by
  chance — an earlier invocation that happens to run long, a later one that happens to finish
  first —; a test cannot wait for chance, so a ScheduleScript holds an invocation at a checkpoint
  until the others have done what the order needs (TestCase >> runSchedule:during:, ADR-011 A.1;
  both executors honour it).
- Invocations name their processes for their roles — C0, C1, ... by logical position, 0-based as
  §20.11 and §20.12.2 number them —, so that a script binds the checkpoints an invocation reaches
  by role and occurrence (ScheduleScript >> checkpoint:for:occurrence:).
- Notes are checkpoint arrivals (Checkpoint reach:): recorded at once and never rolled back, so the
  trace (RuntimeDiagnostics checkpointTrace) keeps what an invocation did even when the
  transaction discards its contribution. The runtime's own arrivals are in the same trace: a
  member's #childCompleted when its candidate outcome is complete, the owner's #childEstablished
  after each establishment, in logical order (ADR-020 P).
- The window. An invocation runs ahead only within the session's speculation window (manytalk
  --speculation-window, 16 by default; RuntimeDiagnostics speculationWindow), the positions past
  the earliest unestablished one that may start as candidates; a window of 0 runs every
  invocation after its predecessors' establishment (M6a). An order that needs n invocations ahead
  cannot happen under a smaller window, so its test skips there (skipUnlessAhead:), naming the
  window it needs and the session's."
Class {
	#name : #ExampleCandidateCase,
	#superclass : #TestCase,
	#category : 'Examples-ProgrammingModel'
}

{ #category : #windows }
ExampleCandidateCase >> skipUnlessAhead: anInteger [
	"Skip the test unless anInteger invocations may run ahead of a family's frontier as candidates
	(ADR-020 J.2): the order it forces cannot happen under a smaller window."
	| window |
	window := RuntimeDiagnostics speculationWindow.
	window < anInteger ifTrue: [
		self skip: 'needs a speculation window of at least ' , anInteger printString
			, ', this session''s is ' , window printString
			, ' (manytalk --speculation-window; ADR-020 J.2)' ]
]

{ #category : #trace }
ExampleCandidateCase >> trace [
	"The checkpoint names passed since the test's script was installed, in pass order: the
	examples' notes and the runtime's own arrivals alike."
	^ RuntimeDiagnostics checkpointTrace
]

{ #category : #trace }
ExampleCandidateCase >> arrivalsAt: aSymbol [
	"How many times aSymbol was passed, by any process."
	^ self trace count: [ :each | each == aSymbol ]
]

{ #category : #trace }
ExampleCandidateCase >> indexOf: aSymbol occurrence: anInteger [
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

{ #category : #trace }
ExampleCandidateCase >> assertPassOf: firstSymbol occurrence: first before: thenSymbol occurrence: then [
	"Fail unless both passes happened and the first one came first."
	| a b |
	a := self indexOf: firstSymbol occurrence: first.
	b := self indexOf: thenSymbol occurrence: then.
	self
		assert: (a > 0 and: [ b > 0 and: [ a < b ] ])
		description: firstSymbol printString , ' (' , first printString , ') before ' , thenSymbol printString , ' (' , then printString , ')'
]

{ #category : #trace }
ExampleCandidateCase >> assertPassOf: firstSymbol before: thenSymbol [
	"The first pass of firstSymbol came before the first pass of thenSymbol."
	self assertPassOf: firstSymbol occurrence: 1 before: thenSymbol occurrence: 1
]
