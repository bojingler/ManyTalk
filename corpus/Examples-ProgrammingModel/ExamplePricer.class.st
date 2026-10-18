"Fixture of example 6 (spec §33.6 item 6, §15.9; Example06ActorWaitCycle): the behaviour of a
pricer actor, which prices a warehouse's stock (three per item) and has to ask the warehouse
for it.

priceStockOf: is the pricer's half of the wait cycle: asked by a warehouse turn that waits for
the answer, it requests the stock from that same warehouse, and the request queues behind the
waiting turn. price:for:acknowledgingTo: is its half of the correlation-identifier composition
(§15.9.2 'B handles the work'): it acknowledges to the client that the work started, asks the
warehouse for the stock — served at once, because the warehouse's starting turn returned — and
sends the warehouse a one-way completion message carrying the correlation identifier. It never
waits for a turn that waits for it. busyUntil: keeps the pricer busy with other work until a
shared flag is set, so that a quote's work message waits in its mailbox."
Class {
	#name : #ExamplePricer,
	#superclass : #IdentityObject,
	#category : 'Examples-ProgrammingModel'
}

{ #category : #pricing }
ExamplePricer >> priceStockOf: aWarehouse [
	"The cycle's second half (§15.9.1): ask the waiting warehouse for its stock."
	^ (aWarehouse request: #stock) value * 3
]

{ #category : #pricing }
ExamplePricer >> price: anId for: aWarehouse acknowledgingTo: aClient [
	"§15.9.2 'B handles the work': acknowledge, obtain the information, send the completion."
	| stock |
	aClient send: #quoteStarted: with: anId.
	stock := (aWarehouse request: #stock) value.
	aWarehouse send: #quoted:price: with: anId with: stock * 3
]

{ #category : #pricing }
ExamplePricer >> busyUntil: aFlag [
	"Other work: the turn runs until the first cell of the SharedReference aFlag is not 0."
	[ (aFlag at: 1) = 0 ] whileTrue: [ Processor yield ]
]
