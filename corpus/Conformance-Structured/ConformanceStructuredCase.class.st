"The common harness of the Conformance-Structured tests (ADR-018 E, F, M.1; docs/maintain/conformance.md
'Stage 4 plan'); it declares no test of its own.

Observation channel. A fork block or a callback is a structured child: what it captures crosses
the structured boundary (ADR-018 B.4), so it never mentions self — the test case is
process-owned — and reports through SharedStorage logs (cell 1 counts the entries that follow)
with the class-side helpers here: logEntry:in:, faultOf: (an authority, boundary or scope error
as the Symbol of its class, so a child logs a refusal without handing an exception over),
pidOfProcessNamed:, waitForFlag:, spinUntilCancelled (a loop whose every turn is a cancellation
point, §8.2), waitForReadyEndpoints:, emptyOperation: and describeEmptyResult:. Values, Symbols,
Associations of values, Process references and protocol objects cross into a log; owned objects
— a fresh Array included — do not. A log takes one writer at a time: an append is three cell
accesses, and a compound operation over several cells is not atomic until M5 (SharedStorage), so
children that may run at once log into logs of their own.

Owners and cancellation. An owner whose cancellation a test needs is a Task the test controls
(task cancel), so its scope or collection runs in another process and the test observes the
outcome through the task's observation (awaitOutcome, §9.8). Waits are polling loops that yield,
which both executors serve (ADR-011 A.1, A.2). The ledger counts are RuntimeDiagnostics
ledgerCounts: { children. childrenCapacity. endpoints. endpointsCapacity. pendingEndpoints.
readyEndpoints. abandonedEndpoints. discardedUnits. regions. sharedStorages } and, from ADR-018 J,
{ leases. leasesCapacity. scopes. aggregatesCapacity. temporaryFootprints }.

The counts are the whole image's. A test that compares them before and after an operation means the
operation's own children, so setUp waits until nothing else runs. What an earlier test left can end long
after that test, and would take itself out of the second count: a child, or a message that an actor has
still to serve, such as the SystemChangeNotifier's after a test that installs methods. A test that leaves
something for good makes the next one fail, which says what still runs."
Class {
	#name : #ConformanceStructuredCase,
	#superclass : #TestCase,
	#category : 'Conformance-Structured'
}

{ #category : #waiting }
ConformanceStructuredCase class >> whatRunsBesideMe [
	"The processes { pid. name. state. waitKind } while there is another one than this, and the names of the actors with a
	turn or a message. Empty when nothing else runs."
	| processes busy |
	processes := RuntimeDiagnostics processes.
	busy := (RuntimeDiagnostics actors reject: [ :row | (row at: 3) isNil and: [ (row at: 4) = 0 ] ])
		collect: [ :row | row at: 1 ].
	(processes size = 1 and: [ busy isEmpty ]) ifTrue: [ ^ #() ].
	^ (processes collect: [ :row | { row at: 1. row at: 2. row at: 4. row at: 5 } ]) , busy
]

{ #category : #logs }
ConformanceStructuredCase class >> logEntry: anObject in: aLog [
	"Append anObject to aLog. Class-side, so that a structured child calls it without capturing
	the test case."
	| count |
	count := (aLog at: 1) + 1.
	aLog at: count + 1 put: anObject.
	aLog at: 1 put: count
]

{ #category : #logs }
ConformanceStructuredCase class >> faultOf: aBlock [
	"Evaluate aBlock and answer #ok, or the name of the class of the authority, boundary, plan or
	scope error it signalled as a Symbol (#OwnershipError, #AccessSuspended, #BoundaryViolation,
	#InvalidCapture, #InvalidArgument, #InvalidFootprint, #BorrowConflict, #RegionSealed,
	#ScopeStateError, #NoResult, #TransactionEffectError, #InvalidAnswer, #OfferStateError)."
	^ [ aBlock value. #ok ]
		on: OwnershipError, BoundaryViolation, InvalidCapture, InvalidArgument, InvalidFootprint,
			BorrowConflict, RegionSealed, ScopeStateError, NoResult, TransactionEffectError,
			InvalidAnswer, OfferStateError
		do: [ :e | e return: e class name asSymbol ]
]

{ #category : #diagnostics }
ConformanceStructuredCase class >> pidOfProcessNamed: aString [
	"The pid of the live process named aString in RuntimeDiagnostics processes ({ pid. name.
	band. state. waitKind. steps. pool }), or nil."
	| row |
	row := RuntimeDiagnostics processes
		detect: [ :each | (each at: 2) = aString and: [ (each at: 4) ~~ #terminal ] ]
		ifNone: [ nil ].
	^ row ifNotNil: [ :found | found at: 1 ]
]

{ #category : #waiting }
ConformanceStructuredCase class >> waitForFlag: aFlag [
	"Yield until cell 1 of aFlag is not 0. Each yield is a cancellation point (§8.2)."
	[ (aFlag at: 1) = 0 ] whileTrue: [ Processor yield ]
]

{ #category : #waiting }
ConformanceStructuredCase class >> spinUntilCancelled [
	"Never return: yield until a cancellation request is delivered at one of the yields (§8.2),
	which is how a child or a callback keeps running until its scope or operation cancels it."
	[ true ] whileTrue: [ Processor yield ]
]

{ #category : #waiting }
ConformanceStructuredCase class >> waitForReadyEndpoints: anInteger [
	"Yield until RuntimeDiagnostics ledgerCounts reports at least anInteger ready endpoints:
	the escrow publications of transfer callbacks that have settled (§11.9.2; ADR-018 F.5)."
	[ (RuntimeDiagnostics ledgerCounts at: 6) < anInteger ] whileTrue: [ Processor yield ]
]

{ #category : #operations }
ConformanceStructuredCase class >> emptyOperation: aSymbol [
	"Run the empty structured operation aSymbol names and answer its value (§10.5, §11.6,
	§11.9.5, §12.7; ADR-018 F.2): #collect and #collectTransfer answer an empty Array, #do the
	receiver, #fixedTree and #associative the initial value 7, #scope the body's value
	#emptyScope. A Symbol rather than a block, so that a Task runs it without capturing an
	ordinary block."
	aSymbol == #collect ifTrue: [ ^ #() parallelCollect: [ :each | each ] ].
	aSymbol == #do ifTrue: [ ^ #() parallelDo: [ :each | each ] ].
	aSymbol == #collectTransfer ifTrue: [ ^ #() parallelCollectTransfer: [ :each | TransferResult build: [ Array with: each ] ] ].
	aSymbol == #fixedTree ifTrue: [ ^ #() parallelReduceFixed: [ :left :right | left + right ] initial: 7 ].
	aSymbol == #associative ifTrue: [ ^ #() parallelReduce: [ :left :right | left + right ] initial: 7 ].
	aSymbol == #scope ifTrue: [ ^ TaskScope run: [ :scope | #emptyScope ] ].
	^ InvalidArgument signal: 'no empty structured operation is named ', aSymbol printString
]

{ #category : #operations }
ConformanceStructuredCase class >> emptyOperationKinds [
	"The kinds emptyOperation: runs, each with what describeEmptyResult: makes of the value it
	answers when it succeeds."
	^ #( #(#collect #emptyArray) #(#do #emptyArray) #(#collectTransfer #emptyArray) #(#fixedTree 7) #(#associative 7) #(#scope #emptyScope) )
]

{ #category : #operations }
ConformanceStructuredCase class >> describeEmptyResult: anObject [
	"anObject as a log can hold it: #emptyArray or #nonEmptyArray for an array — the empty Array
	an operation answers may be a fresh, process-owned one, which no shared cell takes —, the
	object itself otherwise."
	anObject isArray ifFalse: [ ^ anObject ].
	^ anObject isEmpty ifTrue: [ #emptyArray ] ifFalse: [ #nonEmptyArray ]
]

{ #category : #logs }
ConformanceStructuredCase >> newLog [
	"A log a child appends to: cell 1 counts the entries that follow it."
	^ SharedStorage size: 64 initial: 0
]

{ #category : #logs }
ConformanceStructuredCase >> newFlag [
	"A flag cell: 0 until a test sets it."
	^ SharedStorage size: 1 initial: 0
]

{ #category : #logs }
ConformanceStructuredCase >> entriesOf: aLog [
	"The logged entries, oldest first, as an Array."
	| count |
	count := aLog at: 1.
	^ ((2 to: count + 1) collect: [ :i | aLog at: i ]) asArray
]

{ #category : #logs }
ConformanceStructuredCase >> log: anObject in: aLog [
	self class logEntry: anObject in: aLog
]

{ #category : #running }
ConformanceStructuredCase >> setUp [
	"See the class comment. In a served image others work beside the tests all the time."
	super setUp.
	TestCase isServed ifFalse: [ self waitUntilNothingElseRuns ]
]

{ #category : #waiting }
ConformanceStructuredCase >> waitUntilNothingElseRuns [
	"Let the others run, and look at the clock only if that takes long: under the reference executor a seed's run has to
	stay the same. Fail after half a minute, and say what runs."
	| deadline |
	1 to: 20000 do: [ :i |
		self class whatRunsBesideMe isEmpty ifTrue: [ ^ self ].
		Processor yield ].
	deadline := SystemClock monotonicMillis + 30000.
	[ SystemClock monotonicMillis < deadline ] whileTrue: [
		self class whatRunsBesideMe isEmpty ifTrue: [ ^ self ].
		SystemClock sleepMillis: 1 ].
	self fail: 'something of an earlier test still runs beside this process: ' , self class whatRunsBesideMe printString
]

{ #category : #waiting }
ConformanceStructuredCase >> waitUntil: aBlock [
	"Yield until aBlock answers true; other processes make progress meanwhile."
	1 to: 2000000 do: [ :i |
		aBlock value ifTrue: [ ^ self ].
		Processor yield ].
	self fail: 'the awaited condition never held'
]

{ #category : #waiting }
ConformanceStructuredCase >> settle: aFuture [
	"Yield until aFuture is terminal; answer it. A polling wait that delivers nothing: the
	outcome is read as data afterwards."
	[ aFuture isPending ] whileTrue: [ Processor yield ].
	^ aFuture
]

{ #category : #diagnostics }
ConformanceStructuredCase >> isProcessNamed: aString waitingOn: aKind [
	"Whether a live process named aString is parked on a wait of aKind (#checkpoint, #scope,
	#future, ...; RuntimeDiagnostics processes, §31)."
	^ RuntimeDiagnostics processes anySatisfy: [ :row |
		(row at: 2) = aString and: [ (row at: 4) == #waiting and: [ (row at: 5) == aKind ] ] ]
]

{ #category : #diagnostics }
ConformanceStructuredCase >> ledgerFootprint [
	"RuntimeDiagnostics ledgerCounts (see the class comment)."
	^ RuntimeDiagnostics ledgerCounts
]

{ #category : #diagnostics }
ConformanceStructuredCase >> childrenOf: aFootprint [
	^ aFootprint at: 1
]

{ #category : #diagnostics }
ConformanceStructuredCase >> endpointsOf: aFootprint [
	^ aFootprint at: 3
]

{ #category : #diagnostics }
ConformanceStructuredCase >> pendingEndpointsOf: aFootprint [
	^ aFootprint at: 5
]

{ #category : #diagnostics }
ConformanceStructuredCase >> readyEndpointsOf: aFootprint [
	^ aFootprint at: 6
]

{ #category : #diagnostics }
ConformanceStructuredCase >> abandonedEndpointsOf: aFootprint [
	^ aFootprint at: 7
]

{ #category : #diagnostics }
ConformanceStructuredCase >> discardedUnitsOf: aFootprint [
	^ aFootprint at: 8
]

{ #category : #diagnostics }
ConformanceStructuredCase >> liveLeasesOf: aFootprint [
	"The live leases (ADR-018 J, element 11)."
	^ aFootprint at: 11
]

{ #category : #diagnostics }
ConformanceStructuredCase >> scopesOf: aFootprint [
	"The live scope records — scopes, collections and reductions (ADR-018 J, element 13)."
	^ aFootprint at: 13
]
