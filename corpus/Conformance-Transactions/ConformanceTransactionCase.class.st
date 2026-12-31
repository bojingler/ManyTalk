"The common harness of the stage-5 conformance tests of transactions (ADR-019 Q.5;
docs/maintain/conformance.md 'Stage 5 plan'); it declares no test of its own. Its patterns:

- Logs are written outside attempts. A SharedStorage log (newLog, logEntry:in:, entriesOf:) is
  written by a process after its transaction, or by an ensure: block that runs below the
  boundary: a write inside an attempt is tentative and is discarded with the attempt.
- Notes survive rollback. note: arrives at a checkpoint named after its argument, and an
  arrival is recorded in RuntimeDiagnostics checkpointTrace, which no rollback touches
  (ADR-019 B.8, P), so a test reads what a discarded attempt saw or did (arrivalsAt:,
  notesBeginningWith:). Inside an attempt the checkpoint is a diagnostic (H.2).
- Forcing a retry. Either a script holds an attempt at #atomicBeforeCommit while the test writes a
  cell the attempt read, so that its commit fails validation (D.5), or the attempt reads a cell
  again after the test wrote it, so that the read-version extension fails (D.3) and the attempt
  retries at once, inside its body. A code change under an attempt retries it too (B.10).
- Retried attempts arrive again at every checkpoint, so a script binds one attempt's arrival by
  occurrence (checkpoint:for:occurrence:, ADR-018 I), and a declared occurrence of #atomicEntered
  proves that the n-th attempt began: runSchedule:during: fails unless it was arrived at. A held
  arrival enters the trace only once it passes, and Checkpoint await: answers at a name's first
  arrival, so a test waits for a later, held occurrence through the process's #checkpoint wait
  (isProcessNamed:waitingOn:) or through a name only that attempt reaches.
- The processes a test holds or cancels are tasks named after their role, whose bodies are
  class-side methods, so that no block sent to a boundary operation captures the test case.

Waits are polling loops that yield, which both executors serve."
Class {
	#name : #ConformanceTransactionCase,
	#superclass : #TestCase,
	#category : 'Conformance-Transactions'
}

{ #category : #logs }
ConformanceTransactionCase class >> logEntry: anObject in: aLog [
	"Append anObject — a Symbol, a String, an Integer, a Boolean or another value — to aLog,
	whose cell 1 counts the entries that follow it. Outside attempts only. Class-side, so that a
	task calls it without capturing the test case."
	| count |
	count := (aLog at: 1) + 1.
	aLog at: count + 1 put: anObject.
	aLog at: 1 put: count
]

{ #category : #notes }
ConformanceTransactionCase class >> note: aStringOrSymbol [
	"Arrive at the checkpoint named aStringOrSymbol: a mark that survives a rollback (ADR-019
	Q.5). Unconstrained unless a script declares the name."
	Checkpoint reach: aStringOrSymbol asSymbol
]

{ #category : #notes }
ConformanceTransactionCase class >> hashesOf: aCollection [
	"The identity hashes of aCollection's elements as one String, each preceded by a space."
	^ aCollection inject: '' into: [ :text :each | text , ' ' , each identityHash printString ]
]

{ #category : #faults }
ConformanceTransactionCase class >> faultOf: aBlock [
	"Evaluate aBlock and answer #ok, or the class name of the Error it signalled as a Symbol
	(#TransactionEffectError, #BoundaryViolation, ...): how a test records a refusal inside an
	attempt, which handles it in scope, without the exception crossing the boundary."
	^ [ aBlock value. #ok ]
		on: Error
		do: [ :e | e return: e class name asSymbol ]
]

{ #category : #waiting }
ConformanceTransactionCase class >> spinUntilCancelled [
	"Never return: yield until a cancellation request is delivered at one of the yields (§8.2)."
	[ true ] whileTrue: [ Processor yield ]
]

{ #category : #waiting }
ConformanceTransactionCase class >> waitForFlag: aFlag [
	"Yield until cell 1 of aFlag is not 0. Each yield is a cancellation point (§8.2)."
	[ (aFlag at: 1) = 0 ] whileTrue: [ Processor yield ]
]

{ #category : #logs }
ConformanceTransactionCase >> newLog [
	"A log for logEntry:in:: cell 1 counts the entries that follow it."
	^ SharedStorage size: 64 initial: 0
]

{ #category : #logs }
ConformanceTransactionCase >> newFlag [
	"A flag cell: 0 until a test sets it."
	^ SharedStorage size: 1 initial: 0
]

{ #category : #logs }
ConformanceTransactionCase >> entriesOf: aLog [
	"The logged entries, oldest first, as an Array."
	| count |
	count := aLog at: 1.
	^ ((2 to: count + 1) collect: [ :i | aLog at: i ]) asArray
]

{ #category : #notes }
ConformanceTransactionCase >> trace [
	"The checkpoint names passed since the test began or its script was installed, in pass
	order: runtime-internal checkpoints and notes alike."
	^ RuntimeDiagnostics checkpointTrace
]

{ #category : #notes }
ConformanceTransactionCase >> arrivalsAt: aSymbol [
	"How many times the checkpoint aSymbol was passed, by any process."
	^ self trace count: [ :each | each == aSymbol ]
]

{ #category : #notes }
ConformanceTransactionCase >> notesBeginningWith: aString [
	"The passed checkpoint names that begin with aString, in pass order, as an Array."
	^ (self trace select: [ :each | each beginsWith: aString ]) asArray
]

{ #category : #notes }
ConformanceTransactionCase >> markTraceStart [
	"Pass a checkpoint named fresh for this run — an object ID in the name, never reused (§2.1),
	where an identity hash may repeat — and answer its name, from which traceSince: reads: a
	composition that runs tests one after another in one image (TestRunner, as WS-P5.1's) clears
	no trace between them, as manytalk test does before every test, so a count over the whole
	trace counts an earlier run's passes too (slice WS-K12's finding 2; slice WS-D9.2)."
	| marker |
	marker := ('traceStart' , (Array new: 1) objectId printString) asSymbol.
	Checkpoint reach: marker.
	^ marker
]

{ #category : #notes }
ConformanceTransactionCase >> traceSince: aMarker [
	"The checkpoint names passed after aMarker, a name markTraceStart answered, in pass order."
	| trace start |
	trace := self trace.
	start := trace indexOf: aMarker.
	self assert: start > 0 description: 'the trace kept no pass of ' , aMarker printString.
	^ (trace copyFrom: start + 1 to: trace size) asArray
]

{ #category : #notes }
ConformanceTransactionCase >> arrivalsAt: aSymbol since: aMarker [
	"How many times the checkpoint aSymbol was passed after aMarker, by any process."
	^ (self traceSince: aMarker) count: [ :each | each == aSymbol ]
]

{ #category : #notes }
ConformanceTransactionCase >> notesBeginningWith: aString since: aMarker [
	"The checkpoint names passed after aMarker that begin with aString, in pass order."
	^ ((self traceSince: aMarker) select: [ :each | each beginsWith: aString ]) asArray
]

{ #category : #fixtures }
ConformanceTransactionCase >> pair [
	^ ConformanceTransactionalPair left: #entry right: #entry
]

{ #category : #fixtures }
ConformanceTransactionCase >> run: aBlock in: aSymbol [
	"Evaluate aBlock in a transaction, or in a closed child of one, which a transfer out of aBlock leaves
	too."
	^ aSymbol == #child
		ifTrue: [ Transaction atomic: [ Transaction atomicNested: aBlock ] ]
		ifFalse: [ Transaction atomic: aBlock ]
]

{ #category : #fixtures }
ConformanceTransactionCase >> forward: anException with: aSymbol [
	"Hand anException, which a running handler handles, on with pass or outer, or signal it again."
	aSymbol == #pass ifTrue: [ ^ anException pass ].
	aSymbol == #outer ifTrue: [ ^ anException outer ].
	^ anException signal
]

{ #category : #faults }
ConformanceTransactionCase >> refusalOf: aBlock [
	"The class name of the error aBlock signals, and whether anything had unwound when it did: the
	ensure: block below the send would have run."
	| var unwound |
	unwound := false.
	^ [ [ aBlock value. #performed ] ensure: [ unwound := true ] ]
		on: Error
		do: [ :e | e return: { e class name asSymbol. unwound } ]
]

{ #category : #waiting }
ConformanceTransactionCase >> waitForArrivals: anInteger at: aSymbol [
	"Yield until aSymbol has been passed anInteger times."
	self waitUntil: [ (self arrivalsAt: aSymbol) >= anInteger ]
]

{ #category : #waiting }
ConformanceTransactionCase >> waitUntil: aBlock [
	"Yield until aBlock answers true; other processes make progress meanwhile."
	1 to: 2000000 do: [ :i |
		aBlock value ifTrue: [ ^ self ].
		Processor yield ].
	self fail: 'the awaited condition never held'
]

{ #category : #diagnostics }
ConformanceTransactionCase >> isProcessNamed: aString waitingOn: aKind [
	"Whether a live process named aString is parked on a wait of aKind (#checkpoint, #access,
	#future, ...; RuntimeDiagnostics processes rows { pid. name. band. state. waitKind. steps.
	pool })."
	^ RuntimeDiagnostics processes anySatisfy: [ :row |
		(row at: 2) = aString and: [ (row at: 4) == #waiting and: [ (row at: 5) == aKind ] ] ]
]
