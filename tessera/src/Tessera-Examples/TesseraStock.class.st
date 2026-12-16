"I am the stock of TESSERA §1.2's example, a remote object: count items left, and notes, which only a turn that is then rejected writes (§7.2: a rejected turn that tentatively wrote fields, allocated objects and enqueued an instruction publishes none of them). sellOneFor: anOrderId reserves one item or fails with TesseraSoldOut, enqueues the shipment (TesseraShipOrder for: anOrderId) and answers what remains: ""on success, the stock change, recorded value of remaining, and shipment instruction belong to one transition"". sellOneFor:andOneFor: sells two in one turn, two effects in one request, one shipment for each order (§7.6 L2650; TM6's slice 6j; the history format's version 10)."
Class {
	#name : #TesseraStock,
	#superclass : #TesseraObject,
	#instVars : [ 'count', 'notes' ],
	#category : 'Tessera-Examples'
}

{ #category : #'instance creation' }
TesseraStock class >> new [
	^ self basicNew setCount: 0
]

{ #category : #queries }
TesseraStock >> count [
	^ count
]

{ #category : #queries }
TesseraStock >> notes [
	^ notes
]

{ #category : #requests }
TesseraStock >> replenish: anInteger [
	count := count + anInteger.
	^ count
]

{ #category : #requests }
TesseraStock >> reserveOneOrFail [
	count < 1 ifTrue: [ ^ TesseraSoldOut new signal: 'sold out' ].
	count := count - 1.
	^ count
]

{ #category : #requests }
TesseraStock >> sellOneFor: anOrderId [
	"TESSERA §1.2's turn: reserve, enqueue the shipment, answer what remains."
	| remaining |
	remaining := self reserveOneOrFail.
	Tessera outbox enqueue: (TesseraShipOrder for: anOrderId).
	^ remaining
]

{ #category : #requests }
TesseraStock >> sellOneThenChangeMindFor: anOrderId [
	"Write a field, allocate an object, enqueue an instruction, then fail: none of it is published (§7.2)."
	count := count - 1.
	notes := OrderedCollection new.
	notes add: anOrderId.
	Tessera outbox enqueue: (TesseraShipOrder for: anOrderId).
	^ Error signal: 'the buyer changed their mind'
]

{ #category : #initialization }
TesseraStock >> setCount: anInteger [
	count := anInteger.
	notes := nil
]

{ #category : #requests }
TesseraStock >> replenish: anInteger reorderingBelow: aThreshold [
	"Replenish, then enqueue a reorder only while the count is still below aThreshold: a mutation whose turn enqueues an effect only on a condition that it may find false (§7.3 L2483, the drain test's item 3; TM6's slice 6h). Answers the count."
	count := count + anInteger.
	count < aThreshold ifTrue: [ Tessera outbox enqueue: (TesseraShipOrder for: 'reorder') ].
	^ count
]

{ #category : #requests }
TesseraStock >> sellOneFor: anOrderId andOneFor: anotherOrderId [
	"Two sales in one turn, two effects in one request (§7.6 L2650; TM6's slice 6j): reserve two items, or fail sold out with neither taken, and enqueue a shipment for each order, in that order; answer what remains."
	count < 2 ifTrue: [ ^ TesseraSoldOut new signal: 'sold out' ].
	count := count - 2.
	Tessera outbox enqueue: (TesseraShipOrder for: anOrderId).
	Tessera outbox enqueue: (TesseraShipOrder for: anotherOrderId).
	^ count
]
