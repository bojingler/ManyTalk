"A reference that the sender of a unit has kept is no use to it any more, but it may send it to the actor that owns the object now. It is a
reference into the actor's own storage then (spec §15.11.4, §7.5).

By itself or in a value, in another unit, and as the one thing that still holds a member. Nobody else gets one: no other actor, and not the
actor from itself (ADR-017, open question 2)."
Class {
	#name : #ConformanceKeptReferenceTest,
	#superclass : #TestCase,
	#category : 'Conformance-Transfer'
}

{ #category : #support }
ConformanceKeptReferenceTest >> keeper [
	^ (Actor spawn: ConformanceUnitKeeper with: (ActorSpec named: 'keeper')) reference
]

{ #category : #support }
ConformanceKeptReferenceTest >> nameOf: aBlock [
	^ ConformanceUnitKeeper nameOf: aBlock
]

{ #category : #support }
ConformanceKeptReferenceTest class >> send: anObject asRootTo: anActorReference in: aRegion [
	anActorReference send: #receive: with: (TransferArgument root: anObject unit: (TransferUnit define: aRegion))
]

{ #category : #support }
ConformanceKeptReferenceTest class >> memberGivenTo: anActorReference [
	"A unit goes to the actor: an Array whose first slot holds the member that I answer, of two slots."
	| region member root |
	region := OwnedRegion create.
	member := region allocateDuring: [ Array new: 2 ].
	root := region allocateDuring: [ Array with: member with: nil ].
	self send: root asRootTo: anActorReference in: region.
	^ member
]

{ #category : #tests }
ConformanceKeptReferenceTest >> testByItselfAndInAValue [
	| actor member |
	actor := self keeper.
	member := self class memberGivenTo: actor.
	self assert: #OwnershipError equals: (self nameOf: [ member at: 1 ]).
	self assert: #(#written true) equals: (actor request: #write:into: with: #written with: member) value.
	self assert: #(#inAnArray true) equals: (actor request: #writeInto: with: { member } asReadOnlyCopy) value.
	actor send: #hold: with: member.
	self assert: #OwnershipError equals: (self nameOf: [ member at: 1 ])
]

{ #category : #tests }
ConformanceKeptReferenceTest >> testInAnotherUnit [
	"The second unit's root refers to the member of the first."
	| actor member region root |
	actor := self keeper.
	member := self class memberGivenTo: actor.
	(actor request: #write:into: with: #(1) with: member) value.
	region := OwnedRegion create.
	root := region allocateDuring: [ Array with: nil with: member ].
	self class send: root asRootTo: actor in: region.
	self assert: #(#mine 1) equals: (actor request: #followTheSecondSlot) value
]

{ #category : #tests }
ConformanceKeptReferenceTest >> testAnotherActorGetsNone [
	"By itself, in a value and in a unit, which stays mine."
	| actor other member region root unit |
	actor := self keeper.
	other := self keeper.
	member := self class memberGivenTo: actor.
	region := OwnedRegion create.
	root := region allocateDuring: [ Array with: nil with: member ].
	unit := TransferUnit define: region.
	{ [ other send: #hold: with: member ]. [ other send: #hold: with: { member } asReadOnlyCopy ].
		[ other send: #receive: with: (TransferArgument root: root unit: unit) ] }
			doWithIndex: [ :send :i | self assert: i -> #BoundaryViolation equals: i -> (self nameOf: send) ].
	self assert: region unit == unit.
	self assert: (root at: 2) == member
]

{ #category : #tests }
ConformanceKeptReferenceTest >> testTheActorItselfSendsNone [
	"What is the actor's stays where it is, as before, also if a child of its turn sends it."
	| actor |
	actor := self keeper.
	self class memberGivenTo: actor.
	self
		assert: #(#BoundaryViolation #BoundaryViolation #BoundaryViolation)
		equals: (actor request: #sendMyselfWhatIsMine) value
]

{ #category : #support }
ConformanceKeptReferenceTest class >> taskOf: anActorReference waitingFor: aCell passingOnTo: another queueing: aBoolean [
	"The actor's turn spoils the member and passes the unit on. If aBoolean says so, a message that waits for the turn to end has
	the member. I don't hold it any more."
	| member task |
	member := self memberGivenTo: anActorReference.
	task := anActorReference request: #waitUntil:thenSpoilAndPassOnTo: with: aCell with: another.
	aBoolean ifTrue: [ anActorReference send: #hold: with: member ].
	^ task
]

{ #category : #tests }
ConformanceKeptReferenceTest >> testAMessageThatWaitsHoldsTheMember [
	"§4.17.4: a member that refers to what may not go along refuses the transfer as long as somebody holds it."
	{ false -> #accepted. true -> #BoundaryViolation } do: [ :each |
		| cell task |
		cell := SharedStorage size: 1 initial: 0.
		task := self class taskOf: self keeper waitingFor: cell passingOnTo: self keeper queueing: each key.
		cell at: 1 put: 1.
		self assert: each equals: each key -> task value ]
]

{ #category : #support }
ConformanceKeptReferenceTest class >> unitLinkedThroughTheFirst: anActorReference with: anObject [
	"Two units go to the actor, which lets the root of the first refer to a member of the second, and answers the second. Its root refers
	to that of the first then, which is the actor's, and the member to anObject. I hold neither of the two any more. Answers a transfer
	argument for it."
	| firstRegion first region member root receiver |
	firstRegion := OwnedRegion create.
	first := firstRegion allocateDuring: [ Array new: 2 ].
	self send: first asRootTo: anActorReference in: firstRegion.
	(anActorReference request: #keepMyRoot) value.
	region := OwnedRegion create.
	member := region allocateDuring: [ Array new: 1 ].
	root := region allocateDuring: [ Array with: member with: nil ].
	self send: root asRootTo: anActorReference in: region.
	receiver := TransferReceiver new.
	(anActorReference request: #linkFromTheFirstUnit withArguments: #() transferTo: receiver) value.
	receiver claim.
	member at: 1 put: anObject.
	root at: 2 put: first.
	^ TransferArgument root: root unit: receiver region unit
]

{ #category : #tests }
ConformanceKeptReferenceTest >> testWhatTheActorsObjectLeadsBackTo [
	"The unit's root leads to a member only by way of an object of the actor's. So the actor gets at the member, and it is judged."
	| actor var argument |
	actor := self keeper.
	argument := self class unitLinkedThroughTheFirst: actor with: 5.
	self assert: #accepted equals: (self nameOf: [ actor send: #receive: with: argument ]).
	self assert: #(#mine 5) equals: (actor request: #followTheSecondSlot) value.
	argument := self class unitLinkedThroughTheFirst: actor with: OrderedCollection new.
	self assert: #BoundaryViolation equals: (self nameOf: [ actor send: #receive: with: argument ]).
	self assert: #prepared equals: argument state
]

{ #category : #support }
ConformanceKeptReferenceTest class >> sendUnitsTo: anActorReference times: anInteger [
	"Each has a member that refers to something of mine, and that nobody holds. So at some time the runtime asks whether anybody else can get at
	the units that I have received before, after about 1,250 of these. The build that compares every decision asks at one in four, and each of them
	takes long there. So I stop once it has asked, but not before the 50th."
	| before |
	before := RuntimeDiagnostics transferStops at: 1.
	1 to: anInteger do: [ :i |
		| region mine |
		(i > 50 and: [ (RuntimeDiagnostics transferStops at: 1) > before ]) ifTrue: [ ^ self ].
		region := OwnedRegion create.
		mine := OrderedCollection new.
		region allocateDuring: [ Array with: mine ].
		self send: (region allocateDuring: [ Array with: i ]) asRootTo: anActorReference in: region ]
]

{ #category : #tests }
ConformanceKeptReferenceTest >> testTheAnswerDoesNotChangeWithTime [
	"The actor doesn't hold its object any more, and I do. By it, the actor gets at the member of my unit, or another one if the
	first has been sent the object by itself. That is so after many other transfers too."
	#(0 300 3000) do: [ :times |
		| actor other argument first |
		actor := self keeper.
		other := self keeper.
		argument := self class unitLinkedThroughTheFirst: actor with: OrderedCollection new.
		self class sendUnitsTo: self keeper times: times.
		self assert: times -> #BoundaryViolation equals: times -> (self nameOf: [ actor send: #receive: with: argument ]).
		first := self class takeTheFirstFrom: argument.
		(actor request: #hold: with: first) value.
		self assert: times -> #BoundaryViolation equals: times -> (self nameOf: [ other send: #receive: with: argument ]) ]
]

{ #category : #support }
ConformanceKeptReferenceTest class >> takeTheFirstFrom: aTransferArgument [
	"The actor's object that the unit refers to, which it doesn't any more."
	| first |
	first := aTransferArgument root at: 2.
	aTransferArgument root at: 2 put: nil.
	^ first
]

{ #category : #tests }
ConformanceKeptReferenceTest >> testWhatWaitsInTheActorsOwnMailbox [
	"The actor asks whether anybody else gets at its units while a reference to a member waits for it. The message that waits holds the member, so the
	unit stays once the member is spoilt, whether the actor has asked before or not."
	#(0 300 3000) do: [ :times |
		| cell actor sink task |
		cell := SharedStorage size: 1 initial: 0.
		actor := self keeper.
		sink := self keeper.
		task := self class taskOf: actor waitingFor: cell sending: times to: sink passingOnTo: self keeper.
		cell at: 1 put: 1.
		self assert: times -> #BoundaryViolation equals: times -> task value ]
]

{ #category : #support }
ConformanceKeptReferenceTest class >> taskOf: anActorReference waitingFor: aCell sending: anInteger to: aSink passingOnTo: another [
	"As taskOf:waitingFor:passingOnTo:queueing:, and the turn sends many units of its own in between."
	| member task |
	member := self memberGivenTo: anActorReference.
	task := anActorReference request: #waitUntil:send:to:thenSpoilAndPassOnTo: withArguments: { aCell. anInteger. aSink. another }.
	anActorReference send: #hold: with: member.
	^ task
]

{ #category : #support }
ConformanceKeptReferenceTest class >> answersFor: anInteger [
	"What this process gets, which does everything itself: a reference that it has kept, sent by itself and in another unit; the same for an
	object that leads back to a unit of its own and is spoilt, after so many other units; and a member that only a waiting message has."
	| actor cell member first region root linked task |
	actor := (Actor spawn: ConformanceUnitKeeper with: (ActorSpec named: 'keeper')) reference.
	member := self memberGivenTo: actor.
	first := (actor request: #write:into: with: 1 with: member) value.
	region := OwnedRegion create.
	root := region allocateDuring: [ Array with: nil with: member ].
	self send: root asRootTo: actor in: region.
	linked := self unitLinkedThroughTheFirst: actor with: OrderedCollection new.
	self sendUnitsTo: (Actor spawn: ConformanceUnitKeeper with: (ActorSpec named: 'sink')) reference times: anInteger.
	cell := SharedStorage size: 1 initial: 0.
	task := self
		taskOf: (Actor spawn: ConformanceUnitKeeper with: (ActorSpec named: 'waiting')) reference
		waitingFor: cell
		passingOnTo: actor
		queueing: false.
	"The turn tries only now: as long as the method above runs, its variable holds the member, and the refusal would be right."
	cell at: 1 put: 1.
	^ { first. ConformanceUnitKeeper nameOf: [ actor send: #receive: with: linked ]. linked state. task value } asLiteralArray
]

{ #category : #tests }
ConformanceKeptReferenceTest >> testAChildAndAFutureLikeAnyOther [
	"Whoever has handed the unit over may send what it has kept: a process of its own, a future, and a structured child, whose storage
	lies in its parent's region."
	| expected |
	expected := #(#(1 true) #BoundaryViolation #prepared #accepted).
	#(0 300) do: [ :times |
		self assert: times -> expected equals: times -> (self class answersFor: times).
		self assert: times -> expected equals: times -> [ ConformanceKeptReferenceTest answersFor: times ] future value.
		self
			assert: times -> expected
			equals: times -> (TaskScope run: [ :scope | (scope fork: [ ConformanceKeptReferenceTest answersFor: times ]) value ]) ]
]

{ #category : #tests }
ConformanceKeptReferenceTest >> testInWhatAChildHasBuilt [
	"A child of mine hands a unit over and puts the reference that it has kept into an object, which lies in my region (§4.21.5). I send it on by
	itself, and then with the region."
	#(0 400) do: [ :times |
		| actor region root |
		actor := self keeper.
		region := OwnedRegion create.
		root := region allocateDuring: [
			TaskScope run: [ :scope |
				(scope fork: [ Array with: nil with: (ConformanceKeptReferenceTest memberGivenTo: actor) ]) value ] ].
		self class sendUnitsTo: self keeper times: times.
		self assert: times -> #(#(1) true) equals: times -> (actor request: #write:into: with: #(1) with: (root at: 2)) value.
		self class send: root asRootTo: actor in: region.
		self assert: times -> #(#mine 1) equals: times -> (actor request: #followTheSecondSlot) value ]
]
