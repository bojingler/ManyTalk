"Non-reentrant isolation (spec §13.1, §15.9.1, §27.3; ADR-017 C.2): an actor has at most one
active turn, and the turn stays active while it waits, runs its cleanups and establishes its
outcome. Waiting releases the worker, not the actor's exclusion: no scheduler decision, helping
policy, future observation or worker release may start a later turn of the actor meanwhile, and
no path runs a queued message on a waiting process.

- F-34.3-007 ('actor waits with active-turn exclusion'): a turn waiting on a future keeps the
  exclusion; a message accepted meanwhile starts only after the first turn arrived at
  #actorTurnEnded — the script holds the first turn there, in its cleanup, while the test
  inspects the actor.
- F-34.3-113 ('a waiting turn continuing to exclude later turns'): a turn parked on a request to
  another actor whose turn the script holds at #actorTurnStarted keeps its actor's exclusion,
  which RuntimeDiagnostics actors shows — the waiting turn active, the later message queued —
  until the turn, held again at #actorTurnEnded, ends.
- F-34.3-114 ('helping and inlining not introducing reentrancy'): a process waiting on a request
  queued behind a busy turn is never helped into it (the queued message has no process; its
  turn runs in a fresh process after the busy turn), and in the cycle of §15.9.1 — A's turn waits
  for a request to B whose turn waits for a request queued behind A's turn — no second turn of A
  starts and B's request never runs on A's waiting process; cancelling the request that keeps
  A's turn waiting breaks the cycle through its protocol.

The scripts bind the runtime-internal checkpoints of ADR-017 G to roles: a turn passes
#actorTurnStarted under its actor's name and relabels itself before it waits, so its
#actorTurnEnded is bound to that label alone. Both executors run every test."
Class {
	#name : #ActorExclusionTest,
	#superclass : #ConformanceActorCase,
	#category : 'Conformance-Actors'
}

{ #category : #tests }
ActorExclusionTest >> testTurnWaitingOnAFutureKeepsExclusion [
	<conforms: 'F-34.3-007'>
	| log flag actor gate script waiting |
	"§13.1: the turn waits on a future — its worker is released — and a message accepted
	meanwhile stays queued; released, the turn finishes its method and arrives at
	#actorTurnEnded, where the script holds it: in its cleanup it is still the active turn and
	the later message has not started. Only after the turn ended does the later turn start (the
	log, a SharedStorage, records every step)."
	log := self newLog.
	flag := self newFlag.
	actor := self spawn: 'exclusion007' log: log.
	self settle: actor.
	gate := [ [ (flag at: 1) = 0 ] whileTrue: [ Processor yield ]. #opened ] future.
	actor send: #waitOn:as: with: gate with: 'exclusion007 waiting'.
	self waitUntil: [ self isProcessNamed: 'exclusion007 waiting' waitingOn: #future ].
	waiting := self pidOf: 'exclusion007 waiting'.
	script := ScheduleScript named: #waitingTurnKeepsExclusion.
	script checkpoint: #actorTurnEnded for: 'exclusion007 waiting'.
	script checkpoint: #actorTurnStarted for: 'exclusion007'.
	script checkpoint: #endingTurnInspected.
	script order: #endingTurnInspected before: #actorTurnEnded.
	self runSchedule: script during: [
		actor send: #note: with: #later.
		self assertActor: actor active: waiting queued: 1.
		self yieldAWhile.
		self assert: #(#waitStarted) asArray equals: (self entriesOf: log).
		self assertActor: actor active: waiting queued: 1.
		flag at: 1 put: 1.
		self waitUntil: [ self isProcessNamed: 'exclusion007 waiting' waitingOn: #checkpoint ].
		self yieldAWhile.
		self assert: #(#waitStarted #waitEnded) asArray equals: (self entriesOf: log).
		self assertActor: actor active: waiting queued: 1.
		Checkpoint reach: #endingTurnInspected.
		self waitUntil: [ (self entriesOf: log) includes: #later ] ].
	self assert: #(#waitStarted #waitEnded #later) asArray equals: (self entriesOf: log).
	self assert: gate value == #opened
]

{ #category : #tests }
ActorExclusionTest >> testTurnParkedOnARequestExcludesLaterTurnsUntilItEnds [
	<conforms: 'F-34.3-113'>
	| log asker busy script |
	"§13.1, §31.1: the asker's turn requests busy and parks on the reply; the script holds busy's
	turn at #actorTurnStarted, so the request is active and unanswered. A later message to the
	asker is accepted and stays queued: RuntimeDiagnostics actors names the parked turn as the
	asker's active turn with one message queued, and its wait-chain edge is a known request edge
	to busy's active turn. Answered, the parked turn finishes its method and the script holds it
	at #actorTurnEnded: still active, the later message still queued. Released, it ends, and only
	then does the later turn run."
	log := self newLog.
	asker := self spawn: 'asker113' log: log.
	busy := self spawn: 'busy113' log: nil.
	self settle: asker.
	self settle: busy.
	script := ScheduleScript named: #parkedTurnExcludesLaterTurns.
	script checkpoint: #actorTurnStarted for: 'busy113'.
	script checkpoint: #actorTurnEnded for: 'asker113 asking'.
	script checkpoint: #requestInspected.
	script checkpoint: #endingTurnInspected.
	script order: #requestInspected before: #actorTurnStarted.
	script order: #endingTurnInspected before: #actorTurnEnded.
	script order: #requestInspected before: #endingTurnInspected.
	self runSchedule: script during: [ | asking busyTurn chain edge next |
		asker send: #ask:as: with: busy with: 'asker113 asking'.
		self waitUntil: [ (self isProcessNamed: 'asker113 asking' waitingOn: #future) and: [ self isProcessNamed: 'busy113' waitingOn: #checkpoint ] ].
		asking := self pidOf: 'asker113 asking'.
		busyTurn := self pidOf: 'busy113'.
		asker send: #note: with: #later.
		self assertActor: asker active: asking queued: 1.
		self assertActor: busy active: busyTurn queued: 0.
		chain := self chainWithPid: asking size: 2.
		edge := self edgeOf: asking in: chain.
		self assert: #('asker113' #future #active 'busy113') asArray equals: (edge copyFrom: 2 to: 5).
		self assert: busyTurn equals: (edge at: 6).
		self assert: (edge at: 7).
		"busy's turn is held at a checkpoint: a wait the runtime does not follow, where the chain ends"
		next := self edgeOf: busyTurn in: chain.
		self assert: #checkpoint equals: (next at: 3).
		self deny: (next at: 7).
		self deny: (chain at: 2).
		self yieldAWhile.
		self assert: #(#askStarted) asArray equals: (self entriesOf: log).
		self assertActor: asker active: asking queued: 1.
		Checkpoint reach: #requestInspected.
		self waitUntil: [ self isProcessNamed: 'asker113 asking' waitingOn: #checkpoint ].
		self yieldAWhile.
		self assert: #(#askStarted #askEnded) asArray equals: (self entriesOf: log).
		self assertActor: asker active: asking queued: 1.
		Checkpoint reach: #endingTurnInspected.
		self waitUntil: [ (self entriesOf: log) includes: #later ] ].
	self assert: #(#askStarted #askEnded #later) asArray equals: (self entriesOf: log)
]

{ #category : #tests }
ActorExclusionTest >> testWaiterOnAQueuedRequestIsNeverHelpedIntoIt [
	<conforms: 'F-34.3-114'>
	| log flag seen busy holder requester requesting edge served |
	"§13.1, §27.3: a requester waits on a request queued behind busy's running turn. The queued
	message has a record and a pid but no process, so there is nothing to help and nothing to
	inline: its wait-chain edge stays #queued behind busy's turn, and it is served only after
	that turn ended, in a turn process of its own — not the requester's."
	log := self newLog.
	flag := self newFlag.
	seen := SharedStorage size: 1 initial: nil.
	busy := self spawn: 'busy114' log: log.
	self settle: busy.
	busy send: #holdUntil: with: flag.
	self waitUntil: [ (self entriesOf: log) includes: #holdStarted ].
	holder := (self rowOf: busy) at: 3.
	requester := Task execute: [
		Processor activeProcess name: 'requester114'.
		seen at: 1 put: Processor activeProcess.
		(busy request: #noteAndAnswerProcess: with: #requested) value ].
	self waitUntil: [ self isProcessNamed: 'requester114' waitingOn: #future ].
	requesting := self pidOf: 'requester114'.
	edge := self edgeOf: requesting in: (self chainWithPid: requesting size: 1).
	self assert: #(#future #queued 'busy114') asArray equals: (edge copyFrom: 3 to: 5).
	self assert: holder equals: (edge at: 6).
	self assert: (edge at: 7).
	self assertActor: busy active: holder queued: 1.
	self yieldAWhile.
	self assert: #(#holdStarted) asArray equals: (self entriesOf: log).
	self assertActor: busy active: holder queued: 1.
	flag at: 1 put: 1.
	served := requester observation value.
	self assert: #(#holdStarted #holdEnded #requested) asArray equals: (self entriesOf: log).
	self assert: (served isKindOf: Process).
	self deny: served == (seen at: 1)
]

{ #category : #tests }
ActorExclusionTest >> testRequestCycleNeitherReentersNorRunsOnTheWaitingProcess [
	<conforms: 'F-34.3-114'>
	| logA logB a b task relaying asking var count entriesA entriesB |
	"§15.9.1: A's turn waits for a request to B; B's turn waits for a request queued behind A's
	turn. The runtime does not resolve the cycle: no second turn of A starts (one live process
	carries A's name, A's active turn is the relay turn, its log shows the relay turn only), and
	B's request is not executed on A's waiting process. Cancelling the client's request to A —
	the declared protocol — delivers cancellation to A's waiting turn, which ends; then B's
	request runs in a fresh turn of A, whose Process is not the relay turn's."
	logA := self newLog.
	logB := self newLog.
	a := self spawn: 'cycle114A' log: logA.
	b := self spawn: 'cycle114B' log: logB.
	self settle: a.
	self settle: b.
	task := a request: #relayTo: with: b.
	self waitUntil: [ (self isProcessNamed: 'cycle114A' waitingOn: #future) and: [ self isProcessNamed: 'cycle114B' waitingOn: #future ] ].
	relaying := self pidOf: 'cycle114A'.
	asking := self pidOf: 'cycle114B'.
	self yieldAWhile.
	"A process awake for nothing (ADR-011 B.2) has no name in the snapshot."
	self waitUntil: [
		count := RuntimeDiagnostics processes count: [ :row | (row at: 2) = 'cycle114A' and: [ (row at: 4) ~~ #terminal ] ].
		count > 0 ].
	self assert: 1 equals: count.
	self assertActor: a active: relaying queued: 1.
	self assertActor: b active: asking queued: 0.
	self assert: #relayStarted equals: (self entriesOf: logA) first.
	self assert: 2 equals: (self entriesOf: logA) size.
	self assert: #(#askStarted) asArray equals: (self entriesOf: logB).
	task cancel.
	self assert: task awaitOutcome isCancelled.
	self settle: b.
	entriesA := self entriesOf: logA.
	entriesB := self entriesOf: logB.
	self assert: 2 equals: entriesA size.
	self deny: (entriesA includes: #relayEnded).
	self assert: 3 equals: entriesB size.
	self assert: #askStarted equals: (entriesB at: 1).
	self assert: #askEnded equals: (entriesB at: 3).
	self assert: ((entriesB at: 2) isKindOf: Process).
	self deny: (entriesB at: 2) == (entriesA at: 2).
	self assert: #accepting equals: a state
]
