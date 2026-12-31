"The shared-cell litmus tests of ADR-015 §6 (§3.3–3.4: accesses to shared storage are
sequentially consistent). Futures write and read the cells of a SharedStorage; each spins on a
start cell the test process sets last, so that under the parallel executor (manytalk test
--parallel; the 1000-seed soak of docs/maintain/conformance.md) they run on different workers at the same
time. Store buffering, message passing and independent reads of independent writes must never
show an outcome that no interleaving of the accesses explains. The Rust tests of
crates/mt-conformance/tests/shared_cells.rs run the same shapes on raw worker threads; these run
them through the executor, the facilities and the access barrier. Since slice WS-A9.4 (§4.14.5;
ADR-019 J.3) the three shapes run once more over the slots of a shared region of ordinary objects
— the slots of one of its Arrays and slot 1 of three of its objects (TransactionSharedRegionCells)
—, which the barrier admits through its third cache set and the mode accesses by the versioned
protocol. The shapes take the storage as a method argument, an immutable binding, so the spawned
blocks capture it by value."
Class {
	#name : #SharedCellLitmusTest,
	#superclass : #TestCase,
	#category : 'Kernel-Tests'
}

{ #category : #shapes }
SharedCellLitmusTest >> independentReadsOn: cells [
	"x := 1 || y := 1 || r1 := x. r2 := y || r3 := y. r4 := x. Answers { r1 * 2 + r2. r3 * 2 + r4 };
	{ 2. 2 } — the readers seeing the two writes in opposite orders — is forbidden."
	| writeX writeY readXY readYX |
	writeX := [ [ (cells at: 3) = 0 ] whileTrue: [ ]. cells at: 1 put: 1. 0 ] future.
	writeY := [ [ (cells at: 3) = 0 ] whileTrue: [ ]. cells at: 2 put: 1. 0 ] future.
	readXY := [ [ (cells at: 3) = 0 ] whileTrue: [ ]. (cells at: 1) * 2 + (cells at: 2) ] future.
	readYX := [ [ (cells at: 3) = 0 ] whileTrue: [ ]. (cells at: 2) * 2 + (cells at: 1) ] future.
	cells at: 3 put: 1.
	writeX value.
	writeY value.
	^ Array with: readXY value with: readYX value
]

{ #category : #shapes }
SharedCellLitmusTest >> messagePassingOn: cells [
	"data := 42. flag := 1 || if flag = 1, read data. Answers what the reader saw: -1 without
	the flag, else the data; 0 — the flag without the data — is forbidden."
	| writer reader |
	writer := [ [ (cells at: 3) = 0 ] whileTrue: [ ]. cells at: 1 put: 42. cells at: 2 put: 1. 0 ] future.
	reader := [ [ (cells at: 3) = 0 ] whileTrue: [ ].
		(cells at: 2) = 1 ifTrue: [ cells at: 1 ] ifFalse: [ -1 ] ] future.
	cells at: 3 put: 1.
	writer value.
	^ reader value
]

{ #category : #fixture }
SharedCellLitmusTest >> rounds [
	"Rounds per test and seed."
	^ 50
]

{ #category : #shapes }
SharedCellLitmusTest >> storeBufferingOn: cells [
	"x := 1. r1 := y || y := 1. r2 := x. Answers r1 * 2 + r2; 0 — both reads seeing the initial
	values — is forbidden."
	| left right |
	left := [ [ (cells at: 3) = 0 ] whileTrue: [ ]. cells at: 1 put: 1. cells at: 2 ] future.
	right := [ [ (cells at: 3) = 0 ] whileTrue: [ ]. cells at: 2 put: 1. cells at: 1 ] future.
	cells at: 3 put: 1.
	^ left value * 2 + right value
]

{ #category : #tests }
SharedCellLitmusTest >> testIndependentReadsAgreeOnOneOrderOfTheWrites [
	1 to: self rounds do: [ :round |
		| seen |
		seen := self independentReadsOn: (SharedStorage size: 3 initial: 0).
		self deny: (seen first = 2 and: [ seen last = 2 ]) ]
]

{ #category : #tests }
SharedCellLitmusTest >> testMessagePassingNeverShowsTheFlagWithoutTheData [
	1 to: self rounds do: [ :round |
		| seen |
		seen := self messagePassingOn: (SharedStorage size: 3 initial: 0).
		self assert: (seen = -1 or: [ seen = 42 ]) ]
]

{ #category : #tests }
SharedCellLitmusTest >> testStoreBufferingNeverReadsBothInitialValues [
	1 to: self rounds do: [ :round |
		self deny: (self storeBufferingOn: (SharedStorage size: 3 initial: 0)) = 0 ]
]

{ #category : #fixture }
SharedCellLitmusTest >> sharedRegionStoragesIn: aSharedRegion [
	"Fresh storages of aSharedRegion (§4.14.5; ADR-019 J.3; WS-A9.4), each answering at: and
	at:put: over three locations at 0: the slots of one Array of the region, and slot 1 of three
	objects of the region (TransactionSharedRegionCells)."
	^ Array
		with: (aSharedRegion allocateDuring: [ Array with: 0 with: 0 with: 0 ])
		with: (TransactionSharedRegionCells in: aSharedRegion)
]

{ #category : #fixture }
SharedCellLitmusTest >> sharedRegionRounds [
	"Rounds per test, storage and seed over a shared region."
	^ 25
]

{ #category : #tests }
SharedCellLitmusTest >> testIndependentReadsOverASharedRegionAgreeOnOneOrderOfTheWrites [
	"§3.3, §4.14.5, ADR-019 J.3 (WS-A9.4): independent reads of independent writes over a shared
	region's slots."
	| region |
	region := SharedRegion create.
	1 to: self sharedRegionRounds do: [ :round |
		(self sharedRegionStoragesIn: region) do: [ :cells |
			| seen |
			seen := self independentReadsOn: cells.
			self deny: (seen first = 2 and: [ seen last = 2 ]) ] ]
]

{ #category : #tests }
SharedCellLitmusTest >> testMessagePassingOverASharedRegionNeverShowsTheFlagWithoutTheData [
	"§3.3, §4.14.5, ADR-019 J.3 (WS-A9.4): message passing over a shared region's slots."
	| region |
	region := SharedRegion create.
	1 to: self sharedRegionRounds do: [ :round |
		(self sharedRegionStoragesIn: region) do: [ :cells |
			| seen |
			seen := self messagePassingOn: cells.
			self assert: (seen = -1 or: [ seen = 42 ]) ] ]
]

{ #category : #tests }
SharedCellLitmusTest >> testStoreBufferingOverASharedRegionNeverReadsBothInitialValues [
	"§3.3, §4.14.5, ADR-019 J.3 (WS-A9.4): store buffering over a shared region's slots, every
	access an ordinary one through the barrier's third cache set and the mode's shared path."
	| region |
	region := SharedRegion create.
	1 to: self sharedRegionRounds do: [ :round |
		(self sharedRegionStoragesIn: region) do: [ :cells |
			self deny: (self storeBufferingOn: cells) = 0 ] ]
]
