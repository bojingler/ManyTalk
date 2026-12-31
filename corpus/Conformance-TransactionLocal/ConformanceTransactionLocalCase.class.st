"The common harness of the stage-6 conformance tests of transaction-local grants (ADR-020 I, R.5;
docs/maintain/conformance.md 'Stage 6 plan'); it declares no test of its own. Its patterns:

- The test process is the transaction's parent and the lent storage's manager, named for its
  role: only the manager of a SharedStorage or the managing principal of a shared region lends it
  (§4.15.2; ADR-018 B.5, ADR-019 J.6), and the grants of a plan admitted inside a transaction are
  transaction-local (ADR-020 H.2). Plans and footprints are made before the transaction (§4.16.5:
  'plan descriptions must already be available').
- External executions are tasks named for their roles. The ordinary writer
  (write:into:tag:log:) arrives at #writerBegins<tag>, which a script holds until the grant is
  live, writes with at:put: — the plain form, which a transaction-local grant suspends
  transparently (§4.14.2, §4.16.6) —, notes #writerWrote<tag> and logs the fault it met (#ok for
  none) outside any transaction. A driver does what must happen while the test process is inside
  its transaction: writing the trigger (writeTrigger:after:tag:), cancelling the writer through a
  CancellationCapability handed to it (cancel:whenWaiting:tag:).
- A member waits inside its attempt for the writer's park (awaitAccessWaitOf:orNote:): it polls
  RuntimeDiagnostics processes for the wait kind #access (ADR-019 I.4) and yields, both of which an
  attempt runs and neither of which is rolled back; a retried member, whose writer has finished,
  stops waiting at the writer's note.
- Orders are read from the trace (indexOf:occurrence:, lastIndexOf:before:): the owner's
  #childEstablished and the grants' #leaseReturned — passed by the owner as it returns them
  (ADR-020 I.6) — before the writer's performing pass of #awaitBeforeAccess, its last pass
  before its note: a plain at:put: that a transaction-local grant suspends waits transparently in
  the storage's queue, with the waiting forms' checkpoints — #awaitParked as it parks,
  #awaitBeforeAccess once it has revalidated, right before its write (ADR-019 F.3, I.2, P; it
  does not pass #sharedWriteBeforeAcceptance then, WS-A9.2's notes) —; the retried operation's
  #collectionAdmitted after that performing pass.
- The trigger, which dooms the family while it lives (R.5): the parent reads it before the
  operation; a script holds the member after a read while the driver writes it; released, the
  member reads it, its version above the member's read version, so the extension finds the
  parent's retained read stale and the transaction retries from its outermost attempt (C.4, E.3).

Waits are polling loops that yield, which both executors serve."
Class {
	#name : #ConformanceTransactionLocalCase,
	#superclass : #TestCase,
	#category : 'Conformance-TransactionLocal'
}

{ #category : #logs }
ConformanceTransactionLocalCase class >> logEntry: anObject in: aLog [
	"Append anObject to aLog, whose cell 1 counts the entries that follow it. Outside attempts
	only; class-side, so that a task calls it without capturing the test case."
	| count |
	count := (aLog at: 1) + 1.
	aLog at: count + 1 put: anObject.
	aLog at: 1 put: count
]

{ #category : #notes }
ConformanceTransactionLocalCase class >> note: aStringOrSymbol [
	"Arrive at the checkpoint named aStringOrSymbol: a mark that survives every rollback."
	Checkpoint reach: aStringOrSymbol asSymbol
]

{ #category : #roles }
ConformanceTransactionLocalCase class >> named: aString [
	"Name the active process aString, the role a script binds its checkpoints to."
	Processor activeProcess name: aString
]

{ #category : #faults }
ConformanceTransactionLocalCase class >> faultOf: aBlock [
	"Evaluate aBlock and answer #ok, or the class name of the authority, boundary or transaction
	error it signalled as a Symbol (#OwnershipError, #AccessSuspended — the OwnershipError of
	authority an ordinary grant suspends —, #BorrowConflict, #InvalidFootprint,
	#TransactionEffectError, ...). A cancellation is no error: it ends the caller."
	^ [ aBlock value. #ok ]
		on: OwnershipError, BoundaryViolation, BorrowConflict, InvalidFootprint, TransactionEffectError, ResourceExhausted
		do: [ :e | e return: e class name asSymbol ]
]

{ #category : #diagnostics }
ConformanceTransactionLocalCase class >> isProcessNamed: aString waitingOn: aKind [
	"Whether a live process named aString is parked on a wait of aKind (RuntimeDiagnostics
	processes rows { pid. name. band. state. waitKind. steps. pool. inTransaction }); nil as aKind
	accepts any wait."
	^ RuntimeDiagnostics processes anySatisfy: [ :row |
		(row at: 2) = aString and: [ (row at: 4) == #waiting and: [ aKind isNil or: [ (row at: 5) == aKind ] ] ] ]
]

{ #category : #diagnostics }
ConformanceTransactionLocalCase class >> pidOfProcessNamed: aString [
	"The pid of the running process named aString — the caller, for its own name —, or nil."
	| row |
	row := RuntimeDiagnostics processes
		detect: [ :each | (each at: 2) = aString and: [ (each at: 4) == #running ] ]
		ifNone: [ nil ].
	^ row isNil ifTrue: [ nil ] ifFalse: [ row at: 1 ]
]

{ #category : #waiting }
ConformanceTransactionLocalCase class >> awaitAccessWaitOf: aRole orNote: aSymbol [
	"Yield until a process named aRole is parked on a waiting access (#access) or the checkpoint
	aSymbol has been passed; answer whether the wait was seen. Runs inside an attempt: diagnostics
	and yields are never rolled back."
	[ (self isProcessNamed: aRole waitingOn: #access) ifTrue: [ ^ true ].
	  RuntimeDiagnostics checkpointTrace includes: aSymbol ] whileFalse: [ Processor yield ].
	^ false
]

{ #category : #waiting }
ConformanceTransactionLocalCase class >> awaitWaitOf: aRole except: aKind [
	"Yield until a process named aRole is parked on a wait of another kind than aKind — an
	operation's wait, not a script's hold (#checkpoint) —; answer that wait's kind."
	| var kind |
	kind := nil.
	[ kind isNil ] whileTrue: [
		RuntimeDiagnostics processes do: [ :row |
			((row at: 2) = aRole and: [ (row at: 4) == #waiting and: [ (row at: 5) ~~ aKind ] ])
				ifTrue: [ kind := row at: 5 ] ].
		kind isNil ifTrue: [ Processor yield ] ].
	^ kind
]

{ #category : #waiting }
ConformanceTransactionLocalCase class >> awaitNote: aSymbol [
	"Yield until the checkpoint aSymbol has been passed."
	[ RuntimeDiagnostics checkpointTrace includes: aSymbol ] whileFalse: [ Processor yield ]
]

{ #category : #waiting }
ConformanceTransactionLocalCase class >> awaitNote: aSymbol orNote: anotherSymbol [
	"Yield until the checkpoint aSymbol or anotherSymbol has been passed; answer which."
	[ | trace |
	  trace := RuntimeDiagnostics checkpointTrace.
	  (trace includes: aSymbol) ifTrue: [ ^ aSymbol ].
	  trace includes: anotherSymbol ] whileFalse: [ Processor yield ].
	^ anotherSymbol
]

{ #category : #tasks }
ConformanceTransactionLocalCase class >> write: aValue into: aReference tag: aString log: aLog [
	"The ordinary writer, role 'writer<aString>': arrive at #writerBegins<aString>, write aValue
	into cell 1 of aReference with at:put:, note #writerWrote<aString>, log the fault met (#ok for
	none) and answer it. A cancellation accepted while the write waits ends the task without a note
	or a log entry."
	| fault |
	self named: 'writer' , aString.
	Checkpoint reach: ('writerBegins' , aString) asSymbol.
	fault := self faultOf: [ aReference at: 1 put: aValue ].
	self note: 'writerWrote' , aString.
	self logEntry: fault in: aLog.
	^ fault
]

{ #category : #tasks }
ConformanceTransactionLocalCase class >> writeTrigger: aTrigger after: aSymbol tag: aString [
	"The driver of R.5's trigger: wait until aSymbol has been arrived at — the member held after its
	read —, write the trigger and arrive at #triggerWritten<aString>, which releases the member."
	Checkpoint await: aSymbol.
	aTrigger at: 1 put: (aTrigger at: 1) + 1.
	Checkpoint reach: ('triggerWritten' , aString) asSymbol.
	^ #written
]

{ #category : #tasks }
ConformanceTransactionLocalCase class >> cancel: aCapability whenWaiting: aRole tag: aString [
	"The canceller: once the process named aRole is parked on its access, request its cancellation
	through aCapability and note #writerCancelled<aString>. Should the writer write instead — its
	note #writerWrote<aString> passed —, it gives up without cancelling, so that a failing test
	leaves no canceller behind."
	(self awaitAccessWaitOf: aRole orNote: ('writerWrote' , aString) asSymbol) ifFalse: [ ^ #gaveUp ].
	aCapability cancel.
	self note: 'writerCancelled' , aString.
	^ #cancelled
]

{ #category : #callbacks }
ConformanceTransactionLocalCase class >> member: aRole reading: aReference trigger: aTriggerOrNil tag: aString [
	"A member holding a transaction-local grant over aReference's storage: name the process aRole,
	note #memberHolds<aString>, wait until the writer — role 'writer<aString>' — is parked on its
	access or has written, note what it saw, read cell 1 and note it; with a trigger, arrive at
	#memberRead<aString>, where a script may hold it, and read the trigger. Answer the value read."
	| parked value |
	self named: aRole.
	self note: 'memberHolds' , aString.
	parked := self awaitAccessWaitOf: 'writer' , aString orNote: ('writerWrote' , aString) asSymbol.
	self note: 'writerParked' , aString , ' ' , parked printString.
	value := aReference at: 1.
	self note: 'memberSaw' , aString , ' ' , value printString.
	aTriggerOrNil isNil ifFalse: [
		Checkpoint reach: ('memberRead' , aString) asSymbol.
		aTriggerOrNil at: 1 ].
	^ value
]

{ #category : #logs }
ConformanceTransactionLocalCase >> newLog [
	"A log for logEntry:in:: cell 1 counts the entries that follow it."
	^ SharedStorage size: 64 initial: 0
]

{ #category : #logs }
ConformanceTransactionLocalCase >> newCell: anObject [
	"A shared cell holding anObject."
	^ SharedStorage size: 1 initial: anObject
]

{ #category : #logs }
ConformanceTransactionLocalCase >> entriesOf: aLog [
	"The logged entries, oldest first, as an Array."
	| count |
	count := aLog at: 1.
	^ ((2 to: count + 1) collect: [ :i | aLog at: i ]) asArray
]

{ #category : #notes }
ConformanceTransactionLocalCase >> trace [
	"The checkpoint names passed since the test began or its script was installed, in pass order."
	^ RuntimeDiagnostics checkpointTrace
]

{ #category : #notes }
ConformanceTransactionLocalCase >> arrivalsAt: aSymbol [
	"How many times the checkpoint aSymbol was passed, by any process."
	^ self trace count: [ :each | each == aSymbol ]
]

{ #category : #notes }
ConformanceTransactionLocalCase >> notesBeginningWith: aString [
	"The passed checkpoint names that begin with aString, in pass order, as an Array."
	^ (self trace select: [ :each | each beginsWith: aString ]) asArray
]

{ #category : #notes }
ConformanceTransactionLocalCase >> indexOf: aSymbol occurrence: anInteger [
	"The position in the trace of the anInteger-th pass of aSymbol, or 0."
	| var seen |
	seen := 0.
	self trace doWithIndex: [ :each :index |
		each == aSymbol ifTrue: [
			seen := seen + 1.
			seen = anInteger ifTrue: [ ^ index ] ] ].
	^ 0
]

{ #category : #notes }
ConformanceTransactionLocalCase >> lastIndexOf: aSymbol before: anIndex [
	"The position in the trace of the last pass of aSymbol before position anIndex, or 0."
	| var last |
	last := 0.
	self trace doWithIndex: [ :each :index |
		(index < anIndex and: [ each == aSymbol ]) ifTrue: [ last := index ] ].
	^ last
]

{ #category : #notes }
ConformanceTransactionLocalCase >> assertPassOf: firstSymbol occurrence: first before: thenSymbol occurrence: then [
	"Fail unless both passes happened and the first one came first."
	| a b |
	a := self indexOf: firstSymbol occurrence: first.
	b := self indexOf: thenSymbol occurrence: then.
	self
		assert: (a > 0 and: [ b > 0 and: [ a < b ] ])
		description: firstSymbol printString , ' (' , first printString , ') before ' , thenSymbol printString , ' (' , then printString , ')'
]

{ #category : #waiting }
ConformanceTransactionLocalCase >> waitUntil: aBlock [
	"Yield until aBlock answers true; other processes make progress meanwhile."
	1 to: 2000000 do: [ :i |
		aBlock value ifTrue: [ ^ self ].
		Processor yield ].
	self fail: 'the awaited condition never held'
]
