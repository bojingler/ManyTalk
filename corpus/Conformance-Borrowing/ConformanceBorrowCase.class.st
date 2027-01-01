"The common harness of the Conformance-Borrowing tests (ADR-018 B, M.1; docs/maintain/conformance.md
'Stage 4 plan'); it declares no test of its own. A test builds the storage it lends in an
explicit OwnedRegion (newRegion, arrayOf:in:) — a process's default region has no control, so
nothing in it can be registered or lent (ADR-018 open question 13) — and lends a registered
subregion, a range or the whole region (wholeOf:) in the one under: plan of a fork or a
collection (ADR-013). Children report into SharedStorage logs through the class-side
logEntry:in: and faultOf:, which they reach as a global: a child never captures the test case,
whose storage is process-owned and crosses no boundary (ADR-018 B.4). Authority is read through
the faults a test provokes (OwnershipError, BorrowConflict, InvalidFootprint, BoundaryViolation),
faultOf: naming an AccessSuspended — the OwnershipError of authority a live grant suspends —
apart from an OwnershipError of missing authority (ADR-019 I.1, WS-A9.1); the lease records
through RuntimeDiagnostics ledgerCounts (element 11, the live leases; ADR-018
J), the waits through RuntimeDiagnostics processes. Waits are polling loops that yield, which
both executors serve."
Class {
	#name : #ConformanceBorrowCase,
	#superclass : #TestCase,
	#category : 'Conformance-Borrowing'
}

{ #category : #running }
ConformanceBorrowCase >> setUp [
	"The tests compare the counts of the whole image (SystemAtRest)."
	super setUp.
	SystemAtRest awaitFor: self
]

{ #category : #logs }
ConformanceBorrowCase class >> logEntry: anObject in: aLog [
	"Append anObject — a Symbol, an Integer, a Boolean or another value — to aLog, whose cell 1
	counts the entries that follow it. Class-side, so that a child calls it without capturing
	the test case."
	| count |
	count := (aLog at: 1) + 1.
	aLog at: count + 1 put: anObject.
	aLog at: 1 put: count
]

{ #category : #logs }
ConformanceBorrowCase class >> faultOf: aBlock [
	"Evaluate aBlock and answer #ok, or the name of the authority, boundary or plan error it
	signalled, as a Symbol: how a child reports a fault into a log without handing the
	exception over. An AccessSuspended is caught as the OwnershipError it is and answered as
	#AccessSuspended."
	^ [ aBlock value. #ok ]
		on: OwnershipError, BorrowConflict, InvalidFootprint, BoundaryViolation, InvalidCapture, InvalidArgument
		do: [ :e | e return: e class name asSymbol ]
]

{ #category : #logs }
ConformanceBorrowCase >> newLog [
	"A log for logEntry:in:: cell 1 counts the entries that follow it."
	^ SharedStorage size: 64 initial: 0
]

{ #category : #logs }
ConformanceBorrowCase >> newFlag [
	"A flag cell: 0 until a test sets it."
	^ SharedStorage size: 1 initial: 0
]

{ #category : #logs }
ConformanceBorrowCase >> entriesOf: aLog [
	"The logged entries, oldest first, as an Array."
	| count |
	count := aLog at: 1.
	^ ((2 to: count + 1) collect: [ :i | aLog at: i ]) asArray
]

{ #category : #storage }
ConformanceBorrowCase >> newRegion [
	"A fresh OwnedRegion of the test process: lendable storage (§4.12)."
	^ OwnedRegion create
]

{ #category : #storage }
ConformanceBorrowCase >> arrayOf: anInteger in: aRegion [
	"A fresh Array of anInteger nils allocated in aRegion."
	^ aRegion allocateDuring: [ Array new: anInteger ]
]

{ #category : #storage }
ConformanceBorrowCase >> wholeOf: aRegion [
	"The whole-region footprint of aRegion (ADR-018 B.3, §4.13.4): the owner lends every member."
	^ aRegion control wholeRegionFootprint
]

{ #category : #waiting }
ConformanceBorrowCase >> waitUntil: aBlock [
	"Yield until aBlock answers true; other processes make progress meanwhile."
	1 to: 2000000 do: [ :i |
		aBlock value ifTrue: [ ^ self ].
		Processor yield ].
	self fail: 'the awaited condition never held'
]

{ #category : #diagnostics }
ConformanceBorrowCase >> isProcessNamed: aString waitingOn: aKind [
	"Whether a live process named aString is parked on a wait of aKind (#checkpoint, #scope,
	#lease, ...; RuntimeDiagnostics processes rows { pid. name. band. state. waitKind. steps.
	pool })."
	^ RuntimeDiagnostics processes anySatisfy: [ :row |
		(row at: 2) = aString and: [ (row at: 4) == #waiting and: [ (row at: 5) == aKind ] ] ]
]

{ #category : #diagnostics }
ConformanceBorrowCase >> ledgerFootprint [
	"RuntimeDiagnostics ledgerCounts: the ten counts of M2 and M3, then { leases.
	leasesCapacity. scopes. aggregatesCapacity. temporaryFootprints } (ADR-018 J)."
	^ RuntimeDiagnostics ledgerCounts
]

{ #category : #diagnostics }
ConformanceBorrowCase >> liveLeases [
	"The live leases (ledgerCounts element 11, ADR-018 J)."
	^ self ledgerFootprint at: 11
]
