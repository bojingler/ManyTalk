"The recovery rows of closed children (spec §16.5, §16.7.10–16.7.12, §20.6–20.7, §6.8.6,
Companion §2.4; ADR-020 D.6, E.1–E.5, R.1), all scripted: a retry and a member's re-execution
both restarting the private cells a collection's plan imports from their template (F-34.3-043,
orders retryDiscardsImportedEnvironments and reexecutionRestoresPrivateCells), a parent's
recovery record invalidated with the failure it was built from (F-34.3-062, order
recoveryInvalidated), a later member's outcome invalidated with the earlier outcome it read
(F-34.3-063, order laterOutcomeInvalidated), and attempt-local derived cancellation removed by a
retry while an external cancellation request persists (F-34.3-065, orders
derivedCancellationDiscardedOnRetry and externalRequestSurvivesRetry), and a plan's answer to a
member that is found stale (F-34.3-730, order answeredThenStale; §19.12.4). Each transaction runs in a
task named after its role; a whole retry is forced at the commit — the parent writes a shared cell,
so its commit validates every retained read (ADR-019 D.5), and the script holds it at
#atomicBeforeCommit while the test writes a location some retained read covers —, a member's
re-execution by holding it after its read (ConformanceClosedChildCase). Each attempt notes its
start, so that the notes of every attempt and every execution are read by occurrence.

Written by WS-D6's round 1; every test skipped until WS-F4.1 (M6a's families, the acceptor,
re-execution, doom and the derived decision, ADR-020 D, E, H) had merged, and runs since, with
M6b's members run ahead too (WS-F4.2's window)."
Class {
	#name : #ConformanceChildRecoveryTest,
	#superclass : #ConformanceClosedChildCase,
	#category : 'Conformance-ClosedChildren'
}

{ #category : #tasks }
ConformanceChildRecoveryTest class >> importingCountIn: aRole reading: aConflict writing: anOut log: aLog [
	"F-34.3-043's first task (role aRole): count is a var cell of this method, 10. Inside
	Transaction atomic:, which reads aConflict and writes anOut, two callbacks each increment the
	private copy of count that the collection's plan imports (under: #(count), §6.8.6) and note the
	value they saw. The task logs, after the transaction, its own count — never touched by a
	callback — and the callbacks' answers."
	| var count result |
	ConformanceClosedChildCase named: aRole.
	count := 10.
	result := Transaction atomic: [
		ConformanceClosedChildCase note: #attempt043.
		aConflict at: 1.
		anOut at: 1 put: #written.
		#(0 1) parallelCollect: [ :i |
				count := count + 1.
				ConformanceClosedChildCase note: 'count043 C' , i printString , ' ' , count printString.
				count ]
			under: #(count) ].
	ConformanceClosedChildCase logEntry: count in: aLog.
	result do: [ :each | ConformanceClosedChildCase logEntry: each in: aLog ].
	^ #done
]

{ #category : #tasks }
ConformanceChildRecoveryTest class >> reexecutedCountIn: aRole reading: aCell log: aLog [
	"F-34.3-043's second task (role aRole): the same import, two callbacks named for their
	positions; C0 increments its copy, notes it, reads aCell and arrives at #c0Read043, where the
	script holds it while the test writes aCell, so that its establishment finds the read stale and
	re-executes it (ADR-020 E.1)."
	| var count result |
	ConformanceClosedChildCase named: aRole.
	count := 10.
	result := Transaction atomic: [
		#(0 1) parallelCollect: [ :i |
				ConformanceClosedChildCase memberAt: i.
				count := count + 1.
				ConformanceClosedChildCase note: 'count043 C' , i printString , ' ' , count printString.
				i = 0 ifTrue: [
					aCell at: 1.
					Checkpoint reach: #c0Read043 ].
				count ]
			under: #(count) ].
	ConformanceClosedChildCase logEntry: count in: aLog.
	result do: [ :each | ConformanceClosedChildCase logEntry: each in: aLog ].
	^ #done
]

{ #category : #callbacks }
ConformanceChildRecoveryTest class >> failReading: aLimit [
	"A member that reads aLimit and fails with a payload derived from what it read: the limit plus
	one (§16.7.9's failure witness)."
	(ConformanceChildFailure payload: (aLimit at: 1) + 1) signal: 'over the limit'
]

{ #category : #tasks }
ConformanceChildRecoveryTest class >> recoverFrom: aLimit into: aRecords named: aRole log: aLog [
	"F-34.3-062's task: inside Transaction atomic: one member reads aLimit and fails with the limit
	plus one; the parent's handler builds a recovery record from the failure's payload and writes it
	into aRecords — a writing commit, validated —, and the transaction answers the record."
	| record |
	ConformanceClosedChildCase named: aRole.
	record := Transaction atomic: [
		ConformanceClosedChildCase note: #attempt062.
		[ #(0) parallelCollect: [ :i | ConformanceChildRecoveryTest failReading: aLimit ] ]
			on: CollectionFailure
			do: [ :failure |
				| text |
				text := 'recovered from ' , ((failure failures at: 1) fieldAt: #payload ifAbsent: [ nil ]) printString.
				aRecords at: 1 put: text.
				failure return: text ] ].
	ConformanceClosedChildCase logEntry: record in: aLog.
	^ #done
]

{ #category : #tasks }
ConformanceChildRecoveryTest class >> chainFrom: aY through: anX into: aZ named: aRole log: aLog [
	"F-34.3-063's task: inside Transaction atomic: C0 reads y and writes x := y + 1; C1, run after
	C0's establishment, reads x — C0's write, from the family's delta (ADR-020 C.3) — and writes z
	:= x * 10. The members' writes make the commit a writing one, validated."
	| outcome |
	ConformanceClosedChildCase named: aRole.
	outcome := Transaction atomic: [
		ConformanceClosedChildCase note: #attempt063.
		#(0 1) parallelDo: [ :i |
			i = 0
				ifTrue: [ anX at: 1 put: (aY at: 1) + 1 ]
				ifFalse: [ aZ at: 1 put: (anX at: 1) * 10 ] ].
		#committed ].
	ConformanceClosedChildCase logEntry: outcome in: aLog.
	^ #done
]

{ #category : #callbacks }
ConformanceChildRecoveryTest class >> gatedAt: anInteger by: aGate [
	"F-34.3-065's callback at logical position anInteger: it notes that it runs and reads aGate;
	while the gate is closed (0) position 0 fails, and its established failure cancels the
	unfinished positions 1 and 2 (ADR-020 E.4), which meanwhile wait for that derived cancellation
	and note it as they accept it ('cancelled065 C1'). Without the wait, a member run ahead of C0's
	establishment (M6b) could complete first and keep its own outcome (D35, stream default 13), and
	the decision would cancel nothing (WS-D6.2). With the gate open every position completes."
	ConformanceClosedChildCase memberAt: anInteger.
	ConformanceClosedChildCase note: 'ran065 C' , anInteger printString.
	(aGate at: 1) = 0 ifTrue: [
		anInteger = 0 ifTrue: [ (ConformanceChildFailure payload: 0) signal: 'the gate is closed' ].
		[ ConformanceClosedChildCase spinUntilCancelled ]
			ifCurtailed: [ ConformanceClosedChildCase note: 'cancelled065 C' , anInteger printString ] ].
	^ anInteger
]

{ #category : #tasks }
ConformanceChildRecoveryTest class >> derivedCancellationBy: aGate writing: anOut named: aRole log: aLog [
	"F-34.3-065's task: inside Transaction atomic: three callbacks gated by aGate; while the gate is
	closed C0 fails and the derived decision cancels C1 and C2; the parent's handler notes whether
	the aggregate retained that cancellation ('handled065 true'), writes anOut — a writing commit,
	validated — and recovers. The task logs the transaction's answer."
	| outcome |
	ConformanceClosedChildCase named: aRole.
	outcome := Transaction atomic: [
		ConformanceClosedChildCase note: #attempt065.
		[ #(0 1 2) parallelCollect: [ :i | ConformanceChildRecoveryTest gatedAt: i by: aGate ].
		  anOut at: 1 put: #allRan.
		  #allRan ]
			on: CollectionFailure
			do: [ :failure |
				ConformanceClosedChildCase note: 'handled065 ' , failure cancellation notNil printString.
				anOut at: 1 put: #recovered.
				failure return: #recovered ] ].
	ConformanceClosedChildCase logEntry: outcome in: aLog.
	^ #done
]

{ #category : #tests }
ConformanceChildRecoveryTest >> testARetryRestartsImportedCellsFromTheirTemplate [
	<conforms: 'F-34.3-043'>
	| conflict out log script |
	"§34.3 'transactional retry discarding imported environments', order
	retryDiscardsImportedEnvironments (§6.8.6: each invocation's private cells start from the
	collection's template; §16.5, §20.3 'Parent retry discards child outcomes from that attempt';
	ADR-020 B.5, E.3): two callbacks increment the private copy of a var cell their plan imports
	(under: #(count)) and note what they saw. The parent's commit is held at #atomicBeforeCommit
	while the test writes a cell the parent read, so the commit fails and the transaction retries
	(#atomicRetrying, the second #atomicEntered). The retried callbacks start again from the
	template: all four executions noted 11, none 12, and the task's own count is still 10."
	conflict := self newCell: 0.
	out := self newCell: nil.
	log := self newLog.
	script := ScheduleScript named: #retryDiscardsImportedEnvironments.
	script checkpoint: #atomicBeforeCommit for: 'parent043a' occurrence: 1.
	script checkpoint: #conflictWritten043.
	script order: #conflictWritten043 before: #atomicBeforeCommit.
	script checkpoint: #atomicRetrying for: 'parent043a' occurrence: 1.
	script checkpoint: #atomicEntered for: 'parent043a' occurrence: 2.
	self runSchedule: script during: [
		| task |
		task := Task execute: [ ConformanceChildRecoveryTest importingCountIn: 'parent043a' reading: conflict writing: out log: log ].
		Checkpoint await: #atomicBeforeCommit.
		conflict at: 1 put: 1.
		Checkpoint reach: #conflictWritten043.
		self assert: #done equals: task observation value ].
	self assert: 2 equals: (self arrivalsAt: #attempt043).
	self assert: 4 equals: (self notesBeginningWith: 'count043 ') size.
	self assert: 2 equals: (self arrivalsAt: #'count043 C0 11').
	self assert: 2 equals: (self arrivalsAt: #'count043 C1 11').
	self assert: { 10. 11. 11 } equals: (self entriesOf: log)
]

{ #category : #tests }
ConformanceChildRecoveryTest >> testAReexecutionRestartsImportedCellsFromTheirTemplate [
	<conforms: 'F-34.3-043'>
	| cell log script |
	"§34.3 'transactional retry discarding imported environments', order
	reexecutionRestoresPrivateCells (Companion §2.4: 'On child retry, the runtime restores the
	callback's applicable entry state, including invocation-private lexical bindings'; ADR-020 B.5,
	E.1): C0 increments its private copy of the imported cell, notes 11, reads a shared cell and is
	held at #c0Read043 while the test writes that cell; released, C0 completes, its establishment
	finds its read stale and the owner re-executes it (#childInvalidated). The re-executed callback
	starts from the template again and notes 11, not 12; C1, run after C0's establishment, notes 11
	once; the parent's own count is still 10."
	cell := self newCell: 0.
	log := self newLog.
	script := ScheduleScript named: #reexecutionRestoresPrivateCells.
	script checkpoint: #c0Read043 for: 'C0' occurrence: 1.
	script checkpoint: #cellWritten043.
	script order: #cellWritten043 before: #c0Read043.
	script checkpoint: #childInvalidated for: 'parent043b' occurrence: 1.
	self runSchedule: script during: [
		| task |
		task := Task execute: [ ConformanceChildRecoveryTest reexecutedCountIn: 'parent043b' reading: cell log: log ].
		Checkpoint await: #c0Read043.
		cell at: 1 put: 1.
		Checkpoint reach: #cellWritten043.
		self assert: #done equals: task observation value ].
	self assert: 1 equals: (self arrivalsAt: #childInvalidated).
	self assert: 3 equals: (self notesBeginningWith: 'count043 ') size.
	self assert: 2 equals: (self arrivalsAt: #'count043 C0 11').
	self assert: 1 equals: (self arrivalsAt: #'count043 C1 11').
	self assert: { 10. 11. 11 } equals: (self entriesOf: log)
]

{ #category : #tasks }
ConformanceChildRecoveryTest class >> answeredIn: aRole reading: aCell tracing: aTrace log: aLog [
	"F-34.3-730's task: C0 reads aCell and signals; the plan of the collection answers, once, and the
	restart's block writes into the cell of aTrace that the read value names."
	| result |
	ConformanceClosedChildCase named: aRole.
	result := Transaction atomic: [
		#(0 1)
			parallelCollect: [ :i |
				ConformanceClosedChildCase memberAt: i.
				i = 0
					ifTrue: [ | read |
						read := aCell at: 1.
						[ ZeroDivide signal ]
							withRestart: #use
							offering: { #factor -> #scalar }
							do: [ :factor |
								aTrace at: read put: factor.
								Checkpoint reach: #c0Applied730.
								read * factor ] ]
					ifFalse: [ i ] ]
			answering: (AnswerPlan on: ZeroDivide choose: #use with: { 10 }) ].
	result do: [ :each | ConformanceClosedChildCase logEntry: each in: aLog ].
	^ #done
]

{ #category : #tests }
ConformanceChildRecoveryTest >> testAnEntryAppliedInAStaleChildLeavesNoTrace [
	<conforms: 'F-34.3-730'>
	| cell trace log script |
	"§34.3 'a plan entry applied in a stale candidate child leaving no application-visible trace', order
	answeredThenStale (§19.12.4: 'A plan entry it applies remains provisional with the candidate.'): the
	plan has answered C0's signal when the test writes what C0 read. The re-executed callback reads
	the new value and is answered again, although the entry applies once; what the restart wrote for the
	old value is not there."
	cell := self newCell: 1.
	trace := SharedStorage size: 2 initial: 0.
	log := self newLog.
	script := ScheduleScript named: #answeredThenStale.
	script checkpoint: #c0Applied730 for: 'C0' occurrence: 1.
	script checkpoint: #cellWritten730.
	script order: #cellWritten730 before: #c0Applied730.
	self runSchedule: script during: [ | task |
		task := Task execute: [
			ConformanceChildRecoveryTest answeredIn: 'parent730' reading: cell tracing: trace log: log ].
		Checkpoint await: #c0Applied730.
		cell at: 1 put: 2.
		Checkpoint reach: #cellWritten730.
		self assert: #done equals: task observation value ].
	self assert: 2 equals: (self arrivalsAt: #c0Applied730).
	self assert: { 0. 10 } equals: { trace at: 1. trace at: 2 }.
	self assert: { 20. 1 } equals: (self entriesOf: log)
]

{ #category : #tests }
ConformanceChildRecoveryTest >> testRecoveryWritesFollowTheRevalidatedFailure [
	<conforms: 'F-34.3-062'>
	| limit records log script var seen |
	"§34.3 'invalidation of parent recovery writes when their supporting child failure becomes
	invalid', order recoveryInvalidated (§16.7.10, §16.7.11: 'It is insufficient to delete a
	failure entry while retaining the parent recovery effects that the failure caused'; ADR-020
	D.6, E.3, E.6): a member reads limit (7) and fails with 8; the parent's handler writes a
	recovery record built from the failure. Held at #atomicBeforeCommit, the transaction's record
	is invisible to the test, which writes limit := 9; the commit's validation fails on the failed
	member's retained read and the transaction retries: only the second attempt's record — built
	from 10 — is committed, and the first one was never observed."
	limit := self newCell: 7.
	records := self newCell: #none.
	log := self newLog.
	script := ScheduleScript named: #recoveryInvalidated.
	script checkpoint: #atomicBeforeCommit for: 'parent062' occurrence: 1.
	script checkpoint: #limitWritten062.
	script order: #limitWritten062 before: #atomicBeforeCommit.
	script checkpoint: #atomicRetrying for: 'parent062' occurrence: 1.
	self runSchedule: script during: [
		| task |
		task := Task execute: [ ConformanceChildRecoveryTest recoverFrom: limit into: records named: 'parent062' log: log ].
		Checkpoint await: #atomicBeforeCommit.
		seen := records at: 1.
		limit at: 1 put: 9.
		Checkpoint reach: #limitWritten062.
		self assert: #done equals: task observation value ].
	self assert: #none equals: seen.
	self assert: 'recovered from 10' equals: (records at: 1).
	self assert: { 'recovered from 10' } equals: (self entriesOf: log).
	self assert: 2 equals: (self arrivalsAt: #attempt062)
]

{ #category : #tests }
ConformanceChildRecoveryTest >> testLaterOutcomesFollowARevalidatedEarlierOutcome [
	<conforms: 'F-34.3-063'>
	| x y z log script var during |
	"§34.3 'invalidation of later child outcomes dependent on an invalidated earlier outcome', order
	laterOutcomeInvalidated (§16.7.10: 'If a successful earlier child supplies state read by a
	later failure witness, the later failure depends on the earlier contribution'; §16.7.11;
	ADR-020 C.3, D.6, E.3): C0 reads y (1) and writes x := 2; C1 reads x from the delta and writes
	z := 20. While the commit is held at #atomicBeforeCommit an ordinary reader sees neither write
	and the test writes y := 5: the validation fails on C0's retained read, the transaction retries,
	and the committed x and z both follow the new y — 6 and 60."
	x := self newCell: 0.
	y := self newCell: 1.
	z := self newCell: 0.
	log := self newLog.
	script := ScheduleScript named: #laterOutcomeInvalidated.
	script checkpoint: #atomicBeforeCommit for: 'parent063' occurrence: 1.
	script checkpoint: #yWritten063.
	script order: #yWritten063 before: #atomicBeforeCommit.
	script checkpoint: #atomicRetrying for: 'parent063' occurrence: 1.
	self runSchedule: script during: [
		| task |
		task := Task execute: [ ConformanceChildRecoveryTest chainFrom: y through: x into: z named: 'parent063' log: log ].
		Checkpoint await: #atomicBeforeCommit.
		during := { x at: 1. z at: 1 }.
		y at: 1 put: 5.
		Checkpoint reach: #yWritten063.
		self assert: #done equals: task observation value ].
	self assert: { 0. 0 } equals: during.
	self assert: 6 equals: (x at: 1).
	self assert: 60 equals: (z at: 1).
	self assert: 2 equals: (self arrivalsAt: #attempt063)
]

{ #category : #tests }
ConformanceChildRecoveryTest >> testDerivedCancellationIsDiscardedOnRetry [
	<conforms: 'F-34.3-065'>
	| gate out log script |
	"§34.3 'removal of attempt-local derived cancellation on retry while preserving external
	cancellation requests', order derivedCancellationDiscardedOnRetry (§16.7.12: a derived decision
	'must not become an independent persistent cancellation request against a later retry';
	§20.7, Companion §2.4; ADR-020 E.4): with the gate closed, C0 reads it and fails; its
	established failure cancels C1 and C2 — which wait for it, run ahead or not —, so the parent's
	handler receives the aggregate with the cancellation retained and recovers. The commit is held
	at #atomicBeforeCommit while the test opens the gate, so C0's retained read is stale and the
	transaction retries: the derived cancellation went with the first attempt — every
	'cancelled065' note precedes the second attempt's start —, and in the retried attempt C0
	succeeds and C1 and C2 run uncancelled — their notes follow the second attempt's start —, no
	handler runs and the transaction answers #allRan."
	gate := self newCell: 0.
	out := self newCell: #none.
	log := self newLog.
	script := ScheduleScript named: #derivedCancellationDiscardedOnRetry.
	script checkpoint: #atomicBeforeCommit for: 'parent065a' occurrence: 1.
	script checkpoint: #gateOpened065.
	script order: #gateOpened065 before: #atomicBeforeCommit.
	script checkpoint: #atomicRetrying for: 'parent065a' occurrence: 1.
	self runSchedule: script during: [
		| task |
		task := Task execute: [ ConformanceChildRecoveryTest derivedCancellationBy: gate writing: out named: 'parent065a' log: log ].
		Checkpoint await: #atomicBeforeCommit.
		gate at: 1 put: 1.
		Checkpoint reach: #gateOpened065.
		self assert: #done equals: task observation value ].
	self assert: { #allRan } equals: (self entriesOf: log).
	self assert: #allRan equals: (out at: 1).
	self assert: 2 equals: (self arrivalsAt: #attempt065).
	self assert: #(#'handled065 true') asArray equals: (self notesBeginningWith: 'handled065 ').
	#(#'cancelled065 C1' #'cancelled065 C2') do: [ :note |
		(self arrivalsAt: note) > 0 ifTrue: [
			self assertPassOf: note occurrence: (self arrivalsAt: note) before: #attempt065 occurrence: 2 ] ].
	self assertPassOf: #attempt065 occurrence: 2 before: #'ran065 C1' occurrence: (self arrivalsAt: #'ran065 C1').
	self assertPassOf: #attempt065 occurrence: 2 before: #'ran065 C2' occurrence: (self arrivalsAt: #'ran065 C2')
]

{ #category : #tests }
ConformanceChildRecoveryTest >> testAnExternalRequestSurvivesTheRetry [
	<conforms: 'F-34.3-065'>
	| gate out log script |
	"§34.3 F-34.3-065, order externalRequestSurvivesRetry (§16.7.12: 'An independently recorded
	external cancellation request remains effective regardless of whether a derived decision is
	discarded'; §20.10's last paragraph, §8.9; ADR-020 E.5, ADR-019 B.6): the same scenario — the
	first attempt's handler receives the derived cancellation retained —; while the commit is held
	at #atomicBeforeCommit the test cancels the task and then opens the gate. The request is not
	snapshot data: the failed commit's rollback does not erase it, and the retry point delivers it
	— the task ends cancelled, no second attempt starts, nothing is committed."
	gate := self newCell: 0.
	out := self newCell: #none.
	log := self newLog.
	script := ScheduleScript named: #externalRequestSurvivesRetry.
	script checkpoint: #atomicBeforeCommit for: 'parent065b' occurrence: 1.
	script checkpoint: #gateOpened065.
	script order: #gateOpened065 before: #atomicBeforeCommit.
	script checkpoint: #atomicRetrying for: 'parent065b' occurrence: 1.
	self runSchedule: script during: [
		| task |
		task := Task execute: [ ConformanceChildRecoveryTest derivedCancellationBy: gate writing: out named: 'parent065b' log: log ].
		Checkpoint await: #atomicBeforeCommit.
		task cancel.
		gate at: 1 put: 1.
		Checkpoint reach: #gateOpened065.
		self assert: task observation awaitOutcome isCancelled ].
	self assert: 1 equals: (self arrivalsAt: #attempt065).
	self assert: #(#'handled065 true') asArray equals: (self notesBeginningWith: 'handled065 ').
	self assert: #() asArray equals: (self entriesOf: log).
	self assert: #none equals: (out at: 1)
]
