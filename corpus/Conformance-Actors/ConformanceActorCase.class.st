"The common harness of the Conformance-Actors tests (ADR-017 L; docs/maintain/conformance.md 'Stage 3
plan'); it declares no test of its own. Behaviours are ConformanceActorProbe actors (or the
correlation fixtures) logging into SharedStorage cells, the observation channel of the harness:
a test reads the order of turns from the log, the lifecycle and the queues from
RuntimeDiagnostics actors, the waits from RuntimeDiagnostics processes and waitChains (§31.1).

Every actor a test spawns has a name of its own (the row it serves and a role), because a turn's
process carries its actor's name — the role a ScheduleScript binds the runtime-internal
checkpoints #actorTurnStarted and #actorTurnEnded to — and because RuntimeDiagnostics actors
lists every actor whose record exists, in spawn order, terminated ones included until their
records are reclaimed (ADR-017 A4.5, M4 slice 0): a test finds its own actor's record as the
newest one with that name and the identity hash of its reference. A test
that installs a script waits for the init turns of the actors the script names first (settle:),
so that no init turn arrives at a checkpoint the script declares. Waits are polling loops that
yield (waitUntil:), which both executors serve: the reference executor runs the other processes
at each yield, the parallel one on its other workers (ADR-011 A.1, A.2). A test that finds the
ledger as it was reads its baseline once the session-wide counts hold still
(quiescentLedgerCounts, slice WS-K58): the children earlier tests left behind — every accepted
message holds one until it settles — settle while a later test runs."
Class {
	#name : #ConformanceActorCase,
	#superclass : #TestCase,
	#category : 'Conformance-Actors'
}

{ #category : #logs }
ConformanceActorCase >> newLog [
	"A log for ConformanceActorProbe: cell 1 counts the entries that follow it."
	^ SharedStorage size: 64 initial: 0
]

{ #category : #logs }
ConformanceActorCase >> newFlag [
	"A flag cell: 0 until a test sets it."
	^ SharedStorage size: 1 initial: 0
]

{ #category : #logs }
ConformanceActorCase >> entriesOf: aLog [
	"The logged entries, oldest first, as an Array."
	| count |
	count := aLog at: 1.
	^ ((2 to: count + 1) collect: [ :i | aLog at: i ]) asArray
]

{ #category : #spawning }
ConformanceActorCase >> spawn: aName log: aLog [
	"A ConformanceActorProbe actor named aName, unbounded, without a reporter; its reference."
	^ (self spawn: aName log: aLog capacity: nil admission: nil reporter: nil) reference
]

{ #category : #spawning }
ConformanceActorCase >> spawn: aName log: aLog reporter: aReporter [
	"A probe actor whose one-way failures are reported to aReporter (§15.4); its reference."
	^ (self spawn: aName log: aLog capacity: nil admission: nil reporter: aReporter) reference
]

{ #category : #spawning }
ConformanceActorCase >> spawn: aName log: aLog capacity: aCapacity admission: anAdmission reporter: aReporter [
	"A probe actor with a mailbox of aCapacity (nil: unbounded) and anAdmission (#reject or
	#wait; Companion §3.1–3.2); answers its owner-bound ActorControl."
	^ Actor
		spawn: ConformanceActorProbe
		with: (ActorSpec build: [ :spec |
			spec name: aName; arguments: aLog; capacity: aCapacity; admission: anAdmission; reporter: aReporter ])
]

{ #category : #waiting }
ConformanceActorCase >> settle: anActorReference [
	"Two request round trips: after the first, every message sent to the actor before it — the
	init message included — has ended its turn; after the second, so has every message those
	turns sent to the actor."
	(anActorReference request: #yourself) value.
	(anActorReference request: #yourself) value
]

{ #category : #waiting }
ConformanceActorCase >> waitUntil: aBlock [
	"Yield until aBlock answers true; other processes make progress meanwhile."
	1 to: 2000000 do: [ :i |
		aBlock value ifTrue: [ ^ self ].
		Processor yield ].
	self fail: 'the awaited condition never held'
]

{ #category : #waiting }
ConformanceActorCase >> yieldAWhile [
	"Give every other process a chance to run: whatever could start a turn too early would."
	1 to: 200 do: [ :i | Processor yield ]
]

{ #category : #diagnostics }
ConformanceActorCase >> rowOfProcessNamed: aString [
	"The RuntimeDiagnostics processes record { pid. name. band. state. waitKind. steps. pool } of
	the newest live process named aString, or nil."
	| rows |
	rows := RuntimeDiagnostics processes select: [ :row | (row at: 2) = aString and: [ (row at: 4) ~~ #terminal ] ].
	rows isEmpty ifTrue: [ ^ nil ].
	^ rows inject: rows first into: [ :newest :row | (row at: 1) > (newest at: 1) ifTrue: [ row ] ifFalse: [ newest ] ]
]

{ #category : #diagnostics }
ConformanceActorCase >> isProcessNamed: aString waitingOn: aKind [
	"Whether the process named aString — a turn carries its actor's name or the role it gave
	itself — is parked on a wait of aKind (#future, #mailbox, #checkpoint, ...)."
	| row |
	row := self rowOfProcessNamed: aString.
	^ row notNil and: [ (row at: 4) == #waiting and: [ (row at: 5) == aKind ] ]
]

{ #category : #diagnostics }
ConformanceActorCase >> pidOf: aString [
	"The pid of the live process named aString, which waits until the test goes on. The look is
	repeated until it finds the process: a parked process may be woken for nothing (ADR-011 B.2),
	and until it has parked again its row carries no name."
	| var row |
	self waitUntil: [ (row := self rowOfProcessNamed: aString) notNil ].
	^ row at: 1
]

{ #category : #diagnostics }
ConformanceActorCase >> rowOf: anActorReference [
	"The RuntimeDiagnostics actors record { name. state. activeTurn. queued. capacity.
	pendingSenders. turns. failures. referenceHash } of anActorReference (§31.1; ADR-017 F.1):
	the newest record with its name and the identity hash of the reference."
	| hash rows |
	hash := anActorReference identityHash.
	rows := RuntimeDiagnostics actors select: [ :row | (row at: 9) = hash and: [ (row at: 1) = anActorReference name ] ].
	^ rows last
]

{ #category : #diagnostics }
ConformanceActorCase >> assertActor: anActorReference active: aPid queued: aCount [
	"The actor's record names aPid as its active turn and counts aCount queued messages."
	| row |
	row := self rowOf: anActorReference.
	self assert: aPid equals: (row at: 3).
	self assert: aCount equals: (row at: 4)
]

{ #category : #diagnostics }
ConformanceActorCase >> chainWithPid: aPid [
	"The RuntimeDiagnostics waitChains chain { edges. cycle } with an edge of the process aPid,
	or nil (§31.1; ADR-017 F.2)."
	^ RuntimeDiagnostics waitChains
		detect: [ :chain | (chain at: 1) anySatisfy: [ :edge | (edge at: 1) = aPid ] ]
		ifNone: [ nil ]
]

{ #category : #diagnostics }
ConformanceActorCase >> chainWithPid: aPid size: anInteger [
	"The wait chain with an edge of the process aPid, from the first look that shows it with
	anInteger edges: a process of the chain woken for nothing (ADR-011 B.2) has no edge until it
	has parked again."
	| var chain |
	self waitUntil: [
		chain := self chainWithPid: aPid.
		chain notNil and: [ (chain at: 1) size = anInteger ] ].
	^ chain
]

{ #category : #diagnostics }
ConformanceActorCase >> edgeOf: aPid in: aChain [
	"The edge { pid. actor. waitKind. request. target. targetPid. known } of aChain whose
	waiting process is aPid."
	^ (aChain at: 1) detect: [ :edge | (edge at: 1) = aPid ]
]

{ #category : #diagnostics }
ConformanceActorCase >> waitForPendingSenders: anInteger of: anActorReference [
	"Yield until anInteger senders wait for capacity of anActorReference's mailbox; a sender woken
	for nothing (ADR-011 B.2) is not counted until it has parked again."
	self waitUntil: [ ((self rowOf: anActorReference) at: 6) = anInteger ]
]

{ #category : #diagnostics }
ConformanceActorCase >> childCount [
	"Live child records of the admission ledger (RuntimeDiagnostics ledgerCounts at: 1): every
	accepted message holds one until it settles."
	^ RuntimeDiagnostics ledgerCounts at: 1
]

{ #category : #diagnostics }
ConformanceActorCase >> quiescentLedgerCounts [
	"RuntimeDiagnostics ledgerCounts (§31) once they have held still across 1000 yields in a row
	(slice WS-K58). The counts are session-wide: every accepted actor message holds a child
	record until it settles, and every future and task until it does, so the children an earlier
	test leaves behind settle while a later test runs — the announcements SystemChangeNotifier
	has still to deliver after a test that installs and removes many methods among them. A
	baseline read once the ledger holds still leaves out what earlier tests left running. The
	wait is a polling loop that yields, like waitUntil:, which both executors serve: the
	reference executor runs the other processes at each yield, the parallel one on its other
	workers as well. A ledger that has not held still within 200000 yields fails the test, saying
	so, rather than answering a baseline that is still moving (slice WS-K58b)."
	| var counts var still |
	counts := RuntimeDiagnostics ledgerCounts.
	still := 0.
	1 to: 200000 do: [ :i |
		| now |
		Processor yield.
		now := RuntimeDiagnostics ledgerCounts.
		now = counts
			ifTrue: [
				still := still + 1.
				still = 1000 ifTrue: [ ^ now ] ]
			ifFalse: [
				counts := now.
				still := 0 ] ].
	^ self fail: 'the ledger counts did not hold still for 1000 yields within 200000: '
		, counts printString
]

{ #category : #support }
ConformanceActorCase class >> argumentFor: aBlock [
	"A transfer argument for a new unit: aBlock allocates in its region and answers the root."
	| region root |
	region := OwnedRegion create.
	root := region allocateDuring: aBlock.
	^ TransferArgument root: root unit: (TransferUnit define: region)
]

{ #category : #transfer }
ConformanceActorCase >> newEnvelope: aSymbol [
	"A transfer argument for a sealed unit of the current process whose root holds aSymbol (§15.11.2)."
	^ ConformanceActorCase argumentFor: [ Array with: aSymbol ]
]
