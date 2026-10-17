"I am the diagnostics namespace of spec §31, not a lifecycle API. Implementation diagnostics
(physical workers, attempts and retries, conflict metadata, queue state, grant tables, admission
ledger occupancy) are exposed here, as class-side messages added by the runtime crates when the
corresponding machinery exists. Everything answered here is an implementation observation
outside the logical lifecycle APIs and outside the Level 0 refinement guarantee (§21.6, §33.1
last distinction): it must not be used to make application decisions that are meant to have
reference semantics. Diagnostic grant observations are distinct from ordinary authority
inspection (§4.16.7). I have no instances.

Stage 2 (ADR-011 A.1, C.4): processes answers one read-only record { pid. name. band. state.
waitKind. steps } per process the scheduler knows — pids, never worker identities or ledger
record indices; state is #runnable, #running, #waiting or #terminal and waitKind the logical kind
of a wait (#future, #checkpoint, #service, #sleep, ...) or nil. ledgerCounts answers the footprint
snapshot of the admission ledger as ten Integers { children. childrenCapacity. endpoints.
endpointsCapacity. pendingEndpoints. readyEndpoints. abandonedEndpoints. discardedUnits. regions.
sharedStorages }, comparable before and after an operation (X-27.6.10-01 is one equality).
checkpointTrace answers the checkpoint names passed since the last script install (or clear), in
pass order: the oracle a seed replays. collectGarbage runs a stop-the-world collection led by the
calling worker and answers the collection count (M2 slice 2, ADR-011 A.2).

Code modification (ADR-014): codeModificationEpoch answers the code-modification epoch of §28.3,
which advances with every method installation and removal and every Smalltalk at:put:; isSealed:
answers whether the class side of a class, or the global binding a Symbol names, is sealed."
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
	"An Array of read-only records { pid. name. band. state. waitKind. steps }, one per process
	the scheduler knows (§31; ADR-011 C.4)."
	<primitive: #processesSnapshot>
	self primitiveFailed
]

{ #category : #ledger }
RuntimeDiagnostics class >> ledgerCounts [
	"The footprint snapshot of the admission ledger: { children. childrenCapacity. endpoints.
	endpointsCapacity. pendingEndpoints. readyEndpoints. abandonedEndpoints. discardedUnits.
	regions. sharedStorages } (harness requirement 10; X-27.6.10-01/02, C-6-004)."
	<primitive: #ledgerCounts>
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
