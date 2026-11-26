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

{ #category : #growing }
TesseraShopFixture >> grow: aSize [
	"A transition that writes aSize bytes into one field, for the transition bound's cases: past the bound it is not admitted, at the bound it commits."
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

{ #category : #immutability }
TesseraShopFixture >> publishNew: aLabel count: anInteger [
	"§1.1.3: a new item, frozen and published deeply immutable with the turn; held by nothing of the shop, it is published all the same."
	^ (TesseraItemFixture label: aLabel count: anInteger) publishDeeplyImmutable
]

{ #category : #immutability }
TesseraShopFixture >> publishNewThenRestock: aLabel [
	"A store into a temporary frozen earlier in the turn: Rejected(ImmutabilityViolation), null."
	| item |
	item := (TesseraItemFixture label: aLabel count: 1) publishDeeplyImmutable.
	item restock: 1.
	^ item count
]

{ #category : #immutability }
TesseraShopFixture >> publishItem: aLabel [
	"publishDeeplyImmutable sent to a published mutable item: no in-place conversion."
	^ (items at: aLabel) publishDeeplyImmutable
]

{ #category : #immutability }
TesseraShopFixture >> republish: anObject [
	^ anObject publishDeeplyImmutable
]

{ #category : #immutability }
TesseraShopFixture >> publishPairWith: aLabel [
	"A frozen graph, a new Array, that references a published mutable item."
	^ { items at: aLabel. 3 } publishDeeplyImmutable
]

{ #category : #immutability }
TesseraShopFixture >> copyOf: aLabel [
	^ (items at: aLabel) deeplyImmutableCopy
]

{ #category : #immutability }
TesseraShopFixture >> copyOfPair: anImmutableItem with: aLabel [
	"A copy of a new Array holding a deeply immutable item and a mutable one: the first is shared, the second copied; answers what the copy is."
	| copy |
	copy := { anImmutableItem. items at: aLabel } deeplyImmutableCopy.
	^ { (copy at: 1) == anImmutableItem. (copy at: 2) == (items at: aLabel). copy isDeeplyImmutable. (copy at: 2) isDeeplyImmutable. (copy at: 2) count }
]

{ #category : #immutability }
TesseraShopFixture >> restock: anItem by: anInteger [
	anItem restock: anInteger.
	^ anItem count
]

{ #category : #immutability }
TesseraShopFixture >> isImmutable: anObject [
	^ anObject isDeeplyImmutable
]

{ #category : #immutability }
TesseraShopFixture >> isItemImmutable: aLabel [
	^ (items at: aLabel) isDeeplyImmutable
]

{ #category : #immutability }
TesseraShopFixture >> publishItemCatching: aLabel [
	"A violation the application catches: the turn is rejected all the same (§1.1.3: it aborts the turn)."
	^ [ (items at: aLabel) publishDeeplyImmutable. #published ] on: Error do: [ :e | e return: #caught ]
]
