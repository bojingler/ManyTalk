"Actor wait-chain diagnostics (spec §31.1, §15.9.1; ADR-017 F; row F-34.3-117, 'known actor wait
cycles being presented by diagnostics'). RuntimeDiagnostics waitChains answers the chains of the
parked processes, each { edges. cycle }, an edge { pid. actor. waitKind. request. target.
targetPid. known }; RuntimeDiagnostics actors one record per actor { name. state. activeTurn.
queued. capacity. pendingSenders. turns. failures. referenceHash }.

The tests build the cycle of §15.9.1 — A's turn waits for a request to B whose active turn waits
for a request queued behind A's turn — and check that the presentation names the actors and
their waiting turns, the logical wait, the destination actor of each request and whether it is
queued or active, that the waiting actor keeps its exclusion (its active turn is the waiting
one, the request to it queued), and that the cycle is identified, also when the chain is
entered from a process waiting on the cycle. Known edges are distinguished from unknown ones: a
wait on an independent task's future is a known edge to the task's process, a sender waiting for
mailbox capacity a known #pending edge, a wait at a checkpoint an unknown edge where the chain
ends, its name fresh per run, so the class runs twice in one image (ADR-028 O.4 item 2).
Inspection is diagnostics only: the records are read-only and hold names, pids, Symbols and
Booleans — no actor contents, no turn context — and inspecting resolves nothing; cancellation, the
declared protocol, breaks the cycle. Both executors run every test (the parallel executor takes
the snapshot inside a world stop)."
Class {
	#name : #ActorDiagnosticsTest,
	#superclass : #ConformanceActorCase,
	#category : 'Conformance-Actors'
}

{ #category : #support }
ActorDiagnosticsTest >> assertOnlyDiagnosticData: aChain [
	"§31.1: a chain grants no access to actor contents and exposes no turn context — it is
	read-only and holds names, pids, Symbols, Booleans and nil only."
	self assert: aChain isReadOnly.
	self assert: (aChain at: 1) isReadOnly.
	(aChain at: 1) do: [ :edge |
		self assert: edge isReadOnly.
		self assert: 7 equals: edge size.
		edge do: [ :field |
			self assert: (field isNil or: [ field isString or: [ field isSymbol or: [ field isInteger or: [ field == true or: [ field == false ] ] ] ] ]) ] ]
]

{ #category : #tests }
ActorDiagnosticsTest >> testRequestCycleIsPresentedAsACycle [
	<conforms: 'F-34.3-117'>
	| logA logB a b task relaying asking chain edgeA edgeB again |
	"The cycle is one chain marked as a cycle: A's turn waits on a #future for its request to B,
	which is #active (B's turn is the one running it); B's turn waits on a #future for its request
	to A, which is #queued behind A's active turn — both known edges, each pointing at the other
	actor's turn. A keeps its exclusion: its active turn is the waiting one, B's request queued.
	Inspected twice, nothing has moved; cancelling the client's request to A ends A's waiting turn
	and the chain disappears."
	logA := self newLog.
	logB := self newLog.
	a := self spawn: 'cycle117A' log: logA.
	b := self spawn: 'cycle117B' log: logB.
	self settle: a.
	self settle: b.
	task := a request: #relayTo: with: b.
	self waitUntil: [ (self isProcessNamed: 'cycle117A' waitingOn: #future) and: [ self isProcessNamed: 'cycle117B' waitingOn: #future ] ].
	relaying := self pidOf: 'cycle117A'.
	asking := self pidOf: 'cycle117B'.
	chain := self chainWithPid: relaying size: 2.
	self assertOnlyDiagnosticData: chain.
	self assert: (chain at: 2).
	self assert: 2 equals: (chain at: 1) size.
	edgeA := self edgeOf: relaying in: chain.
	edgeB := self edgeOf: asking in: chain.
	self assert: { relaying. 'cycle117A'. #future. #active. 'cycle117B'. asking. true } equals: edgeA.
	self assert: { asking. 'cycle117B'. #future. #queued. 'cycle117A'. relaying. true } equals: edgeB.
	self assertActor: a active: relaying queued: 1.
	self assertActor: b active: asking queued: 0.
	self assert: chain equals: (self chainWithPid: asking size: 2).
	self yieldAWhile.
	again := self chainWithPid: relaying size: 2.
	self assert: chain equals: again.
	self assert: 2 equals: (self entriesOf: logA) size.
	self assert: #(#askStarted) asArray equals: (self entriesOf: logB).
	task cancel.
	self assert: task awaitOutcome isCancelled.
	self settle: b.
	self assert: (self chainWithPid: relaying) isNil.
	self assert: (self chainWithPid: asking) isNil
]

{ #category : #tests }
ActorDiagnosticsTest >> testChainLeadingIntoACycleIsMarkedAsACycle [
	<conforms: 'F-34.3-117'>
	| logA logB a b c task waiter relaying asking calling chain var count |
	"A third actor's turn that requests A while A's turn is in the cycle waits on a request
	#queued behind A's turn: its chain starts with that known edge and runs into the cycle, which
	is identified (cycle true); every process of the cycle appears on one chain only."
	logA := self newLog.
	logB := self newLog.
	a := self spawn: 'cycle117C-A' log: logA.
	b := self spawn: 'cycle117C-B' log: logB.
	c := self spawn: 'cycle117C-C' log: nil.
	self settle: a.
	self settle: b.
	self settle: c.
	task := a request: #relayTo: with: b.
	self waitUntil: [ (self isProcessNamed: 'cycle117C-A' waitingOn: #future) and: [ self isProcessNamed: 'cycle117C-B' waitingOn: #future ] ].
	waiter := c request: #ask:as: with: a with: 'cycle117C-C calling'.
	self waitUntil: [ self isProcessNamed: 'cycle117C-C calling' waitingOn: #future ].
	relaying := self pidOf: 'cycle117C-A'.
	asking := self pidOf: 'cycle117C-B'.
	calling := self pidOf: 'cycle117C-C calling'.
	chain := self chainWithPid: calling size: 3.
	self assertOnlyDiagnosticData: chain.
	self assert: (chain at: 2).
	self assert: { calling. 'cycle117C-C'. #future. #queued. 'cycle117C-A'. relaying. true } equals: ((chain at: 1) at: 1).
	self assert: (((chain at: 1) collect: [ :edge | edge at: 1 ]) asArray) = { calling. relaying. asking }.
	"No chain shows relaying while it is awake for nothing (ADR-011 B.2)."
	self waitUntil: [
		count := RuntimeDiagnostics waitChains count: [ :each | (each at: 1) anySatisfy: [ :edge | (edge at: 1) = relaying ] ].
		count > 0 ].
	self assert: 1 equals: count.
	self assertActor: a active: relaying queued: 2.
	task cancel.
	self assert: task awaitOutcome isCancelled.
	self settle: b.
	self assert: c == waiter value.
	self assert: (self chainWithPid: calling) isNil
]

{ #category : #tests }
ActorDiagnosticsTest >> testKnownAndUnknownEdgesAreDistinguished [
	<conforms: 'F-34.3-117'>
	| log fullLog flag waiter task full sender holder turn taskPid senderPid chain first second edge released |
	"§31.1: 'a diagnostic report must distinguish known edges from inferred or unknown
	dependencies'. A turn waiting on an independent task's future has a known edge to the task's
	process (no request, no destination actor); the task parked at a checkpoint waits on something
	the runtime does not follow: an unknown edge (known false, no target), where the chain ends
	without a cycle. A sender waiting for capacity of a full waiting mailbox has a known #pending
	edge to the actor's active turn. The task's checkpoint is named fresh per run, an object ID in
	the name: an arrival is kept for the session (ADR-011 A.1), so a second run in one image would
	find a fixed name arrived and the task would not wait (ADR-028 O.4 item 2)."
	log := self newLog.
	fullLog := self newLog.
	flag := self newFlag.
	waiter := self spawn: 'waiter117' log: log.
	full := (self spawn: 'full117' log: fullLog capacity: 1 admission: #wait reporter: nil) reference.
	self settle: waiter.
	self settle: full.
	released := ('edges117Released' , (Array new: 1) objectId printString) asSymbol.
	task := Task execute: [ Processor activeProcess name: 'task117'. Checkpoint await: released. #released ].
	waiter send: #waitOn:as: with: task observation with: 'waiter117 waiting'.
	full send: #holdUntil: with: flag.
	self waitUntil: [ (self entriesOf: fullLog) includes: #holdStarted ].
	full send: #note: with: #queued.
	sender := Task execute: [ Processor activeProcess name: 'sender117'. full send: #note: with: #pending. #sent ].
	self waitUntil: [ (self isProcessNamed: 'waiter117 waiting' waitingOn: #future) and: [ (self isProcessNamed: 'task117' waitingOn: #checkpoint) and: [ self isProcessNamed: 'sender117' waitingOn: #mailbox ] ] ].
	turn := self pidOf: 'waiter117 waiting'.
	taskPid := self pidOf: 'task117'.
	senderPid := self pidOf: 'sender117'.
	holder := (self rowOf: full) at: 3.
	chain := self chainWithPid: turn size: 2.
	self assertOnlyDiagnosticData: chain.
	self deny: (chain at: 2).
	self assert: 2 equals: (chain at: 1) size.
	first := self edgeOf: turn in: chain.
	second := self edgeOf: taskPid in: chain.
	self assert: { turn. 'waiter117'. #future. nil. nil. taskPid. true } equals: first.
	self assert: { taskPid. nil. #checkpoint. nil. nil. nil. false } equals: second.
	edge := self edgeOf: senderPid in: (self chainWithPid: senderPid size: 1).
	self assert: { senderPid. nil. #mailbox. #pending. 'full117'. holder. true } equals: edge.
	self waitForPendingSenders: 1 of: full.
	Checkpoint reach: released.
	self assert: #released equals: task observation value.
	flag at: 1 put: 1.
	self assert: #sent equals: sender observation value.
	self settle: waiter.
	self assert: #(#waitStarted #waitEnded) asArray equals: (self entriesOf: log).
	self waitUntil: [ (self chainWithPid: senderPid) isNil and: [ (self chainWithPid: turn) isNil ] ]
]
