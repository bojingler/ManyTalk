"Fixture of example 6 (spec §33.6 item 6, §15.9; Example06ActorWaitCycle): the behaviour of a
warehouse actor. Its actor-local state is its stock, a stock version that every restock
advances, and the quotes it has started: correlation identifier → { the version the quote
started at. the client to notify }. A pricer actor prices the stock and needs to ask the
warehouse for it.

Two ways to get a quote. quoteThroughPricer: is the wait cycle of §15.9.1: the turn requests the
pricer and waits for the price, the pricer's turn requests the warehouse's stock, and that
request queues behind the very turn that waits for it — neither proceeds, and the runtime does
not resolve the cycle. startQuoteWith:notifying: is the correlation-identifier composition of
§15.9.2: the turn records an identifier and the state the quote depends on, sends the pricer a
work message with shareable data and its own reference, and returns the identifier — it waits
for nothing, so the pricer's stock request is served by a later turn. The completion turn
(quoted:price:) revalidates before it notifies: an identifier the warehouse does not hold is
ignored (a duplicate or a stranger), and a quote whose stock changed since it started is
reported stale instead of being completed with a price for stock that no longer exists."
Class {
	#name : #ExampleWarehouse,
	#superclass : #IdentityObject,
	#instVars : [ 'stock', 'version', 'lastQuote', 'quotes' ],
	#category : 'Examples-ProgrammingModel'
}

{ #category : #'instance creation' }
ExampleWarehouse class >> newActorBehaviour: anInteger [
	"The init turn: a warehouse holding anInteger items, stock version 0, no quote started."
	^ self new setStock: anInteger
]

{ #category : #initialization }
ExampleWarehouse >> setStock: anInteger [
	stock := anInteger.
	version := 0.
	lastQuote := 0.
	quotes := Dictionary new
]

{ #category : #stock }
ExampleWarehouse >> stock [
	"The information a pricer asks for; this turn waits for nothing."
	^ stock
]

{ #category : #stock }
ExampleWarehouse >> restock: anInteger [
	"A turn that changes the state a started quote depends on."
	stock := stock + anInteger.
	version := version + 1
]

{ #category : #quoting }
ExampleWarehouse >> quoteThroughPricer: aPricer [
	"The wait cycle of §15.9.1: this turn waits for the pricer, whose turn asks this warehouse for
	its stock — a request that cannot start before this turn ends. Do not write this."
	^ (aPricer request: #priceStockOf: with: Actor current) value
]

{ #category : #quoting }
ExampleWarehouse >> startQuoteWith: aPricer notifying: aClient [
	"§15.9.2 'A handles Start': record a correlation identifier with the stock version the quote
	starts at and the client to notify, send the pricer the identifier, this warehouse's
	reference and the client's (shareable data only), and return. The reply is the identifier:
	the result of this initiating turn, not the price (§15.9.5)."
	| id |
	lastQuote := lastQuote + 1.
	id := lastQuote.
	quotes at: id put: (Array with: version with: aClient).
	aPricer send: #price:for:acknowledgingTo: withArguments: (Array with: id with: Actor current with: aClient).
	^ id
]

{ #category : #quoting }
ExampleWarehouse >> quoted: anId price: aPrice [
	"§15.9.2 'A handles the completion': validate the correlation identifier and the current
	state, then notify the client — the later computation's completion notification, or the news
	that the quote went stale because an intervening turn restocked."
	| started client |
	(quotes includesKey: anId) ifFalse: [ ^ self ].
	started := quotes removeKey: anId.
	client := started at: 2.
	(started at: 1) = version
		ifTrue: [ client send: #quote:completedAt: with: anId with: aPrice ]
		ifFalse: [ client send: #quoteIsStale: with: anId ]
]
