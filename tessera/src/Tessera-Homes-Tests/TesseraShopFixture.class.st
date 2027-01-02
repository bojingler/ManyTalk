"A fixture of Tessera-Homes-Tests, the home's root: items by label (a Dictionary of TesseraItemFixture), the count sold, the last part of a price list published over several turns, and a large object, a list (keepList:) or an object of another home (keepFirstOf:). Its operations are the requests and queries of the tests, among them some that the home must refuse or record as rejected: one that spawns an actor (an effect), one that stores a block (not persistable), one that answers its Dictionary (not a value), one that grows past the transition bound, one that publishes a price list larger than a transition (§7.2's receipt cases); stores that write only the array holding a collection's elements (putInList:at:, replace:count:); and the staging turns of TM5 (publishCatalogue:of:, a deeply immutable graph a supplier bundles; labelOf:, sumOfLabelsIn:, firstOf:, keepFirstOf:, labelOfKept, relabel:, publishShelfHolding:, which read, keep, store into and hold an object of another home)."
Class {
	#name : #TesseraShopFixture,
	#superclass : #TesseraObject,
	#instVars : [ 'items', 'sold', 'priceList', 'large' ],
	#classVars : [ 'once Hoarding := [ self hoardInARule ]', 'once Spinning := [ self spinInARule ]', 'once Three := [ 3 ]' ],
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
TesseraShopFixture >> shelve: aNumber [
	"Add to my large object a shelf of that number, a Dictionary with five places: each key a number with a plan that all keys of all shelves share and whose parts are shared too, so that a key's hash reads 4,683 objects and values."
	| var plan shelf |
	large isNil ifTrue: [
		plan := (1 to: 8) asArray.
		3 timesRepeat: [ | part |
			part := plan.
			plan := ((1 to: 8) collect: [ :i | part ]) asArray ].
		large := Dictionary new.
		large at: 'plan' put: plan ].
	plan := large at: 'plan'.
	shelf := Dictionary new.
	1 to: 5 do: [ :i | shelf at: { i. plan } put: aNumber * 10 + i ].
	large at: aNumber put: shelf
]

{ #category : #queries }
TesseraShopFixture >> hasPlace: aPlace on: aNumber [
	"Whether the shelf of aNumber finds what is under aPlace, by an equal key."
	^ ((large at: aNumber) at: { aPlace. large at: 'plan' } ifAbsent: [ nil ]) = (aNumber * 10 + aPlace)
]

{ #category : #requests }
TesseraShopFixture >> stock: aLabel count: anInteger [
	"Restock an item, or add it; answer its count."
	(items includesKey: aLabel)
		ifTrue: [ (items at: aLabel) restock: anInteger ]
		ifFalse: [ items at: aLabel put: (TesseraItemFixture label: aLabel count: anInteger) ].
	^ (items at: aLabel) count
]

{ #category : #requests }
TesseraShopFixture >> price: anArray [
	"Keep the price list as it came, an array literal or an Array, and answer whether it is a literal here."
	priceList := anArray.
	^ priceList class == LiteralArray
]

{ #category : #queries }
TesseraShopFixture >> priceIs: anArray [
	"Whether the price list kept is anArray, by = and as an object of the same class."
	^ { priceList = anArray. priceList class == anArray class }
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
	"An instruction that is no value (edition 18 R8)."
	TesseraOutbox enqueue: [ 1 ].
	^ 0
]

{ #category : #effects }
TesseraShopFixture >> enqueueMany: anInteger [
	"More effects than the profile allows a request (P0-default-24: 16)."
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
TesseraShopFixture >> storeIntoFrozen: aKind [
	"A store into what publishDeeplyImmutable or deeplyImmutableCopy froze earlier in the turn, a collection of the kind that aKind names (testAStoreIntoAnyFrozenCollectionAbortsTheTurn); #undone stores the old content back."
	aKind = #array ifTrue: [ { 1. 2 } publishDeeplyImmutable at: 1 put: 0 ].
	aKind = #copiedArray ifTrue: [ { 1. 2 } deeplyImmutableCopy at: 1 put: 0 ].
	aKind = #innerArray ifTrue: [ | inner |
		inner := { 1. 2 }.
		{ inner. 3 } publishDeeplyImmutable.
		inner at: 1 put: 0 ].
	aKind = #heldArray ifTrue: [ (TesseraItemFixture label: { 1. 2 } count: 1) publishDeeplyImmutable label at: 1 put: 0 ].
	aKind = #orderedCollection ifTrue: [ (OrderedCollection with: 1) publishDeeplyImmutable add: 2 ].
	aKind = #set ifTrue: [ (Set with: 1) publishDeeplyImmutable add: 2 ].
	aKind = #dictionary ifTrue: [ (Dictionary new at: #a put: 1; yourself) publishDeeplyImmutable at: #a put: 2 ].
	aKind = #byteBuffer ifTrue: [ (ByteBuffer new: 2) publishDeeplyImmutable at: 1 put: 7 ].
	aKind = #undone ifTrue: [ { 1. 2 } publishDeeplyImmutable at: 1 put: 0; at: 1 put: 1 ].
	^ aKind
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

{ #category : #'receipt cases' }
TesseraShopFixture >> priceListOf: aCount entriesOf: aSize [
	"A new Array of aCount new entries, each a new Array of its index and aSize bytes: one object of about aSize bytes encoded."
	| list |
	list := Array new: aCount.
	1 to: aCount do: [ :i | list at: i put: { i. ByteArray new: aSize } ].
	^ list
]

{ #category : #'receipt cases' }
TesseraShopFixture >> publishPriceList: aCount of: aSize [
	"§7.2, a transition larger than an entry: a deeply immutable price list of aCount objects of about aSize bytes each, published with publishDeeplyImmutable; it reads nothing of another home and produces no effect, and answers an integer. It publishes aCount + 1 objects, the list and its entries (the history format's version 12)."
	(self priceListOf: aCount entriesOf: aSize) publishDeeplyImmutable.
	^ aCount
]

{ #category : #'receipt cases' }
TesseraShopFixture >> publishPriceList: aCount of: aSize last: aLastSize [
	"The price list with one entry more, of aLastSize bytes, so that a test can set the turn's charge to the byte."
	({ { aCount + 1. ByteArray new: aLastSize } } , (self priceListOf: aCount entriesOf: aSize)) publishDeeplyImmutable.
	^ aCount + 1
]

{ #category : #'receipt cases' }
TesseraShopFixture >> publishPriceListThenFail: aCount of: aSize [
	"The price list published, then, as the turn's last instruction, a small application failure whatever came before it: the turn is recorded as rejected and charged no object (§1.3)."
	(self priceListOf: aCount entriesOf: aSize) publishDeeplyImmutable.
	^ Error signal: 'price list withdrawn'
]

{ #category : #'receipt cases' }
TesseraShopFixture >> publishPriceListPart: aCount of: aSize [
	"One part of a price list published over several turns (§1.1.3): a new Array of the part before it (nil for the first) and aCount entries, frozen and published, then held by the shop. Answers the entries published so far."
	| part |
	part := { priceList } , (self priceListOf: aCount entriesOf: aSize).
	part publishDeeplyImmutable.
	priceList := part.
	^ self priceListEntries
]

{ #category : #'receipt cases' }
TesseraShopFixture >> priceListEntries [
	"The entries of every part of the price list, each part naming the one before it."
	| var part var count |
	part := priceList.
	count := 0.
	[ part notNil ] whileTrue: [
		count := count + part size - 1.
		part := part first ].
	^ count
]

{ #category : #'receipt cases' }
TesseraShopFixture >> isPriceListImmutable [
	^ priceList isDeeplyImmutable
]

{ #category : #'receipt cases' }
TesseraShopFixture >> hold: aCount of: aSize thenPublishLittle: aLabel [
	"§7.2, what the transition charge counts: aCount new objects of about aSize bytes held until the evaluation ends (up to the private-allocation bound, P0-default-24: 4 MiB and 10,000 objects) and then dropped, and one small object published."
	| held |
	held := self priceListOf: aCount entriesOf: aSize.
	{ aLabel } publishDeeplyImmutable.
	^ held size
]

{ #category : #'receipt cases' }
TesseraShopFixture >> holdLarge: aSize [
	"A large mutable object published by the shop: a new Array of a counter and aSize bytes."
	large := { 0. ByteArray new: aSize }.
	^ aSize
]

{ #category : #'receipt cases' }
TesseraShopFixture >> bumpLarge [
	"A store into one small field of the large published object: the turn is charged that object's whole version."
	large at: 1 put: (large at: 1) + 1.
	^ large at: 1
]

{ #category : #'receipt cases' }
TesseraShopFixture >> atEveryBound: aLabel effects: aCount of: aSize extra: anExtra result: aResultSize [
	"§7.2, what the transition charge counts: a binding the test sets to its bound by aLabel's length, aCount effects of aSize bytes each (the first anExtra bytes longer), and a result of aResultSize bytes."
	1 to: aCount do: [ :i | TesseraOutbox enqueue: (ByteArray new: (i = 1 ifTrue: [ aSize + anExtra ] ifFalse: [ aSize ])) ].
	^ ByteArray new: aResultSize
]

{ #category : #collections }
TesseraShopFixture >> keepList: aCount [
	"An OrderedCollection of 1 to aCount in a field, for the stores into a collection's array."
	large := OrderedCollection new.
	1 to: aCount do: [ :each | large add: each ].
	^ large size
]

{ #category : #collections }
TesseraShopFixture >> putInList: anInteger at: anIndex [
	"A store into the OrderedCollection's array alone: at:put: writes no field of the collection itself."
	large at: anIndex put: anInteger.
	^ anInteger
]

{ #category : #collections }
TesseraShopFixture >> listAt: anIndex [
	^ large at: anIndex
]

{ #category : #collections }
TesseraShopFixture >> replace: aLabel count: anInteger [
	"A store into the Dictionary's array alone — another item under a label it holds, its tally unchanged —, which makes the new item reachable."
	items at: aLabel put: (TesseraItemFixture label: aLabel count: anInteger).
	^ anInteger
]

{ #category : #'work bound' }
TesseraShopFixture >> spin [
	"A turn that never ends, for the work bound (TesseraProfile turnWork; hood item H3): the home stops it at the bound."
	| var n |
	n := 0.
	[ n >= 0 ] whileTrue: [ n := n + 1 ].
	^ n
]

{ #category : #values }
TesseraShopFixture >> returning: aValue [
	^ aValue
]

{ #category : #values }
TesseraShopFixture >> keepAndReturn: aValue [
	large := aValue.
	^ aValue
]

{ #category : #values }
TesseraShopFixture >> large [
	^ large
]

{ #category : #values }
TesseraShopFixture >> storeInto: anArray [
	"Whether a store into anArray, which came as an argument, is refused at once, and its first element afterwards."
	^ { [ anArray at: 1 put: 9. #stored ] on: ImmutableError do: [ :e | e return: #refused ]. anArray first }
]

{ #category : #values }
TesseraShopFixture >> storeIntoLarge [
	"The home changes the Array that it kept."
	large at: 1 put: 9.
	^ large
]

{ #category : #values }
TesseraShopFixture >> isOne: anObject and: another [
	^ anObject == another
]

{ #category : #values }
TesseraShopFixture >> oneArrayTwice [
	| array |
	array := { 1 }.
	^ { array. array }
]

{ #category : #identity }
TesseraShopFixture >> keepNew: aLabel [
	"A new item kept under aLabel; answers the identityHash that it had before it was kept."
	| item hash |
	item := TesseraItemFixture label: aLabel count: 1.
	hash := item identityHash.
	items at: aLabel put: item.
	^ hash
]

{ #category : #identity }
TesseraShopFixture >> keepCopyOf: aLabel under: another by: aSelector [
	"A copy of an item, made by aSelector and kept under another; answers its identityHash."
	| copy hash |
	copy := (items at: aLabel) perform: aSelector.
	hash := copy identityHash.
	items at: another put: copy.
	^ hash
]

{ #category : #identity }
TesseraShopFixture >> hashOf: aLabel [
	^ (items at: aLabel) identityHash
]

{ #category : #identity }
TesseraShopFixture >> make: aCount then: aSelector [
	"Make aCount items, drop them, and perform aSelector."
	aCount timesRepeat: [ TesseraItemFixture new ].
	^ aSelector ifNotNil: [ self perform: aSelector ]
]

{ #category : #identity }
TesseraShopFixture >> makeInAChild: aCount then: aSelector [
	"Make aCount items in a child transaction that is discarded, and perform aSelector."
	[ Transaction atomicNested: [ aCount timesRepeat: [ TesseraItemFixture new ]. Error signal ] ] on: Error do: [ :e | e return: nil ].
	^ aSelector ifNotNil: [ self perform: aSelector ]
]

{ #category : #identity }
TesseraShopFixture >> hashesAroundADiscardedChild [
	"The identityHash of an item made in a child transaction that is discarded, and of the next one."
	| discarded |
	discarded := [ Transaction atomicNested: [ Error signal: TesseraItemFixture new identityHash printString ] ]
		on: Error
		do: [ :e | e return: e messageText ].
	^ { discarded. TesseraItemFixture new identityHash printString }
]

{ #category : #immutability }
TesseraShopFixture >> violate [
	"A violation of §1.1.3: the published root, a mutable object, is not converted in place."
	^ self publishDeeplyImmutable
]

{ #category : #refused }
TesseraShopFixture >> startAFuture [
	^ [ 1 ] future value
]

{ #category : #refused }
TesseraShopFixture >> runOutOfMemory [
	"A tebibyte, more than a heap holds and no more than an object may have: refused at the bound on what a turn allocates. Where a run sets that higher, the kernel ends the process of the turn."
	^ (ByteArray new: (1 bitShift: 40)) size
]

{ #category : #refused }
TesseraShopFixture >> readTheClock [
	^ SystemClock monotonicMillis
]

{ #category : #refused }
TesseraShopFixture >> inAChild: aSelector with: someArguments [
	"A store, and a send of this object's own in a child transaction that ends with an error, which a handler takes; then the code goes on."
	sold := sold + 1.
	[ Transaction atomicNested: [ self perform: aSelector withArguments: someArguments. Error signal ] ] on: Exception do: [ :e | e return: nil ].
	^ sold
]

{ #category : #'work bound' }
TesseraShopFixture >> spinGuarded [
	"spin after a store, inside a handler of every exception and an ensure: block: the bound ends the turn all the same, neither runs, and the store is rolled back (hood item H3: no handler inside the attempt sees it)."
	sold := 7.
	^ [ [ self spin ] on: Exception do: [ :e | e return: -1 ] ] ensure: [ sold := -1 ]
]

{ #category : #'work bound' }
TesseraShopFixture >> hoard [
	"Keep one ByteArray more, again and again: the bound on what a turn allocates is passed with few steps."
	| kept |
	kept := OrderedCollection new.
	[ true ] whileTrue: [ kept add: (ByteArray new: 100000) ]
]

{ #category : #'work bound' }
TesseraShopFixture >> drop: aCount [
	"aCount ByteArrays of 1 MiB, one after the other and none of them kept: each counts all the same."
	aCount timesRepeat: [ ByteArray new: 1048576 ].
	^ aCount
]

{ #category : #'work bound' }
TesseraShopFixture >> hoardGuarded [
	"hoard as spinGuarded spins."
	sold := 7.
	^ [ [ self hoard ] on: Exception do: [ :e | e return: -1 ] ] ensure: [ sold := -1 ]
]

{ #category : #'work bound' }
TesseraShopFixture >> recurse [
	"Call myself, again and again: what grows is the stack, which counts too."
	^ self recurse + 1
]

{ #category : #'work bound' }
TesseraShopFixture >> readARuleThat: aSymbol [
	"The value of a write-once binding whose rule runs in the turn, as its first reader: it never ends (#spins), keeps one ByteArray more again and again (#hoards), or answers 3."
	aSymbol == #spins ifTrue: [ ^ Spinning ].
	aSymbol == #hoards ifTrue: [ ^ Hoarding ].
	^ Three
]

{ #category : #'work bound' }
TesseraShopFixture class >> spinInARule [
	[ true ] whileTrue: [ ]
]

{ #category : #'work bound' }
TesseraShopFixture class >> hoardInARule [
	| kept |
	kept := OrderedCollection new.
	[ true ] whileTrue: [ kept add: (ByteArray new: 100000) ]
]

{ #category : #'work bound' }
TesseraShopFixture >> copyABufferOf: aSize times: aCount [
	"aCount deeply immutable copies of a ByteBuffer of aSize. Then fail: what was copied would be published, and is more than a transition."
	| buffer |
	buffer := ByteBuffer new: aSize.
	aCount timesRepeat: [ buffer deeplyImmutableCopy ].
	^ self error: 'copied'
]

{ #category : #'work bound' }
TesseraShopFixture >> copyTogether: aCount buffersOf: aSize [
	"One deeply immutable copy of an Array that holds aCount ByteBuffers of aSize. Then fail, as copyABufferOf:times: does."
	((1 to: aCount) collect: [ :i | ByteBuffer new: aSize ]) asArray deeplyImmutableCopy.
	^ self error: 'copied'
]

{ #category : #'work bound' }
TesseraShopFixture >> copyAndDiscard: aCount buffersOf: aSize [
	"A new object and a deeply immutable copy of a ByteBuffer of aSize, aCount times, each pair in a child transaction that is discarded, and a last new object: its identityHash tells its serial."
	| buffer |
	buffer := ByteBuffer new: aSize.
	aCount timesRepeat: [
		[ Transaction atomicNested: [ TesseraItemFixture new. buffer deeplyImmutableCopy. Error signal ] ] on: Error do: [ :e | e return: nil ] ].
	^ TesseraItemFixture new identityHash
]

{ #category : #'work bound' }
TesseraShopFixture >> copyAndDiscard: aCount rowsOf: aNumber buffersOf: aSize [
	"A deeply immutable copy of an Array of aNumber ByteBuffers of aSize, aCount times, each in a child transaction that is discarded."
	| row |
	row := ((1 to: aNumber) collect: [ :each | ByteBuffer new: aSize ]) asArray.
	aCount timesRepeat: [
		[ Transaction atomicNested: [ row deeplyImmutableCopy. Error signal ] ] on: Error do: [ :e | e return: nil ] ].
	^ 'copied'
]

{ #category : #'work bound' }
TesseraShopFixture >> copy: aCount timesASetWhoseKeyDoes: aTask [
	"A deeply immutable copy of one Set (setWhoseKeyDoes:), aCount times."
	| set |
	set := self setWhoseKeyDoes: aTask.
	aCount timesRepeat: [ set deeplyImmutableCopy ].
	^ 'copied'
]

{ #category : #'work bound' }
TesseraShopFixture >> discardCopies: aCount ofASetWhoseKeyDoes: aTask [
	"As copy:timesASetWhoseKeyDoes:, each copy in a child transaction that is discarded."
	| set |
	set := self setWhoseKeyDoes: aTask.
	aCount timesRepeat: [
		[ Transaction atomicNested: [ set deeplyImmutableCopy. Error signal ] ] on: Error do: [ :e | e return: nil ] ].
	^ 'copied'
]

{ #category : #'work bound' }
TesseraShopFixture >> setWhoseKeyDoes: aTask [
	"A Set of one key whose class defines its hash, which does aTask each time from now on (TesseraCostlyKeyFixture)."
	| set key |
	set := Set new.
	key := TesseraCostlyKeyFixture new.
	set add: key.
	key task: aTask.
	^ set
]

{ #category : #'work bound' }
TesseraShopFixture >> makeAndCopyInNestedChildren: aSize then: aSelector [
	"Eight new objects and three deeply immutable copies of a ByteBuffer of aSize: an object and a copy by me, two and a copy in a child transaction, three in a child of that, all discarded, and then two objects and a copy. Then aSelector."
	| buffer |
	buffer := ByteBuffer new: aSize.
	TesseraItemFixture new.
	buffer deeplyImmutableCopy.
	[ Transaction atomicNested: [
		2 timesRepeat: [ TesseraItemFixture new ].
		buffer deeplyImmutableCopy.
		[ Transaction atomicNested: [ 3 timesRepeat: [ TesseraItemFixture new ]. Error signal ] ] on: Error do: [ :e | e return: nil ].
		Error signal ] ] on: Error do: [ :e | e return: nil ].
	2 timesRepeat: [ TesseraItemFixture new ].
	buffer deeplyImmutableCopy.
	^ self perform: aSelector
]

{ #category : #'work bound' }
TesseraShopFixture >> copyASetOf: aCount thatDo: anIntegerOrSymbol [
	"A deeply immutable copy of a Set of aCount keys whose class defines their hash. Once they are in it the first has its task."
	| set first |
	set := Set new.
	first := TesseraCostlyKeyFixture new.
	set add: first.
	aCount - 1 timesRepeat: [ set add: TesseraCostlyKeyFixture new ].
	first task: anIntegerOrSymbol.
	^ set deeplyImmutableCopy size
]

{ #category : #'work bound' }
TesseraShopFixture >> copyKeysThatRead: aCount [
	"A deeply immutable copy of a Set of aCount keys, each an Array of an object whose class defines its hash, of its number, and of six Arrays of eight Arrays of eight: the hash of a key reads some 450 things."
	| set |
	set := Set new.
	1 to: aCount do: [ :i | | key |
		key := Array new: 8.
		key at: 1 put: TesseraCostlyKeyFixture new; at: 2 put: i.
		3 to: 8 do: [ :k | | part |
			part := Array new: 8.
			1 to: 8 do: [ :n | part at: n put: (Array new: 8) ].
			key at: k put: part ].
		set add: key ].
	^ set deeplyImmutableCopy size
]

{ #category : #staging }
TesseraShopFixture >> publishCatalogue: aCount of: aSize [
	"TM5's slice 5b2: a deeply immutable catalogue, published with the turn and answered as a live reference — a shelf whose contents are a new Array of aCount entries, each a shelf of its index whose contents are a new Array of aSize bytes and a leaf, a shelf of its index with no contents —, so that a supplier's bundle of it runs breadth-first (§1.2 rule 5): 2 + 3 × aCount objects."
	| entries |
	entries := Array new: aCount.
	1 to: aCount do: [ :i | entries at: i put: (TesseraShelfFixture label: i contents: { ByteArray new: aSize. TesseraShelfFixture label: i contents: nil }) ].
	^ (TesseraShelfFixture label: 'catalogue' contents: entries) publishDeeplyImmutable
]

{ #category : #staging }
TesseraShopFixture >> labelOf: aShelf [
	"A send to an argument, which inside a turn reads the object it names (TesseraStagingTest)."
	^ aShelf label
]

{ #category : #staging }
TesseraShopFixture >> sumOfLabelsIn: aShelf [
	"The sum of the labels of a shelf's entries: a turn that reads an object of another home and, through it, what it reaches (TesseraStagingTest, TM5's slice 5b4)."
	^ aShelf contents inject: 0 into: [ :sum :each | sum + each label ]
]

{ #category : #staging }
TesseraShopFixture >> firstOf: aShelf [
	"A shelf's first entry, an object of the shelf's home, answered as the turn's result (TesseraStagingTest)."
	^ aShelf contents at: 1
]

{ #category : #staging }
TesseraShopFixture >> keepFirstOf: aShelf [
	"Keep a shelf's first entry, an object of the shelf's home, in a field of this home, where it is a stored reference (TesseraStagingTest)."
	large := aShelf contents at: 1.
	^ true
]

{ #category : #staging }
TesseraShopFixture >> comparing: anObject [
	"The object that a field holds, or that a collection in it holds, compared with anObject in every way that must agree (TESSERA §1.1.1): ==, both ways round, =, both ways round, identityHash, and what a Set and an IdentityDictionary find."
	| held set map |
	held := (large isKindOf: Array) ifTrue: [ large first ] ifFalse: [ (large isKindOf: Set) ifTrue: [ large anyOne ] ifFalse: [ large ] ].
	set := (large isKindOf: Set) ifTrue: [ large ] ifFalse: [ Set with: held ].
	map := IdentityDictionary new.
	map at: held put: 1.
	^ { held == anObject. anObject == held. held = anObject. anObject = held. held identityHash = anObject identityHash. set includes: anObject. map includesKey: anObject }
]

{ #category : #staging }
TesseraShopFixture >> refersToItself: anOid timeline: aTimeline [
	"Whether a reference that this code makes to the object of anOid, this object's, is this object."
	| made |
	made := RemoteStandIn for: TesseraShopFixture oid: anOid timeline: aTimeline.
	^ made == self and: [ made = self and: [ self == made and: [ made identityHash = self identityHash ] ] ]
]

{ #category : #staging }
TesseraShopFixture >> keepComparing: anObject in: aSymbol [
	"keep:in:, and comparing: in the same turn, with anObject and with a reference to its object that this turn makes anew: seven answers for each."
	self keep: anObject in: aSymbol.
	^ (self comparing: anObject) , (self comparing: (RemoteStandIn for: TesseraShopFixture oid: anObject oid timeline: anObject timeline))
]

{ #category : #requests }
TesseraShopFixture >> oddState: aSymbol [
	"Leave large in a state that no ordinary method leaves, of the kind that aSymbol names (TesseraHomeTest >> testWhateverATurnLeavesTheHomeGoesOn)."
	aSymbol = #keysOfEveryKind ifTrue: [ large := Dictionary new. large at: 1 put: 1; at: 1.0 put: 2; at: 'a' put: 3; at: #a put: 4; at: nil put: 5; at: 0.0 / 0.0 put: 6; at: 0.0 put: 7; at: -0.0 put: 8 ].
	aSymbol = #aSetOfItself ifTrue: [ large := Set new. large add: large ].
	aSymbol = #aDictionaryOfItself ifTrue: [ large := Dictionary new. large at: large put: large ].
	aSymbol = #aReadOnlyArray ifTrue: [ large := { 1. 2 } asReadOnlyCopy ].
	aSymbol = #aListCutShort ifTrue: [ large := OrderedCollection withAll: (1 to: 200). large removeFirst: 199 ].
	aSymbol = #anEmptiedSet ifTrue: [ large := Set withAll: (1 to: 200). 1 to: 200 do: [ :i | large remove: i ] ].
	aSymbol = #anArray ifTrue: [ large := Array new: 3 ].
	aSymbol = #anArrayResized ifTrue: [ large basicResize: 5 ].
	aSymbol = #halfACharacter ifTrue: [ large := String with: (Character value: 16rD800) ].
	aSymbol = #surrogates ifTrue: [ large := Dictionary new. #(16rD800 16rDFFF 16rFFFD) do: [ :code | large at: (Character value: code) put: code; at: (String with: (Character value: code)) put: code ] ].
	aSymbol = #anotherTimeline ifTrue: [ large := RemoteStandIn for: TesseraItemFixture oid: (ByteArray new: 16) timeline: 99 ].
	^ true
]

{ #category : #values }
TesseraShopFixture >> surrogates [
	"What oddState: #surrogates left: of each of the three code points what its Character names, then how many keys there are and what the text of a surrogate names."
	^ { large at: (Character value: 16rD800). large at: (Character value: 16rDFFF). large at: (Character value: 16rFFFD). large size. large at: (String with: (Character value: 16rFFFD)) }
]

{ #category : #staging }
TesseraShopFixture >> isKept: anObject [
	"Whether the object that large holds, or that its first element is where it is a collection, is anObject; and, of a Set, whether the Set finds it."
	(large isKindOf: Set) ifTrue: [ ^ { large anyOne == anObject. large includes: anObject } ].
	(large isKindOf: TesseraObject) ifTrue: [ ^ { large == anObject } ].
	^ { (large isKindOf: Array) ifTrue: [ large first == anObject ] ifFalse: [ large == anObject ] }
]

{ #category : #staging }
TesseraShopFixture >> keep: anObject in: aSymbol [
	"Keep anObject in a field, by itself, or in a new Array or a new Set there."
	large := aSymbol = #array ifTrue: [ { anObject } ] ifFalse: [ aSymbol = #set ifTrue: [ Set with: anObject ] ifFalse: [ anObject ] ].
	^ true
]

{ #category : #staging }
TesseraShopFixture >> labelOfKept [
	"The label of the shelf keepFirstOf: kept: local state that chooses the object of another home a turn reads (TESSERA §1.2 rule 7; TesseraStagingTest)."
	^ large label
]

{ #category : #staging }
TesseraShopFixture >> relabel: aShelf [
	"A store into an object of another home, deeply immutable where it was staged (TesseraStagingTest)."
	aShelf setLabel: 'relabelled' contents: aShelf contents.
	^ true
]

{ #category : #staging }
TesseraShopFixture >> emptyFirstOf: aShelf [
	"A store into the Array that a shelf of another home holds, deeply immutable where it was staged; answers what the turn then reads there (TesseraStagingTest)."
	aShelf contents at: 1 put: nil.
	^ aShelf contents at: 1
]

{ #category : #staging }
TesseraShopFixture >> keepShelfHolding: anObject [
	"A new mutable shelf whose contents are anObject, kept in large (TesseraHomeTest: at a home whose configuration does not name its class)."
	large := TesseraShelfFixture label: 'kept' contents: anObject.
	^ true
]

{ #category : #staging }
TesseraShopFixture >> publishShelfHolding: anObject [
	"A new shelf whose contents are anObject, published deeply immutable: a frozen graph whose reference to an object of another home takes that object's flag from what was staged (TESSERA §1.1.3; TesseraStagingTest)."
	^ (TesseraShelfFixture label: 'holder' contents: anObject) publishDeeplyImmutable
]

{ #category : #staging }
TesseraShopFixture >> publishChainOf: aCount [
	"TM5's slice 5d1: a deeply immutable chain of aCount shelves, published with the turn and answered as a live reference to the first — each labelled with its place from 1 and holding the next as its contents, the last none —, so that each child's OID is learned only from its parent (§7.2 L2248, a cold chain A → B → C)."
	^ ((aCount to: 1 by: -1) inject: nil into: [ :inner :each | TesseraShelfFixture label: each contents: inner ]) publishDeeplyImmutable
]

{ #category : #staging }
TesseraShopFixture >> sumAlong: aShelf [
	"The sum of the labels along a chain of shelves (publishChainOf:): a turn that reads every member of a declared closure of another home, one after another (TesseraStagingTimeTest; TM5's slice 5d1)."
	^ aShelf contents isNil
		ifTrue: [ aShelf label ]
		ifFalse: [ aShelf label + (self sumAlong: aShelf contents) ]
]

{ #category : #staging }
TesseraShopFixture >> publishMarkedShelf [
	"TM5's slice 5e4b (§7.2 L2291, 'The home's own state first'): one turn publishes a deeply immutable shelf and sets the flag this home's mutable root holds — the shelf kept in large — in the same commit; answers the shelf, a live reference."
	large := (TesseraShelfFixture label: 'marked' contents: nil) publishDeeplyImmutable.
	^ large
]

{ #category : #staging }
TesseraShopFixture >> testIfMarked: anObject [
	"TM5's slice 5e4b (§7.2 L2291): tests anObject's flag only if the flag this home's root holds is set (publishMarkedShelf), #notMarked where it is not, anObject then untested."
	large isNil ifTrue: [ ^ #notMarked ].
	^ anObject isDeeplyImmutable
]

{ #category : #staging }
TesseraShopFixture >> publishBlob: aSize [
	"TM5's slice 5e5c: a deeply immutable shelf labelled 'blob' whose contents are aSize bytes, published with the turn and answered as a live reference — one object of about aSize bytes encoded, so that a stager's fetch whose limit is a share of what the bound has left may not hold it (TesseraFetchWindowTest)."
	^ (TesseraShelfFixture label: 'blob' contents: (ByteArray new: aSize)) publishDeeplyImmutable
]

{ #category : #staging }
TesseraShopFixture >> publishLeaves: aCount [
	"TM5's slice 5e5c: aCount small deeply immutable objects and a root that references them (§7.2 L2317), published with the turn and answered as a live reference to the root — a shelf whose contents are a new Array of aCount leaves, each a shelf labelled with its place from 1 and holding nothing: 2 + aCount objects."
	| leaves |
	leaves := Array new: aCount.
	1 to: aCount do: [ :i | leaves at: i put: (TesseraShelfFixture label: i contents: nil) ].
	^ (TesseraShelfFixture label: 'leaves' contents: leaves) publishDeeplyImmutable
]

{ #category : #staging }
TesseraShopFixture >> publishHolderOf: aShelf [
	"TM5's slice 5e5c: a deeply immutable object of this home that holds references to every entry of aShelf, an object of another home this turn declares for reading (§7.2 L2317) — a shelf labelled 'holder' whose contents are a new Array of them —, published with the turn and answered as a live reference; each entry is held as its object's stored reference and takes its flag from what was staged (TESSERA §1.1.3, §1.1.4)."
	^ (TesseraShelfFixture label: 'holder' contents: (Array withAll: aShelf contents)) publishDeeplyImmutable
]

{ #category : #staging }
TesseraShopFixture >> publishLink: aLabel holding: anObject [
	"TM5's slice 5e6: a deeply immutable shelf labelled aLabel whose contents are anObject — nil, or an object of another home this turn declares for reading —, published with the turn and answered as a live reference: a link of a chain that alternates between two homes (§7.2 L2316, 'A chain behind a lagging replica'), walked by sumAlong:."
	^ (TesseraShelfFixture label: aLabel contents: anObject) publishDeeplyImmutable
]

{ #category : #staging }
TesseraShopFixture >> keep: anObject [
	"Keep anObject, an object of another home, in a field of this home, where it is a stored reference; the turn sends nothing to it, so its request declares nothing (TESSERA §7.2 L2240; TesseraDeclaredQueryTest, TM5's slice 5h1)."
	large := anObject.
	^ true
]

{ #category : #staging }
TesseraShopFixture >> keptLabelsAnd: aLabel [
	"{ the sum of the labels of the kept shelf's entries (keep:). the count of aLabel } — a query whose path a field of this home chooses, which reads a shelf of another home and what it reaches, beside this home's own state (TESSERA §7.2 L2329–L2333; TesseraDeclaredQueryTest, TM5's slice 5h1)."
	^ { self sumOfLabelsIn: large. self countOf: aLabel }
]

{ #category : #staging }
TesseraShopFixture >> isKeptImmutable [
	"The flag test of the object keep: kept (TESSERA §1.1.3; TesseraDeclaredQueryTest, TM5's slice 5h1)."
	^ large isDeeplyImmutable
]

{ #category : #staging }
TesseraShopFixture >> countOfKept: aLabel [
	"The count of aLabel at the shop keep: kept, an object of another home (TESSERA §1.1.4: a query that reaches a declared mutable object fails with CrossHomeQuery; TesseraDeclaredQueryTest, TM5's slice 5h1)."
	^ large countOf: aLabel
]

{ #category : #staging }
TesseraShopFixture >> relabelKept [
	"A store into the shelf keep: kept, which a query reads from its staged copy (TESSERA §1.1.4, R5.6: a query that would store stops with MutationRequiresRequest; TesseraDeclaredQueryTest, TM5's slice 5h1)."
	large setLabel: 'relabelled' contents: large contents.
	^ true
]

{ #category : #staging }
TesseraShopFixture >> emptyFirstOfKept [
	"emptyFirstOf: the shelf keep: kept, which a query reads from its staged copy (TesseraDeclaredQueryTest)."
	^ self emptyFirstOf: large
]

{ #category : #staging }
TesseraShopFixture >> sumOfKept [
	"TM5's slice 5h2: the sum of the labels of the entries of the shelf that large holds, large a holder of another home (keep:, publishShelfHolding:): a query that reads two objects of that home, declared for reading (§7.2 L2347, 'Two deliveries while the key stages')."
	^ self sumOfLabelsIn: large contents
]

{ #category : #staging }
TesseraShopFixture >> keepNewShelf [
	"TM5's slice 5h3: a new mutable shelf of this home, kept in large, into which relabelKept then stores: local state that decides whether a query would mutate (§7.2 L2336)."
	large := TesseraShelfFixture label: 'kept' contents: nil.
	^ true
]

{ #category : #requests }
TesseraShopFixture >> sumOfCountsOf: someLabels [
	"Read each named item twice and answer the sum of their counts: a request that stores into nothing, whose dependency set is the shop, its items' Dictionary and each item read, each once (TESSERA v1.6 §1.3 L582; slice 5q)."
	| var sum |
	sum := 0.
	2 timesRepeat: [ someLabels do: [ :each | sum := sum + (items at: each) count ] ].
	^ sum
]

{ #category : #requests }
TesseraShopFixture >> sumOfCountsThenFail: someLabels [
	"Read the named items, then fail: the rejection records the dependency set of what the turn read (TESSERA v1.6 §1.3 L582–583; slice 5q)."
	^ Error signal: 'counted ' , (self sumOfCountsOf: someLabels) printString
]

{ #category : #requests }
TesseraShopFixture >> keepItems: aCount [
	"An Array of aCount items in a field, labelled 1 to aCount, each with a count of 1: aCount published objects made within the turn's work bound (the dependency bound's case; slice 5q)."
	| list |
	list := Array new: aCount.
	1 to: aCount do: [ :i | list at: i put: (TesseraItemFixture label: i count: 1) ].
	large := list.
	^ aCount
]

{ #category : #requests }
TesseraShopFixture >> sumOfKeptItems: aCount [
	"Read the first aCount items of the kept Array and answer the sum of their counts: a dependency set of the shop, the Array and aCount items (Appendix A L3332, §7.2 L2205; slice 5q)."
	| var sum |
	sum := 0.
	1 to: aCount do: [ :i | sum := sum + (large at: i) count ].
	^ sum
]

{ #category : #operations }
TesseraShopFixture >> kept [
	"What the shop keeps (keep:, keepSelf, holdLarge:): a field read by a copy (TesseraCopyTest) or by a query."
	^ large
]

{ #category : #operations }
TesseraShopFixture >> keepSelf [
	"A cycle: the shop keeps itself (TesseraCopyTest)."
	large := self.
	^ true
]

{ #category : #operations }
TesseraShopFixture >> alias: aLabel as: anotherLabel [
	"Sharing: the item of aLabel also under anotherLabel, one object under two keys (TesseraCopyTest)."
	items at: anotherLabel put: (items at: aLabel).
	^ true
]

{ #category : #refused }
TesseraShopFixture >> readClockThen: aName [
	"An effect that a turn refuses (R5.7), in a block whose cleanup fails (#fail), is refused itself (#refuse), ends the loop of nothing (#leave), or enqueues (#enqueue)."
	sold := sold + 1.
	^ [ SystemClock monotonicMillis ] ensure: [
		aName == #fail ifTrue: [ Error signal: 'closing failed' ].
		aName == #refuse ifTrue: [ SystemClock monotonicMillis ].
		aName == #leave ifTrue: [ ^ 5 ].
		aName == #enqueue ifTrue: [ TesseraOutbox enqueue: 1 ] ]
]

{ #category : #refused }
TesseraShopFixture >> signalPlain [
	"An exception that is no Error, and that nothing here handles."
	sold := sold + 1.
	^ Exception new signal: 'no carrier'
]

{ #category : #refused }
TesseraShopFixture >> readingTheClockAfter: aSelector with: someArguments [
	"A send of this object's own under a handler of errors that reads the clock, which no turn may: so a test sees by the refusal that the handler ran. A message that is not understood is no error of the turn's, and handed on."
	^ [ self perform: aSelector withArguments: someArguments ] on: Error do: [ :e |
		(e isKindOf: MessageNotUnderstood) ifTrue: [ e pass ].
		e return: SystemClock monotonicMillis ]
]

{ #category : #refused }
TesseraShopFixture >> catching: aSelector with: someArguments [
	"A send of this object's own under a handler of errors."
	^ [ self perform: aSelector withArguments: someArguments ] on: Error do: [ :e | e return: #caught ]
]

{ #category : #refused }
TesseraShopFixture >> catchingAny: aSelector with: someArguments [
	"A send of this object's own under a handler of every exception but a Warning."
	^ [ self perform: aSelector withArguments: someArguments ] on: Exception do: [ :e | (e isKindOf: Warning) ifTrue: [ e pass ] ifFalse: [ e return: #caught ] ]
]

{ #category : #requests }
TesseraShopFixture >> pass: aSelector warn: aText [
	"A Warning with a default action of its own (TesseraFussyWarning) that a handler here hands on, by pass or by outer."
	sold := sold + 1.
	^ [ TesseraFussyWarning signal: aText ] on: Warning do: [ :w | w perform: aSelector ]
]

{ #category : #requests }
TesseraShopFixture >> passWarning: aSelector [
	"A Warning that a handler here hands on, by pass or by outer; then the turn goes on."
	| answer |
	answer := [ Warning signal: 'few left' ] on: Warning do: [ :w | w perform: aSelector. #afterOuter ].
	sold := sold + 1.
	^ { answer. sold }
]

{ #category : #refused }
TesseraShopFixture >> passWarningOutOfAChild [
	"A Warning that a handler hands on out of a transaction inside the turn, which is discarded with it."
	^ Transaction atomicNested: [
		sold := sold + 1.
		[ Warning signal: 'few left' ] on: Warning do: [ :w | w pass ] ]
]

{ #category : #effects }
TesseraShopFixture >> tell: anInstruction [
	^ TesseraOutbox enqueue: anInstruction
]

{ #category : #handlers }
TesseraShopFixture >> under: aWay do: aBlock [
	"aBlock's value, or #caught, inside something of an application's that takes what is signalled there, or leaves with a ^ of its own: aWay is #exception, #notification, #set or #resuming, a handler, or #ensure or #curtailed, a cleanup block; #none for nothing around it."
	aWay = #exception ifTrue: [ ^ aBlock on: Exception do: [ :e | e return: #caught ] ].
	aWay = #notification ifTrue: [ ^ aBlock on: Notification do: [ :e | e return: #caught ] ].
	aWay = #set ifTrue: [ ^ aBlock on: ZeroDivide , Notification , Error do: [ :e | e return: #caught ] ].
	aWay = #resuming ifTrue: [ ^ aBlock on: Exception do: [ :e | e isResumable ifTrue: [ e resume: #caught ] ifFalse: [ e return: #caught ] ] ].
	aWay = #ensure ifTrue: [ aBlock ensure: [ ^ #caught ] ].
	aWay = #curtailed ifTrue: [ ^ aBlock ifCurtailed: [ ^ #caught ] ].
	^ aBlock value
]

{ #category : #immutability }
TesseraShopFixture >> testPairsWith: aLabel [
	"The flag test of values that hold an identity object: the published mutable item aLabel, a new collection, a new item before and after it is frozen, and, one value in another, that frozen item and a number."
	| item |
	item := TesseraItemFixture label: 'new' count: 1.
	^ { (TesseraPairFixture first: 1 second: (items at: aLabel)) isDeeplyImmutable.
		(TesseraPairFixture first: OrderedCollection new second: 2) isDeeplyImmutable.
		(TesseraPairFixture first: 1 second: item) isDeeplyImmutable.
		(TesseraPairFixture first: 1 second: item publishDeeplyImmutable) isDeeplyImmutable.
		(TesseraPairFixture first: (TesseraPairFixture first: item second: 3) second: 4) isDeeplyImmutable }
]

{ #category : #immutability }
TesseraShopFixture >> publishPairWith: aLabel new: aBoolean [
	"publishDeeplyImmutable sent to a value that holds the published mutable item aLabel, or a new one where aBoolean is true; whether the item is frozen then."
	| item |
	item := aBoolean ifTrue: [ TesseraItemFixture label: aLabel count: 1 ] ifFalse: [ items at: aLabel ].
	(TesseraPairFixture first: 1 second: item) publishDeeplyImmutable.
	^ item isDeeplyImmutable
]

{ #category : #immutability }
TesseraShopFixture >> copyPairWith: aLabel [
	"deeplyImmutableCopy sent to a value that holds the published mutable item aLabel."
	^ (TesseraPairFixture first: 1 second: (items at: aLabel)) deeplyImmutableCopy isDeeplyImmutable
]

{ #category : #immutability }
TesseraShopFixture >> restockAll: somePairs [
	"somePairs is an Array of { an item. how many }, the item a reference: restock each, and answer their labels."
	^ (somePairs collect: [ :pair | pair first restock: (pair at: 2). pair first label ]) asArray
]

{ #category : #handlers }
TesseraShopFixture >> soldOf: aShop under: aWay [
	"A read of aShop, an object of another home, under aWay (under:do:), which nothing declares."
	^ self under: aWay do: [ aShop sold ]
]

{ #category : #handlers }
TesseraShopFixture >> addSoldOf: aShop under: aWay [
	"soldOf:under:, and then a change of this home, which a turn that is rejected does not make."
	| answer |
	answer := self soldOf: aShop under: aWay.
	sold := sold + 7.
	^ answer
]

{ #category : #handlers }
TesseraShopFixture >> soldOf: aShop inAChildUnder: aWay [
	"soldOf:under: in a transaction inside the turn, which goes on once a handler there has taken the error."
	^ Transaction atomicNested: [ self soldOf: aShop under: aWay ]
]

{ #category : #handlers }
TesseraShopFixture >> tellUnder: aWay [
	"An outbox instruction under aWay; its ordinal."
	^ self under: aWay do: [ TesseraOutbox enqueue: #told ]
]

{ #category : #handlers }
TesseraShopFixture >> freezeUnder: aWay [
	"§1.1.3's three primitives under aWay: { whether a new item was frozen by publishDeeplyImmutable. whether a copy of another one is frozen. what the flag test of the first answered under aWay }."
	| item copy |
	item := TesseraItemFixture label: 'frozen' count: 1.
	self under: aWay do: [ item publishDeeplyImmutable ].
	copy := OrderedCollection new.
	self under: aWay do: [ copy add: (TesseraItemFixture label: 'copied' count: 1) deeplyImmutableCopy ].
	^ { item isDeeplyImmutable. copy first isDeeplyImmutable. self under: aWay do: [ item isDeeplyImmutable ] }
]

{ #category : #handlers }
TesseraShopFixture >> inChild: aSelector with: someArguments leaving: aBoolean [
	"A send of this object's own in a transaction inside the turn (Transaction atomicNested:), which an error discards where aBoolean is true, a handler here taking the error; answers what the send answered, or #discarded."
	^ [ Transaction atomicNested: [ | answer |
		answer := self perform: aSelector withArguments: someArguments.
		aBoolean ifTrue: [ Error signal: 'discard' ].
		answer ] ] on: Error do: [ :e | e return: #discarded ]
]

{ #category : #requests }
TesseraShopFixture >> keepTariffs [
	"Prices by an Array of a label and a count: keys that are equal by what they hold."
	large := Dictionary new.
	#('widget' 'gadget' 'gizmo') do: [ :label | 1 to: 2 do: [ :count | large at: { label. count } put: label size * count ] ].
	^ large size
]

{ #category : #requests }
TesseraShopFixture >> tariff: aLabel for: aCount is: aPrice [
	large at: { aLabel. aCount } put: aPrice.
	^ large size
]

{ #category : #queries }
TesseraShopFixture >> tariff: aLabel for: aCount [
	^ large at: { aLabel. aCount } ifAbsent: [ #none ]
]

{ #category : #requests }
TesseraShopFixture >> keepAKeyOfItself [
	"A Dictionary with a key that the turn changes, once it is placed, into one that holds itself: its hash does not end."
	| key |
	key := Array new: 1.
	large := Dictionary new.
	large at: key put: 1; at: { 'widget'. 1 } put: 2.
	key at: 1 put: key.
	^ large size
]

{ #category : #requests }
TesseraShopFixture >> warn: aText handling: aBoolean [
	"A Warning that nothing here handles, with a handler of the errors of its default action around it or without."
	sold := sold + 1.
	aBoolean ifFalse: [ ^ TesseraFussyWarning signal: aText ].
	^ [ TesseraFussyWarning signal: aText ] on: Error do: [ :e | e return: #handled ]
]

{ #category : #operations }
TesseraShopFixture >> keepTwoCrates [
	"Two crates of equal contents, kept in large: { whether they are equal here. the size of a Set of both } (TesseraRequestsTest)."
	| one another |
	one := TesseraCrateFixture label: 'left' contents: 'apples'.
	another := TesseraCrateFixture label: 'right' contents: 'apples'.
	large := { one. another }.
	^ { one = another. (Set with: one with: another) size }
]

{ #category : #operations }
TesseraShopFixture >> crateAt: anIndex [
	"One of the crates that keepTwoCrates kept."
	^ large at: anIndex
]

{ #category : #staging }
TesseraShopFixture >> publishCrates [
	"A deeply immutable crate whose contents, a Dictionary, have a key that names a second crate, whose own have a key that names a shelf (TesseraStagingTest)."
	| inner |
	inner := TesseraCrateFixture label: 'inner' contents: (Dictionary new at: { TesseraShelfFixture label: 'leaf' contents: nil. 1 } put: 2; yourself).
	^ (TesseraCrateFixture label: 'outer' contents: (Dictionary new at: { inner. 1 } put: 3; yourself)) publishDeeplyImmutable
]

{ #category : #staging }
TesseraShopFixture >> keysOfTheCopyOf: aCrate innerFirst: aBoolean [
	"The deep copy, inside this turn, of publishCrates' two crates, in either order, and of a Dictionary of the turn's own that has aCrate, the request's argument, in its key: whether the argument is a stand-in, whether what the crate names is one, whether a copy is, and what each copied Dictionary answers for its key (TesseraStagingTest)."
	| inner var own var copies outerCopy innerCopy |
	inner := aCrate contents keys asArray first first.
	own := Dictionary new at: { aCrate. 1 } put: 4; yourself.
	copies := (aBoolean ifTrue: [ { inner. own. aCrate } ] ifFalse: [ { aCrate. own. inner } ]) deepCopy.
	own := copies at: 2.
	copies := { copies first. copies last }.
	outerCopy := copies detect: [ :each | each label = 'outer' ].
	innerCopy := copies detect: [ :each | each label = 'inner' ].
	^ {
		aCrate isRemote.
		inner isRemote.
		outerCopy isRemote or: [ innerCopy isRemote ].
		outerCopy contents at: { innerCopy. 1 } ifAbsent: [ #lost ].
		innerCopy contents at: innerCopy contents keys asArray first copy ifAbsent: [ #lost ].
		own at: { outerCopy. 1 } ifAbsent: [ #lost ] }
]

{ #category : #nesting }
TesseraShopFixture >> nest: anInteger around: anObject [
	"anObject in anInteger Arrays, one in the other: each takes two levels of the encoding (edition 18 R2, a tuple)."
	^ (1 to: anInteger) inject: anObject into: [ :inner :i | { inner } ]
]

{ #category : #nesting }
TesseraShopFixture >> sizeOf: anArray [
	^ anArray size
]

{ #category : #nesting }
TesseraShopFixture >> enqueue: anInteger around: anObject [
	TesseraOutbox enqueue: (self nest: anInteger around: anObject).
	^ anInteger
]

{ #category : #nesting }
TesseraShopFixture >> keepLiterals: anInteger around: anObject [
	"A field that holds array literals, which are values: they stand in the object's version, as deep as they nest."
	large := (1 to: anInteger) inject: anObject into: [ :inner :i | { inner } asLiteralArray ].
	^ anInteger
]

{ #category : #nesting }
TesseraShopFixture >> arrayThatHoldsItself [
	| array |
	array := Array new: 1.
	array at: 1 put: array.
	^ array
]

{ #category : #nesting }
TesseraShopFixture >> enqueueAnArrayThatHoldsItself [
	TesseraOutbox enqueue: self arrayThatHoldsItself.
	^ 0
]

{ #category : #nesting }
TesseraShopFixture >> twoToThe: anInteger [
	^ 1 bitShift: anInteger
]

{ #category : #nesting }
TesseraShopFixture >> doubled: anInteger [
	"An Array that holds one Array twice, that one another twice, and so on, anInteger of them: small here, 2^anInteger elements when it is written."
	^ (1 to: anInteger) inject: 7 into: [ :inner :i | { inner. inner } ]
]

{ #category : #nesting }
TesseraShopFixture >> enqueueDoubled: anInteger [
	TesseraOutbox enqueue: (self doubled: anInteger).
	^ 0
]

{ #category : #nesting }
TesseraShopFixture >> keepDoubled: anInteger [
	"The same of array literals, which stand in a field as values."
	large := (1 to: anInteger) inject: 7 into: [ :inner :i | { inner. inner } asLiteralArray ].
	^ 0
]

{ #category : #nesting }
TesseraShopFixture >> bytes: aSize times: anInteger [
	"One ByteArray of aSize, anInteger times in an Array."
	| bytes |
	bytes := ByteArray new: aSize.
	^ (1 to: anInteger) collect: [ :i | bytes ]
]

{ #category : #requests }
TesseraShopFixture >> keepFrozenTariffs [
	"Two tariffs in a Dictionary that is deeply immutable from now on."
	large := (Dictionary new at: { 1. 0 } put: 1; at: { 2. 0 } put: 2; yourself) publishDeeplyImmutable.
	^ large size
]

{ #category : #requests }
TesseraShopFixture >> reenterATariff [
	"Take one key out and put it back, unchanged."
	| key price |
	key := large keys asArray first.
	price := large removeKey: key.
	large at: key put: price.
	^ large size
]

{ #category : #'rebuilt replicas' }
TesseraShopFixture >> renameTariff: aLabel for: aCount to: anotherCount [
	"Change the key of a tariff as a key may be changed: take it out, change it, put it back. Answers what is found under its new contents."
	| key price |
	key := large keys detect: [ :each | each = { aLabel. aCount } ].
	price := large removeKey: key.
	key at: 2 put: anotherCount.
	large at: key put: price.
	^ self tariff: aLabel for: anotherCount
]

{ #category : #'rebuilt replicas' }
TesseraShopFixture >> bendTariff: aLabel for: aCount to: anotherCount [
	"Change a key where it is, and nothing else, as one should not. Answers whether it is still found in this turn, by its old contents or its new ones."
	(large keys detect: [ :each | each = { aLabel. aCount } ]) at: 2 put: anotherCount.
	^ (large includesKey: { aLabel. aCount }) or: [ large includesKey: { aLabel. anotherCount } ]
]

{ #category : #requests }
TesseraShopFixture >> renameTariffAndRehash: aLabel for: aCount to: anotherCount [
	"Change a key where it is, and place all keys anew (HashedCollection >> rehash). Answers what is found under its new contents."
	(large keys detect: [ :each | each = { aLabel. aCount } ]) at: 2 put: anotherCount.
	large rehash.
	^ self tariff: aLabel for: anotherCount
]

{ #category : #'rebuilt replicas' }
TesseraShopFixture >> countOfTariffs [
	^ large size
]

{ #category : #requests }
TesseraShopFixture >> keepTariffOfCrateWith: anArray is: aPrice [
	"A crate with an Array of its own as a key, whose class has the hash of what it contains."
	large ifNil: [ large := Dictionary new ].
	large at: (TesseraCrateFixture label: 'kept' contents: anArray copy) put: aPrice.
	^ aPrice
]

{ #category : #requests }
TesseraShopFixture >> tariffOfCrateWith: anArray [
	^ large at: (TesseraCrateFixture label: 'asked' contents: anArray copy) ifAbsent: [ #none ]
]

{ #category : #requests }
TesseraShopFixture >> changeCrateWith: anArray first: anObject [
	"Take the crate out, change its Array and not itself, and put it back. Answers what is found under its new contents."
	| key price contents |
	key := large keys detect: [ :each | each contents = anArray ].
	price := large removeKey: key.
	contents := key contents.
	contents at: 1 put: anObject.
	large at: key put: price.
	^ self tariffOfCrateWith: contents
]

{ #category : #requests }
TesseraShopFixture >> openTariffs [
	large := Dictionary new.
	^ 0
]

{ #category : #requests }
TesseraShopFixture >> rehashTariffs [
	large rehash.
	^ large size
]

{ #category : #requests }
TesseraShopFixture >> keepBags [
	"A Set of an item and a Dictionary keyed by an Array."
	large := { Set with: (TesseraItemFixture label: 'x' count: 1). Dictionary new at: { 1. 2 } put: 7; yourself }.
	^ 0
]

{ #category : #accessing }
TesseraShopFixture >> bags [
	^ large
]

{ #category : #requests }
TesseraShopFixture >> raiseTariffsBy: anInteger [
	"Another price under each key, or the same where anInteger is 0; the keys stay where they are."
	large keys do: [ :each | large at: each put: (large at: each) + anInteger ].
	^ large size
]

{ #category : #'rebuilt replicas' }
TesseraShopFixture >> openRanking [
	"An empty Dictionary, for prices by rank (TesseraRankedFixture)."
	large := { Dictionary new. nil }.
	^ true
]

{ #category : #'rebuilt replicas' }
TesseraShopFixture >> rankCrates: aCount [
	"A register of ranks, keyed by crates, which are equal by what they hold."
	| ranks |
	ranks := Dictionary new.
	1 to: aCount do: [ :i | ranks at: (TesseraCrateFixture label: 'rank' contents: i) put: 'rank ' , i printString ].
	large at: 2 put: ranks.
	^ aCount
]

{ #category : #'rebuilt replicas' }
TesseraShopFixture >> priceRanks: aCount [
	"A price for each rank, by an object that is equal to every other of the same rank."
	1 to: aCount do: [ :i | large first at: (self ranked: i) put: i * 10 ].
	^ aCount
]

{ #category : #'rebuilt replicas' }
TesseraShopFixture >> ranked: anInteger [
	^ TesseraRankedFixture crate: (TesseraCrateFixture label: 'asked' contents: anInteger) ranks: (large at: 2)
]

{ #category : #'rebuilt replicas' }
TesseraShopFixture >> priceOfRank: anInteger [
	^ large first at: (self ranked: anInteger) ifAbsent: [ #none ]
]

{ #category : #'rebuilt replicas' }
TesseraShopFixture >> tally: aFirst to: aLast [
	"Counts by number, in a Dictionary whose keys are values."
	large isNil ifTrue: [ large := Dictionary new ].
	aFirst to: aLast do: [ :i | large at: i put: 1 ].
	^ large size
]

{ #category : #'rebuilt replicas' }
TesseraShopFixture >> clearTallies [
	"Begin again with one count."
	large removeAll.
	large at: 1 put: 1.
	^ large size
]

{ #category : #'rebuilt replicas' }
TesseraShopFixture >> talliesByWeekday [
	"The sum of the counts of each day of the week, the numbers being days: a walk for each."
	^ ((0 to: 6) collect: [ :day | | var sum |
		sum := 0.
		large keysAndValuesDo: [ :key :each | key \\ 7 = day ifTrue: [ sum := sum + each ] ].
		sum ]) asArray
]

{ #category : #'rebuilt replicas' }
TesseraShopFixture >> rankAndPrice: aCount [
	"openRanking, rankCrates: and priceRanks: in one turn; how many prices it finds."
	self openRanking; rankCrates: aCount; priceRanks: aCount.
	^ ((1 to: aCount) select: [ :i | (self priceOfRank: i) = (i * 10) ]) size
]

{ #category : #requests }
TesseraShopFixture >> openAliasOf: aRank [
	"Crates and their ranks, and in the same Dictionary what is equal by the rank of the second."
	large := Dictionary new.
	1 to: 4 do: [ :i | large at: (TesseraCrateFixture label: 'r' contents: i) put: aRank , i printString ].
	large at: (TesseraRankedFixture crate: (TesseraCrateFixture label: 'q' contents: 2) ranks: large) put: #alias.
	^ self alias
]

{ #category : #requests }
TesseraShopFixture >> rankOneMore: anInteger [
	large at: (TesseraCrateFixture label: 'n' contents: 100 + anInteger) put: anInteger.
	^ self alias
]

{ #category : #accessing }
TesseraShopFixture >> alias [
	^ large at: (TesseraRankedFixture crate: (TesseraCrateFixture label: 'asked' contents: 2) ranks: large) ifAbsent: [ #none ]
]

{ #category : #requests }
TesseraShopFixture >> openStrictly: aRank [
	"prices, keyed by what looks its rank up and signals where there is none, before the ranks."
	| ranks |
	ranks := Dictionary new at: (TesseraCrateFixture label: 'r' contents: 2) put: aRank; yourself.
	large := { Dictionary new at: (TesseraStrictlyRankedFixture crate: (TesseraCrateFixture label: 'q' contents: 2) ranks: ranks) put: #price; yourself. ranks }.
	^ 0
]

{ #category : #requests }
TesseraShopFixture >> strictPriceOfACopy [
	^ self strictPriceIn: large deeplyImmutableCopy
]

{ #category : #accessing }
TesseraShopFixture >> strictPrice [
	^ self strictPriceIn: large
]

{ #category : #accessing }
TesseraShopFixture >> strictPriceIn: aPair [
	^ aPair first at: (TesseraStrictlyRankedFixture crate: (TesseraCrateFixture label: 'asked' contents: 2) ranks: aPair last) ifAbsent: [ #none ]
]

{ #category : #requests }
TesseraShopFixture >> openRankOf: aRank [
	"ranks, keyed by a crate of 1; prices, keyed by what looks up the rank of a crate of 2, which has none."
	| ranks prices |
	ranks := Dictionary new at: (TesseraCrateFixture label: 'r' contents: 1) put: aRank; yourself.
	prices := Dictionary new.
	prices at: (TesseraRankedFixture crate: (TesseraCrateFixture label: 'q' contents: 2) ranks: ranks) put: #price.
	large := { prices. ranks }.
	^ 0
]

{ #category : #requests }
TesseraShopFixture >> moveRank [
	"The crate of 1 is one of 2 now: taken out, changed and put back; so is the key of the prices, which has another hash by it. Answers what is found."
	| ranks crate rank prices held |
	ranks := large at: 2.
	prices := large at: 1.
	held := prices associations.
	held do: [ :each | prices removeKey: each key ].
	crate := ranks keys asArray first.
	rank := ranks removeKey: crate.
	crate setLabel: 'r' contents: 2.
	ranks at: crate put: rank.
	held do: [ :each | prices at: each key put: each value ].
	^ self priceOfMovedRank
]

{ #category : #accessing }
TesseraShopFixture >> priceOfMovedRank [
	^ (large at: 1) at: (TesseraRankedFixture crate: (TesseraCrateFixture label: 'asked' contents: 2) ranks: (large at: 2)) ifAbsent: [ #none ]
]

{ #category : #requests }
TesseraShopFixture >> openStirred [
	items at: #pool put: TesseraKeyStirrer newPool.
	large := TesseraKeyStirrer newRegisters.
	^ 0
]

{ #category : #requests }
TesseraShopFixture >> stir: aCount seed: anInteger [
	"Answers what is found then."
	| stirrer |
	stirrer := TesseraKeyStirrer pool: (items at: #pool) registers: large seed: anInteger.
	stirrer stir: aCount.
	^ stirrer answers
]

{ #category : #accessing }
TesseraShopFixture >> stirredAnswers [
	^ (TesseraKeyStirrer pool: (items at: #pool) registers: large seed: 0) answers
]

{ #category : #values }
TesseraShopFixture >> answerOne: aClaim [
	"An object that cannot leave a home (one:)."
	^ self class one: aClaim
]

{ #category : #values }
TesseraShopFixture >> keepOne: aClaim [
	large := self class one: aClaim.
	^ true
]

{ #category : #values }
TesseraShopFixture class >> one: aClaim [
	"An instance of a subclass of Array (#subclass), or a declared value that claims to be what aClaim names."
	^ aClaim = #subclass
		ifTrue: [ TesseraRowFixture with: 1 with: 2 ]
		ifFalse: [ TesseraLabelFixture claiming: aClaim ]
]

{ #category : #values }
TesseraShopFixture class >> claims [
	^ #(#subclass #isNil #isString #isArray #isSymbol #isCharacter #isInteger #isRemote #kindOf #standIn #structure #class #classNumber #classNil #classFails #isValueNumber)
]

{ #category : #requests }
TesseraShopFixture >> keepMask: aClaim [
	"Publish an item that says aClaim of its class, and answer it."
	large := TesseraMaskFixture claiming: aClaim.
	^ large
]

{ #category : #refused }
TesseraShopFixture >> failWith: aClaim [
	"Fail with an exception that says aClaim of itself."
	^ (TesseraFailureFixture new claim: aClaim; yourself) signal: 'broken'
]

{ #category : #requests }
TesseraShopFixture >> publish: aCount arraysOf: aSize [
	"Publishes one deeply immutable Array of aCount others, each with aSize fields that hold nil."
	((1 to: aCount) collect: [ :i | Array new: aSize ]) asArray publishDeeplyImmutable.
	^ aCount
]

{ #category : #accessing }
TesseraShopFixture >> keepKeyThatHarmsAt: anInteger [
	"Keep a Set with one key whose hash does harm from now on (TesseraHostileKeyFixture)."
	| key |
	key := TesseraHostileKeyFixture new.
	large := Set new.
	large add: key.
	key place: anInteger.
	^ 'kept'
]

{ #category : #accessing }
TesseraShopFixture >> askedOfTheKey [
	"How often the key of keepKeyThatHarmsAt: says that its hash was asked."
	| var asked |
	asked := nil.
	large do: [ :each | asked := each asked ].
	^ asked
]

{ #category : #accessing }
TesseraShopFixture >> copyKeyThatHarmsAt: anInteger [
	"How often the key in a deeply immutable copy of such a Set says that its hash was asked, and that in the Set."
	| set key var copied |
	set := Set new.
	key := TesseraHostileKeyFixture new.
	set add: key.
	key place: anInteger.
	copied := nil.
	set deeplyImmutableCopy do: [ :each | copied := each asked ].
	^ copied * 10 + key asked
]

{ #category : #accessing }
TesseraShopFixture >> hearOfACopiedKeyThatDoes: aTask [
	"The class and the words of the exception that a copy of a Set signals whose key's hash does aTask."
	^ [ (self setWhoseKeyDoes: aTask) deeplyImmutableCopy. 'none' ] on: Error do: [ :e | e return: e class name asString , ' ' , e messageText ]
]
