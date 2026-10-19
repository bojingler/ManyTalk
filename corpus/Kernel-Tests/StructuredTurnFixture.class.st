"Fixture of StructuredTurnTest (ADR-018 H; spec §14): an actor behaviour whose turns run
structured work — a scope, a parallel collection, a transfer collection, a region the actor owns
lent to a child, an allocation lease into one granted to a child, and a join that the actor's
closing interrupts. It logs into a SharedReference given as the spawn arguments (cell 1 the
count), one writer at a time, and its replies are values, so they cross back to the requester."
Class {
	#name : #StructuredTurnFixture,
	#superclass : #IdentityObject,
	#instVars : [ 'log' ],
	#category : 'Kernel-Tests'
}

{ #category : #'instance creation' }
StructuredTurnFixture class >> newActorBehaviour: aLog [
	"The init turn: the behaviour logs into aLog (a SharedReference, or nil for no log)."
	^ self new setLog: aLog
]

{ #category : #initialization }
StructuredTurnFixture >> setLog: aLog [
	log := aLog
]

{ #category : #logging }
StructuredTurnFixture >> note: anObject [
	"Append anObject to the log."
	| n |
	log isNil ifTrue: [ ^ self ].
	n := (log at: 1) + 1.
	log at: n + 1 put: anObject.
	log at: 1 put: n
]

{ #category : #turns }
StructuredTurnFixture >> scopeSum [
	"A scope in a turn: the turn's process owns it, and both children have settled when run:
	answers (§10.8)."
	^ TaskScope run: [ :scope |
		| first second |
		first := scope fork: [ 20 ].
		second := scope fork: [ 22 ].
		scope join.
		first value + second value ]
]

{ #category : #turns }
StructuredTurnFixture >> collectionSum [
	"A parallel collection in a turn (§11): its result Array is the actor's."
	^ ((1 to: 10) parallelCollect: [ :i | i * i ]) inject: 0 into: [ :sum :each | sum + each ]
]

{ #category : #turns }
StructuredTurnFixture >> lendActorRegion [
	"The turn creates a region — the actor's (ADR-017 A.3) — and an Array in it. A fork that
	captures the Array without a plan is refused (BoundaryViolation): the child runs with a plain
	context, and lexical nesting grants nothing (ADR-018 H). Lent the Array's range exclusively,
	a child with private allocation (§4.21.2) writes a Symbol, which the actor's domain may hold,
	then an Array of its own, which it may not — the store is validated against the actor's domain
	(B.4 step 5); under its default allocation lease the Array would be the actor's and install.
	The turn logs the refusal and answers the Symbol it reads after the join and the child's
	answer."
	| region data range child |
	region := OwnedRegion create.
	data := region allocateDuring: [ Array new: 2 ].
	range := region registerRangeOf: data from: 1 length: 2.
	child := TaskScope run: [ :scope |
		| forked |
		self note: ([ scope fork: [ data at: 1 ]. #accepted ] on: BoundaryViolation do: [ :e | e return: #BoundaryViolation ]).
		forked := scope
			fork: [
				data at: 1 put: #fromTheChild.
				[ data at: 2 put: (Array new: 1). #stored ] on: BoundaryViolation do: [ :e | e return: #BoundaryViolation ] ]
			under: (BorrowRequest exclusive: range) , AllocationRequest private.
		scope join.
		forked value ].
	^ (data at: 1) -> child
]

{ #category : #turns }
StructuredTurnFixture >> growActorRegion [
	"The turn grants a child an allocation lease into a region it creates (§4.21.2: the issuer is
	the turn's principal, ADR-018 H); the child allocates an Array under it and answers it, and the
	turn receives fresh storage of its region and reads it. Answers the sum."
	| region array |
	region := OwnedRegion create.
	array := TaskScope run: [ :scope |
		| forked |
		forked := scope
			fork: [ :authority | (authority allocationNamed: #growth) allocateDuring: [ Array with: 3 with: 4 ] ]
			under: (AllocationRequest into: region named: #growth).
		scope join.
		forked value ].
	^ array inject: 0 into: [ :sum :each | sum + each ]
]

{ #category : #turns }
StructuredTurnFixture >> transferSum [
	"A transfer collection run by the turn delivers to the actor's domain (§11.9.1; ADR-018 H):
	the turn writes into a claimed root. Answers the sum of the roots' first elements."
	| roots |
	roots := (1 to: 3) parallelCollectTransfer: [ :i | TransferResult build: [ Array with: i ] ].
	(roots at: 1) at: 1 put: 10.
	^ roots inject: 0 into: [ :sum :root | sum + root first ]
]

{ #category : #turns }
StructuredTurnFixture >> joinUntilClosed: aFlag [
	"A turn whose scope has one child that spins until cancelled, logging its cleanup; the turn
	parks in the join. Closing the actor requests the turn's cancellation (§15.7): the join accepts
	it, propagates it to the child and settles it — the cleanup logged — before the turn ends and
	the actor terminates (ADR-018 H). Nothing after the join runs."
	| theLog |
	theLog := log.
	self note: #joining.
	TaskScope run: [ :scope |
		scope fork: [
			[ aFlag at: 1 put: 1.
			  [ true ] whileTrue: [ Processor yield ] ]
				ensure: [
					| n |
					n := (theLog at: 1) + 1.
					theLog at: n + 1 put: #childCleanup.
					theLog at: 1 put: n ] ].
		scope join ].
	self note: #afterTheJoin
]
