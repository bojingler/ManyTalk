"Actor isolation against independent work (spec §14.1, §14.3, §15.9.3, §34.1, §6.9.3; ADR-017
A.3, B.3).

- F-34.3-116 ('independent coordinators receiving no actor-exclusive authority'): futures and
  tasks created in a turn cannot retain turn authority, even when the turn joins them. Their
  captures go through the boundary: an actor-owned object a binding names, the behaviour itself,
  the same object through a task or a snapshot plan, and a transfer descriptor are refused with
  BoundaryViolation, a mutable cell without a plan with InvalidCapture; a future given a deeply
  shareable value derived from actor state is accepted and joined. Transferred storage is what
  they may receive: a coordinator that requests the actor in transfer mode owns the unit it
  claims, and the turn's retained alias into it faults (§14.3, 'transfer out of the actor revokes
  its incompatible authority'); a coordinator that sends its own unit into another actor keeps
  no authority over it — its retained alias faults with OwnershipError. The independent
  coordinator of §15.9.3 completes with references and shareable data only: it outlives the turn
  that created it, observes a reply and a failure as data with awaitOutcome and reports both as
  a later message.
- F-34.3-146 ('owned, borrowed, and actor-exclusive captures being rejected'), the
  actor-exclusive leg the stage-2 plan left to M3: a safe callable made in a turn cannot capture
  actor-owned storage (InvalidCapture). The owned leg is SafeCallableTest's, the borrowed leg M4's.

Both executors run every test."
Class {
	#name : #ActorIsolationTest,
	#superclass : #ConformanceActorCase,
	#category : 'Conformance-Actors'
}

{ #category : #tests }
ActorIsolationTest >> testIndependentWorkCannotCaptureActorOwnedState [
	<conforms: 'F-34.3-116'>
	| log actor |
	"§14.3, §34.1: inside a turn (ConformanceActorProbe >> noteCaptureVerdicts) a future over an
	actor-owned binding, a future reading an instance variable (it captures the behaviour), a
	task over the actor-owned binding, a snapshot plan naming a cell that holds an actor-owned
	object and a future over a transfer descriptor are refused with BoundaryViolation before
	anything is accepted; a mutable cell without a plan is InvalidCapture; a future over the
	deeply shareable size of actor state is accepted and the turn joins it (answer 2)."
	log := self newLog.
	actor := self spawn: 'isolated116' log: log.
	(actor request: #noteCaptureVerdicts) value.
	self
		assert: #(#boundaryViolation #boundaryViolation #boundaryViolation #boundaryViolation #boundaryViolation #invalidCapture 2) asArray
		equals: (self entriesOf: log).
	self assert: #accepting equals: actor state
]

{ #category : #tests }
ActorIsolationTest >> testCoordinatorCompletesThroughALaterMessage [
	<conforms: 'F-34.3-116'>
	| log flag actor served |
	"§15.9.3: the turn hands an independent task the actor's reference, another actor's
	reference and a shareable flag, and ends without waiting. Only after that turn ended is the
	flag set: the coordinator was not cancelled by the turn's completion. It requests the other
	actor twice, observes a reply and a failure as data (awaitOutcome) and sends both back as a
	later message, which a later turn records."
	log := self newLog.
	flag := self newFlag.
	actor := self spawn: 'coordinating116' log: log.
	served := self spawn: 'served116' log: nil.
	self settle: actor.
	actor send: #coordinateWith:until: with: served with: flag.
	self waitUntil: [ (self entriesOf: log) includes: #coordinationTurnEnded ].
	self waitUntil: [ (self rowOfProcessNamed: 'coordinating116') isNil ].
	self assert: #(#coordinationStarted #coordinationTurnEnded) asArray equals: (self entriesOf: log).
	flag at: 1 put: 1.
	self waitUntil: [ (self entriesOf: log) size = 5 ].
	self assert: #(#coordinationStarted #coordinationTurnEnded #coordinated #succeeded #Error) asArray equals: (self entriesOf: log)
]

{ #category : #tests }
ActorIsolationTest >> testTransferOutOfTheActorRevokesItsAuthority [
	<conforms: 'F-34.3-116'>
	| log actor |
	"§14.3: a coordinator created in a turn requests that actor in transfer mode; the hand-out
	turn builds a unit in an actor region, keeps an alias to its root in the behaviour and
	answers the unit, which escrow carries to the coordinator's receiver. The coordinator owns
	what it claimed — it changes the root and reports what it reads — while the actor's
	retained alias faults with OwnershipError in a later turn."
	log := self newLog.
	actor := self spawn: 'handingOut116' log: log.
	actor send: #coordinateHandOut.
	self waitUntil: [ (self entriesOf: log) size = 3 ].
	self assert: #(#handOutCoordinated #coordinated #changedByTheCoordinator) asArray equals: (self entriesOf: log).
	self assert: #ownershipError equals: (actor request: #touchRetained) value
]

{ #category : #tests }
ActorIsolationTest >> testCoordinatorKeepsNoAuthorityOverWhatItSent [
	<conforms: 'F-34.3-116'>
	| log received home receiving |
	"§14.3, §15.2: a coordinator created in a turn builds a unit of its own and sends it to
	another actor in a transfer envelope. Acceptance moves the unit into that actor, so the
	coordinator's retained alias faults with OwnershipError; the receiving actor's turn reads,
	unseals and changes it."
	log := self newLog.
	received := self newLog.
	home := self spawn: 'coordinatorHome116' log: log.
	receiving := self spawn: 'receiving116' log: received.
	home send: #coordinateTransferTo: with: receiving.
	self waitUntil: [ (self entriesOf: log) size = 2 ].
	self settle: receiving.
	self assert: #(#coordinated #ownershipError) asArray equals: (self entriesOf: log).
	self assert: #(#fromTheCoordinator #changedByTheActor) asArray equals: (self entriesOf: received)
]

{ #category : #tests }
ActorIsolationTest >> testSafeCallablesCannotCaptureActorExclusiveStorage [
	<conforms: 'F-34.3-146'>
	| log actor |
	"§6.9.3, the actor-exclusive leg: inside a turn (ConformanceActorProbe >>
	noteSafeCallableVerdicts) a safe callable over an actor-owned binding, one reading an
	instance variable (the behaviour) and one snapshotting a cell that holds an actor-owned
	object are refused with InvalidCapture before any callable exists; a callable over deeply
	shareable values is built and invoked (answer 7)."
	log := self newLog.
	actor := self spawn: 'safeCallables146' log: log.
	(actor request: #noteSafeCallableVerdicts) value.
	self assert: #(#invalidCapture #invalidCapture #invalidCapture 7) asArray equals: (self entriesOf: log)
]

{ #category : #tests }
ActorIsolationTest >> testAMessageHasACompletedSelector [
	"§15.1, §1.3: the accepted message is the actor's, and the sender can change nothing of it. A Symbol still under
	construction is no selector. A completed one is as good as the literal, whoever made it (§1.1)."
	| log actor made |
	made := [ :text | | bytes |
		bytes := Symbol basicNew: text size.
		text asByteArray doWithIndex: [ :byte :index | bytes basicAt: index put: byte ].
		bytes ].
	log := self newLog.
	actor := self spawn: 'selectors' log: log.
	{ [ :selector | actor send: selector with: 1 ]. [ :selector | actor request: selector with: 1 ].
		[ :selector | actor privateSend: selector arguments: #(1) kind: #request ] } do: [ :sending |
			self should: [ sending value: (made value: 'note:') ] raise: InvalidArgument.
			sending value: (made value: 'note:') complete ].
	self settle: actor.
	self assert: #(1 1 1) asArray equals: (self entriesOf: log)
]
