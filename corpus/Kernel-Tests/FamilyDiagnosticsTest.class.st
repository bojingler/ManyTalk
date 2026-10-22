"RuntimeDiagnostics attempts over closed-child families (spec §31, §20.12.1, §4.16.7; ADR-020
N.1, I.8, F.7; slice WS-E7.1): the members of a parallelCollect: inside a transaction are listed
beside the transaction's attempt, under its age, each naming its parent's pid, its position, its
mode, its state and its re-executions, and the parent's record carries the family's entry — the
positions, the frontier, the established outcomes, the invalidations and re-executions, the
window, the positions not started and the doom —, counts and pids only.

The legs: a member held inside an atomicNested: layer while the later positions wait to start,
the bound of attempts: listing the parent first; the counts after an establishment, a failure and
a re-execution — a member invalidated at its establishment and held in its re-execution, then the
owner held after the failure's establishment —; and a failed member waiting on #turn for its
establishment with its per-position transaction-local grant, its candidate failure provisional
(§20.12.1's provisional detection) while the family has established none. Every member is the
head until WS-F4.2 adds candidates (M6b), so mode is #head throughout. The tasks and callbacks
are class-side methods, so that no block sent to a boundary operation captures the test case;
each scripted transaction runs in a task named after its role, so that the test process stays
free to look, write and release."
Class {
	#name : #FamilyDiagnosticsTest,
	#superclass : #TestCase,
	#category : 'Kernel-Tests'
}

{ #category : #callbacks }
FamilyDiagnosticsTest class >> name: aPrefix at: anInteger [
	"A member names itself for its position: aPrefix, a space, C and the position."
	Processor activeProcess name: aPrefix , ' C' , anInteger printString
]

{ #category : #tasks }
FamilyDiagnosticsTest class >> heldMemberWriting: aCell [
	"In a task named 'ownerFD1': three members; FD1 C0 writes aCell inside an atomicNested: layer
	and is held there at #heldFD1, so the later positions wait to start (M6a's serial readiness).
	Answers whether the collection answered #(0 1 2) (the Array itself is the task's own)."
	Processor activeProcess name: 'ownerFD1'.
	^ Transaction atomic: [
		(#(0 1 2) parallelCollect: [ :i |
			FamilyDiagnosticsTest name: 'FD1' at: i.
			i = 0 ifTrue: [ Transaction atomicNested: [ aCell at: 1 put: 5. Checkpoint reach: #heldFD1 ] ].
			i ]) asArray = #(0 1 2) ]
]

{ #category : #callbacks }
FamilyDiagnosticsTest class >> secondReading: aCell [
	"FD2 C1: reads aCell — 0 in its first execution, held at #c1ReadFD2 while the test writes
	1, which its establishment then finds stale; 1 in its re-execution, held at #c1AgainFD2 — and
	answers what it read without reading again."
	| seen |
	seen := aCell at: 1.
	seen = 0
		ifTrue: [ Checkpoint reach: #c1ReadFD2 ]
		ifFalse: [ Checkpoint reach: #c1AgainFD2 ].
	^ seen
]

{ #category : #callbacks }
FamilyDiagnosticsTest class >> countedAt: anInteger reading: aCell [
	"FD2's members: C0 succeeds, C1 re-executes (secondReading:), C2 fails, C3 never starts."
	FamilyDiagnosticsTest name: 'FD2' at: anInteger.
	anInteger = 1 ifTrue: [ ^ self secondReading: aCell ].
	anInteger = 2 ifTrue: [ ^ Error signal: 'FD2 C2 fails' ].
	^ anInteger
]

{ #category : #tasks }
FamilyDiagnosticsTest class >> countsReading: aCell [
	"In a task named 'ownerFD2': four members (countedAt:reading:); the transaction handles the
	operation's CollectionFailure and answers #failed."
	Processor activeProcess name: 'ownerFD2'.
	^ Transaction atomic: [
		[ (#(0 1 2 3) parallelCollect: [ :i | FamilyDiagnosticsTest countedAt: i reading: aCell ]) asArray ]
			on: CollectionFailure
			do: [ :failure | failure return: #failed ] ]
]

{ #category : #tasks }
FamilyDiagnosticsTest class >> failingMemberLending [
	"In a task named 'ownerFD3', the manager of three fresh storages: three members under a plan
	that lends each its own storage exclusively — a per-position transaction-local grant inside
	the transaction —; FD3 C1 fails. The transaction handles the operation's CollectionFailure
	and answers #failed."
	| storages plan |
	Processor activeProcess name: 'ownerFD3'.
	storages := (1 to: 3) collect: [ :k | SharedStorage managedSize: 1 initial: 0 ].
	plan := BorrowRequest exclusiveEach: (storages collect: [ :each | each footprint ]).
	^ Transaction atomic: [
		[ (#(0 1 2) parallelCollect: [ :i |
				FamilyDiagnosticsTest name: 'FD3' at: i.
				i = 1 ifTrue: [ Error signal: 'FD3 C1 fails' ].
				i ]
			under: plan) asArray ]
			on: CollectionFailure
			do: [ :failure | failure return: #failed ] ]
]

{ #category : #support }
FamilyDiagnosticsTest >> rowNamed: aString in: rows [
	"The RuntimeDiagnostics attempts record of the process named aString in rows, or nil."
	^ rows detect: [ :each | (each at: 2) = aString ] ifNone: [ nil ]
]

{ #category : #support }
FamilyDiagnosticsTest >> waitUntil: aString waitsOn: aKind [
	"Yield until the process named aString is parked on a wait of aKind: in its slot, so that a
	snapshot lists it under either executor."
	1 to: 2000000 do: [ :i |
		(RuntimeDiagnostics processes anySatisfy: [ :row |
			(row at: 2) = aString and: [ (row at: 4) == #waiting and: [ (row at: 5) == aKind ] ] ])
				ifTrue: [ ^ self ].
		Processor yield ].
	self fail: aString , ' never waited on ' , aKind
]

{ #category : #support }
FamilyDiagnosticsTest >> memberPartOf: aRow [
	"A record's member part { parent. position. mode. member. outcome. reexecutions }."
	^ (11 to: 16) collect: [ :index | aRow at: index ]
]

{ #category : #tests }
FamilyDiagnosticsTest >> testListsAHeldMemberUnderItsParentsFamily [
	"ADR-020 N.1: while FD1 C0 is held inside an atomicNested: layer, the transaction's attempt —
	parked in the operation's join (#scope) — carries the family's entry: the owner's pid, three
	positions, none established, no invalidation or re-execution, the window 0 (M6a), two
	positions not started, not doomed. C0's record follows it, under the same age: parked on the
	checkpoint, no retry, its buffered write, one open layer, no grant, the owner as its parent,
	position 0, the head, running, no outcome yet, no re-execution, no family of its own; both
	processes are marked in RuntimeDiagnostics processes. attempts: 1 answers the parent only: the
	oldest transaction first, then the pid."
	| cell script var rows var limited var marks owner member |
	cell := SharedStorage size: 1 initial: 0.
	script := ScheduleScript named: #heldMemberFD1.
	script checkpoint: #heldFD1 for: 'FD1 C0'.
	script checkpoint: #lookedFD1.
	script order: #lookedFD1 before: #heldFD1.
	self runSchedule: script during: [
		| task |
		task := Task execute: [ FamilyDiagnosticsTest heldMemberWriting: cell ].
		self waitUntil: 'FD1 C0' waitsOn: #checkpoint.
		self waitUntil: 'ownerFD1' waitsOn: #scope.
		rows := RuntimeDiagnostics attempts.
		limited := RuntimeDiagnostics attempts: 1.
		marks := (RuntimeDiagnostics processes select: [ :each | (each at: 8) == true ]) collect: [ :each | each at: 2 ].
		Checkpoint reach: #lookedFD1.
		self assert: task observation value ].
	owner := self rowNamed: 'ownerFD1' in: rows.
	member := self rowNamed: 'FD1 C0' in: rows.
	self assert: owner notNil.
	self assert: member notNil.
	self assert: 17 equals: owner size.
	self assert: 17 equals: member size.
	self assert: (rows indexOf: member) equals: (rows indexOf: owner) + 1.
	self assert: { #parked. #scope. 0. 0 } equals: { owner at: 4. owner at: 5. owner at: 9. owner at: 10 }.
	self assert: (Array new: 6) equals: (self memberPartOf: owner) asArray.
	self assert: { owner at: 1. 3. 0. 0. 0. 0. 0. 0. 0. 2. false } equals: (owner at: 17) asArray.
	self assert: { #parked. #checkpoint. 0. 1. 0. 1 }
		equals: { member at: 4. member at: 5. member at: 3. member at: 7. member at: 9. member at: 10 }.
	self assert: { owner at: 1. 0. #head. #running. nil. 0 } equals: (self memberPartOf: member) asArray.
	self assert: nil equals: (member at: 17).
	self assert: 1 equals: limited size.
	self assert: (owner at: 1) equals: (limited first at: 1).
	self assert: (marks includes: 'ownerFD1').
	self assert: (marks includes: 'FD1 C0').
	self assert: (RuntimeDiagnostics attempts noneSatisfy: [ :each | (each at: 2) = 'FD1 C0' or: [ (each at: 2) = 'ownerFD1' ] ])
]

{ #category : #tests }
FamilyDiagnosticsTest >> testCountsAnEstablishmentAFailureAndAReexecution [
	"ADR-020 N.1, E.1, E.4: FD2 C0 succeeds; C1 reads a cell and is held while the test writes it,
	so its establishment finds the read stale and the owner discards its contribution: while C1
	re-executes — held again — the family counts one success, one invalidation and one
	re-execution, and C1's record its re-execution; C2 then fails, and while the owner is held
	after that failure's establishment (#childEstablished, its third) the family counts two
	successes and one failure at a frontier of 3, the position C3 never started — the failure's
	derived decision settles it —, and no member is listed any more: an established outcome is no
	member's."
	| cell script var again var counts held member settled ownerPid |
	cell := SharedStorage size: 1 initial: 0.
	script := ScheduleScript named: #countsFD2.
	script checkpoint: #c1ReadFD2 for: 'FD2 C1'.
	script checkpoint: #cellWrittenFD2.
	script order: #cellWrittenFD2 before: #c1ReadFD2.
	script checkpoint: #c1AgainFD2 for: 'FD2 C1'.
	script checkpoint: #lookedAgainFD2.
	script order: #lookedAgainFD2 before: #c1AgainFD2.
	script checkpoint: #childEstablished for: 'ownerFD2' occurrence: 3.
	script checkpoint: #lookedFD2.
	script order: #lookedFD2 before: #childEstablished.
	self runSchedule: script during: [
		| task |
		task := Task execute: [ FamilyDiagnosticsTest countsReading: cell ].
		Checkpoint await: #c1ReadFD2.
		cell at: 1 put: 1.
		Checkpoint reach: #cellWrittenFD2.
		Checkpoint await: #c1AgainFD2.
		self waitUntil: 'FD2 C1' waitsOn: #checkpoint.
		self waitUntil: 'ownerFD2' waitsOn: #scope.
		again := RuntimeDiagnostics attempts.
		Checkpoint reach: #lookedAgainFD2.
		self waitUntil: 'ownerFD2' waitsOn: #checkpoint.
		counts := RuntimeDiagnostics attempts.
		Checkpoint reach: #lookedFD2.
		self assert: #failed equals: task observation value ].
	held := self rowNamed: 'ownerFD2' in: again.
	member := self rowNamed: 'FD2 C1' in: again.
	self assert: held notNil.
	self assert: member notNil.
	ownerPid := held at: 1.
	self assert: { ownerPid. 4. 1. 1. 0. 0. 1. 1. 0. 2. false } equals: (held at: 17) asArray.
	self assert: { ownerPid. 1. #head. #running. nil. 1 } equals: (self memberPartOf: member) asArray.
	settled := self rowNamed: 'ownerFD2' in: counts.
	self assert: settled notNil.
	self assert: { #parked. #checkpoint } equals: { settled at: 4. settled at: 5 }.
	self assert: { ownerPid. 4. 3. 2. 1. 0. 1. 1. 0. 1. false } equals: (settled at: 17) asArray.
	self assert: (counts noneSatisfy: [ :each | (each at: 11) = ownerPid ])
]

{ #category : #tests }
FamilyDiagnosticsTest >> testAFailedMemberWaitsForItsTurnProvisionally [
	"ADR-020 N.1, F.7, I.8 (§20.12.1: a failure is detected when the member completes, provisionally,
	and established in logical order): the owner is held after FD3 C0's establishment, so C1 —
	which fails — completes, hands its candidate failure in and waits on #turn: its record is
	complete with the outcome #failed and keeps its per-position transaction-local grant
	(RuntimeDiagnostics leases lists it #transactionLocal, held by C1, with its transaction's age),
	while the family has established one success and no failure yet, one position not started.
	Released, the failure is established and the transaction handles the CollectionFailure. C1's
	name was set inside its member's attempt and its contribution is discarded with it: the
	snapshots, taken before, answer copies of the names (WS-E7.1), which a collection after the
	discard leaves intact."
	| script var rows var leases var processRows owner member mine |
	script := ScheduleScript named: #provisionalFD3.
	script checkpoint: #childEstablished for: 'ownerFD3' occurrence: 1.
	script checkpoint: #lookedFD3.
	script order: #lookedFD3 before: #childEstablished.
	self runSchedule: script during: [
		| task |
		task := Task execute: [ FamilyDiagnosticsTest failingMemberLending ].
		self waitUntil: 'FD3 C1' waitsOn: #turn.
		self waitUntil: 'ownerFD3' waitsOn: #checkpoint.
		rows := RuntimeDiagnostics attempts.
		leases := RuntimeDiagnostics leases.
		processRows := RuntimeDiagnostics processes.
		Checkpoint reach: #lookedFD3.
		self assert: #failed equals: task observation value ].
	RuntimeDiagnostics collectGarbage.
	self assert: (processRows anySatisfy: [ :each | (each at: 2) = 'FD3 C1' ]).
	owner := self rowNamed: 'ownerFD3' in: rows.
	member := self rowNamed: 'FD3 C1' in: rows.
	self assert: owner notNil.
	self assert: member notNil.
	self assert: { owner at: 1. 3. 1. 1. 0. 0. 0. 0. 0. 1. false } equals: (owner at: 17) asArray.
	self assert: 0 equals: (owner at: 9).
	self assert: { #parked. #turn. 1. 0 } equals: { member at: 4. member at: 5. member at: 9. member at: 10 }.
	self assert: { owner at: 1. 1. #head. #complete. #failed. 0 } equals: (self memberPartOf: member) asArray.
	mine := leases select: [ :each | (each at: 4) = (member at: 1) ].
	self assert: 1 equals: mine size.
	self assert: #transactionLocal equals: (mine first at: 2).
	self assert: (mine first at: 7) isInteger
]
