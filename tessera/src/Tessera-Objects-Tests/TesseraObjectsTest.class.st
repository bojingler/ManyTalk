"Tessera-Objects against edition 18 (OBJ-01 to OBJ-03) and in a round trip: a graph of remote objects of one home, with an OrderedCollection, a Dictionary, a Set, a supplier and a reference to another home, published into a table, encoded, and installed in a fresh table in reverse order, the state the same; the trace of what a turn made reachable; the allocation block; what cannot be persisted refused; keys that are equal by what they hold, found in whatever order they are installed."
Class {
	#name : #TesseraObjectsTest,
	#superclass : #TestCase,
	#category : 'Tessera-Objects-Tests'
}

{ #category : #helpers }
TesseraObjectsTest >> bytes: aHexString [
	^ TesseraTce bytesFromHex: aHexString
]

{ #category : #helpers }
TesseraObjectsTest >> classes [
	^ { TesseraStockFixture. TesseraSupplierFixture. TesseraPlaceFixture. TesseraBasketFixture. TesseraPricedFixture. TesseraCountedFixture }
]

{ #category : #helpers }
TesseraObjectsTest >> foreign [
	"A reference to an object of home 9."
	^ TesseraStoredReference oid: (TesseraOids oidOfHome: 9 serial: 42)
]

{ #category : #helpers }
TesseraObjectsTest >> publish: someObjects in: aTable [
	"Register every persistent object someObjects reach, as a turn's publication does (T16)."
	| codec |
	codec := TesseraObjectCodec on: aTable classes: self classes.
	(codec reachableUnpublishedFrom: someObjects) do: [ :each | aTable register: each as: aTable allocateOid ].
	^ codec
]

{ #category : #helpers }
TesseraObjectsTest >> tableOfHome: aHome [
	^ (TesseraHomeTable home: aHome) grantSerials: 1 to: 100; yourself
]

{ #category : #tests }
TesseraObjectsTest >> testAGraphRoundTrips [
	| supplier stock table codec versions copy codecCopy copiedStock again |
	supplier := TesseraSupplierFixture new name: 'acme'; yourself.
	stock := TesseraStockFixture new setCount: 5 supplier: supplier elsewhere: self foreign; yourself.
	table := self tableOfHome: 7.
	codec := self publish: { stock } in: table.
	self assert: table size = 5 description: 'the stock, its supplier, its history, prices and tags'.
	versions := ({ stock. supplier. stock history. stock prices. stock tags } collect: [ :each | codec versionOf: each ]) asArray.
	copy := self tableOfHome: 7.
	codecCopy := TesseraObjectCodec on: copy classes: self classes.
	codecCopy applyAll: versions reversed.
	copiedStock := copy objectAt: (table oidOf: stock).
	self assert: copiedStock class equals: TesseraStockFixture.
	self deny: copiedStock == stock.
	self assert: copiedStock count equals: 5.
	self assert: copiedStock label equals: 'widgets'.
	self assert: copiedStock history asArray equals: #(3 2) asArray.
	self assert: (copiedStock prices at: #chf) equals: 12.
	self assert: (copiedStock tags includes: #new).
	self assert: (copiedStock tags includes: 7).
	self assert: copiedStock supplier name equals: 'acme'.
	self assert: copiedStock supplier == (copy objectAt: (table oidOf: supplier)).
	self assert: copiedStock elsewhere == (RemoteStandIn for: TesseraStockFixture oid: self foreign oid timeline: 1) description: 'a reference to another home is its object''s stand-in, whatever class a stand-in names'.
	again := (versions collect: [ :each | codecCopy versionOf: (copy objectAt: (TesseraObjectVersions oidOf: each)) ]) asArray.
	self
		assert: (versions collect: [ :each | TesseraTce encode: each ]) asArray = (again collect: [ :each | TesseraTce encode: each ]) asArray
		description: 'the installed state encodes to the same bytes'
]

{ #category : #tests }
TesseraObjectsTest >> testTheObjectVectors [
	| o1 o2 one two three |
	o1 := self bytes: '000a0000000000000000000000000001'.
	o2 := self bytes: '000a0000000000000000000000000002'.
	one := TesseraObjectVersions oid: o1 classOid: (self bytes: '00000000000000000000000000000c01') shape: 1 immutable: false format: 0
		named: ((Dictionary new) at: 1 put: 1; at: 2 put: { 6. o2 }; yourself) indexed: nil.
	two := TesseraObjectVersions oid: o2 classOid: (self bytes: '00000000000000000000000000000c02') shape: 1 immutable: true format: 2 named: Dictionary new indexed: 'EUR' utf8Encoded.
	three := TesseraObjectVersions oid: (self bytes: '00000000000000000000000000000a03') classOid: (self bytes: '00000000000000000000000000000c03') shape: 1 immutable: false format: 1
		named: Dictionary new indexed: { 1. nil. { 3. 'x' utf8Encoded } }.
	self assert: (TesseraTce hexOf: (TesseraTce encode: one)) equals: '880150000a00000000000000000000000000015000000000000000000000000000000c01010000a2010102820650000a0000000000000000000000000002f6'.
	self assert: (TesseraTce hexOf: (TesseraObjectVersions checksumOf: one)) equals: '485c0727f20a2e91d216d7492bc2c666'.
	self assert: (TesseraTce hexOf: (TesseraTce encode: two)) equals: '880150000a00000000000000000000000000025000000000000000000000000000000c02010102a043455552'.
	self assert: (TesseraTce hexOf: (TesseraObjectVersions checksumOf: two)) equals: 'cbe567c4a79aa027b42f40d0a1cbd163'.
	self assert: (TesseraTce hexOf: (TesseraTce encode: three)) equals: '88015000000000000000000000000000000a035000000000000000000000000000000c03010001a08301f682034178'.
	self assert: (TesseraTce hexOf: (TesseraObjectVersions checksumOf: three)) equals: 'd7520d018da26d68b2c89e80988af5c6'
]

{ #category : #tests }
TesseraObjectsTest >> testTheTableAllocatesFromItsBlockAndNeverBack [
	| table first |
	table := (TesseraHomeTable home: 7) grantSerials: 10 to: 11; yourself.
	first := table allocateOid.
	self assert: (TesseraOids homeOf: first) equals: 7.
	self assert: (TesseraOids serialOf: first) equals: 10.
	self assert: (TesseraOids serialOf: table allocateOid) equals: 11.
	self should: [ table allocateOid ] raise: TesseraAllocationExhausted.
	table advanceSerialTo: 5.
	self assert: table nextSerial = 12 description: 'the counter never goes back'.
	self should: [ table register: TesseraSupplierFixture new as: (TesseraOids oidOfHome: 8 serial: 1) ] raise: TesseraEncodingError
]

{ #category : #tests }
TesseraObjectsTest >> testTheTraceFindsWhatATurnMadeReachable [
	| table codec stock newcomer found |
	table := self tableOfHome: 7.
	stock := TesseraStockFixture new setCount: 1 supplier: nil elsewhere: nil; yourself.
	codec := self publish: { stock } in: table.
	newcomer := TesseraSupplierFixture new name: 'globex'; yourself.
	stock supplier: newcomer.
	found := codec reachableUnpublishedFrom: { stock }.
	self assert: found size equals: 1.
	self assert: found first == newcomer
]

{ #category : #tests }
TesseraObjectsTest >> testWhatCannotBePersistedIsRefused [
	"A block cannot be persisted; nor can an object the home has not published."
	| table codec stock |
	table := self tableOfHome: 7.
	stock := TesseraStockFixture new setCount: 1 supplier: [ :x | x ] elsewhere: nil; yourself.
	codec := self publish: { stock } in: table.
	self should: [ codec versionOf: stock ] raise: TesseraEncodingError.
	self should: [ codec versionOf: TesseraSupplierFixture new ] raise: TesseraEncodingError
]

{ #category : #tests }
TesseraObjectsTest >> testAnOrdinaryObjectIsNotPersisted [
	"An object of an ordinary class, neither a resident nor one of the five kernel collections, has no place in a home: not in a resident's field, not in a collection, not as an object of its own. The loops over an object's slots count on it (TesseraObjectCodec slotsOf:): an ordinary class can get, lose and move variables while its objects exist (Foundation §28.3), the classes a home stores cannot."
	| table codec stock ordinary kept |
	table := self tableOfHome: 7.
	ordinary := TesseraHomeTable new.
	self deny: ordinary isValue.
	stock := TesseraStockFixture new setCount: 1 supplier: ordinary elsewhere: nil; yourself.
	kept := OrderedCollection with: 1 with: ordinary.
	codec := self publish: { stock. kept } in: table.
	self deny: (codec isPersistent: ordinary).
	self assert: (codec isPersistent: kept).
	self assert: (codec reachableUnpublishedFrom: { stock. kept }) isEmpty.
	{ stock. kept. ordinary } do: [ :each | self should: [ codec versionOf: each ] raise: TesseraEncodingError ]
]

{ #category : #helpers }
TesseraObjectsTest >> registerByContents [
	"A Dictionary whose keys are equal by what they hold, three of each kind that look the same while they are empty; made anew by each call."
	| register |
	register := Dictionary new.
	1 to: 3 do: [ :i |
		register
			at: { i. i + 1 } put: i;
			at: (OrderedCollection with: i) put: 10 + i;
			at: (TesseraPlaceFixture aisle: 'a' shelf: i) put: 20 + i;
			at: { { i. nil }. OrderedCollection with: i with: i } put: 30 + i;
			at: (Dictionary new at: i put: { i }; yourself) put: 40 + i;
			at: { Dictionary new at: { i } put: { i. i }; yourself } put: 50 + i;
			at: (TesseraPlaceFixture aisle: { Dictionary new at: i put: i; yourself } shelf: i) put: 60 + i;
			at: (Set with: i with: 7) put: 70 + i;
			at: { Set with: { i } with: (Set with: i) } put: 80 + i ].
	^ register
]

{ #category : #helpers }
TesseraObjectsTest >> versionsOf: anObject [
	"The versions of anObject, first, and of all it reaches, published as the objects of home 7."
	| table codec objects |
	table := (TesseraHomeTable home: 7) grantSerials: 1 to: 100000; yourself.
	codec := TesseraObjectCodec on: table classes: self classes.
	objects := codec reachableUnpublishedFrom: { anObject }.
	objects do: [ :each | table register: each as: table allocateOid ].
	^ (objects collect: [ :each | codec versionOf: each ]) asArray
]

{ #category : #helpers }
TesseraObjectsTest >> installed: someVersions root: anOid [
	"The object of anOid once someVersions are installed in a fresh table of home 7."
	| table |
	table := self tableOfHome: 7.
	(TesseraObjectCodec on: table classes: self classes) applyAll: someVersions.
	^ table objectAt: anOid
]

{ #category : #helpers }
TesseraObjectsTest >> assert: aDictionary holds: anExpected [
	"Whether aDictionary finds each key of anExpected, by a key that is equal and another object, with an equal value, and holds no more."
	self assert: aDictionary size equals: anExpected size.
	anExpected keysAndValuesDo: [ :key :value | self assert: (aDictionary at: key ifAbsent: [ #lost ]) = value description: 'the key ' , key printString ]
]

{ #category : #tests }
TesseraObjectsTest >> testAKeyIsFoundByWhatItHoldsWhereverItsVersionStands [
	"A Dictionary and a Set place a key by its hash, and an Array, an OrderedCollection, a Set, a Dictionary and a resident that defines = take theirs from what they hold: they are filled before the collection that places them, in whatever order their versions stand (TesseraHashedFill). Installed in a home, copied from another home for a turn, and copied by deeplyImmutableCopy."
	| register versions root tags |
	register := self registerByContents.
	versions := self versionsOf: register.
	root := TesseraObjectVersions oidOf: versions first.
	self assert: (self installed: versions root: root) holds: self registerByContents.
	self assert: (self installed: versions reversed root: root) holds: self registerByContents.
	self
		assert: ((TesseraStagedCodec on: (self tableOfHome: 8) classes: self classes) copiesOf: versions) size
		equals: versions size.
	self
		assert: (((TesseraStagedCodec on: (self tableOfHome: 8) classes: self classes) copiesOf: versions) at: root)
		holds: self registerByContents.
	self
		assert: ((TesseraObjectCodec on: (self tableOfHome: 8) classes: self classes) copyGraphOf: register sharing: [ :each | false ]) first
		holds: self registerByContents.
	tags := self versionsOf: (Set withAll: self registerByContents keys).
	{ tags. tags reversed } do: [ :each | | copy |
		copy := self installed: each root: (TesseraObjectVersions oidOf: tags first).
		self assert: copy size equals: register size.
		self registerByContents keysDo: [ :key | self assert: (copy includes: key) description: 'the member ' , key printString ] ]
]

{ #category : #helpers }
TesseraObjectsTest >> keyOfDepth: anInteger drawing: aBlock [
	"A key drawn with aBlock, which answers a number from 0 up to and without its argument: a small number, or a collection or a place of such keys, at most anInteger deep."
	| kind next |
	kind := aBlock value: (anInteger = 0 ifTrue: [ 1 ] ifFalse: [ 6 ]).
	next := [ self keyOfDepth: anInteger - 1 drawing: aBlock ].
	kind = 0 ifTrue: [ ^ aBlock value: 3 ].
	kind = 1 ifTrue: [ ^ { next value. next value } ].
	kind = 2 ifTrue: [ ^ OrderedCollection with: next value with: next value ].
	kind = 3 ifTrue: [ ^ Dictionary new at: next value put: next value; yourself ].
	kind = 4 ifTrue: [ ^ Set with: next value with: next value ].
	^ TesseraPlaceFixture aisle: next value shelf: (aBlock value: 3)
]

{ #category : #tests }
TesseraObjectsTest >> testKeysOfAnyNestingAreFound [
	"Forty Dictionaries of eight drawn keys each, up to three deep in each other, drawn values beside them: installed from their versions in both orders, each finds the keys that it was made with, and encodes to the same bytes."
	1 to: 40 do: [ :seed | | var state draw drawn versions root |
		state := seed.
		draw := [ :limit | state := state * 1103515245 + 12345 \\ 2147483648. state // 65536 \\ limit ].
		drawn := Dictionary new.
		8 timesRepeat: [ drawn at: (self keyOfDepth: 3 drawing: draw) put: (self keyOfDepth: 2 drawing: draw) ].
		versions := self versionsOf: drawn.
		root := TesseraObjectVersions oidOf: versions first.
		{ versions. versions reversed } do: [ :each | self assert: (self installed: each root: root) holds: drawn ] ]
]

{ #category : #tests }
TesseraObjectsTest >> testAKeyThatCannotBePlacedStaysInItsCollection [
	"A turn may change a key after it has placed it: into one that holds itself, one whose equality takes 2^64 steps (each Array holds the one before it twice), one equal to another, or one whose class's hash fails. Its entry is committed, and is installed without waiting for such a hash and without losing anything: the collection has every key and value, finds those that can be found, and encodes to the same bytes."
	| register members inner endless looping lonely var large broken equal var versions var copy var again var table var codec |
	endless := Array new: 1.
	looping := Dictionary new.
	lonely := Set new.
	large := { 1 }.
	1 to: 64 do: [ :i | large := { large. large } ].
	broken := TesseraPlaceFixture aisle: 'a' shelf: 1.
	equal := { 7 }.
	register := Dictionary new.
	members := Set new.
	inner := Array new: 1.
	register at: endless put: #endless; at: looping put: #looping; at: lonely put: #lonely; at: broken put: #broken; at: equal put: #equal; at: { 8 } put: #eight; at: 'text' put: #text; at: inner put: #large.
	members add: endless; add: lonely; add: inner; add: { 8 }; add: 9.
	endless at: 1 put: endless.
	looping at: 1 put: looping.
	lonely add: lonely.
	inner at: 1 put: large.
	broken setAisle: 'a' shelf: nil.
	equal at: 1 put: 8.
	{ register. members } do: [ :each |
		versions := self versionsOf: each.
		{ versions. versions reversed } do: [ :some |
			copy := self installed: some root: (TesseraObjectVersions oidOf: versions first).
			self assert: copy size equals: each size.
			table := self tableOfHome: 7.
			codec := TesseraObjectCodec on: table classes: self classes.
			codec applyAll: some.
			again := (versions collect: [ :version | codec versionOf: (table objectAt: (TesseraObjectVersions oidOf: version)) ]) asArray.
			self assert: (again collect: [ :version | TesseraTce encode: version ]) asArray = (versions collect: [ :version | TesseraTce encode: version ]) asArray description: 'nothing is lost' ] ].
	copy := self installed: (self versionsOf: register) root: (TesseraObjectVersions oidOf: (self versionsOf: register) first).
	self assert: (copy at: 'text') equals: #text.
	self assert: (#(#equal #eight) includes: (copy at: { 8 })) description: 'one of the two that are equal now'.
	register valuesDo: [ :each | self assert: (copy includes: each) description: each ]
]

{ #category : #tests }
TesseraObjectsTest >> testAHashThatReadsCollectionsIsAskedOnceTheyAreFull [
	"The hash of a resident's class may read anything: here the size of a Set of Arrays and the sums of a Dictionary, keyed by an Array, of an object without an equality of its own. Two such residents that know each other are keys as others are."
	| basket register versions first second |
	basket := [ :n | TesseraBasketFixture number: 1 lines: (Set withAll: ((1 to: n) collect: [ :i | { i } ])) supplier: (TesseraSupplierFixture new name: (Dictionary new at: { 1 } put: n; at: { 2 } put: 1; yourself); yourself) ].
	register := Dictionary new.
	1 to: 6 do: [ :n | register at: (basket value: n) put: n ].
	first := TesseraBasketFixture number: 7 lines: Set new supplier: nil.
	second := TesseraBasketFixture number: 8 lines: Set new supplier: nil.
	first other: second.
	second other: first.
	register at: first put: 7; at: { second } put: 8.
	versions := self versionsOf: register.
	{ versions. versions reversed } do: [ :each | | copy |
		copy := self installed: each root: (TesseraObjectVersions oidOf: versions first).
		self assert: copy size equals: 8.
		1 to: 6 do: [ :n | self assert: (copy at: (basket value: n) ifAbsent: [ #lost ]) equals: n ].
		self assert: (copy at: (TesseraBasketFixture number: 7 lines: Set new supplier: nil) ifAbsent: [ #lost ]) equals: 7.
		self assert: (copy at: { TesseraBasketFixture number: 8 lines: Set new supplier: nil } ifAbsent: [ #lost ]) equals: 8 ].
	self
		assert: (((TesseraObjectCodec on: (self tableOfHome: 8) classes: self classes) copyGraphOf: register sharing: [ :each | false ]) first at: (basket value: 3) ifAbsent: [ #lost ])
		equals: 3
]

{ #category : #tests }
TesseraObjectsTest >> testWhatKeysShareIsHashedOnce [
	"A turn may put many keys that hold one Array, and then store into this a chain of Arrays, each holding the one before it twice. With 17 of them the hash of each key reads 2^18 Arrays, and all 400 together would take minutes, on every replica, each time the Dictionary is installed; but each Array's hash is taken once (TesseraHashedFill hashOf:), and every key has its place. With 20 it reads more than any turn could: such a key is held and enumerated, and has no place. The keys beside them are found either way."
	#(17 20) do: [ :depth | | shared register var chain versions copy |
		shared := Array new: 1.
		register := Dictionary new.
		1 to: 400 do: [ :i | register at: { i. shared } put: i ].
		1 to: 20 do: [ :i | register at: { 'light'. i } put: i negated ].
		chain := { 1 }.
		depth timesRepeat: [ chain := { chain. chain } ].
		shared at: 1 put: chain.
		versions := self versionsOf: register.
		copy := self installed: versions root: (TesseraObjectVersions oidOf: versions first).
		self assert: copy size equals: 420.
		self assert: (copy inject: 0 into: [ :sum :each | sum + each ]) equals: 400 * 401 // 2 - 210.
		1 to: 20 do: [ :i | self assert: (copy at: { 'light'. i } ifAbsent: [ #lost ]) equals: i negated ].
		depth = 17 ifTrue: [ | var asked |
			asked := nil.
			copy keysDo: [ :key | key first = 400 ifTrue: [ asked := key ] ].
			self assert: (copy at: asked ifAbsent: [ #lost ]) equals: 400 ] ]
]

{ #category : #tests }
TesseraObjectsTest >> testAHashPutTogetherFromPartsIsTheKernels [
	"TesseraHashedFill hashOf: does what SequenceableCollection, Set and Dictionary >> hash do, but for asking a part twice: if one of them changes, a key is placed where nobody looks for it."
	| part register samples fill |
	part := { 1. 'two'. #three. 4.5. $6. nil. true. 8. 'the ninth is not read' }.
	register := Dictionary new.
	register at: 1 put: 2; at: part put: 3; at: { part. part } put: 4.
	samples := {
		#() asArray. part. { part. part. { part } }.
		OrderedCollection new. (OrderedCollection withAll: part). (OrderedCollection with: part with: register).
		Dictionary new. register. { register. OrderedCollection with: register }.
		Set new. (Set withAll: { part. 17. #three }). (Set with: register with: (Set with: part)). { Set with: part }.
		17. 'text'. 3/4. ByteBuffer new }.
	fill := TesseraHashedFill on: (TesseraObjectCodec on: (self tableOfHome: 7) classes: self classes).
	2 timesRepeat: [ samples do: [ :each | self assert: (fill hashOf: each) equals: each hash ] ]
]

{ #category : #helpers }
TesseraObjectsTest >> findBeginnings: aGroupCount keysOfEach: aCount [
	"aCount keys with each of aGroupCount beginnings, stored in turn, are found after a fill. The hash of an Array reads its first eight elements: keys that differ only after them have the same one, however many there are, and a fill compares none of them (TesseraKeyTable)."
	| register versions |
	register := Dictionary new.
	1 to: aCount do: [ :i |
		1 to: aGroupCount do: [ :group |
			register at: { 1. 2. 3. 4. 5. 6. 7. group. { i }. Dictionary new at: { i } put: i; yourself } put: group * 1000 + i ] ].
	versions := self versionsOf: register.
	{ versions. versions reversed } do: [ :each | self assert: (self installed: each root: (TesseraObjectVersions oidOf: versions first)) holds: register ]
]

{ #category : #tests }
TesseraObjectsTest >> testManyKeysWithOneHashAreToldApart [
	self findBeginnings: 1 keysOfEach: 250
]

{ #category : #tests }
TesseraObjectsTest >> testKeysOfManyHashesInTurnAreToldApart [
	self findBeginnings: 15 keysOfEach: 16
]

{ #category : #tests }
TesseraObjectsTest >> testATableIsLaidOutAsPlainScanningDoes [
	"Three hundred tables of 6 to 65 drawn keys with a few hashes among them, equal keys too: slot for slot what one scan after the other gives, each key in the first free place from its hash's remainder on."
	1 to: 300 do: [ :seed | | var state draw count table set plain var index |
		state := seed.
		draw := [ :limit | state := state * 1103515245 + 12345 \\ 2147483648. state // 65536 \\ limit ].
		count := 6 + (draw value: 60).
		table := TesseraKeyTable room: count.
		plain := Array new: (TesseraKeyTable capacityFor: count).
		count timesRepeat: [ | key |
			key := draw value: 12.
			table place: key.
			index := key hash \\ plain size + 1.
			[ (plain at: index) isNil ] whileFalse: [ index := index \\ plain size + 1 ].
			plain at: index put: key ].
		set := Set new.
		table installIn: set.
		self assert: set size equals: count.
		self assert: (set instVarAt: 1) = plain description: 'the table drawn with ' , seed printString ]
]

{ #category : #tests }
TesseraObjectsTest >> testAKeyWithoutAPlaceIsOutOfTheWay [
	"A key whose class's = and hash fail is held where hardly any scan meets it, in a table that takes some entries before it grows: the others are removed, and more are added."
	| broken register versions copy |
	broken := TesseraPlaceFixture aisle: 'a' shelf: 1.
	register := Dictionary new.
	register at: broken put: #broken.
	1 to: 9 do: [ :i | register at: { i } put: i ].
	broken setAisle: 'a' shelf: nil.
	versions := self versionsOf: register.
	copy := self installed: versions root: (TesseraObjectVersions oidOf: versions first).
	1 to: 9 do: [ :i | self assert: (copy removeKey: { i }) equals: i ].
	20 to: 32 do: [ :i | copy at: { i } put: i ].
	20 to: 32 do: [ :i | self assert: (copy at: { i }) equals: i ].
	self assert: copy size equals: 14.
	self assert: (copy includes: #broken)
]

{ #category : #tests }
TesseraObjectsTest >> testAKeyThatLooksSomethingUpIsFoundInEachOfTwoDictionaries [
	"Two Dictionaries hold one key, an Array of many values with a resident whose hash looks something up in a third Dictionary, whose keys are residents. Each of forty such pairs finds it in both, whatever is filled first: the versions are installed in both orders (TesseraHashedFill placeLate:)."
	| var first var second var firstReversed var secondReversed |
	first := 0. second := 0. firstReversed := 0. secondReversed := 0.
	1 to: 40 do: [ :shelf | | place prices plan resident key a b versions finds |
		place := TesseraPlaceFixture aisle: 'a' shelf: shelf.
		prices := Dictionary new at: place put: shelf * 7 + 5; yourself.
		plan := (1 to: 8) collect: [ :i | ((1 to: 8) collect: [ :j | i * j ]) asArray ].
		resident := TesseraPricedFixture new setPrices: prices key: place; yourself.
		key := { resident. plan asArray }.
		a := Dictionary new at: key put: #a; yourself.
		b := Dictionary new at: key put: #b; yourself.
		versions := self versionsOf: { a. prices. b }.
		finds := [ :some :index | | root dictionary |
			root := self installed: some root: (TesseraObjectVersions oidOf: versions first).
			dictionary := root at: index.
			(dictionary includesKey: dictionary keys asArray first) ifTrue: [ 1 ] ifFalse: [ 0 ] ].
		first := first + (finds value: versions value: 1).
		second := second + (finds value: versions value: 3).
		firstReversed := firstReversed + (finds value: versions reversed value: 1).
		secondReversed := secondReversed + (finds value: versions reversed value: 3) ].
	self assert: { first. second. firstReversed. secondReversed } equals: { 40. 40. 40. 40 }
]

{ #category : #tests }
TesseraObjectsTest >> testAKeyWithAHashOfItsOwnIsAskedTwiceAtMost [
	"A Dictionary whose key has a hash of its class's own, alone or beside another, is placed, and placed again to see whether a slot moves, since the key might look something up in one of them (TesseraHashedFill placeLate:); none does, and that is the end. Counted is the work: that of two askings of each key and half of one more is enough, and that of one and a half is not."
	| fits one |
	fits := [ :steps :aBlock | [ Transaction atomic: [ Transaction stepLimit: steps during: aBlock ]. true ] on: TransactionFailure do: [ :e | e return: false ] ].
	one := (1 to: 100) detect: [ :each | fits value: each * 10000 value: [ (TesseraCountedFixture aisle: 'a' shelf: 1) hash ] ].
	#(1 2) do: [ :many | | versions installing |
		versions := self versionsOf: ((1 to: many) collect: [ :i | Dictionary new at: (TesseraCountedFixture aisle: 'a' shelf: i) put: i; yourself ]) asArray copy.
		installing := [ self installed: versions root: (TesseraObjectVersions oidOf: versions first) ].
		self assert: (fits value: one * 10000 * many * 5 // 2 value: installing).
		self deny: (fits value: one * 10000 * many * 3 // 2 value: installing) ]
]

{ #category : #tests }
TesseraObjectsTest >> testWhyAStoredClassKeepsItsVariablesIsSaid [
	"Where the kernel's tools look for it: in a pragma of the class side, one String."
	| pragmas |
	pragmas := (Behavior methodOf: (Behavior classOf: TesseraObject) at: #layoutAdvice) pragmas.
	self assert: (pragmas collect: [ :each | each key ]) asArray equals: { #layoutAdvice: }.
	self assert: (pragmas first value first beginsWith: 'may be stored by a TESSERA home')
]

{ #category : #tests }
TesseraObjectsTest >> testAStoredClassIsRefusedOtherVariables [
	"Foundation §28.3: an ordinary class gets, loses, moves and renames variables while its objects exist. A class of a home's objects does not, whatever the change, and the answer is the text of TesseraObject class >> layoutAdvice. The class stays as it was."
	| names header changes |
	names := Behavior allInstanceVariableNamesOf: TesseraStockFixture.
	header := [ :variables |
		'Class { #name : #TesseraStockFixture, #superclass : #TesseraObject, #instVars : [ ' , (', ' join: (variables collect: [ :each | each asString printString ])) , ' ], #category : ''Tessera-Objects-Tests'' }' ].
	changes := {
		{ #(#count #label #history #prices #tags #supplier #elsewhere #weight). nil }.
		{ #(#count #label #history #prices #tags #supplier). nil }.
		{ #(#label #count #history #prices #tags #supplier #elsewhere). nil }.
		{ #(#amount #label #history #prices #tags #supplier #elsewhere). { #count -> #amount } } }.
	changes do: [ :each | | definition classification refusal |
		definition := header value: each first.
		classification := PackageManager classify: (ClassDefinitionReader read: definition) against: TesseraStockFixture.
		self deny: classification newVersionPossible.
		self assert: (classification reason beginsWith: 'the objects of TesseraStockFixture may be stored by a TESSERA home') description: classification reason printString.
		refusal := PackageManager
			apply: (ClassUpdate className: 'TesseraStockFixture' definition: definition comment: nil methods: #() renamed: each last)
			ifRefused: [ :its | its ].
		self assert: refusal tag equals: #refused.
		self assert: (refusal text includesSubstring: 'may be stored by a TESSERA home') description: refusal text.
		self assert: (Behavior allInstanceVariableNamesOf: TesseraStockFixture) equals: names ]
]

{ #category : #tests }
TesseraObjectsTest >> testWhatIsNoValueIsFoundAmongValues [
	"A codec asks each class once whether its objects are values, and passes over neighbours of one class. Persistent objects, a stand-in and an object that cannot be stored are found wherever they stand, between values of the same class and of others; of values none is."
	| table codec inner standIn other holder |
	table := self tableOfHome: 7.
	codec := TesseraObjectCodec on: table classes: self classes.
	inner := OrderedCollection with: 1.
	standIn := RemoteStandIn for: TesseraStockFixture oid: (TesseraOids oidOfHome: 8 serial: 1) timeline: 1.
	other := Object.
	holder := { nil. nil. inner. nil. 1. standIn. 2. 'a'. #a. $a. inner. 1.5. true. other. false. 2 raisedTo: 100. nil }.
	2 timesRepeat: [
		self assert: ((codec identitiesIn: holder) collect: [ :each | holder indexOf: each ]) asArray equals: { 3. 6. 3. 14 } ].
	self assert: (codec identitiesIn: { nil. 1. 'a' }) isEmpty.
	self assert: (codec identitiesIn: (ByteBuffer new: 3)) isEmpty.
	#(nil 1 1.5 'a' #a $a true) do: [ :each | self assert: (codec isValue: each) description: each printString ].
	{ inner. standIn. other. Array new: 1 } do: [ :each | self deny: (codec isValue: each) ]
]

{ #category : #tests }
TesseraObjectsTest >> testWhatTheBudgetCountsOfAField [
	"The values of a version are counted as they are written, the plain ones too, so that one too large is refused before all of it is made (TesseraByteBudget)."
	| table codec array budget |
	table := self tableOfHome: 7.
	codec := TesseraObjectCodec on: table classes: self classes.
	array := { nil. 1. true. 1.5. 'abc'. SmallInteger maxVal. #(4 nil) }.
	table register: array as: table allocateOid.
	budget := TesseraByteBudget of: 1000.
	codec within: budget do: [ codec versionOf: array ].
	self assert: budget taken equals: 1 + 1 + 1 + 9 + 6 + 1 + (3 + 1 + 1).
	self should: [ codec within: (TesseraByteBudget of: 1) do: [ codec versionOf: array ] ] raise: TesseraLengthError
]

{ #category : #tests }
TesseraObjectsTest >> testEveryCodecKnowsAValue [
	"Whichever way a codec was set up (the decoder of a copy has no home's table), it tells a value from an object."
	{ TesseraObjectCodec on: (self tableOfHome: 7) classes: self classes. TesseraObjectCodec new } do: [ :codec |
		self assert: (codec isValue: 3).
		self deny: (codec isValue: (Array new: 1)) ]
]

{ #category : #tests }
TesseraObjectsTest >> testTheLeastEncodedSizeIsNoMoreThanTheEncodedOne [
	"TesseraObjectCodec leastEncodedSizeOf:, by which a home counts a copy before it makes it: never more than edition 18's R3 writes, and for large collections of small things nearly all of it."
	| table codec objects |
	table := self tableOfHome: 7.
	codec := TesseraObjectCodec on: table classes: self classes.
	objects := {
		#() copy. Array new: 3. Array new: 5000. { 1. 2. 3 }. OrderedCollection new. (OrderedCollection new add: 1; yourself).
		Set new. (Set with: 1 with: 2). Dictionary new. (Dictionary new at: 1 put: nil; at: 2 put: nil; yourself).
		ByteBuffer new: 0. ByteBuffer new: 70000. TesseraBasketFixture number: 1 lines: nil supplier: nil }.
	objects do: [ :each | table register: each as: table allocateOid ].
	objects do: [ :each | | least written |
		least := codec leastEncodedSizeOf: each.
		written := (TesseraTce encode: (codec versionOf: each)) size.
		self assert: least <= written description: each class name , ' ' , least printString , ' ' , written printString.
		self assert: written - least < 200 description: each class name , ' ' , least printString , ' ' , written printString ]
]
