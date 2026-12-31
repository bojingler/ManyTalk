"Example 6 of spec §33.6: an actor wait cycle and a non-reentrant asynchronous composition
avoiding it (§13.1, §15.9, §31.1). The actors are a warehouse (ExampleWarehouse), a pricer that
needs the warehouse's stock to price it (ExamplePricer) and a client that records what it is
told (ExampleQuoteClient).

The cycle. A warehouse turn asks the pricer for a price and waits for the reply; to price, the
pricer's turn asks the warehouse for its stock and waits too. An actor has one active turn and
waiting keeps it active (§13.1), so the pricer's request queues behind the very warehouse turn
that waits for the pricer: neither proceeds. The runtime does not resolve the cycle — it never
runs the queued request reentrantly, on the waiting turn's process, or by releasing the turn
(§15.9.1) — but it presents it: RuntimeDiagnostics waitChains answers one chain marked as a
cycle, whose edges name the waiting turns, the actors they wait for and whether each awaited
request is active or queued behind a turn (§31.1). Only a declared protocol breaks it:
cancelling the quote request delivers cancellation to the waiting warehouse turn, which ends,
and a fresh warehouse turn then serves the pricer.

The composition. The warehouse turn that starts a quote records a correlation identifier and
the state the quote depends on (the stock version and the client), sends the pricer a work
message with shareable data — the identifier, its own reference, the client's — and returns: no
turn ever waits for a dependency that needs its own actor (§15.9.2). The pricer acknowledges to
the client, asks the warehouse for its stock (served at once by a later turn, which waits for
nothing) and sends the warehouse a completion message with the identifier. The completion turn
revalidates: it ignores an identifier it does not hold, and when an intervening turn changed
the stock, it tells the client the quote went stale instead of completing it with a price for
stock that no longer exists.

Request completion stays explicit (§15.9.5). Three things are distinct and arrive as distinct
messages: the result of the initiating turn — the reply to the start request, the correlation
identifier, which arrives without waiting for the price; the acknowledgment that the work
started — the pricer's quoteStarted: to the client; and the later computation's completion
notification — the warehouse's quote:completedAt: (or quoteIsStale:) to the client.

The example uses the application rules of the corpus: messages carry values and actor
references only, never blocks; the client's log is a SharedStorage. See
docs/understand/programming-model/06-actor-wait-cycle.md."
Class {
	#name : #Example06ActorWaitCycle,
	#superclass : #TestCase,
	#category : 'Examples-ProgrammingModel'
}

{ #category : #fixture }
Example06ActorWaitCycle >> spawn: aBehaviourClass named: aString with: anArgument [
	"An actor of aBehaviourClass named aString, whose behaviour is created from anArgument;
	answers its reference."
	^ (Actor spawn: aBehaviourClass with: (ActorSpec build: [ :spec | spec name: aString; arguments: anArgument ])) reference
]

{ #category : #fixture }
Example06ActorWaitCycle >> isParkedOnAFuture: aString [
	"Whether the process named aString — a turn carries its actor's name — waits on a future
	(RuntimeDiagnostics processes, §31)."
	^ RuntimeDiagnostics processes anySatisfy: [ :each |
		(each at: 2) = aString and: [ (each at: 4) == #waiting and: [ (each at: 5) == #future ] ] ]
]

{ #category : #fixture }
Example06ActorWaitCycle >> waitUntil: aBlock [
	"Yield until aBlock answers true: the actors run meanwhile."
	1 to: 2000000 do: [ :i |
		aBlock value ifTrue: [ ^ self ].
		Processor yield ].
	self fail: 'the awaited condition never held'
]

{ #category : #fixture }
Example06ActorWaitCycle >> entriesOf: aLog [
	"The entries the client logged, oldest first."
	| count |
	count := aLog at: 1.
	^ ((2 to: count + 1) collect: [ :i | aLog at: i ]) asArray
]

{ #category : #examples }
Example06ActorWaitCycle >> testWaitCycleIsShownByDiagnosticsAndBrokenByCancellation [
	<conforms: 'E-33.6-06'>
	| warehouse pricer quote chain warehouseEdge pricerEdge |
	"The warehouse turn waits for the pricer, the pricer's turn waits for a request queued behind
	that warehouse turn: one wait chain, marked as a cycle. Cancelling the quote request — the
	declared protocol — ends the waiting warehouse turn; a fresh turn serves the pricer."
	warehouse := self spawn: ExampleWarehouse named: 'example06 warehouse' with: 10.
	pricer := self spawn: ExamplePricer named: 'example06 pricer' with: nil.
	quote := warehouse request: #quoteThroughPricer: with: pricer.
	self waitUntil: [ (self isParkedOnAFuture: 'example06 warehouse') and: [ self isParkedOnAFuture: 'example06 pricer' ] ].
	chain := RuntimeDiagnostics waitChains detect: [ :each |
		(each at: 1) anySatisfy: [ :edge | (edge at: 2) = 'example06 warehouse' ] ].
	self assert: (chain at: 2).
	warehouseEdge := (chain at: 1) detect: [ :edge | (edge at: 2) = 'example06 warehouse' ].
	pricerEdge := (chain at: 1) detect: [ :edge | (edge at: 2) = 'example06 pricer' ].
	self assert: #(#future #active 'example06 pricer') asArray equals: (warehouseEdge copyFrom: 3 to: 5).
	self assert: #(#future #queued 'example06 warehouse') asArray equals: (pricerEdge copyFrom: 3 to: 5).
	quote cancel.
	self assert: quote awaitOutcome isCancelled.
	(pricer request: #yourself) value.
	self assert: (RuntimeDiagnostics waitChains noneSatisfy: [ :each |
		(each at: 1) anySatisfy: [ :edge | (edge at: 2) = 'example06 warehouse' or: [ (edge at: 2) = 'example06 pricer' ] ] ]).
	self assert: 10 equals: (warehouse request: #stock) value
]

{ #category : #examples }
Example06ActorWaitCycle >> testCorrelationIdentifierCompositionAvoidsTheCycle [
	<conforms: 'E-33.6-06'>
	| log client warehouse pricer id |
	"The same quote without the cycle (§15.9.2). The start request answers the correlation
	identifier — the initiating turn's result; the client then receives the acknowledgment that
	the work started and, later, the completion notification with the price (§15.9.5)."
	log := SharedStorage size: 16 initial: 0.
	client := self spawn: ExampleQuoteClient named: 'example06 client' with: log.
	warehouse := self spawn: ExampleWarehouse named: 'example06 composing warehouse' with: 10.
	pricer := self spawn: ExamplePricer named: 'example06 composing pricer' with: nil.
	id := (warehouse request: #startQuoteWith:notifying: with: pricer with: client) value.
	self assert: 1 equals: id.
	self waitUntil: [ (log at: 1) = 5 ].
	self assert: { #acknowledged. id. #completed. id. 30 } equals: (self entriesOf: log).
	self assert: 10 equals: (warehouse request: #stock) value
]

{ #category : #examples }
Example06ActorWaitCycle >> testCompletionRevalidatesStateChangedByAnInterveningTurn [
	<conforms: 'E-33.6-06'>
	| log busy client warehouse pricer id |
	"The pricer is busy when the quote starts, so the work message waits in its mailbox while the
	warehouse restocks — an intervening turn. The completion turn compares the stock version the
	quote started at with the current one and tells the client the quote went stale. A second
	completion for the same identifier is ignored: the identifier was consumed."
	log := SharedStorage size: 16 initial: 0.
	busy := SharedStorage size: 1 initial: 0.
	client := self spawn: ExampleQuoteClient named: 'example06 stale client' with: log.
	warehouse := self spawn: ExampleWarehouse named: 'example06 restocked warehouse' with: 10.
	pricer := self spawn: ExamplePricer named: 'example06 busy pricer' with: nil.
	pricer send: #busyUntil: with: busy.
	id := (warehouse request: #startQuoteWith:notifying: with: pricer with: client) value.
	warehouse send: #restock: with: 5.
	self assert: 15 equals: (warehouse request: #stock) value.
	busy at: 1 put: 1.
	self waitUntil: [ (log at: 1) = 4 ].
	self assert: { #acknowledged. id. #stale. id } equals: (self entriesOf: log).
	warehouse send: #quoted:price: with: id with: 99.
	(warehouse request: #stock) value.
	(client request: #yourself) value.
	self assert: 4 equals: (log at: 1)
]
