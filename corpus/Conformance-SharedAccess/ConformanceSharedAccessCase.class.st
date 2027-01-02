"The common harness of the Conformance-SharedAccess tests (ADR-019 I, J, Q.5; docs/maintain/conformance.md
'Stage 5 plan'); it declares no test of its own. A test builds the storage it lends — a
SharedStorage it manages (SharedStorage managedSize:initial:), an OwnedRegion, a SharedRegion —
and lends its footprint in the one under: plan of a fork (ADR-013). Children, waiting tasks and
futures report through SharedStorage logs and the class-side logEntry:in: and faultOf:, which
they reach as a global, so that no block sent to a boundary operation captures the test case.
faultOf: answers the class name of the authority or boundary error a block signalled:
#AccessSuspended for an access whose authority a live ordinary grant suspends, #OwnershipError
for one without authority (ADR-019 I.1). Waits are polling loops that yield; a waiting access is
seen through RuntimeDiagnostics processes (the wait kind #access, I.4) and the checkpoint trace."
Class {
	#name : #ConformanceSharedAccessCase,
	#superclass : #TestCase,
	#category : 'Conformance-SharedAccess'
}

{ #category : #logs }
ConformanceSharedAccessCase class >> logEntry: anObject in: aLog [
	"Append anObject — a Symbol, a String, an Integer, a Boolean or another value — to aLog, whose
	cell 1 counts the entries that follow it. One writer per log: an append is three cell
	accesses, not atomic outside a transaction."
	| count |
	count := (aLog at: 1) + 1.
	aLog at: count + 1 put: anObject.
	aLog at: 1 put: count
]

{ #category : #faults }
ConformanceSharedAccessCase class >> faultOf: aBlock [
	"Evaluate aBlock and answer #ok, or the class name of the authority or boundary error it
	signalled as a Symbol (#AccessSuspended, #OwnershipError, #BoundaryViolation, ...)."
	^ [ aBlock value. #ok ]
		on: OwnershipError, BoundaryViolation, BorrowConflict, InvalidFootprint, TransactionEffectError
		do: [ :e | e return: e class name asSymbol ]
]

{ #category : #waiting }
ConformanceSharedAccessCase class >> waitForFlag: aFlag [
	"Yield until cell 1 of aFlag is not 0. Each yield is a cancellation point (§8.2)."
	[ (aFlag at: 1) = 0 ] whileTrue: [ Processor yield ]
]

{ #category : #logs }
ConformanceSharedAccessCase >> newLog [
	"A log for logEntry:in:: cell 1 counts the entries that follow it."
	^ SharedStorage size: 64 initial: 0
]

{ #category : #logs }
ConformanceSharedAccessCase >> newFlag [
	"A flag cell: 0 until a test sets it."
	^ SharedStorage size: 1 initial: 0
]

{ #category : #logs }
ConformanceSharedAccessCase >> entriesOf: aLog [
	"The logged entries, oldest first, as an Array."
	| count |
	count := aLog at: 1.
	^ ((2 to: count + 1) collect: [ :i | aLog at: i ]) asArray
]

{ #category : #notes }
ConformanceSharedAccessCase >> arrivalsAt: aSymbol [
	"How many times the checkpoint aSymbol was passed since the test began or its script was
	installed (RuntimeDiagnostics checkpointTrace; a held arrival counts once it has passed)."
	^ RuntimeDiagnostics checkpointTrace count: [ :each | each == aSymbol ]
]

{ #category : #waiting }
ConformanceSharedAccessCase >> waitUntil: aBlock [
	"Yield until aBlock answers true; other processes make progress meanwhile."
	1 to: 2000000 do: [ :i |
		aBlock value ifTrue: [ ^ self ].
		Processor yield ].
	self fail: 'the awaited condition never held'
]

{ #category : #diagnostics }
ConformanceSharedAccessCase >> isProcessNamed: aString waitingOn: aKind [
	"Whether a live process named aString is parked on a wait of aKind (#access, #checkpoint,
	#scope, ...; RuntimeDiagnostics processes rows { pid. name. band. state. waitKind. steps.
	pool })."
	^ RuntimeDiagnostics processes anySatisfy: [ :row |
		(row at: 2) = aString and: [ (row at: 4) == #waiting and: [ (row at: 5) == aKind ] ] ]
]

{ #category : #waiting }
ConformanceSharedAccessCase >> lend: aBorrowRequest returning: aCallable while: aBlock [
	"The value of aBlock, which runs while a child holds aBorrowRequest. It gets a flag, and cell 1 of that has the child evaluate aCallable
	and return the borrow. The child returns it after aBlock in any case."
	| flag holding |
	flag := self newFlag.
	holding := self newFlag.
	^ TaskScope run: [ :scope |
		| answer |
		scope
			fork: [
				holding at: 1 put: 1.
				ConformanceSharedAccessCase waitForFlag: flag.
				aCallable value ]
			under: aBorrowRequest.
		ConformanceSharedAccessCase waitForFlag: holding.
		answer := aBlock value: flag.
		flag at: 1 put: 1.
		scope join.
		answer ]
]

{ #category : #waiting }
ConformanceSharedAccessCase >> untilWaits: aString [
	self waitUntil: [ self isProcessNamed: aString waitingOn: #access ]
]
