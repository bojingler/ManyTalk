"The common harness of the stage-6 conformance tests of closed child transactions (ADR-020 R.5;
docs/maintain/conformance.md 'Stage 6 plan'); it declares no test of its own. It keeps the habits of the
stage-5 harness (ConformanceTransactionCase) — SharedStorage logs written outside attempts, notes
that survive every rollback, one test method per scripted order, processes that name themselves
for their roles, class-side bodies so that no block sent to a boundary operation captures the
test case — and adds R.5's patterns for families:

- Naming members for their roles. A callback names its process first (named:, 'C0', 'C1', ...
  by logical position, 0-based as §20.11 and ADR-020 number them), so that a script binds the
  checkpoints it reaches by role. A re-executed member names itself again — the name is
  transactional process state, restored from its entry checkpoint (ADR-020 K.2) — and arrives
  again at every checkpoint, and a retried parent's members are new processes with the same
  roles, so a script binds an occurrence (checkpoint:for:occurrence:, ADR-018 I); a plain role
  binding would fail the run at the second process of the role. #callbackStarted comes before
  the callback's first statement, before a member could name itself: a script binds it by
  occurrence alone, if at all.
- Running members ahead (M6b, ADR-020 J.2, K.2): a script holds C0 at a checkpoint it reaches
  after its naming until the later members have arrived where the order needs them — at
  #childCompleted, or at a note they pass before a hold of their own —, so that they have started
  as candidates; a row whose order needs n members ahead skips under a smaller window
  (skipUnlessAhead:; a window of 0 is M6a's serial readiness).
- Holding a member at a checkpoint it reaches after its naming or after a read. The transaction
  runs in a task named after its role, so that the test process stays free: it waits for the
  held arrival (Checkpoint await:, which answers at the arrival), writes, and releases the member
  by arriving at the checkpoint the script orders before the hold.
- Forcing a re-execution: a script holds a member after its read while the test writes the
  location it read, so that its establishment finds the read stale; the member is discarded and
  re-executed with the same Process (ADR-020 D.2 item 1, E.1), the owner arriving at
  #childInvalidated.
- The trigger, which dooms a family while it lives (R.5): the parent reads a trigger cell before
  the operation, a script holds a member after a read while the test writes the trigger, and the
  released member reads the trigger, whose version exceeds its read version, so that its
  extension finds the parent's retained read stale and dooms the transaction, which retries from
  its outermost attempt (C.4, E.3; #familyDoomed). An established member's stale read alone dooms
  nothing before the outer commit, since an establishment revalidates the retained reads only
  when the member's read version exceeds the family's (D.1, step 1).
- A whole retry at the commit: the parent writes a shared cell — a read-only commit is not
  validated (ADR-019 D.5) — and a script holds it at #atomicBeforeCommit while the test writes a
  location one of the family's retained reads covers; the commit's joint validation fails
  (§16.7.13) and the transaction retries.
- Reading a re-executed member's notes by occurrence: notesBeginningWith: answers every
  execution's notes in pass order, so the first execution's note is the first, and
  indexOf:occurrence: places an arrival in the trace.
- Counting establishments through the owner's #childEstablished, re-executions through
  #childInvalidated and dooms through #familyDoomed (ADR-020 P).

Notes are checkpoint arrivals (note:): recorded at once, never rolled back (ADR-019 B.8, P), so a
test reads what a discarded member or attempt saw. Waits are polling loops that yield, which
both executors serve; a member may poll RuntimeDiagnostics, whose snapshots are diagnostics that
an attempt runs and never rolls back."
Class {
	#name : #ConformanceClosedChildCase,
	#superclass : #TestCase,
	#category : 'Conformance-ClosedChildren'
}

{ #category : #logs }
ConformanceClosedChildCase class >> logEntry: anObject in: aLog [
	"Append anObject — a Symbol, a String, an Integer, a Boolean or another value — to aLog, whose
	cell 1 counts the entries that follow it. Outside attempts only: inside one the append is
	tentative. Class-side, so that a task calls it without capturing the test case."
	| count |
	count := (aLog at: 1) + 1.
	aLog at: count + 1 put: anObject.
	aLog at: 1 put: count
]

{ #category : #notes }
ConformanceClosedChildCase class >> note: aStringOrSymbol [
	"Arrive at the checkpoint named aStringOrSymbol: a mark that survives every rollback, a
	member's discard and a doom included. Unconstrained unless a script declares the name."
	Checkpoint reach: aStringOrSymbol asSymbol
]

{ #category : #roles }
ConformanceClosedChildCase class >> named: aString [
	"Name the active process aString, the role a script binds its checkpoints to."
	Processor activeProcess name: aString
]

{ #category : #roles }
ConformanceClosedChildCase class >> memberAt: anInteger [
	"Name a member for its logical position anInteger (0-based): 'C0', 'C1', ..."
	self named: 'C' , anInteger printString
]

{ #category : #faults }
ConformanceClosedChildCase class >> faultOf: aBlock [
	"Evaluate aBlock and answer #ok, or the class name of the Error it signalled as a Symbol."
	^ [ aBlock value. #ok ]
		on: Error
		do: [ :e | e return: e class name asSymbol ]
]

{ #category : #diagnostics }
ConformanceClosedChildCase class >> pidOfProcessNamed: aString [
	"The pid of the running process named aString — the caller, when it asks for its own name —
	from RuntimeDiagnostics processes, diagnostics that an attempt may read; nil when none runs
	under that name. A process that ended under the same name is not taken for it."
	| row |
	row := RuntimeDiagnostics processes
		detect: [ :each | (each at: 2) = aString and: [ (each at: 4) == #running ] ]
		ifNone: [ nil ].
	^ row isNil ifTrue: [ nil ] ifFalse: [ row at: 1 ]
]

{ #category : #waiting }
ConformanceClosedChildCase class >> spinUntilCancelled [
	"Never return: yield until a cancellation is delivered at one of the yields (§8.2)."
	[ true ] whileTrue: [ Processor yield ]
]

{ #category : #logs }
ConformanceClosedChildCase >> newLog [
	"A log for logEntry:in:: cell 1 counts the entries that follow it."
	^ SharedStorage size: 64 initial: 0
]

{ #category : #logs }
ConformanceClosedChildCase >> newCell: anObject [
	"A shared cell holding anObject."
	^ SharedStorage size: 1 initial: anObject
]

{ #category : #logs }
ConformanceClosedChildCase >> entriesOf: aLog [
	"The logged entries, oldest first, as an Array."
	| count |
	count := aLog at: 1.
	^ ((2 to: count + 1) collect: [ :i | aLog at: i ]) asArray
]

{ #category : #notes }
ConformanceClosedChildCase >> trace [
	"The checkpoint names passed since the test began or its script was installed, in pass
	order: runtime-internal checkpoints and notes alike."
	^ RuntimeDiagnostics checkpointTrace
]

{ #category : #notes }
ConformanceClosedChildCase >> arrivalsAt: aSymbol [
	"How many times the checkpoint aSymbol was passed, by any process."
	^ self trace count: [ :each | each == aSymbol ]
]

{ #category : #notes }
ConformanceClosedChildCase >> notesBeginningWith: aString [
	"The passed checkpoint names that begin with aString, in pass order, as an Array: a re-executed
	member's or a retried attempt's notes by occurrence."
	^ (self trace select: [ :each | each beginsWith: aString ]) asArray
]

{ #category : #notes }
ConformanceClosedChildCase >> indexOf: aSymbol occurrence: anInteger [
	"The position in the trace of the anInteger-th pass of aSymbol, or 0 when it was passed fewer
	times."
	| var seen |
	seen := 0.
	self trace doWithIndex: [ :each :index |
		each == aSymbol ifTrue: [
			seen := seen + 1.
			seen = anInteger ifTrue: [ ^ index ] ] ].
	^ 0
]

{ #category : #notes }
ConformanceClosedChildCase >> assertPassOf: firstSymbol occurrence: first before: thenSymbol occurrence: then [
	"Fail unless both passes happened and the first one came first."
	| a b |
	a := self indexOf: firstSymbol occurrence: first.
	b := self indexOf: thenSymbol occurrence: then.
	self
		assert: (a > 0 and: [ b > 0 and: [ a < b ] ])
		description: firstSymbol printString , ' (' , first printString , ') before ' , thenSymbol printString , ' (' , then printString , ')'
]

{ #category : #windows }
ConformanceClosedChildCase >> skipUnlessAhead: anInteger [
	"Skip the test unless anInteger positions may run ahead of a family's frontier as candidates
	(RuntimeDiagnostics speculationWindow, the session's --speculation-window; ADR-020 J.2): an
	M6b row's order that needs anInteger members executed before their predecessors'
	establishment cannot happen under a smaller window, and a window of 0 runs every member after
	its predecessors (M6a). The default window, 16, runs every row."
	RuntimeDiagnostics speculationWindow < anInteger ifTrue: [
		self skip: 'needs a speculation window of at least ' , anInteger printString , ' (ADR-020 J.2)' ]
]

{ #category : #waiting }
ConformanceClosedChildCase >> waitUntil: aBlock [
	"Yield until aBlock answers true; other processes make progress meanwhile."
	1 to: 2000000 do: [ :i |
		aBlock value ifTrue: [ ^ self ].
		Processor yield ].
	self fail: 'the awaited condition never held'
]

{ #category : #diagnostics }
ConformanceClosedChildCase >> isProcessNamed: aString waitingOn: aKind [
	"Whether a live process named aString is parked on a wait of aKind (#checkpoint, #turn,
	#scope, ...; RuntimeDiagnostics processes rows { pid. name. band. state. waitKind. steps.
	pool. inTransaction })."
	^ RuntimeDiagnostics processes anySatisfy: [ :row |
		(row at: 2) = aString and: [ (row at: 4) == #waiting and: [ (row at: 5) == aKind ] ] ]
]
