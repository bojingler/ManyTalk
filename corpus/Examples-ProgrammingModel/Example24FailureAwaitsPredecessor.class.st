"Example 24 of spec §33.6: a later transactional candidate failure delayed by predecessor
validation (§20.12.1–20.12.3, §20.2, §20.5, §20.7, §20.10, §8.9; ADR-020 C.3, D.1, E.4, F.7, J.2,
N.1; E-33.6-24).

§20.12.2's two members inside Transaction atomic:, with a third that is still at work: a
transaction-compatible parallelCollect: of three invocations, whose failure the transaction
handles.

	Transaction atomic: [
		[ (1 to: 3) parallelCollect: [ :i |
				Example24FailureAwaitsPredecessor invocation: i recordingIn: results ].
		  #noFailure ]
			on: CollectionFailure
			do: [ :failure | failure return: failure positions asArray ] ]

Invocation 1 — C0, the family's first member — is a long-running computation: it sums 1 to 2000
in two halves and records the sum. Invocation 2 — C1 — rejects its input at once: it signals an
Error. Invocation 3 — C2 — is other work, which records #otherWork when it finishes.

Inside a transaction every invocation is a closed child transaction, and the outcomes are
established one position at a time in logical order: C0's, then C1's, then C2's (§20.2). Later
invocations run ahead of their predecessors' establishment as candidates (ADR-020 J.2), so C1
starts while C0 computes and reaches its failure at once. §20.12.1's three events then happen
apart (testTheLaterFailureWaitsForTheEarlierInvocation):

1. Provisional detection. C1 has unwound and handed in a candidate failure while C0 still
   computes. RuntimeDiagnostics attempts says so: C1's record is #complete with the candidate
   outcome #failed, C0's #running, and the family's frontier is 0 with no established failure.
   Nothing follows from it: C0 is not cancelled — 'C1's physical detection of a signal does not
   authorize failure-derived cancellation of C0 or other siblings' (§20.12.2) —, C2 goes on, and
   no handler runs.
2. Outcome establishment. C0 finishes and its success is established; then C1's failure is
   validated at its logical position and established (§20.5, §16.7).
3. Structured response. Only then does the operation cancel its unfinished invocations — C2 — and
   settle them, and only then does it deliver the CollectionFailure, the cancellation retained
   (§20.7, §8.9). The handler recovers, so the transaction commits C0's sum and nothing of C1 or
   C2 (§20.8).

The test forces that order with a schedule script — the device a test uses to make happen what a
program meets by chance, whenever C0 happens to run long: C0 is held halfway until a watcher, a
task outside the transaction, has read RuntimeDiagnostics attempts, and C2 is held in its work
until C1's failure has been established. A program needs no script: the same three events happen
whenever invocation 1 runs longer than invocation 2. The order needs two invocations run ahead
of C0, so the test skips under a speculation window below 2 (ExampleCandidateCase).

The latency consequence (§20.12.3). Neither ordinary nor transactional structured execution
promises a bounded failure-response latency, and a transaction-compatible collection adds a
dependency: a later invocation's failure is established — and answered, by the cancellation of
its siblings and the delivery of the aggregate — only once every earlier invocation's outcome is
established, however long the earlier invocation runs. Running ahead lets C1's and C2's work
overlap C0's; it does not deliver C1's failure earlier, and under a speculation window of 0 C1 does
not even start before C0 is established. Hence the remedies Collection's class comment names: a
program that wants an early failure response from independent work runs it outside the
transaction, or splits a long invocation into shorter ones; one whose invocations share state
that must commit together, or not at all, pays for that guarantee with this delay.

Outside a transaction (testOutsideATransactionTheFailureRespondsAtOnce) the same three
invocations show the other side, C1 failing once C0 is halfway and C2 at work: an ordinary
structured operation establishes C1's failure when C1 settles, without waiting for earlier
positions, and cancels C0 halfway and C2 at work at once (§20.12.2's first paragraph). The failure
response is early; C0's work is lost, and nothing is rolled back — an ordinary invocation's effects
stay (example 3).

See docs/understand/programming-model/24-failure-awaits-predecessor.md."
Class {
	#name : #Example24FailureAwaitsPredecessor,
	#superclass : #ExampleCandidateCase,
	#category : 'Examples-ProgrammingModel'
}

{ #category : #invocations }
Example24FailureAwaitsPredecessor class >> invocation: anInteger recordingIn: results [
	"The operation's callback for input position anInteger, which names its process for its role,
	C0 to C2. Invocation 1 is the long-running computation, invocation 2 rejects its input at once
	— it notes #example24C1Fails and signals —, invocation 3 is other work. results is a
	SharedStorage of three cells, one per invocation."
	Processor activeProcess name: 'C' , (anInteger - 1) printString.
	anInteger = 2 ifTrue: [
		Checkpoint reach: #example24C1Fails.
		^ Error signal: 'invocation 2 rejects its input' ].
	anInteger = 3 ifTrue: [ ^ self otherWorkRecordingIn: results ].
	^ self longComputationRecordingIn: results
]

{ #category : #invocations }
Example24FailureAwaitsPredecessor class >> longComputationRecordingIn: results [
	"C0's work: the sum of 1 to 2000 in two halves, reaching #example24Halfway between them —
	where a schedule may hold it —, then recorded in results' first cell and noted
	(#example24C0Done). An ifCurtailed: block notes a cancellation (#example24C0Cancelled)."
	^ [ | half sum |
	    half := (1 to: 1000) inject: 0 into: [ :total :each | total + each ].
	    Checkpoint reach: #example24Halfway.
	    sum := (1001 to: 2000) inject: half into: [ :total :each | total + each ].
	    results at: 1 put: sum.
	    Checkpoint reach: #example24C0Done.
	    sum ]
		ifCurtailed: [ Checkpoint reach: #example24C0Cancelled ]
]

{ #category : #invocations }
Example24FailureAwaitsPredecessor class >> otherWorkRecordingIn: results [
	"C2's work: it notes its start (#example24C2Started), reaches #example24C2Working — where a
	schedule may hold it, as a stand-in for work still running — and records #otherWork in
	results' third cell. An ifCurtailed: block notes a cancellation (#example24C2Cancelled)."
	^ [ Checkpoint reach: #example24C2Started.
	    Checkpoint reach: #example24C2Working.
	    results at: 3 put: #otherWork.
	    #otherWork ]
		ifCurtailed: [ Checkpoint reach: #example24C2Cancelled ]
]

{ #category : #watching }
Example24FailureAwaitsPredecessor class >> watchInto: observed [
	"The watcher, a task outside the transaction. Once C0 is held halfway, C1 waits for its turn —
	its candidate outcome complete —, C2 is held in its work and the owner waits in the
	operation's join, it records in observed what RuntimeDiagnostics attempts then says (spec §31;
	ADR-020 N.1): C1's mode, state and candidate outcome, C0's state, and the family's frontier and
	established failures. Then it releases C0, arriving at #example24Observed. Answers #observed."
	| var rows c0 c1 family |
	self waitUntil: 'C0' waitsOn: #checkpoint.
	self waitUntil: 'C1' waitsOn: #turn.
	self waitUntil: 'C2' waitsOn: #checkpoint.
	self waitUntil: 'owner24' waitsOn: #scope.
	[ rows := RuntimeDiagnostics attempts.
	  #('C0' 'C1' 'owner24') allSatisfy: [ :name | (self row: name in: rows) notNil ] ]
		whileFalse: [ Processor yield ].
	c0 := self row: 'C0' in: rows.
	c1 := self row: 'C1' in: rows.
	family := (self row: 'owner24' in: rows) at: 17.
	observed at: 1 put: (c1 at: 13).
	observed at: 2 put: (c1 at: 14).
	observed at: 3 put: (c1 at: 15).
	observed at: 4 put: (c0 at: 14).
	observed at: 5 put: (family at: 3).
	observed at: 6 put: (family at: 5).
	Checkpoint reach: #example24Observed.
	^ #observed
]

{ #category : #watching }
Example24FailureAwaitsPredecessor class >> waitUntil: aString waitsOn: aKind [
	"Yield until the process named aString is parked on a wait of aKind (RuntimeDiagnostics
	processes rows { pid. name. band. state. waitKind. ... }), so that a snapshot lists it under
	either executor."
	1 to: 2000000 do: [ :i |
		(RuntimeDiagnostics processes anySatisfy: [ :row |
			(row at: 2) = aString and: [ (row at: 4) == #waiting and: [ (row at: 5) == aKind ] ] ])
				ifTrue: [ ^ self ].
		Processor yield ].
	Error signal: aString , ' never waited on ' , aKind
]

{ #category : #watching }
Example24FailureAwaitsPredecessor class >> row: aString in: rows [
	"The RuntimeDiagnostics attempts record of the process named aString — { pid. name. retries.
	state. waitKind. reads. redo. undo. grants. layers. parent. position. mode. member. outcome.
	reexecutions. family } —, or nil."
	^ rows detect: [ :each | (each at: 2) = aString ] ifNone: [ nil ]
]

{ #category : #running }
Example24FailureAwaitsPredecessor >> summaryOf: failure [
	"What the handler answers: the input positions of the established failures, their messages,
	and whether a cancellation was retained (§8.9)."
	^ {
		failure positions asArray.
		(failure failures collect: [ :each | each messageText ]) asArray.
		failure cancellation notNil }
]

{ #category : #examples }
Example24FailureAwaitsPredecessor >> testTheLaterFailureWaitsForTheEarlierInvocation [
	<conforms: 'E-33.6-24'>
	| results observed script var outcome |
	self skipUnlessAhead: 2.
	results := SharedStorage size: 3 initial: nil.
	observed := SharedStorage size: 6 initial: nil.
	Processor activeProcess name: 'owner24'.
	"C0 stays halfway until the watcher has looked; C2 stays in its work until C1's failure is
	established, the owner's second establishment (C0's is the first)."
	script := ScheduleScript named: #laterFailureAwaitsPredecessor.
	script checkpoint: #example24Halfway for: 'C0' occurrence: 1.
	script checkpoint: #example24Observed.
	script order: #example24Observed before: #example24Halfway.
	script checkpoint: #example24C2Working for: 'C2' occurrence: 1.
	script checkpoint: #childEstablished for: 'owner24' occurrence: 2.
	script order: #childEstablished before: #example24C2Working.
	self runSchedule: script during: [
		| watcher |
		watcher := Task execute: [ Example24FailureAwaitsPredecessor watchInto: observed ].
		outcome := Transaction atomic: [
			[ (1 to: 3) parallelCollect: [ :i |
					Example24FailureAwaitsPredecessor invocation: i recordingIn: results ].
			  #noFailure ]
				on: CollectionFailure
				do: [ :failure |
					Checkpoint reach: #example24FailureDelivered.
					failure return: (self summaryOf: failure) ] ].
		self assert: #observed equals: watcher observation value ].
	"1. Provisional detection: C1, run ahead as a candidate, had handed in its failure — complete,
	#failed — while C0 still ran and the family had established nothing."
	self assert: #(#candidate #complete #failed #running 0 0) asArray equals: (ExampleFault cells: observed).
	self assertPassOf: #example24C1Fails before: #example24C0Done.
	"2. Outcome establishment: C0 was not cancelled; it finished and was established first."
	self assert: 1 equals: (self arrivalsAt: #example24C0Done).
	self assert: 0 equals: (self arrivalsAt: #example24C0Cancelled).
	"3. Structured response: only after C0's establishment was C2 cancelled, and the failure was
	delivered after that, the cancellation retained."
	self assertPassOf: #childEstablished occurrence: 1 before: #example24C2Cancelled occurrence: 1.
	self assertPassOf: #example24C2Cancelled before: #example24FailureDelivered.
	self assert: { #(2) asArray. #('invocation 2 rejects its input') asArray. true } equals: outcome.
	"The handler recovered: the commit published C0's sum, and nothing of C1 or C2."
	self assert: { 2001000. nil. nil } equals: (ExampleFault cells: results)
]

{ #category : #examples }
Example24FailureAwaitsPredecessor >> testOutsideATransactionTheFailureRespondsAtOnce [
	<conforms: 'E-33.6-24'>
	| results script var outcome |
	results := SharedStorage size: 3 initial: nil.
	"C1 fails once C0 is halfway and C2 in its work; the script releases neither of them, so only
	the failure's response — a cancellation — can."
	script := ScheduleScript named: #ordinaryFailureRespondsAtOnce.
	script checkpoint: #example24Halfway for: 'C0' occurrence: 1.
	script checkpoint: #example24C2Working for: 'C2' occurrence: 1.
	script checkpoint: #example24C1Fails for: 'C1' occurrence: 1.
	script order: #example24Halfway before: #example24C1Fails.
	script order: #example24C2Working before: #example24C1Fails.
	script checkpoint: #example24FailureDelivered.
	script order: #example24FailureDelivered before: #example24Halfway.
	script order: #example24FailureDelivered before: #example24C2Working.
	self runSchedule: script during: [
		outcome := [ (1 to: 3) parallelCollect: [ :i |
					Example24FailureAwaitsPredecessor invocation: i recordingIn: results ].
				#noFailure ]
			on: CollectionFailure
			do: [ :failure |
				Checkpoint reach: #example24FailureDelivered.
				failure return: (self summaryOf: failure) ] ].
	"C1's failure was answered at once: C0 was cancelled halfway and C2 in its work, before the
	failure was delivered with the cancellation retained."
	self assert: { #(2) asArray. #('invocation 2 rejects its input') asArray. true } equals: outcome.
	self assert: 1 equals: (self arrivalsAt: #example24C0Cancelled).
	self assert: 0 equals: (self arrivalsAt: #example24C0Done).
	self assert: 1 equals: (self arrivalsAt: #example24C2Cancelled).
	self assertPassOf: #example24C1Fails before: #example24C0Cancelled.
	self assertPassOf: #example24C0Cancelled before: #example24FailureDelivered.
	"Nothing was recorded: C0 and C2 were cancelled before they got there."
	self assert: #(nil nil nil) asArray equals: (ExampleFault cells: results)
]
