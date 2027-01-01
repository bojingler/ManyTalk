"The common harness of the Conformance-Allocation tests (ADR-018 C, M.1; docs/maintain/conformance.md
'Stage 4 plan'); it declares no test of its own. A test builds the owner's graph in an explicit
OwnedRegion — a process's default region has no control, so nothing in it can be registered or
lent (ADR-018 open question 13) — registers the slots a child may write, and forks children
under one plan (ADR-013: a BorrowRequest, an AllocationRequest or a CapturePlan composing them)
inside TaskScope run:. Children report through SharedStorage logs (cell 1 counts the entries),
never through objects the owner owns; a test reads authority through the faults it provokes
(OwnershipError, BoundaryViolation) and the lease records through RuntimeDiagnostics leases and
ledgerCounts (§31; ADR-018 J, K). Waits are polling loops that yield, which both executors
serve."
Class {
	#name : #ConformanceAllocationCase,
	#superclass : #TestCase,
	#category : 'Conformance-Allocation'
}

{ #category : #running }
ConformanceAllocationCase >> setUp [
	"The tests compare the counts of the whole image (SystemAtRest)."
	super setUp.
	SystemAtRest awaitFor: self
]

{ #category : #logs }
ConformanceAllocationCase >> newLog [
	"A log a child appends Symbols or Integers to: cell 1 counts the entries that follow it."
	^ SharedStorage size: 64 initial: 0
]

{ #category : #logs }
ConformanceAllocationCase >> newFlag [
	"A flag cell: 0 until a test sets it."
	^ SharedStorage size: 1 initial: 0
]

{ #category : #logs }
ConformanceAllocationCase >> entriesOf: aLog [
	"The logged entries, oldest first, as an Array."
	| count |
	count := aLog at: 1.
	^ ((2 to: count + 1) collect: [ :i | aLog at: i ]) asArray
]

{ #category : #logs }
ConformanceAllocationCase >> log: anObject in: aLog [
	"Append anObject to aLog (the class-side form, logEntry:in:, is what children call)."
	self class logEntry: anObject in: aLog
]

{ #category : #logs }
ConformanceAllocationCase class >> logEntry: anObject in: aLog [
	"Append anObject to aLog. A class-side method, so a child calls it without capturing the
	test case, which is process-owned and crosses no boundary."
	| count |
	count := (aLog at: 1) + 1.
	aLog at: count + 1 put: anObject.
	aLog at: 1 put: count
]

{ #category : #logs }
ConformanceAllocationCase class >> faultOf: aBlock [
	"Evaluate aBlock and answer #ok, or the class name of the authority or boundary error it
	signalled as a Symbol (#OwnershipError, #AccessSuspended, #BoundaryViolation, #BorrowConflict,
	#InvalidFootprint, #ResourceExhausted, #RegionSealed): how a child reports a fault into a log
	without handing the exception over. AccessSuspended, the OwnershipError of authority a live
	grant suspends (ADR-019 I.1), is caught as an OwnershipError and named apart from missing
	authority."
	^ [ aBlock value. #ok ]
		on: OwnershipError, BoundaryViolation, BorrowConflict, InvalidFootprint, ResourceExhausted, RegionSealed
		do: [ :e | e return: e class name asSymbol ]
]

{ #category : #waiting }
ConformanceAllocationCase >> waitUntil: aBlock [
	"Yield until aBlock answers true; other processes make progress meanwhile."
	1 to: 2000000 do: [ :i |
		aBlock value ifTrue: [ ^ self ].
		Processor yield ].
	self fail: 'the awaited condition never held'
]

{ #category : #diagnostics }
ConformanceAllocationCase >> isProcessNamed: aString waitingOn: aKind [
	"Whether a live process named aString is parked on a wait of aKind (#checkpoint, #scope,
	#lease, ...; RuntimeDiagnostics processes rows { pid. name. band. state. waitKind. steps.
	pool })."
	^ RuntimeDiagnostics processes anySatisfy: [ :row |
		(row at: 2) = aString and: [ (row at: 4) == #waiting and: [ (row at: 5) == aKind ] ] ]
]

{ #category : #diagnostics }
ConformanceAllocationCase >> ledgerFootprint [
	"RuntimeDiagnostics ledgerCounts: the ten counts of M2 and M3, then { leases.
	leasesCapacity. scopes. aggregatesCapacity. temporaryFootprints } (ADR-018 J)."
	^ RuntimeDiagnostics ledgerCounts
]

{ #category : #diagnostics }
ConformanceAllocationCase >> liveLeases [
	"The live leases RuntimeDiagnostics ledgerCounts reports (element 11, ADR-018 J)."
	^ self ledgerFootprint at: 11
]

{ #category : #diagnostics }
ConformanceAllocationCase >> temporaryFootprints [
	"The live temporary footprints RuntimeDiagnostics ledgerCounts reports (element 15)."
	^ self ledgerFootprint at: 15
]

{ #category : #fixtures }
ConformanceAllocationCase >> ownerGraphIn: aRegion slots: anInteger [
	"A parent node allocated in aRegion with anInteger empty child slots (an Array of nils, also
	in aRegion): the existing graph a child grows (§4.21.1)."
	^ aRegion allocateDuring: [
		(ConformanceGraphNode payload: #parent) children: (Array new: anInteger); yourself ]
]
