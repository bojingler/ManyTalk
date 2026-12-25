"Tessera-Objects against edition 17 (OBJ-01 to OBJ-03) and in a round trip: a graph of remote objects of one home, with an OrderedCollection, a Dictionary, a Set, a supplier and a reference to another home, published into a table, encoded, and installed in a fresh table in reverse order, the state the same; the trace of what a turn made reachable; the allocation block; what cannot be persisted refused."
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
	^ { TesseraStockFixture. TesseraSupplierFixture }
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
	self assert: copiedStock elsewhere = self foreign description: 'a reference to another home stays a stored reference'.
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
