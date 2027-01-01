"ByteWriter growth, big-endian integers and UTF-8 code points."
Class {
	#name : #ByteWriterTest,
	#superclass : #TestCase,
	#category : 'Web-Server'
}

{ #category : #tests }
ByteWriterTest >> testGrowsPastItsInitialCapacity [
	| writer contents |
	writer := ByteWriter new.
	self assert: writer isEmpty.
	1 to: 1000 do: [:index | writer nextPut: index \\ 256].
	self assert: writer size equals: 1000.
	contents := writer contents.
	self assert: contents size equals: 1000.
	self assert: (contents at: 1) equals: 1.
	self assert: (contents at: 256) equals: 0.
	self assert: (contents at: 1000) equals: 1000 \\ 256
]

{ #category : #tests }
ByteWriterTest >> testBigEndianIntegers [
	| writer |
	writer := ByteWriter new.
	writer nextPutUint16: 16r0102; nextPutUint32: 16r03040506; nextPutUint64: 16r0708090A0B0C0D0E.
	self assert: writer contents equals: #[1 2 3 4 5 6 7 8 9 10 11 12 13 14]
]

{ #category : #tests }
ByteWriterTest >> testCodePointsAreUtf8 [
	| writer |
	writer := ByteWriter new.
	writer nextPutCodePoint: 16r41; nextPutCodePoint: 16rE9; nextPutCodePoint: 16r20AC; nextPutCodePoint: 16r1F600.
	self assert: writer contents equals: #[65 195 169 226 130 172 240 159 152 128].
	self assert: writer contents utf8Decoded size equals: 4
]

{ #category : #tests }
ByteWriterTest >> testNextPutAllAndUtf8 [
	| writer |
	writer := ByteWriter new.
	writer nextPutAll: #[1 2]; nextPutUtf8: 'ab'.
	self assert: writer contents equals: #[1 2 97 98]
]

{ #category : #tests }
ByteWriterTest >> testContentsStayWhatTheyWere [
	"contents copies once, out of a buffer that goes on being written; and many bytes at once are one copy, past several times the buffer's size too."
	| writer first many |
	writer := ByteWriter new.
	self assert: #[] equals: writer contents.
	writer nextPut: 1; nextPutAll: #[2 3]; nextPutAll: #(4 5); nextPutAll: #[].
	first := writer contents.
	self assert: #[1 2 3 4 5] equals: first.
	many := (1 to: 3000) asArray collect: [ :i | i \\ 256 ].
	writer nextPutAll: many asByteArray.
	self assert: #[1 2 3 4 5] equals: first.
	self assert: first , many asByteArray equals: writer contents.
	self assert: 3005 equals: writer size.
	self should: [ writer nextPutAll: #(6 700) ] raise: Error.
	self assert: 3005 equals: writer contents size
]
