"A fixture of Tessera-Homes-Tests, the home's root: items by label (a Dictionary of TesseraItemFixture) and the count sold. Its operations are the requests and queries of the tests, among them some that the home must refuse or record as rejected: one that spawns an actor (an effect), one that stores a block (not persistable), one that answers its Dictionary (not a value), one that grows past the transition bound."
Class {
	#name : #TesseraShopFixture,
	#superclass : #TesseraObject,
	#instVars : [ 'items', 'sold' ],
	#category : 'Tessera-Homes-Tests'
}

{ #category : #'instance creation' }
TesseraShopFixture class >> new [
	^ self basicNew setUp
]

{ #category : #refused }
TesseraShopFixture >> bump [
	"A store into a published object: as a query, refused."
	sold := sold + 1.
	^ sold
]

{ #category : #queries }
TesseraShopFixture >> countOf: aLabel [
	^ (items at: aLabel) count
]

{ #category : #refused }
TesseraShopFixture >> grow: aSize [
	"A transition past the transition bound."
	sold := ByteArray new: aSize.
	^ 0
]

{ #category : #queries }
TesseraShopFixture >> item: aLabel [
	"A remote object as a result: its live reference."
	^ items at: aLabel
]

{ #category : #refused }
TesseraShopFixture >> itemsCollection [
	"A home-private object as a result: not a value, never leaves the home."
	^ items
]

{ #category : #queries }
TesseraShopFixture >> labels [
	^ (items keys asArray sorted: [ :a :b | a <= b ]) asArray
]

{ #category : #requests }
TesseraShopFixture >> reserve: anInteger of: aLabel [
	"Take anInteger of an item, or fail: an application-signalled failure."
	| item |
	item := items at: aLabel.
	item count < anInteger ifTrue: [ ^ Error signal: 'not enough ' , aLabel ].
	item take: anInteger.
	sold := sold + anInteger.
	^ item count
]

{ #category : #initialization }
TesseraShopFixture >> setUp [
	items := Dictionary new.
	sold := 0
]

{ #category : #queries }
TesseraShopFixture >> sold [
	^ sold
]

{ #category : #refused }
TesseraShopFixture >> spawnSomething [
	"An effect inside the turn's transaction."
	Actor spawn: TesseraLocalLog with: (ActorSpec build: [ :spec | spec arguments: 'g' utf8Encoded ]).
	^ 0
]

{ #category : #requests }
TesseraShopFixture >> stock: aLabel count: anInteger [
	"Restock an item, or add it; answer its count."
	(items includesKey: aLabel)
		ifTrue: [ (items at: aLabel) restock: anInteger ]
		ifFalse: [ items at: aLabel put: (TesseraItemFixture label: aLabel count: anInteger) ].
	^ (items at: aLabel) count
]

{ #category : #refused }
TesseraShopFixture >> storeBlock [
	"A block in a field cannot be persisted."
	sold := [ 1 ].
	^ 0
]

{ #category : #queries }
TesseraShopFixture >> countOfItem: anItem [
	"anItem arrives as a stand-in of an item of this home and is the resident here (ADR-T01 D.4)."
	^ anItem count
]

{ #category : #refused }
TesseraShopFixture >> countAt: aShop of: aLabel [
	"aShop of another home, undeclared: inside a turn, Rejected(UndeclaredRead) (TESSERA §1.1.4)."
	^ aShop countOf: aLabel
]

{ #category : #effects }
TesseraShopFixture >> ship: anInteger of: aLabel [
	"Reserve and enqueue the shipment: one outbox instruction (TESSERA §1.2's ShipOrder); answer its ordinal."
	self reserve: anInteger of: aLabel.
	^ TesseraOutbox enqueue: { #ship. aLabel. anInteger }
]

{ #category : #effects }
TesseraShopFixture >> notify: aLabel [
	"Enqueue and change nothing: as a query, refused all the same (R5.6)."
	^ TesseraOutbox enqueue: { #notify. aLabel }
]

{ #category : #effects }
TesseraShopFixture >> shipAndFail: aLabel [
	"Enqueue, then fail: a rejected turn has no effect (R5.5)."
	TesseraOutbox enqueue: { #ship. aLabel. 1 }.
	^ Error signal: 'no carrier for ' , aLabel
]

{ #category : #effects }
TesseraShopFixture >> enqueueBlock [
	"An instruction that is no value (edition 16 R8)."
	TesseraOutbox enqueue: [ 1 ].
	^ 0
]

{ #category : #effects }
TesseraShopFixture >> enqueueMany: anInteger [
	"More effects than the profile allows a request (P0-default-22: 16)."
	1 to: anInteger do: [ :i | TesseraOutbox enqueue: i ].
	^ anInteger
]

{ #category : #queries }
TesseraShopFixture >> bytesOfSize: anInteger [
	"A result of a size the caller chooses: at 65527 bytes its RES is exactly the result bound (§7.2's largest receipt)."
	^ ByteArray new: anInteger
]
