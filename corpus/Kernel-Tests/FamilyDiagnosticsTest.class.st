"RuntimeDiagnostics attempts over closed-child families (spec §31, §20.12.1, §4.16.7; ADR-020
N.1, I.8, F.7; slice WS-E7.1): the members of a parallelCollect: inside a transaction are listed
beside the transaction's attempt, under its age, each naming its parent's pid, its position, its
mode, its state and its re-executions, and the parent's record carries the family's entry — the
positions, the frontier, the established outcomes, the invalidations and re-executions, the
window, the positions not started and the doom —, counts and pids only.

The legs: a member held inside an atomicNested: layer while the later positions wait to start —
or, under a speculation window (M6b), have run ahead as candidates and wait for their turn —, the
bound of attempts: listing the parent first; the counts after an establishment, a failure and a
re-execution — a member invalidated at its establishment and held in its re-execution, then the
owner held after the last establishment —; and a failed member waiting on #turn for its
establishment with its per-position transaction-local grant, its candidate failure provisional
(§20.12.1's provisional detection) while the family has established one success. Each leg reads
the session's window (RuntimeDiagnostics speculationWindow, ADR-020 J.2) and holds what a window
lets run ahead where its snapshot needs it, so that every snapshot is one state under any window
and either executor: a window of 0 runs every member as the head (M6a), a wider one shows the
members started ahead as #candidate (slice WS-F4.2). The tasks and callbacks are class-side
methods, so that no block sent to a boundary operation captures the test case; each scripted
transaction runs in a task named after its role, so that the test process stays free to look,
write and release."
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
	and is held there at #heldFD1, so the later positions wait to start (M6a's serial readiness) or,
	within the window, run ahead as candidates and wait for their turn (M6b). Answers whether the
	collection answered #(0 1 2) (the Array itself is the task's own)."
	Processor activeProcess name: 'ownerFD1'.
	^ Transaction atomic: [
		(#(0 1 2) parallelCollect: [ :i |
			FamilyDiagnosticsTest name: 'FD1' at: i.
			i = 0 ifTrue: [ Transaction atomicNested: [ aCell at: 1 put: 5. Checkpoint reach: #heldFD1 ] ].
			i ]) asArray = #(0 1 2) asArray ]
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
	"FD2's members: C0 succeeds — under a window held at #c0HeldFD2 until C1's first execution has
	completed —, C1 re-executes (secondReading:), C2 fails, C3 spins until it is cancelled. Under a
	window of 0 (M6a) C3 never starts: C2's established failure settles it cancelled. Under a wider
	one C2 notes its start and fails only once C3 runs ahead (#c3SpinsFD2), so the derived
	decision of C2's established failure reaches C3 running, as a candidate, which accepts it and
	is established cancelled after C2."
	| ahead |
	FamilyDiagnosticsTest name: 'FD2' at: anInteger.
	ahead := RuntimeDiagnostics speculationWindow > 0.
	anInteger = 0 ifTrue: [
		ahead ifTrue: [ Checkpoint reach: #c0HeldFD2 ].
		^ anInteger ].
	anInteger = 1 ifTrue: [ ^ self secondReading: aCell ].
	anInteger = 2 ifTrue: [
		ahead ifTrue: [
			Checkpoint reach: #c2StartedFD2.
			Checkpoint await: #c3SpinsFD2 ].
		^ Error signal: 'FD2 C2 fails' ].
	Checkpoint reach: #c3SpinsFD2.
	[ true ] whileTrue: [ Processor yield ].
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
	the transaction —; FD3 C1 fails. Under a window FD3 C0 is held at #c0HeldFD3 until C1 has
	completed, so that C1 runs ahead as a candidate. The transaction handles the operation's
	CollectionFailure and answers #failed."
	| storages plan |
	Processor activeProcess name: 'ownerFD3'.
	storages := (1 to: 3) collect: [ :k | SharedStorage managedSize: 1 initial: 0 ].
	plan := BorrowRequest exclusiveEach: (storages collect: [ :each | each footprint ]).
	^ Transaction atomic: [
		[ (#(0 1 2) parallelCollect: [ :i |
				FamilyDiagnosticsTest name: 'FD3' at: i.
				(i = 0 and: [ RuntimeDiagnostics speculationWindow > 0 ]) ifTrue: [ Checkpoint reach: #c0HeldFD3 ].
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
FamilyDiagnosticsTest >> retake: aBlock until: aCondition [
	"aBlock's answer, a snapshot, taken again, yielding in between, until aCondition holds of it, at
	most 100 000 times, then answered as it is. A parked process may be woken for nothing and run for
	a moment (ADR-011 B.2): an operation's last member settles after its owner's last establishment
	and wakes the owner at the zero of its unsettled count, though the owner waits at a checkpoint by
	then; and a wake that met a running process is spent at its next park. A snapshot taken in that
	moment misses the process, or lists it as #running or with no wait."
	| var answer |
	1 to: 100000 do: [ :i |
		answer := aBlock value.
		(aCondition value: answer) ifTrue: [ ^ answer ].
		Processor yield ].
	^ answer
]

{ #category : #support }
FamilyDiagnosticsTest >> snapshot: aBlock listing: names [
	"aBlock's answer, a snapshot of RuntimeDiagnostics attempts, once every process named in names
	is listed in it as parked on a wait (retake:until:). A process another worker runs at the moment
	of a snapshot is not listed (spec section 31; ADR-020 N.1), and one that is woken or parks again
	between the snapshot's look at its state and the look into its slot is listed half: #running, or
	#parked with a nil wait. testCountsAnEstablishmentAFailureAndAReexecution failed so at one of a
	gate's 1000 soak seeds twice: in M6's round 3 on a missing row, in a rehearsal of 0.9.0's on a
	#running one."
	^ self retake: aBlock until: [ :rows |
		names allSatisfy: [ :name |
			| row |
			row := self rowNamed: name in: rows.
			row notNil and: [ (row at: 4) == #parked and: [ (row at: 5) notNil ] ] ] ]
]

{ #category : #support }
FamilyDiagnosticsTest >> namesInTransactionWith: names [
	"The names of the processes RuntimeDiagnostics processes marks as inside a transaction, once
	names are among them (retake:until:): a process another worker runs at that moment is not
	marked."
	^ self
		retake: [ (RuntimeDiagnostics processes select: [ :each | (each at: 8) == true ]) collect: [ :each | each at: 2 ] ]
		until: [ :marks | names allSatisfy: [ :name | marks includes: name ] ]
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
	"ADR-020 N.1, J.2: while FD1 C0 is held inside an atomicNested: layer, the transaction's attempt
	— parked in the operation's join (#scope) — carries the family's entry: the owner's pid, three
	positions, none established, no invalidation or re-execution, the session's window, the
	positions not started — two under a window of 0 (M6a), fewer by those the window lets run
	ahead —, not doomed. C0's record follows it, under the same age: parked on the checkpoint, no
	retry, its buffered write, one open layer, no grant, the owner as its parent, position 0, the
	head, running, no outcome yet, no re-execution, no family of its own; the members that ran
	ahead follow it, each a #candidate whose success is complete and waits for its turn; the owner
	and C0 are marked in RuntimeDiagnostics processes. attempts: 1 answers the parent only: the
	oldest transaction first, then the pid."
	| window ahead cell script var rows var limited var marks owner member |
	window := RuntimeDiagnostics speculationWindow.
	ahead := window min: 2.
	cell := SharedStorage size: 1 initial: 0.
	script := ScheduleScript named: #heldMemberFD1.
	script checkpoint: #heldFD1 for: 'FD1 C0'.
	script checkpoint: #lookedFD1.
	script order: #lookedFD1 before: #heldFD1.
	self runSchedule: script during: [
		| task |
		task := Task execute: [ FamilyDiagnosticsTest heldMemberWriting: cell ].
		self waitUntil: 'FD1 C0' waitsOn: #checkpoint.
		1 to: ahead do: [ :k | self waitUntil: 'FD1 C' , k printString waitsOn: #turn ].
		self waitUntil: 'ownerFD1' waitsOn: #scope.
		rows := self
			snapshot: [ RuntimeDiagnostics attempts ]
			listing: #('ownerFD1' 'FD1 C0') , ((1 to: ahead) collect: [ :k | 'FD1 C' , k printString ]).
		limited := self snapshot: [ RuntimeDiagnostics attempts: 1 ] listing: #('ownerFD1').
		marks := self namesInTransactionWith: #('ownerFD1' 'FD1 C0').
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
	self assert: { owner at: 1. 3. 0. 0. 0. 0. 0. 0. window. 2 - ahead. false } equals: (owner at: 17) asArray.
	self assert: { #parked. #checkpoint. 0. 1. 0. 1 }
		equals: { member at: 4. member at: 5. member at: 3. member at: 7. member at: 9. member at: 10 }.
	self assert: { owner at: 1. 0. #head. #running. nil. 0 } equals: (self memberPartOf: member) asArray.
	self assert: nil equals: (member at: 17).
	1 to: ahead do: [ :k |
		| candidate |
		candidate := self rowNamed: 'FD1 C' , k printString in: rows.
		self assert: (rows indexOf: candidate) equals: (rows indexOf: owner) + 1 + k.
		self assert: { #parked. #turn } equals: { candidate at: 4. candidate at: 5 }.
		self assert: { owner at: 1. k. #candidate. #complete. #succeeded. 0 }
			equals: (self memberPartOf: candidate) asArray ].
	self assert: 1 equals: limited size.
	self assert: (owner at: 1) equals: (limited first at: 1).
	self assert: (marks includes: 'ownerFD1').
	self assert: (marks includes: 'FD1 C0').
	self assert: (RuntimeDiagnostics attempts noneSatisfy: [ :each | (each at: 2) = 'FD1 C0' or: [ (each at: 2) = 'ownerFD1' ] ])
]

{ #category : #tests }
FamilyDiagnosticsTest >> testCountsAnEstablishmentAFailureAndAReexecution [
	"ADR-020 N.1, E.1, E.4, J.2: FD2 C0 succeeds; C1 reads a cell and is held while the test writes
	it, so its establishment finds the read stale and the owner discards its contribution — under
	a window C1 runs ahead and C0 is held until C1's first execution has completed, so that the
	owner, not C1's own promotion, finds it —: while C1 re-executes as the head — held again — the
	family counts one success, one invalidation and one re-execution, the positions not started —
	C2 and C3 under a window of 0, fewer by those the window lets start —, and C1's record its
	re-execution. C2 then fails. Under a window of 0 the owner is held after that failure's
	establishment (#childEstablished, its third): the family counts two successes and one failure
	at a frontier of 3, the position C3 never started — the failure's derived decision settles it
	—, and no member is listed any more: an established outcome is no member's. Under a wider
	window C3 ran ahead, spinning, the derived decision reaches it running and its cancellation is
	established fourth, where the owner is held: two successes, one failure and one cancellation
	at a frontier of 4, every position started, no member listed."
	| window cell script var again var counts held member settled ownerPid |
	window := RuntimeDiagnostics speculationWindow.
	cell := SharedStorage size: 1 initial: 0.
	script := ScheduleScript named: #countsFD2.
	script checkpoint: #c1ReadFD2 for: 'FD2 C1'.
	script checkpoint: #cellWrittenFD2.
	script order: #cellWrittenFD2 before: #c1ReadFD2.
	window > 0 ifTrue: [
		script checkpoint: #c0HeldFD2 for: 'FD2 C0'.
		script checkpoint: #childCompleted for: 'FD2 C1' occurrence: 1.
		script order: #childCompleted before: #c0HeldFD2 ].
	script checkpoint: #c1AgainFD2 for: 'FD2 C1'.
	script checkpoint: #lookedAgainFD2.
	script order: #lookedAgainFD2 before: #c1AgainFD2.
	script checkpoint: #childEstablished for: 'ownerFD2' occurrence: (window = 0 ifTrue: [ 3 ] ifFalse: [ 4 ]).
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
		window > 0 ifTrue: [ Checkpoint await: #c2StartedFD2 ].
		window > 1 ifTrue: [
			Checkpoint await: #c3SpinsFD2.
			self waitUntil: 'FD2 C2' waitsOn: #turn ].
		self waitUntil: 'ownerFD2' waitsOn: #scope.
		again := self snapshot: [ RuntimeDiagnostics attempts ] listing: #('ownerFD2' 'FD2 C1').
		Checkpoint reach: #lookedAgainFD2.
		self waitUntil: 'ownerFD2' waitsOn: #checkpoint.
		counts := self snapshot: [ RuntimeDiagnostics attempts ] listing: #('ownerFD2').
		Checkpoint reach: #lookedFD2.
		self assert: #failed equals: task observation value ].
	held := self rowNamed: 'ownerFD2' in: again.
	member := self rowNamed: 'FD2 C1' in: again.
	self assert: held notNil.
	self assert: member notNil.
	ownerPid := held at: 1.
	self assert: { ownerPid. 4. 1. 1. 0. 0. 1. 1. window. 2 - (window min: 2). false } equals: (held at: 17) asArray.
	self assert: { ownerPid. 1. #head. #running. nil. 1 } equals: (self memberPartOf: member) asArray.
	settled := self rowNamed: 'ownerFD2' in: counts.
	self assert: settled notNil.
	self assert: { #parked. #checkpoint } equals: { settled at: 4. settled at: 5 }.
	window = 0
		ifTrue: [ self assert: { ownerPid. 4. 3. 2. 1. 0. 1. 1. 0. 1. false } equals: (settled at: 17) asArray ]
		ifFalse: [ self assert: { ownerPid. 4. 4. 2. 1. 1. 1. 1. window. 0. false } equals: (settled at: 17) asArray ].
	self assert: (counts noneSatisfy: [ :each | (each at: 11) = ownerPid ])
]

{ #category : #tests }
FamilyDiagnosticsTest >> testAFailedMemberWaitsForItsTurnProvisionally [
	"ADR-020 N.1, F.7, I.8, J.2 (§20.12.1: a failure is detected when the member completes,
	provisionally, and established in logical order): the owner is held after FD3 C0's
	establishment, so C1 — which fails — completes, hands its candidate failure in and waits on
	#turn: its record is complete with the outcome #failed — the head's under a window of 0, a
	#candidate's under a wider one, where C0 is held until C1 has completed — and keeps its
	per-position transaction-local grant (RuntimeDiagnostics leases lists it #transactionLocal,
	held by C1, with its transaction's age), while the family has established one success and no
	failure yet, one position not started under a window of 0 — under a wider one C2 has run ahead
	and waits for its turn too.
	Released, the failure is established and the transaction handles the CollectionFailure. C1's
	name was set inside its member's attempt and its contribution is discarded with it: the
	snapshots, taken before, answer copies of the names (WS-E7.1), which a collection after the
	discard leaves intact."
	| window mode script var rows var leases var processRows owner member mine |
	window := RuntimeDiagnostics speculationWindow.
	mode := window = 0 ifTrue: [ #head ] ifFalse: [ #candidate ].
	script := ScheduleScript named: #provisionalFD3.
	script checkpoint: #childEstablished for: 'ownerFD3' occurrence: 1.
	script checkpoint: #lookedFD3.
	script order: #lookedFD3 before: #childEstablished.
	window > 0 ifTrue: [
		script checkpoint: #c0HeldFD3 for: 'FD3 C0'.
		script checkpoint: #childCompleted for: 'FD3 C1' occurrence: 1.
		script order: #childCompleted before: #c0HeldFD3 ].
	self runSchedule: script during: [
		| task |
		task := Task execute: [ FamilyDiagnosticsTest failingMemberLending ].
		self waitUntil: 'FD3 C1' waitsOn: #turn.
		window > 0 ifTrue: [ self waitUntil: 'FD3 C2' waitsOn: #turn ].
		self waitUntil: 'ownerFD3' waitsOn: #checkpoint.
		rows := self
			snapshot: [ RuntimeDiagnostics attempts ]
			listing: (window > 0 ifTrue: [ #('ownerFD3' 'FD3 C1' 'FD3 C2') ] ifFalse: [ #('ownerFD3' 'FD3 C1') ]).
		leases := RuntimeDiagnostics leases.
		processRows := self
			retake: [ RuntimeDiagnostics processes ]
			until: [ :all | all anySatisfy: [ :each | (each at: 2) = 'FD3 C1' ] ].
		Checkpoint reach: #lookedFD3.
		self assert: #failed equals: task observation value ].
	RuntimeDiagnostics collectGarbage.
	self assert: (processRows anySatisfy: [ :each | (each at: 2) = 'FD3 C1' ]).
	owner := self rowNamed: 'ownerFD3' in: rows.
	member := self rowNamed: 'FD3 C1' in: rows.
	self assert: owner notNil.
	self assert: member notNil.
	self assert: { owner at: 1. 3. 1. 1. 0. 0. 0. 0. window. (window = 0 ifTrue: [ 1 ] ifFalse: [ 0 ]). false } equals: (owner at: 17) asArray.
	self assert: 0 equals: (owner at: 9).
	self assert: { #parked. #turn. 1. 0 } equals: { member at: 4. member at: 5. member at: 9. member at: 10 }.
	self assert: { owner at: 1. 1. mode. #complete. #failed. 0 } equals: (self memberPartOf: member) asArray.
	window > 0 ifTrue: [
		self assert: { owner at: 1. 2. #candidate. #complete. #succeeded. 0 }
			equals: (self memberPartOf: (self rowNamed: 'FD3 C2' in: rows)) asArray ].
	mine := leases select: [ :each | (each at: 4) = (member at: 1) ].
	self assert: 1 equals: mine size.
	self assert: #transactionLocal equals: (mine first at: 2).
	self assert: (mine first at: 7) isInteger
]
