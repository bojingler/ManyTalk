"Fixture of F-34.3-118 (spec §15.9.2; ADR-017 I): the actor A of the correlation-identifier
pattern, an account whose actor-local state is a version number and a running total. The turn
that starts work records a fresh correlation identifier together with the version the result
will depend on, sends the worker B a message carrying the identifier and this actor's reference
— shareable data only — and returns the identifier: it never waits for B, so B may ask A for
information (version), served by a turn of A that waits for nothing. An intervening turn (bump)
may change the version before B's completion message arrives.

The completion turn revalidates before it applies (§15.9.2: it 'must not assume that actor-local
invariants or versions remain as they were when the work began'): an identifier A does not hold
outstanding — a duplicate completion, or one A never issued — is refused (#unknownCorrelation);
a result computed while an intervening turn changed the version is not applied as if nothing had
happened (#revalidatedStale), and the identifier is consumed either way. Every decision is logged
into the SharedStorage given at spawn."
Class {
	#name : #ConformanceCorrelatingActor,
	#superclass : #IdentityObject,
	#instVars : [ 'log', 'version', 'lastId', 'outstanding', 'total' ],
	#category : 'Conformance-Actors'
}

{ #category : #'instance creation' }
ConformanceCorrelatingActor class >> newActorBehaviour: aLog [
	"The init turn: version 0, no work outstanding; decisions are logged into aLog."
	^ self new setLog: aLog
]

{ #category : #initialization }
ConformanceCorrelatingActor >> setLog: aLog [
	log := aLog.
	version := 0.
	lastId := 0.
	total := 0.
	outstanding := Dictionary new
]

{ #category : #recording }
ConformanceCorrelatingActor >> note: anObject [
	"Append anObject to the log (cell 1 counts the entries)."
	| n |
	n := (log at: 1) + 1.
	log at: n + 1 put: anObject.
	log at: 1 put: n
]

{ #category : #work }
ConformanceCorrelatingActor >> startWorkWith: aWorker [
	"§15.9.2 'A handles Start': record a correlation identifier and the version the result will
	depend on, send aWorker the identifier and this actor's reference, and return. The reply of
	the request that started the work is the identifier — the acknowledgment that work was
	started, the result of this initiating turn — never the work's result (§15.9.5)."
	| id |
	lastId := lastId + 1.
	id := lastId.
	outstanding at: id put: version.
	aWorker send: #work:for: with: id with: Actor current.
	self note: #started.
	self note: id.
	^ id
]

{ #category : #work }
ConformanceCorrelatingActor >> version [
	"Information a worker may request while its work is outstanding: served by a turn that
	waits for nothing, so asking for it never closes a cycle (§15.9.2)."
	^ version
]

{ #category : #work }
ConformanceCorrelatingActor >> bump [
	"An intervening turn that changes the actor-local state the outstanding work depends on."
	version := version + 1.
	self note: #bumped
]

{ #category : #work }
ConformanceCorrelatingActor >> complete: anId result: aResult [
	"§15.9.2 'A handles the completion': validate the correlation identifier and the current
	actor-local state, then apply the result — or refuse it."
	| expected |
	(outstanding includesKey: anId) ifFalse: [ ^ self note: #unknownCorrelation ].
	expected := outstanding removeKey: anId.
	expected = version ifFalse: [
		self note: #revalidatedStale.
		^ self note: anId ].
	total := total + aResult.
	self note: #applied.
	self note: aResult
]

{ #category : #accessing }
ConformanceCorrelatingActor >> total [
	"The sum of the applied results."
	^ total
]

{ #category : #accessing }
ConformanceCorrelatingActor >> outstandingCount [
	"How many correlation identifiers wait for their completion."
	^ outstanding size
]
