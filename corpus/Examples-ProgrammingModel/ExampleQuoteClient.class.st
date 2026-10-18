"Fixture of example 6 (spec §33.6 item 6, §15.9.5; Example06ActorWaitCycle): the behaviour of a
client actor that receives the notifications of a quote and records them, in arrival order,
into a SharedReference given at spawn (cell 1 counts the entries): quoteStarted: — the
acknowledgment that the work started, from the pricer; quote:completedAt: — the later
computation's completion notification, from the warehouse; quoteIsStale: — the warehouse's
news that an intervening turn changed the stock the quote depended on."
Class {
	#name : #ExampleQuoteClient,
	#superclass : #IdentityObject,
	#instVars : [ 'log' ],
	#category : 'Examples-ProgrammingModel'
}

{ #category : #'instance creation' }
ExampleQuoteClient class >> newActorBehaviour: aLog [
	^ self new setLog: aLog
]

{ #category : #initialization }
ExampleQuoteClient >> setLog: aLog [
	log := aLog
]

{ #category : #notifications }
ExampleQuoteClient >> quoteStarted: anId [
	"The acknowledgment that work started."
	self note: #acknowledged.
	self note: anId
]

{ #category : #notifications }
ExampleQuoteClient >> quote: anId completedAt: aPrice [
	"The later computation's completion notification."
	self note: #completed.
	self note: anId.
	self note: aPrice
]

{ #category : #notifications }
ExampleQuoteClient >> quoteIsStale: anId [
	"The quote's stock changed while it was being priced."
	self note: #stale.
	self note: anId
]

{ #category : #private }
ExampleQuoteClient >> note: anObject [
	| n |
	n := (log at: 1) + 1.
	log at: n + 1 put: anObject.
	log at: 1 put: n
]
