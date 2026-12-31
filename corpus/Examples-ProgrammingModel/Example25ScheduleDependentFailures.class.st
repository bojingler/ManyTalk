"Example 25 of spec §33.6: ordered aggregation with schedule-dependent failure membership
(§20.12.4, §20.7, §8.9, §27.6.6; ADR-020 E.4, H.4, F.7; E-33.6-25).

A batch of four records, checked by a transaction-compatible parallelCollect: inside
Transaction atomic:, whose handler answers what the operation's CollectionFailure reports:

	Transaction atomic: [
		[ (1 to: 4) parallelCollect: [ :i | Example25ScheduleDependentFailures check: i ].
		  #allValid ]
			on: CollectionFailure
			do: [ :failure | failure return: {
				failure positions asArray.
				(failure failures collect: [ :each | each messageText ]) asArray.
				failure cancellation notNil } ] ]

Records 2 and 4 are invalid: their checks signal an Error naming the record. The same code over
the same records runs under two schedules, one test each, and reports two different sets of
failures, each in position order:

- Record 4's check finishes first (testRecord4FinishesFirstAndBothFailuresAreReported): it finds
  its record invalid before record 2's check does — its failure is even detected first — and is
  complete when record 2's failure is established, so it is established with its own outcome,
  a failure (ADR-020 E.4). The report holds input positions 2 and 4, in that order, and no
  cancellation: no invocation was unfinished when the response came.
- The response reaches record 4's check first (testTheResponseReachesRecord4First): record 4's
  check has started but is still at work when record 2's failure is established, and that
  failure's response — the cancellation of the unfinished invocations (§20.7) — reaches it before
  it finds its record invalid. It accepts the cancellation; the report holds position 2 alone,
  the cancellation retained (§8.9).

Why sorted aggregation is no deterministic set of failures (§20.12.4). The aggregate orders the
established failures by input position (ADR-020 H.4) and keeps the earliest 16 in that order
(§27.6.6): the order decides how the failures are presented, whatever the order in which they
were detected. It does not decide which failures exist. That depends on the schedule — on which
invocations reach their failure before the response to an earlier failure reaches them, and on
when that cancellation is delivered. Under other permitted schedules another invocation may
establish a failure, establish success (record 3's check, when it completes before the
response), accept cancellation before reaching its failure, or produce a candidate failure that
is later discarded (§20.11's required example, R-20.11-01); under a speculation window of 0 or 1,
record 4's check cannot start before record 2's failure is established, and settles cancelled
without running (ADR-020 E.4). So the count and the set of failures are schedule-dependent,
though their order is not. A program that must report every invalid record does not read the
aggregate as that list: each invocation answers its verdict as data — #valid or #invalid — and
the program decides on the collected verdicts, which are the same under every schedule.

The schedules are forced by scripts — the device a test uses to make happen what a program meets
by chance: record 2's check is held until the other three invocations have completed, or until
record 4's check has started, which is then held until record 2's failure is established. Both
orders need record 4's check run ahead of record 2's establishment, two positions past it, so the
tests skip under a speculation window below 2 (ExampleCandidateCase). They sit beside
F-34.3-139's conformance tests (ConformanceOrderedEstablishmentTest), not in place of them.

See docs/understand/programming-model/25-schedule-dependent-failures.md."
Class {
	#name : #Example25ScheduleDependentFailures,
	#superclass : #ExampleCandidateCase,
	#category : 'Examples-ProgrammingModel'
}

{ #category : #checking }
Example25ScheduleDependentFailures class >> check: anInteger [
	"Check record anInteger of the batch, naming the process for its role, C0 to C3. Records 2 and
	4 are invalid. Record 2's check reaches #example25Record2Checking, notes #example25Record2Fails
	and signals. Record 4's notes #example25Record4Started, reaches #example25Record4Checking and
	yields — a cancellation point (§8.2) —, its ifCurtailed: block noting a cancellation there
	(#example25Record4Cancelled); then it notes #example25Record4Fails and signals. A schedule may
	hold a check at those checkpoints; unscripted they pass."
	Processor activeProcess name: 'C' , (anInteger - 1) printString.
	anInteger = 2 ifTrue: [
		Checkpoint reach: #example25Record2Checking.
		Checkpoint reach: #example25Record2Fails.
		^ Error signal: 'record 2 is invalid' ].
	anInteger = 4 ifTrue: [
		[ Checkpoint reach: #example25Record4Started.
		  Checkpoint reach: #example25Record4Checking.
		  Processor yield ]
			ifCurtailed: [ Checkpoint reach: #example25Record4Cancelled ].
		Checkpoint reach: #example25Record4Fails.
		^ Error signal: 'record 4 is invalid' ].
	^ #valid
]

{ #category : #scheduling }
Example25ScheduleDependentFailures class >> watchRecord4 [
	"The second order's watcher, a task outside the transaction: yield until record 4's check (the
	process C3) waits at its checkpoint — held at #example25Record4Checking —, then arrive at
	#example25Record4Held, which releases record 2's check. Answers #held. (WS-D6.2: releasing
	record 2's check as soon as record 4's had started left a window in which record 2's failure
	could be established, and its cancellation reach record 4's check, before that check arrived
	at its hold, so that the schedule never saw the arrival — under the parallel executor.)"
	1 to: 2000000 do: [ :i |
		(RuntimeDiagnostics processes anySatisfy: [ :row |
			(row at: 2) = 'C3' and: [ (row at: 4) == #waiting and: [ (row at: 5) == #checkpoint ] ] ])
				ifTrue: [
					Checkpoint reach: #example25Record4Held.
					^ #held ].
		Processor yield ].
	^ Error signal: 'record 4''s check never waited at its checkpoint'
]

{ #category : #checking }
Example25ScheduleDependentFailures >> checkBatch [
	"The batch checked inside Transaction atomic: by the test process, named owner25 for the
	scripts. The handler answers what the CollectionFailure reports — the input positions of the
	established failures and their messages, in the aggregate's order, and whether a cancellation
	was retained (§8.9) — and the transaction commits."
	Processor activeProcess name: 'owner25'.
	^ Transaction atomic: [
		[ (1 to: 4) parallelCollect: [ :i | Example25ScheduleDependentFailures check: i ].
		  #allValid ]
			on: CollectionFailure
			do: [ :failure |
				failure return: {
					failure positions asArray.
					(failure failures collect: [ :each | each messageText ]) asArray.
					failure cancellation notNil } ] ]
]

{ #category : #examples }
Example25ScheduleDependentFailures >> testRecord4FinishesFirstAndBothFailuresAreReported [
	<conforms: 'E-33.6-25'>
	| script var report |
	self skipUnlessAhead: 2.
	"Record 2's check waits until the three other invocations have completed, record 4's failure
	among them."
	script := ScheduleScript named: #laterFailureFinishesFirst.
	script checkpoint: #example25Record2Checking for: 'C1' occurrence: 1.
	script checkpoint: #childCompleted for: nil occurrence: 3.
	script order: #childCompleted before: #example25Record2Checking.
	self runSchedule: script during: [ report := self checkBatch ].
	"Both failures were established and are presented in position order, though record 4's was
	detected first; nothing was cancelled."
	self assert: { #(2 4) asArray. #('record 2 is invalid' 'record 4 is invalid') asArray. false } equals: report.
	self assertPassOf: #example25Record4Fails before: #example25Record2Fails.
	self assert: 0 equals: (self arrivalsAt: #example25Record4Cancelled)
]

{ #category : #examples }
Example25ScheduleDependentFailures >> testTheResponseReachesRecord4First [
	<conforms: 'E-33.6-25'>
	| script var report |
	self skipUnlessAhead: 2.
	"Record 2's check waits until record 4's has started and is held at work — a watcher task sees
	it waiting there —, where it stays until record 2's failure is established, the owner's
	second establishment (record 1's is the first)."
	script := ScheduleScript named: #laterFailureCancelledFirst.
	script checkpoint: #example25Record2Checking for: 'C1' occurrence: 1.
	script checkpoint: #example25Record4Started for: 'C3' occurrence: 1.
	script checkpoint: #example25Record4Held.
	script order: #example25Record4Held before: #example25Record2Checking.
	script checkpoint: #example25Record4Checking for: 'C3' occurrence: 1.
	script checkpoint: #childEstablished for: 'owner25' occurrence: 2.
	script order: #childEstablished before: #example25Record4Checking.
	self runSchedule: script during: [
		| watcher |
		watcher := Task execute: [ Example25ScheduleDependentFailures watchRecord4 ].
		report := self checkBatch.
		self assert: #held equals: watcher observation value ].
	"Only record 2's failure was established: record 4's check accepted the response's
	cancellation before it reached its failure, which the report retains."
	self assert: { #(2) asArray. #('record 2 is invalid') asArray. true } equals: report.
	self assert: 1 equals: (self arrivalsAt: #example25Record4Cancelled).
	self assert: 0 equals: (self arrivalsAt: #example25Record4Fails).
	self assertPassOf: #childEstablished occurrence: 1 before: #example25Record4Cancelled occurrence: 1
]
