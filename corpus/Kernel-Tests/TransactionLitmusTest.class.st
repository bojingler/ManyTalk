"The memory-model exit tests of transactions over SharedStorage cells (spec §3.3–3.4, §16.3;
ADR-019 Q.4, D.2–D.6, B.9; slice WS-T1.2, after WS-T2.1's Rust forms in
crates/mt-conformance/tests/tx_stress.rs and shared_cells.rs). Futures run Transaction atomic:
through the executor, the facilities and the attempt's mode, so the attempts are preempted by the
executor itself, conflict through sharedAt and sharedAtPut, retry with their backoff, and — under
the parallel executor (manytalk test --parallel; the soak of docs/maintain/conformance.md) — commit on
different workers at the same time.

- Strong isolation (§3.4): ordinary readers never see a commit in part. Writers publish one
  increasing value into two cells by one commit; a reader that reads the first cell and then the
  second never finds the second below the first, and every commit lands.
- Opacity (§16.3, B.9; testZombieNeverRuns): a live attempt never runs on a view no
  serialization explains. Scripted, an attempt reads x and is held while another transaction
  commits x + 1 and y - 1; resumed, its read of y cannot be made consistent and it retries at
  once, so the code that would observe x + y ~= 0 never runs. Unscripted, readers inside
  attempts check x + y = 0 while writers keep it; a violation would signal an Error, which would
  cross the boundary and be counted.
- Sequential consistency with transactional writers (§3.3): store buffering, message passing —
  data and flag published by one commit — and independent reads of independent writes, read
  ordinarily and inside read-only attempts; and store buffering inside transactions, which
  serializability forbids to read both initial values.

Over region 0 (slice WS-T2.2; ADR-019 D.1, D.7): every shape runs again — isolation, opacity
unscripted and scripted, SB, MP, IRIW — over var class variables (TransactionRegionZeroBindings,
each under its binding's own orec), the slots of an Array the boot process allocated and
class-side var slots (TransactionRegionZeroMixed slots, TransactionRegionZeroClassSide, under
their stripes), and a mix of a binding, a stripe and a SharedStorage cell
(TransactionRegionZeroMixed); each answers at: and at:put: as a SharedReference does, and the test
resets it first. Over a shared region of ordinary objects (slice WS-A9.4; §4.14.5, ADR-019 J.3,
J.5): every shape runs once more over fresh storages of a SharedRegion — the slots of one of its
Arrays and slot 1 of three of its objects (TransactionSharedRegionCells) —, which every execution
reads and writes through the barrier's third cache set, the versioned protocol and, inside
attempts, TL2. Each future spins on a start location the test sets last; the shapes take the
storage as a method argument, an immutable binding, so the spawned blocks capture it by value."
Class {
	#name : #TransactionLitmusTest,
	#superclass : #TestCase,
	#category : 'Kernel-Tests'
}

{ #category : #fixture }
TransactionLitmusTest >> rounds [
	"Rounds per litmus test and seed."
	^ 20
]

{ #category : #fixture }
TransactionLitmusTest >> arrivalsAt: aSymbol [
	"How many times the checkpoint aSymbol was passed since the test began (ADR-019 P: arrivals
	survive rollback)."
	^ RuntimeDiagnostics checkpointTrace count: [ :each | each == aSymbol ]
]

{ #category : #shapes }
TransactionLitmusTest >> isolationOn: cells writers: writerCount readers: readerCount commits: commitCount reads: readCount [
	"Writers commit, each commitCount times, the next value into cells 1 and 2 by one transaction;
	readers read cell 1, then cell 2, readCount times. Answers { the pairs whose second value is
	below the first (a commit seen in part). cell 1. cell 2 }."
	| writers readers torn |
	writers := (1 to: writerCount) collect: [ :w |
		[ [ (cells at: 3) = 0 ] whileTrue: [ ].
		  1 to: commitCount do: [ :k |
			Transaction atomic: [ | next |
				next := (cells at: 1) + 1.
				cells at: 1 put: next.
				cells at: 2 put: next ] ].
		  0 ] future ].
	readers := (1 to: readerCount) collect: [ :r |
		[ | var count |
		  count := 0.
		  [ (cells at: 3) = 0 ] whileTrue: [ ].
		  1 to: readCount do: [ :k | | first second |
			first := cells at: 1.
			second := cells at: 2.
			second < first ifTrue: [ count := count + 1 ] ].
		  count ] future ].
	cells at: 3 put: 1.
	writers do: [ :each | each value ].
	torn := readers inject: 0 into: [ :sum :each | sum + each value ].
	^ Array with: torn with: (cells at: 1) with: (cells at: 2)
]

{ #category : #shapes }
TransactionLitmusTest >> opacityOn: cells writers: writerCount readers: readerCount attempts: attemptCount [
	"Writers move one unit from cell 2 to cell 1 by a transaction, keeping cell 1 + cell 2 = 0;
	readers check the sum inside read-only attempts, signalling an Error from a live attempt that
	sees another sum — which crosses the boundary and is counted. Answers { the violations
	counted. cell 1 + cell 2. cell 1 }."
	| writers readers var violations |
	writers := (1 to: writerCount) collect: [ :w |
		[ [ (cells at: 3) = 0 ] whileTrue: [ ].
		  1 to: attemptCount do: [ :k |
			Transaction atomic: [
				cells at: 1 put: (cells at: 1) + 1.
				cells at: 2 put: (cells at: 2) - 1.
				(cells at: 1) + (cells at: 2) = 0 ifFalse: [ Error signal: 'a writer saw a broken sum' ] ] ].
		  0 ] future ].
	readers := (1 to: readerCount) collect: [ :r |
		[ | var count |
		  count := 0.
		  [ (cells at: 3) = 0 ] whileTrue: [ ].
		  1 to: attemptCount do: [ :k |
			[ Transaction atomic: [ | x y |
				x := cells at: 1.
				Processor yield.
				y := cells at: 2.
				x + y = 0 ifFalse: [ Error signal: 'zombie: x + y = ' , (x + y) printString ] ] ]
				on: Error
				do: [ :e | count := count + 1. e return: nil ] ].
		  count ] future ].
	cells at: 3 put: 1.
	violations := 0.
	writers do: [ :each | each value ].
	readers do: [ :each | violations := violations + each value ].
	^ Array with: violations with: (cells at: 1) + (cells at: 2) with: (cells at: 1)
]

{ #category : #shapes }
TransactionLitmusTest >> storeBufferingOn: cells inside: aBoolean [
	"x := 1. r1 := y || y := 1. r2 := x, every write by a commit; with aBoolean each side's write
	and read form one transaction. Answers r1 * 2 + r2; 0 — both reads seeing the initial values
	— is forbidden."
	| left right |
	left := aBoolean
		ifTrue: [ [ [ (cells at: 3) = 0 ] whileTrue: [ ].
			Transaction atomic: [ cells at: 1 put: 1. cells at: 2 ] ] future ]
		ifFalse: [ [ [ (cells at: 3) = 0 ] whileTrue: [ ].
			Transaction atomic: [ cells at: 1 put: 1 ].
			cells at: 2 ] future ].
	right := aBoolean
		ifTrue: [ [ [ (cells at: 3) = 0 ] whileTrue: [ ].
			Transaction atomic: [ cells at: 2 put: 1. cells at: 1 ] ] future ]
		ifFalse: [ [ [ (cells at: 3) = 0 ] whileTrue: [ ].
			Transaction atomic: [ cells at: 2 put: 1 ].
			cells at: 1 ] future ].
	cells at: 3 put: 1.
	^ left value * 2 + right value
]

{ #category : #shapes }
TransactionLitmusTest >> messagePassingOn: cells [
	"data := 42. flag := 1, both by one commit || if flag = 1, read data — once ordinarily, once
	inside a read-only attempt. Answers what the two readers saw: -1 without the flag, else the
	data; 0 — the flag without the data — is forbidden."
	| writer ordinary transactional |
	writer := [ [ (cells at: 3) = 0 ] whileTrue: [ ].
		Transaction atomic: [ cells at: 1 put: 42. cells at: 2 put: 1 ].
		0 ] future.
	ordinary := [ [ (cells at: 3) = 0 ] whileTrue: [ ].
		(cells at: 2) = 1 ifTrue: [ cells at: 1 ] ifFalse: [ -1 ] ] future.
	transactional := [ [ (cells at: 3) = 0 ] whileTrue: [ ].
		Transaction atomic: [ (cells at: 2) = 1 ifTrue: [ cells at: 1 ] ifFalse: [ -1 ] ] ] future.
	cells at: 3 put: 1.
	writer value.
	^ Array with: ordinary value with: transactional value
]

{ #category : #shapes }
TransactionLitmusTest >> independentReadsOn: cells [
	"x := 1 || y := 1, each by a commit || r1 := x. r2 := y || r3 := y. r4 := x, the second
	reader inside a read-only attempt. Answers { r1 * 2 + r2. r3 * 2 + r4 }; { 2. 2 } — the
	readers seeing the two writes in opposite orders — is forbidden."
	| writeX writeY readXY readYX |
	writeX := [ [ (cells at: 3) = 0 ] whileTrue: [ ]. Transaction atomic: [ cells at: 1 put: 1 ]. 0 ] future.
	writeY := [ [ (cells at: 3) = 0 ] whileTrue: [ ]. Transaction atomic: [ cells at: 2 put: 1 ]. 0 ] future.
	readXY := [ [ (cells at: 3) = 0 ] whileTrue: [ ]. (cells at: 1) * 2 + (cells at: 2) ] future.
	readYX := [ [ (cells at: 3) = 0 ] whileTrue: [ ].
		Transaction atomic: [ (cells at: 2) * 2 + (cells at: 1) ] ] future.
	cells at: 3 put: 1.
	writeX value.
	writeY value.
	^ Array with: readXY value with: readYX value
]

{ #category : #tests }
TransactionLitmusTest >> testOrdinaryReadersNeverSeeAPartialCommit [
	"§3.4, ADR-019 D.2, D.5, Q.4 (F-34.3-227's shape over cells): two writers commit 25 values
	each into two cells; two ordinary readers never find the second cell below the first, and no
	commit is lost."
	| seen |
	seen := self isolationOn: (SharedStorage size: 3 initial: 0) writers: 2 readers: 2 commits: 25 reads: 100.
	self assert: 0 equals: (seen at: 1).
	self assert: 50 equals: (seen at: 2).
	self assert: 50 equals: (seen at: 3)
]

{ #category : #tests }
TransactionLitmusTest >> testLiveAttemptsNeverSeeAnInconsistentSnapshot [
	"§16.3, ADR-019 B.9, D.3, Q.4 (testZombieNeverRuns unscripted): two writers keep x + y = 0 by
	transactions while two readers check it inside attempts that yield between their reads; no
	live attempt sees another sum, the sum stays 0 and every writer's commit lands."
	| seen |
	seen := self opacityOn: (SharedStorage size: 3 initial: 0) writers: 2 readers: 2 attempts: 25.
	self assert: 0 equals: (seen at: 1).
	self assert: 0 equals: (seen at: 2).
	self assert: 50 equals: (seen at: 3)
]

{ #category : #tests }
TransactionLitmusTest >> testZombieNeverRuns [
	"§16.3, ADR-019 B.9, D.3, Q.4, scripted: an attempt reads x and is held; another transaction
	commits x + 1 and y - 1; resumed, the attempt reads y, a version past its read view whose
	extension fails the revalidation of x, so it retries at once — the code that would see
	x + y = -1 never runs — and its second attempt sees the sum 0."
	| cells script var reader var seen |
	cells := SharedStorage size: 2 initial: 0.
	script := ScheduleScript named: #zombieNeverRuns.
	script checkpoint: #xRead for: 'zombie' occurrence: 1.
	script checkpoint: #committed.
	script order: #committed before: #xRead.
	self runSchedule: script during: [
		reader := [
			Processor activeProcess name: 'zombie'.
			[ Transaction atomic: [ | x y |
				x := cells at: 1.
				Checkpoint reach: #xRead.
				y := cells at: 2.
				Checkpoint reach: #ySeen.
				x + y = 0 ifFalse: [ Error signal: 'zombie: x + y = ' , (x + y) printString ].
				x + y ] ]
				on: Error do: [ :e | e return: e messageText ] ] future.
		Checkpoint await: #xRead.
		Transaction atomic: [
			cells at: 1 put: (cells at: 1) + 1.
			cells at: 2 put: (cells at: 2) - 1 ].
		Checkpoint reach: #committed.
		seen := reader value ].
	self assert: 0 equals: seen.
	self assert: 2 equals: (self arrivalsAt: #xRead).
	self assert: 1 equals: (self arrivalsAt: #ySeen).
	self assert: 1 equals: (self arrivalsAt: #atomicRetrying).
	self assert: 1 equals: (cells at: 1).
	self assert: -1 equals: (cells at: 2)
]

{ #category : #tests }
TransactionLitmusTest >> testStoreBufferingWithTransactionalWritersNeverReadsBothInitialValues [
	1 to: self rounds do: [ :round |
		self deny: (self storeBufferingOn: (SharedStorage size: 3 initial: 0) inside: false) = 0 ]
]

{ #category : #tests }
TransactionLitmusTest >> testStoreBufferingInsideTransactionsIsSerializable [
	"Each side's write and read in one transaction: a serialization puts one transaction first,
	whose write the other reads, so both reading the initial values is forbidden — TL2 retries
	the second committer, whose validation finds its read overwritten (D.5)."
	1 to: self rounds do: [ :round |
		self deny: (self storeBufferingOn: (SharedStorage size: 3 initial: 0) inside: true) = 0 ]
]

{ #category : #tests }
TransactionLitmusTest >> testMessagePassingNeverShowsTheFlagWithoutTheData [
	1 to: self rounds do: [ :round |
		| seen |
		seen := self messagePassingOn: (SharedStorage size: 3 initial: 0).
		self assert: ((seen at: 1) = -1 or: [ (seen at: 1) = 42 ]).
		self assert: ((seen at: 2) = -1 or: [ (seen at: 2) = 42 ]) ]
]

{ #category : #tests }
TransactionLitmusTest >> testIndependentReadsAgreeOnOneOrderOfTheCommits [
	1 to: self rounds do: [ :round |
		| seen |
		seen := self independentReadsOn: (SharedStorage size: 3 initial: 0).
		self deny: (seen first = 2 and: [ seen last = 2 ]) ]
]

{ #category : #fixture }
TransactionLitmusTest >> regionZeroStorages [
	"The region-0 storages the shapes run over (ADR-019 D.1, D.7; WS-T2.2), each answering at:
	and at:put: over three locations: var class variables under their bindings' own orecs; the
	slots of an Array the boot process allocated and the var class-instance variables of a class,
	under their stripes; and a mix of a binding, a stripe and a SharedStorage cell."
	^ Array
		with: TransactionRegionZeroBindings
		with: TransactionRegionZeroMixed slots
		with: TransactionRegionZeroClassSide
		with: TransactionRegionZeroMixed
]

{ #category : #fixture }
TransactionLitmusTest >> resetRegionZero [
	"Every region-0 location of the fixtures back to 0, by ordinary writes."
	TransactionRegionZeroBindings reset.
	TransactionRegionZeroClassSide reset.
	TransactionRegionZeroMixed reset
]

{ #category : #fixture }
TransactionLitmusTest >> regionZeroRounds [
	"Rounds per litmus test, storage and seed over region 0."
	^ 5
]

{ #category : #tests }
TransactionLitmusTest >> testOrdinaryReadersNeverSeeAPartialCommitOverRegionZero [
	"§3.4, §3.4.1, §4.9.1, ADR-019 D.2, D.5, D.7, Q.4 (WS-T2.2): the isolation shape over region 0
	— var class variables, a region-0 object's slots, class-side var slots and a mix of a binding,
	a stripe and a cell —: two writers commit 25 values each into two locations; two ordinary
	readers never find the second below the first, and no commit is lost."
	self regionZeroStorages do: [ :cells |
		| seen |
		self resetRegionZero.
		seen := self isolationOn: cells writers: 2 readers: 2 commits: 25 reads: 100.
		self assert: 0 equals: (seen at: 1).
		self assert: 50 equals: (seen at: 2).
		self assert: 50 equals: (seen at: 3) ]
]

{ #category : #tests }
TransactionLitmusTest >> testLiveAttemptsNeverSeeAnInconsistentSnapshotOverRegionZero [
	"§16.3, ADR-019 B.9, D.3, D.7, Q.4 (WS-T2.2): the opacity shape over region 0 — a var class
	variable pair, a region-0 object's slots, class-side var slots and the mix —: two writers keep
	x + y = 0 by transactions while two readers check it inside attempts that yield between their
	reads; no live attempt sees another sum, the sum stays 0 and every writer's commit lands."
	self regionZeroStorages do: [ :cells |
		| seen |
		self resetRegionZero.
		seen := self opacityOn: cells writers: 2 readers: 2 attempts: 25.
		self assert: 0 equals: (seen at: 1).
		self assert: 0 equals: (seen at: 2).
		self assert: 50 equals: (seen at: 3) ]
]

{ #category : #tests }
TransactionLitmusTest >> testZombieNeverRunsOverRegionZero [
	"§16.3, ADR-019 B.9, D.3, D.7, Q.4, scripted (WS-T2.2): testZombieNeverRuns with x a var class
	variable and y a region-0 object's slot (TransactionRegionZeroMixed: a binding under its own
	orec, a stripe). The attempt reads x and is held; another transaction commits x + 1 and y - 1;
	resumed, the attempt's read of y finds a version past its read view whose extension fails the
	revalidation of x's binding, so it retries at once, and its second attempt sees the sum 0."
	| cells script var reader var seen |
	cells := TransactionRegionZeroMixed.
	self resetRegionZero.
	script := ScheduleScript named: #zombieNeverRunsOverRegionZero.
	script checkpoint: #xRead for: 'zombie' occurrence: 1.
	script checkpoint: #committed.
	script order: #committed before: #xRead.
	self runSchedule: script during: [
		reader := [
			Processor activeProcess name: 'zombie'.
			[ Transaction atomic: [ | x y |
				x := cells at: 1.
				Checkpoint reach: #xRead.
				y := cells at: 2.
				Checkpoint reach: #ySeen.
				x + y = 0 ifFalse: [ Error signal: 'zombie: x + y = ' , (x + y) printString ].
				x + y ] ]
				on: Error do: [ :e | e return: e messageText ] ] future.
		Checkpoint await: #xRead.
		Transaction atomic: [
			cells at: 1 put: (cells at: 1) + 1.
			cells at: 2 put: (cells at: 2) - 1 ].
		Checkpoint reach: #committed.
		seen := reader value ].
	self assert: 0 equals: seen.
	self assert: 2 equals: (self arrivalsAt: #xRead).
	self assert: 1 equals: (self arrivalsAt: #ySeen).
	self assert: 1 equals: (self arrivalsAt: #atomicRetrying).
	self assert: 1 equals: (cells at: 1).
	self assert: -1 equals: (cells at: 2)
]

{ #category : #tests }
TransactionLitmusTest >> testStoreBufferingOverRegionZeroNeverReadsBothInitialValues [
	"§3.3, ADR-019 D.2, D.5, D.7 (WS-T2.2): store buffering over each region-0 storage, every
	write a commit, read ordinarily and — each side's write and read one transaction — inside
	transactions, which serializability forbids to read both initial values."
	self regionZeroStorages do: [ :cells |
		1 to: self regionZeroRounds do: [ :round |
			self resetRegionZero.
			self deny: (self storeBufferingOn: cells inside: false) = 0.
			self resetRegionZero.
			self deny: (self storeBufferingOn: cells inside: true) = 0 ] ]
]

{ #category : #tests }
TransactionLitmusTest >> testMessagePassingOverRegionZeroNeverShowsTheFlagWithoutTheData [
	"§3.3, §3.4, ADR-019 D.2, D.5, D.7 (WS-T2.2): data and flag published by one commit into
	region 0, read ordinarily and inside a read-only attempt: never the flag without the data."
	self regionZeroStorages do: [ :cells |
		1 to: self regionZeroRounds do: [ :round |
			| seen |
			self resetRegionZero.
			seen := self messagePassingOn: cells.
			self assert: ((seen at: 1) = -1 or: [ (seen at: 1) = 42 ]).
			self assert: ((seen at: 2) = -1 or: [ (seen at: 2) = 42 ]) ] ]
]

{ #category : #tests }
TransactionLitmusTest >> testIndependentReadsOverRegionZeroAgreeOnOneOrderOfTheCommits [
	"§3.3, ADR-019 D.2, D.7 (WS-T2.2): two commits into two region-0 locations, read in opposite
	orders ordinarily and inside a read-only attempt: the readers never disagree on their order."
	self regionZeroStorages do: [ :cells |
		1 to: self regionZeroRounds do: [ :round |
			| seen |
			self resetRegionZero.
			seen := self independentReadsOn: cells.
			self deny: (seen first = 2 and: [ seen last = 2 ]) ] ]
]

{ #category : #fixture }
TransactionLitmusTest >> sharedRegionStoragesIn: aSharedRegion [
	"Fresh storages of aSharedRegion the shapes run over (§4.14.5; ADR-019 J.3, J.5; WS-A9.4),
	each answering at: and at:put: over three locations at 0: the slots of one Array of the
	region, under their stripes, and slot 1 of three objects of the region
	(TransactionSharedRegionCells), each under its own."
	^ Array
		with: (aSharedRegion allocateDuring: [ Array with: 0 with: 0 with: 0 ])
		with: (TransactionSharedRegionCells in: aSharedRegion)
]

{ #category : #fixture }
TransactionLitmusTest >> sharedRegionRounds [
	"Rounds per litmus test, storage and seed over a shared region."
	^ 5
]

{ #category : #tests }
TransactionLitmusTest >> testOrdinaryReadersNeverSeeAPartialCommitOverASharedRegion [
	"§3.4, §4.14.5, ADR-019 D.2, D.5, J.3, J.5, Q.4 (WS-A9.4; F-34.3-227's shape): the isolation
	shape over a shared region of ordinary objects — two slots of one of its objects, slot 1 of
	two of them —: two writers commit 25 values each into two locations; two ordinary readers,
	reading through the barrier's third cache set and the versioned protocol, never find the
	second below the first, and no commit is lost."
	(self sharedRegionStoragesIn: SharedRegion create) do: [ :cells |
		| seen |
		seen := self isolationOn: cells writers: 2 readers: 2 commits: 25 reads: 100.
		self assert: 0 equals: (seen at: 1).
		self assert: 50 equals: (seen at: 2).
		self assert: 50 equals: (seen at: 3) ]
]

{ #category : #tests }
TransactionLitmusTest >> testLiveAttemptsNeverSeeAnInconsistentSnapshotOverASharedRegion [
	"§16.3, §4.14.5, ADR-019 B.9, D.3, J.3, Q.4 (WS-A9.4): the opacity shape over a shared region's
	slots: two writers keep x + y = 0 by transactions while two readers check it inside attempts
	that yield between their reads; no live attempt sees another sum, the sum stays 0 and every
	writer's commit lands."
	(self sharedRegionStoragesIn: SharedRegion create) do: [ :cells |
		| seen |
		seen := self opacityOn: cells writers: 2 readers: 2 attempts: 25.
		self assert: 0 equals: (seen at: 1).
		self assert: 0 equals: (seen at: 2).
		self assert: 50 equals: (seen at: 3) ]
]

{ #category : #tests }
TransactionLitmusTest >> testZombieNeverRunsOverASharedRegion [
	"§16.3, §4.14.5, ADR-019 B.9, D.3, J.3, Q.4, scripted (WS-A9.4): testZombieNeverRuns with x and
	y slot 1 of two objects of a shared region (TransactionSharedRegionCells). The attempt reads x
	and is held; another transaction commits x + 1 and y - 1; resumed, the attempt's read of y finds
	a version past its read view whose extension fails the revalidation of x's stripe, so it retries
	at once, and its second attempt sees the sum 0."
	| cells script var reader var seen |
	cells := TransactionSharedRegionCells in: SharedRegion create.
	script := ScheduleScript named: #zombieNeverRunsOverASharedRegion.
	script checkpoint: #xRead for: 'zombie' occurrence: 1.
	script checkpoint: #committed.
	script order: #committed before: #xRead.
	self runSchedule: script during: [
		reader := [
			Processor activeProcess name: 'zombie'.
			[ Transaction atomic: [ | x y |
				x := cells at: 1.
				Checkpoint reach: #xRead.
				y := cells at: 2.
				Checkpoint reach: #ySeen.
				x + y = 0 ifFalse: [ Error signal: 'zombie: x + y = ' , (x + y) printString ].
				x + y ] ]
				on: Error do: [ :e | e return: e messageText ] ] future.
		Checkpoint await: #xRead.
		Transaction atomic: [
			cells at: 1 put: (cells at: 1) + 1.
			cells at: 2 put: (cells at: 2) - 1 ].
		Checkpoint reach: #committed.
		seen := reader value ].
	self assert: 0 equals: seen.
	self assert: 2 equals: (self arrivalsAt: #xRead).
	self assert: 1 equals: (self arrivalsAt: #ySeen).
	self assert: 1 equals: (self arrivalsAt: #atomicRetrying).
	self assert: 1 equals: (cells at: 1).
	self assert: -1 equals: (cells at: 2)
]

{ #category : #tests }
TransactionLitmusTest >> testStoreBufferingOverASharedRegionNeverReadsBothInitialValues [
	"§3.3, §4.14.5, ADR-019 D.2, D.5, J.3 (WS-A9.4): store buffering over a shared region's slots,
	every write a commit, read ordinarily and — each side's write and read one transaction — inside
	transactions, which serializability forbids to read both initial values."
	| region |
	region := SharedRegion create.
	1 to: self sharedRegionRounds do: [ :round |
		(self sharedRegionStoragesIn: region) do: [ :cells |
			self deny: (self storeBufferingOn: cells inside: false) = 0 ].
		(self sharedRegionStoragesIn: region) do: [ :cells |
			self deny: (self storeBufferingOn: cells inside: true) = 0 ] ]
]

{ #category : #tests }
TransactionLitmusTest >> testMessagePassingOverASharedRegionNeverShowsTheFlagWithoutTheData [
	"§3.3, §3.4, §4.14.5, ADR-019 D.2, D.5, J.3 (WS-A9.4): data and flag published by one commit
	into a shared region's slots, read ordinarily and inside a read-only attempt: never the flag
	without the data."
	| region |
	region := SharedRegion create.
	1 to: self sharedRegionRounds do: [ :round |
		(self sharedRegionStoragesIn: region) do: [ :cells |
			| seen |
			seen := self messagePassingOn: cells.
			self assert: ((seen at: 1) = -1 or: [ (seen at: 1) = 42 ]).
			self assert: ((seen at: 2) = -1 or: [ (seen at: 2) = 42 ]) ] ]
]

{ #category : #tests }
TransactionLitmusTest >> testIndependentReadsOverASharedRegionAgreeOnOneOrderOfTheCommits [
	"§3.3, §4.14.5, ADR-019 D.2, J.3 (WS-A9.4): two commits into two locations of a shared region,
	read in opposite orders ordinarily and inside a read-only attempt: the readers never disagree
	on their order."
	| region |
	region := SharedRegion create.
	1 to: self sharedRegionRounds do: [ :round |
		(self sharedRegionStoragesIn: region) do: [ :cells |
			| seen |
			seen := self independentReadsOn: cells.
			self deny: (seen first = 2 and: [ seen last = 2 ]) ] ]
]
