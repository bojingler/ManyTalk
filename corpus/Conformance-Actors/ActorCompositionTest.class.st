"Request composition and turn boundaries (spec §13.2–13.3, §15.9.2, §15.9.4; ADR-017 C.3).

- F-34.3-115 ('later-message continuations receiving fresh process and handler state'): a
  continuation is a later message, not a suspended activation. The turn that runs it has a
  fresh logical process — another Process and another pid — fresh handlers (the earlier turn's
  handler does not catch its signal, whose failure goes to the reporter, §15.4), the
  facility-default process-local value, no dynamic binding of the earlier turn, and the
  cancellation state of the actor protocol: cancelling the earlier turn's request cancels that
  turn, not the continuation. The earlier turn's ensure: block ran before the later turn
  started (§15.9.4).
- F-34.3-118 ('completion-message handling revalidating actor state after intervening turns'):
  the correlation-identifier composition of §15.9.2 (ConformanceCorrelatingActor and
  ConformanceCorrelationWorker). A's starting turn records the identifier and the version and
  returns; B asks A for information without closing a cycle and sends a completion message.
  The script holds B's completion send at #actorSendBeforeAcceptance while A runs an intervening
  turn that changes the version: the completion turn notices and does not apply the result. The
  identifier is validated too: a duplicate completion and one A never issued are refused.

Both executors run every test."
Class {
	#name : #ActorCompositionTest,
	#superclass : #ConformanceActorCase,
	#category : 'Conformance-Actors'
}

{ #category : #support }
ActorCompositionTest >> spawnAccount: aName log: aLog [
	"The actor A of §15.9.2."
	^ (Actor spawn: ConformanceCorrelatingActor with: (ActorSpec build: [ :spec | spec name: aName; arguments: aLog ])) reference
]

{ #category : #support }
ActorCompositionTest >> spawnWorker: aName role: aRoleOrNil [
	"The actor B of §15.9.2; its work turns label their completing part with aRoleOrNil."
	^ (Actor spawn: ConformanceCorrelationWorker with: (ActorSpec build: [ :spec | spec name: aName; arguments: aRoleOrNil ])) reference
]

{ #category : #tests }
ActorCompositionTest >> testLaterMessageRunsInAFreshTurn [
	<conforms: 'F-34.3-115'>
	| log reports collector actor entries |
	"§13.2, §13.3, §15.9.4: the earlier turn logs its Process and pid, then — with a handler for
	ZeroDivide installed, its process-local value set and a dynamic binding in force — sends its
	actor the continuation, and ends; its ensure: block runs first. The continuation's turn logs
	another Process and another pid, the default process-local value and the unbound default,
	then signals ZeroDivide: no handler of the earlier turn catches it, the turn fails and the
	failure is reported to the actor's reporter, not to anybody's handler stack (§15.4)."
	log := self newLog.
	reports := self newLog.
	collector := self spawn: 'reports115' log: reports.
	actor := self spawn: 'continuing115' log: log reporter: collector.
	actor send: #startContinuation.
	self settle: actor.
	self settle: collector.
	entries := self entriesOf: log.
	self assert: 9 equals: entries size.
	self assert: #(#earlierStarted) asArray equals: (entries copyFrom: 1 to: 1).
	self assert: #(#earlierCleanup #laterStarted) asArray equals: (entries copyFrom: 4 to: 5).
	self assert: ((entries at: 2) isKindOf: Process).
	self assert: ((entries at: 6) isKindOf: Process).
	self deny: (entries at: 2) == (entries at: 6).
	self assert: (entries at: 3) isInteger.
	self assert: (entries at: 7) isInteger.
	self deny: (entries at: 3) = (entries at: 7).
	self assert: #(#default #unbound) asArray equals: (entries copyFrom: 8 to: 9).
	self deny: (entries includes: #caughtByEarlierTurn).
	self deny: (entries includes: #laterResumed).
	self assert: #(#failed #continueAndSignal) asArray equals: (self entriesOf: reports).
	self assert: #accepting equals: actor state
]

{ #category : #tests }
ActorCompositionTest >> testContinuationDoesNotInheritTheEarlierTurnsCancellation [
	<conforms: 'F-34.3-115'>
	| log flag actor task |
	"§13.3, §15.6, §15.9.4: the earlier turn — a request — sends its actor a continuation and
	holds; cancelling the request is delivered cooperatively to that turn, whose cleanup runs.
	The continuation is a message of its own: its turn starts with the cancellation state of the
	actor protocol, so checkCancellation finds nothing pending and the turn completes."
	log := self newLog.
	flag := self newFlag.
	actor := self spawn: 'cancelled115' log: log.
	task := actor request: #continueThenHoldUntil: with: flag.
	self waitUntil: [ (self entriesOf: log) includes: #holdStarted ].
	task cancel.
	self assert: task awaitOutcome isCancelled.
	self settle: actor.
	self assert: #(#holdStarted #earlierCleanup #notCancelled) asArray equals: (self entriesOf: log).
	self assert: #accepting equals: actor state
]

{ #category : #tests }
ActorCompositionTest >> testCompletionAfterAnInterveningTurnIsRevalidated [
	<conforms: 'F-34.3-118'>
	| log account worker script |
	"§15.9.2: A starts the work (correlation identifier, version 0) and returns the identifier; B
	asks A for the version and is held by the script right before its completion message is
	accepted. Meanwhile an intervening turn of A changes the version. Released, the completion
	arrives: the identifier is valid, but the version is not the one the work began with, so the
	completion turn does not apply the result; the identifier is consumed."
	log := self newLog.
	account := self spawnAccount: 'account118' log: log.
	worker := self spawnWorker: 'worker118' role: 'worker118 completing'.
	self settle: account.
	self settle: worker.
	script := ScheduleScript named: #completionAfterAnInterveningTurn.
	script checkpoint: #actorSendBeforeAcceptance for: 'worker118 completing'.
	script checkpoint: #interveningTurnApplied.
	script order: #interveningTurnApplied before: #actorSendBeforeAcceptance.
	self runSchedule: script during: [ | id |
		id := (account request: #startWorkWith: with: worker) value.
		self waitUntil: [ self isProcessNamed: 'worker118 completing' waitingOn: #checkpoint ].
		self assert: { #started. id } equals: (self entriesOf: log).
		account send: #bump.
		self waitUntil: [ (self entriesOf: log) includes: #bumped ].
		Checkpoint reach: #interveningTurnApplied.
		self waitUntil: [ (self entriesOf: log) size = 5 ].
		self assert: { #started. id. #bumped. #revalidatedStale. id } equals: (self entriesOf: log) ].
	self assert: 0 equals: (account request: #total) value.
	self assert: 0 equals: (account request: #outstandingCount) value
]

{ #category : #tests }
ActorCompositionTest >> testCompletionRevalidatesTheCorrelationIdentifier [
	<conforms: 'F-34.3-118'>
	| log account worker id |
	"§15.9.2: without an intervening turn the completion is applied (B saw version 0, the result
	is 10). The identifier is then consumed: the same completion again, and a completion for an
	identifier A never issued, are refused without touching the state."
	log := self newLog.
	account := self spawnAccount: 'account118b' log: log.
	worker := self spawnWorker: 'worker118b' role: nil.
	id := (account request: #startWorkWith: with: worker) value.
	self waitUntil: [ (self entriesOf: log) size = 4 ].
	self assert: { #started. id. #applied. 10 } equals: (self entriesOf: log).
	account send: #complete:result: with: id with: 99.
	account send: #complete:result: with: id + 1 with: 99.
	self settle: account.
	self assert: { #started. id. #applied. 10. #unknownCorrelation. #unknownCorrelation } equals: (self entriesOf: log).
	self assert: 10 equals: (account request: #total) value
]
