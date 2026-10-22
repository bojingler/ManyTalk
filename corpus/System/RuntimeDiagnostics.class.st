"I am the diagnostics namespace of spec §31, not a lifecycle API. Implementation diagnostics
(physical workers, attempts and retries, conflict metadata, queue state, grant tables, admission
ledger occupancy) are exposed here, as class-side messages added by the runtime crates when the
corresponding machinery exists. Everything answered here is an implementation observation
outside the logical lifecycle APIs and outside the Level 0 refinement guarantee (§21.6, §33.1
last distinction): it must not be used to make application decisions that are meant to have
reference semantics. Diagnostic grant observations are distinct from ordinary authority
inspection (§4.16.7). I have no instances.

Stage 2 (ADR-011 A.1, C.4): processes answers one read-only record { pid. name. band. state.
waitKind. steps. pool. inTransaction } per process the scheduler knows — pids, never worker
identities or ledger record indices; state is #runnable, #running, #waiting or #terminal,
waitKind the logical kind of a wait (#future, #checkpoint, #service, #sleep, #access, ...; from
M6 #turn, a closed child waiting for its establishment, ADR-020 A.2, declared by slice M6.0) or
nil, pool the pool the process is eligible for, #default or #secondary (the logical association
of §6.6, not a worker; ADR-011 H.1), and inTransaction whether the process runs a transaction —
inside one of its attempts or at its retry point — as attempts lists it (ADR-019 N, appended in
M5 so that the earlier indices keep their meaning). ledgerCounts answers the footprint
snapshot of the admission ledger as ten Integers { children. childrenCapacity. endpoints.
endpointsCapacity. pendingEndpoints. readyEndpoints. abandonedEndpoints. discardedUnits. regions.
sharedStorages }, comparable before and after an operation (X-27.6.10-01 is one equality).
checkpointTrace answers the checkpoint names passed since the last script install (or clear), in
pass order: the oracle a seed replays. collectGarbage runs a stop-the-world collection led by the
calling worker and answers the collection count (M2 slice 2, ADR-011 A.2). classTableIncludes:
answers whether the runtime's class table holds a class and its metaclass at their indices (the
M2 exit: a class declared at run time enters it as a code modification).

Code modification (ADR-014): codeModificationEpoch answers the code-modification epoch of §28.3,
which advances with every method installation and removal and every Smalltalk at:put:; isSealed:
answers whether the class side of a class, or the global binding a Symbol names, is sealed.

Stage 4 (ADR-018 K): leases answers the live leases by kind and grant class, the range-granted
subdivisions, temporary footprints and lease-tree depths, scopes the live scopes, collections and
reductions by kind and state with their unsettled counts — counts and pids, never contents. Slice
M4.0 registered both primitives failing into their bodies; they answer since WS-A6 and WS-F3, and
the web tools' region and lease inspector shows them (diag.grants).

Stage 5 (ADR-019 N): attempts answers the live transactions of the processes the scheduler holds,
oldest first, at most 1024 of them (attempts: aLimit asks for fewer), one read-only record { pid.
name. retries. state. waitKind. reads. redo. undo } each: retries the attempts the transaction
discarded so far, state #running, #parked, #committing (held before its commit) or #retrying (at
its retry point between two attempts, no log), waitKind the kind of a parked process's wait or
nil, and the sizes of the read set, the redo buffer and the undo log — counts and pids, never
contents, locations or versions. A process another worker runs at that moment (the parallel
executor) is not listed. Built by WS-T1.3; the web tools' provisional-attempts view (WS-E6)
reads it."
Class {
	#name : #RuntimeDiagnostics,
	#superclass : #IdentityObject,
	#category : 'System'
}

{ #category : #'instance creation' }
RuntimeDiagnostics class >> new [
	^ self shouldNotImplement
]

{ #category : #scheduling }
RuntimeDiagnostics class >> processes [
	"An Array of read-only records { pid. name. band. state. waitKind. steps. pool.
	inTransaction }, one per process the scheduler knows (§31; ADR-011 C.4; ADR-019 N)."
	<primitive: #processesSnapshot>
	self primitiveFailed
]

{ #category : #actors }
RuntimeDiagnostics class >> actors [
	"An Array of read-only records { name. state. activeTurn. queued. capacity. pendingSenders.
	turns. failures. referenceHash }, one per actor that exists — accepting, closing, or
	terminated and not yet reclaimed — in spawn order (§31.1; ADR-017 F.1): counts and pids only,
	never actor contents; activeTurn is the active turn's pid or nil, referenceHash the identity
	hash of the actor's reference (no table index is exposed). A terminated actor's record is
	reclaimed once nothing refers to it any more (ADR-017, M4 slice 0): it is then counted by
	actorCounts, not listed, and its reference still answers #terminated."
	<primitive: #actorsSnapshot>
	self primitiveFailed
]

{ #category : #actors }
RuntimeDiagnostics class >> actorCounts [
	"A read-only { existing. reclaimed. capacity }: how many actor records exist now (the records
	actors lists), how many were reclaimed in this session, and how many may exist at once (the
	actor table's capacity, manytalk --ledger-actors; ADR-017 F.1, M4 slice 0). Counts only."
	<primitive: #actorCounts>
	self primitiveFailed
]

{ #category : #actors }
RuntimeDiagnostics class >> waitChains [
	"An Array of the known wait chains, each { edges. cycle } with edges an Array of { pid. actor.
	waitKind. request. target. targetPid. known } (§31.1; ADR-017 F.2): which process — the turn
	of which actor — waits on what, a request's destination actor and whether that request is
	#queued or #active (#pending: a sender waiting for mailbox capacity), the process the wait
	depends on, and whether the chain returns to a process or actor already on it. Edges the
	runtime cannot follow (services, sleeps, checkpoints, leases) are marked known: false and end
	their chain. Diagnostics only: it grants no access to actor contents and resolves nothing."
	<primitive: #waitChainsSnapshot>
	self primitiveFailed
]

{ #category : #ledger }
RuntimeDiagnostics class >> ledgerCounts [
	"The footprint snapshot of the admission ledger: { children. childrenCapacity. endpoints.
	endpointsCapacity. pendingEndpoints. readyEndpoints. abandonedEndpoints. discardedUnits.
	regions. sharedStorages. leases. leasesCapacity. scopes. aggregatesCapacity.
	temporaryFootprints } (harness requirement 10; X-27.6.10-01/02, C-6-004; the last five are
	ADR-018 J's: the live leases and the lease capacity, the live structured operations and the
	aggregate capacity, the temporary footprints)."
	<primitive: #ledgerCounts>
	self primitiveFailed
]

{ #category : #classes }
RuntimeDiagnostics class >> classTableIncludes: aClass [
	"Whether the runtime's class table — the table the test runner and the image tools
	enumerate — holds aClass and its metaclass at their class indices. A class declared at run
	time enters it by a code modification with the world stopped (ADR-015 H7); RuntimeTablesTest
	checks that concurrent definitions keep every entry."
	<primitive: #classTableIncludes>
	self primitiveFailed
]

{ #category : #values }
RuntimeDiagnostics class >> isReferenceFree: anObject [
	"Whether anObject is reference-free (ADR-016 §2): an immediate, nil, or a completed value
	whose representation holds no identity reference at any depth — the mark completion records
	in the header (FORMAT bit 14) and the boundary engine and the failure encoder read, admitting
	such a value in O(1). An implementation observation for tests (§31): equality, hashing and
	the value's protocol never observe the mark, and no application primitive answers it."
	<primitive: #valueIsReferenceFree>
	self primitiveFailed
]

{ #category : #memory }
RuntimeDiagnostics class >> collectGarbage [
	"Runs a stop-the-world collection led by the calling worker and answers the number of
	collections so far (§29; ADR-011 A.2). Every other worker parks at a safepoint while the
	collector moves their processes' objects: the hand-over H2 of ADR-015 that
	HandOverTest checks word by word."
	<primitive: #collectGarbage>
	self primitiveFailed
]

{ #category : #'code modification' }
RuntimeDiagnostics class >> codeModificationEpoch [
	"The code-modification epoch of §28.3 as an Integer: it advances with every method
	installation or removal and every Smalltalk at:put: (ADR-014 §3), so two readings around an
	operation tell whether it was code modification."
	<primitive: #codeModificationState>
	self primitiveFailed
]

{ #category : #'code modification' }
RuntimeDiagnostics class >> isSealed: aClassOrSymbol [
	"Whether the class side of a class (its class variables and class-side instance variables not
	declared var), or the global binding a Symbol names, is sealed (ADR-014): read-only to
	ordinary execution, rebound only by code modification."
	<primitive: #codeModificationState>
	aClassOrSymbol isSymbol ifTrue: [ ^ KeyNotFound signalFor: aClassOrSymbol ].
	^ InvalidArgument signal: 'isSealed: takes a class or the name of a global'
]

{ #category : #scheduling }
RuntimeDiagnostics class >> checkpointTrace [
	"The checkpoint names passed since the last script install (or clear), in pass order."
	^ ScheduleScript checkpointTrace
]

{ #category : #structured }
RuntimeDiagnostics class >> leases [
	"Diagnostics of the live leases (spec §31, §4.16.7; ADR-018 K): an Array of read-only
	records { kind. class. state. holderPid. depth. coverage. transaction }, one per live lease —
	kind #exclusive, #readOnly or #allocation; class #ordinary, or #transactionLocal for a grant of
	a plan admitted inside a transaction (ADR-020 I.8); state #active, #returning or #returned (a
	sequential lending's record between grants); depth the lease's distance from the root of its
	lease tree; coverage #subtree, #range, #union, #fresh, #sharedStorage, or #none without a live
	grant; transaction the age of a transaction-local lease's transaction (the id of its first
	attempt), nil for an ordinary one. Counts, pids and ids only, never contents or another
	process's storage; being diagnostics, it reports grants of every class (§4.16.7), which the
	ordinary inspection (OwnedRegion >> grants, SharedRegion >> grants) never does. A structured
	child's default allocation lease has no lease record and is not listed (ADR-018 A9.1)."
	<primitive: #leasesSnapshot>
	self primitiveFailed
]

{ #category : #structured }
RuntimeDiagnostics class >> scopes [
	"Diagnostics of the live structured operations (spec §31; ADR-018 K): a read-only Array of
	read-only rows { kind. state. ownerPid. positions. unsettled. cancelled }, one per live task
	scope, collection or reduction — kind #scope, #collect, #do, #collectTransfer, #fixedTree
	or #associative; state #open, #settling, #settled or #exited; the owner's pid; the
	positions, the members not settled yet, and whether the operation was cancelled. Counts and
	pids only, never contents (WS-F3; the web tools show it under diag.grants)."
	<primitive: #scopesSnapshot>
	^ self error: 'RuntimeDiagnostics scopes is not available yet (primitive #scopesSnapshot, ADR-018 K)'
]

{ #category : #transactions }
RuntimeDiagnostics class >> attempts [
	"Diagnostics of the live transactions (spec §31; ADR-019 N): a read-only Array of read-only
	records { pid. name. retries. state. waitKind. reads. redo. undo }, one per process that runs
	a transaction, oldest first, at most 1024 — the process's pid and name, the attempts the
	transaction discarded so far, the state (#running, #parked, #committing, #retrying), the
	wait kind of a parked process or nil, and the sizes of the read set, the redo buffer and the
	undo log. Counts and pids only, never contents, locations or versions. The selector and its
	fields are corpus choices (§31 asks for diagnostics, not this protocol)."
	<primitive: #attemptsSnapshot>
	^ self error: 'RuntimeDiagnostics attempts is not available in this runtime (primitive #attemptsSnapshot, ADR-019 N)'
]

{ #category : #transactions }
RuntimeDiagnostics class >> attempts: aLimit [
	"As attempts, the oldest aLimit records at most: aLimit an Integer from 1 to 1024 (the web
	tools pass their own bound)."
	<primitive: #attemptsSnapshot>
	(aLimit isInteger and: [ aLimit between: 1 and: 1024 ])
		ifFalse: [ ^ InvalidArgument signal: 'RuntimeDiagnostics attempts: takes an Integer from 1 to 1024' ].
	^ self error: 'RuntimeDiagnostics attempts: is not available in this runtime (primitive #attemptsSnapshot, ADR-019 N)'
]
