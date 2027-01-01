"I am TESSERA's canonical encoding TCE-1 (edition 18, R1) with the port's float type (decision T12), class side only and pure. encode: takes nil, false, true, an Integer (a bignum, tag 2 or 3, beyond 64 bits), a Float, a ByteArray (a byte string), an Array, or a Dictionary whose keys are unsigned Integers (written in ascending order); every length and integer has the shortest head. A Float is CBOR's binary64 item, major type 7 with additional information 27 and its eight IEEE 754 bytes, and nothing else of floating point: never half or single precision, one NaN (7ff8000000000000, the one NaN ManyTalk has), the two zeros apart. decode: is strict: it refuses text strings, floats of other widths and simple values other than false, true and null, indefinite lengths, tags other than 2 and 3, a map key that is not an unsigned Integer or repeats, and trailing bytes while it reads, and every other non-canonical form — a longer head, keys out of order, a bignum that fits a head or has a leading zero, a NaN with another payload — by encoding its result again and comparing the bytes, as edition 18's reference program does. The bytes may come from anybody, so nothing they state is believed before it is checked: a count never beyond what the bytes that are left can hold, those that the arrays and maps around it still need set aside; a bignum of at most bignumBytes; arrays and maps at most nestingBound deep, which encode: refuses too. So a decoding allocates no more slots than there are bytes, and its work grows as they do. Refusals are TesseraEncodingError. TESSERA's typed values (R2) and records (R3 to R8) are arrays of these; TesseraValues maps ManyTalk's values onto them."
Class {
	#name : #TesseraTce,
	#superclass : #ValueObject,
	#kind : #abstract,
	#category : 'Tessera-Encoding'
}

{ #category : #bounds }
TesseraTce class >> bignumBytes [
	"R1: the byte string of a bignum has at most 512 bytes, which hold every Integer of R2, of magnitude below 2^4096."
	^ 512
]

{ #category : #encoding }
TesseraTce class >> bytesOf: aPositiveInteger [
	"Its big-endian bytes, with no leading zero byte, taken seven at a time."
	| var rest digits buffer var first |
	digits := OrderedCollection new.
	rest := aPositiveInteger.
	[ rest > 0 ] whileTrue: [
		digits addFirst: (rest bitAnd: 72057594037927935).
		rest := rest bitShift: -56 ].
	buffer := ByteBuffer new: digits size * 7.
	digits doWithIndex: [ :digit :i |
		1 to: 7 do: [ :k | buffer at: i - 1 * 7 + k put: ((digit bitShift: (7 - k) * -8) bitAnd: 255) ] ].
	first := 1.
	[ first <= buffer size and: [ (buffer at: first) = 0 ] ] whileTrue: [ first := first + 1 ].
	^ buffer byteArrayFrom: first to: buffer size
]

{ #category : #bounds }
TesseraTce class >> checkDepth: anInteger [
	"Refuse an array or a map that stands deeper than nestingBound."
	anInteger > self nestingBound ifTrue: [ ^ self refuseBound: 'arrays and maps nested more than ' , self nestingBound printString , ' deep' ]
]

{ #category : #decoding }
TesseraTce class >> decode: aByteArray [
	"The value whose canonical bytes aByteArray is; TesseraEncodingError for anything else."
	^ self decode: aByteArray from: (ReadStream on: aByteArray) depth: 1
]

{ #category : #decoding }
TesseraTce class >> decode: aByteArray elements: aBound [
	"The value whose canonical bytes aByteArray is, whose arrays and maps have at most aBound elements in all, a key and its value counted as two: for bytes of a sender that has proved nothing yet. TesseraEncodingError for anything else, before more than that is read."
	^ self decode: aByteArray from: ((TesseraBoundedReader on: aByteArray) elements: aBound; yourself) depth: 1
]

{ #category : #decoding }
TesseraTce class >> decode: aByteArray under: anInteger [
	"decode: for the bytes of what a record will hold anInteger levels down (encode:under:): it nests that much less deep, or signals TesseraEncodingBoundError."
	^ self decode: aByteArray from: (ReadStream on: aByteArray) depth: anInteger + 1
]

{ #category : #private }
TesseraTce class >> decode: aByteArray from: reader depth: anInteger [
	"The value of the bytes that reader reads, which stands anInteger deep."
	| value |
	value := self readFrom: reader owed: 0 depth: anInteger.
	reader atEnd ifFalse: [ ^ self refuse: 'trailing bytes' ].
	(self encode: value) = aByteArray ifFalse: [ ^ self refuse: 'not the canonical encoding of its value' ].
	^ value
]

{ #category : #encoding }
TesseraTce class >> encode: aValue [
	"The canonical bytes of aValue."
	| writer |
	writer := TesseraByteWriter new.
	self put: aValue on: writer depth: 1.
	^ writer contents
]

{ #category : #encoding }
TesseraTce class >> encode: aValue under: anInteger [
	"The canonical bytes of aValue, which a record will hold anInteger levels down (TESSERA §1.3, 'The bounds of the encoding': a value passes the bounds where its own encoding does, or where a record of A.1 that holds it would; TesseraRecords levelsAroundOutcome, levelsAroundInstruction). So it nests at most nestingBound - anInteger deep, or signals TesseraEncodingBoundError."
	| writer |
	writer := TesseraByteWriter new.
	self put: aValue on: writer depth: anInteger + 1.
	^ writer contents
]

{ #category : #bounds }
TesseraTce class >> nestingBound [
	"R1: arrays and maps stand at most 4,096 deep in each other, the outermost at 1, in whatever is read or written. Reading and writing take a place on the process's stack for each level."
	^ 4096
]

{ #category : #encoding }
TesseraTce class >> put: aValue on: aStream depth: anInteger [
	"Write aValue; an array or a map of it stands anInteger deep."
	aValue isNil ifTrue: [ ^ aStream nextPut: 246 ].
	aValue == false ifTrue: [ ^ aStream nextPut: 244 ].
	aValue == true ifTrue: [ ^ aStream nextPut: 245 ].
	aValue class == SmallInteger ifTrue: [
		^ aValue < 0 ifTrue: [ self putHead: 1 count: -1 - aValue on: aStream ] ifFalse: [ self putHead: 0 count: aValue on: aStream ] ].
	aValue isInteger ifTrue: [ ^ self putInteger: aValue on: aStream ].
	(aValue isKindOf: Float) ifTrue: [ ^ self putFloat: aValue on: aStream ].
	aValue class == ByteArray ifTrue: [ ^ self putBytes: aValue on: aStream ].
	aValue isArray ifTrue: [
		self checkDepth: anInteger.
		self putHead: 4 count: aValue size on: aStream.
		^ aValue do: [ :each | self put: each on: aStream depth: anInteger + 1 ] ].
	aValue class == Dictionary ifTrue: [ ^ self putMap: aValue on: aStream depth: anInteger ].
	^ self refuse: 'no canonical encoding for a ' , (TesseraValues classNameOf: aValue)
]

{ #category : #encoding }
TesseraTce class >> putBytes: aByteArray on: aStream [
	"A byte string's head, then its bytes in one copy (TesseraByteWriter, or any stream with nextPutAll:)."
	self putHead: 2 count: aByteArray size on: aStream.
	aStream nextPutAll: aByteArray
]

{ #category : #encoding }
TesseraTce class >> putFloat: aFloat on: aStream [
	"CBOR's binary64 item (T12): 0xfb and the eight IEEE 754 bytes, big-endian."
	aStream nextPut: 251.
	aFloat ieeeBytes do: [ :byte | aStream nextPut: byte ]
]

{ #category : #encoding }
TesseraTce class >> putHead: aMajor count: anInteger on: aStream [
	"The shortest head of major type aMajor for the length or integer anInteger."
	| width info |
	anInteger < 24 ifTrue: [ ^ aStream nextPut: (aMajor bitShift: 5) + anInteger ].
	width := anInteger < 256
		ifTrue: [ 1 ]
		ifFalse: [ anInteger < 65536 ifTrue: [ 2 ] ifFalse: [ anInteger < 4294967296 ifTrue: [ 4 ] ifFalse: [ 8 ] ] ].
	info := width = 1
		ifTrue: [ 24 ]
		ifFalse: [ width = 2 ifTrue: [ 25 ] ifFalse: [ width = 4 ifTrue: [ 26 ] ifFalse: [ 27 ] ] ].
	aStream nextPut: (aMajor bitShift: 5) + info.
	width to: 1 by: -1 do: [ :i | aStream nextPut: ((anInteger bitShift: (i - 1) * -8) bitAnd: 255) ]
]

{ #category : #encoding }
TesseraTce class >> putInteger: anInteger on: aStream [
	"Major type 0 or 1 within 64 bits, a bignum (tag 2 or 3) beyond."
	| limit magnitude |
	limit := 1 bitShift: 64.
	(anInteger >= 0 and: [ anInteger < limit ]) ifTrue: [ ^ self putHead: 0 count: anInteger on: aStream ].
	(anInteger < 0 and: [ anInteger >= limit negated ]) ifTrue: [ ^ self putHead: 1 count: -1 - anInteger on: aStream ].
	magnitude := anInteger > 0 ifTrue: [ anInteger ] ifFalse: [ -1 - anInteger ].
	magnitude < (1 bitShift: 8 * self bignumBytes) ifFalse: [ ^ self refuseBound: 'a bignum of more than ' , self bignumBytes printString , ' bytes' ].
	self putHead: 6 count: (anInteger > 0 ifTrue: [ 2 ] ifFalse: [ 3 ]) on: aStream.
	^ self putBytes: (self bytesOf: magnitude) on: aStream
]

{ #category : #encoding }
TesseraTce class >> putMap: aDictionary on: aStream depth: anInteger [
	"Keys are unsigned Integers, each once, in ascending order."
	| keys |
	self checkDepth: anInteger.
	aDictionary keysDo: [ :key |
		(key isInteger and: [ key >= 0 ]) ifFalse: [ ^ self refuse: 'a map key that is not an unsigned Integer' ] ].
	keys := aDictionary keys asArray sorted.
	self putHead: 5 count: keys size on: aStream.
	keys do: [ :key |
		self putInteger: key on: aStream.
		self put: (aDictionary at: key) on: aStream depth: anInteger + 1 ]
]

{ #category : #decoding }
TesseraTce class >> readArgument: anInfo from: aStream [
	| var value |
	anInfo < 24 ifTrue: [ ^ anInfo ].
	anInfo > 27 ifTrue: [ ^ self refuse: 'an indefinite length or a reserved head' ].
	value := 0.
	1 to: (1 bitShift: anInfo - 24) do: [ :i |
		aStream atEnd ifTrue: [ ^ self refuse: 'truncated' ].
		value := (value bitShift: 8) + aStream next ].
	^ value
]

{ #category : #decoding }
TesseraTce class >> readArray: aCount from: aStream owed: anotherCount depth: anInteger [
	"An array of aCount elements, each at least a byte long; anotherCount bytes at least belong to what follows it."
	| array |
	self checkDepth: anInteger.
	aCount <= (aStream tesseraLeft - anotherCount) ifFalse: [ ^ self refuse: 'truncated' ].
	(aStream tesseraTake: aCount) ifFalse: [ ^ self refuse: 'more elements than such a message has' ].
	array := Array new: aCount.
	1 to: aCount do: [ :i | array at: i put: (self readFrom: aStream owed: anotherCount + aCount - i depth: anInteger + 1) ].
	^ array
]

{ #category : #decoding }
TesseraTce class >> readBignum: aTag from: aStream [
	"The Integer of the bignum tag aTag: a byte string of at most bignumBytes, folded seven bytes at a time."
	| initial count bytes var sum var digit |
	(aTag = 2 or: [ aTag = 3 ]) ifFalse: [ ^ self refuse: 'a tag other than 2 and 3' ].
	aStream atEnd ifTrue: [ ^ self refuse: 'truncated' ].
	initial := aStream next.
	(initial bitShift: -5) = 2 ifFalse: [ ^ self refuse: 'a bignum whose content is not a byte string' ].
	count := self readArgument: (initial bitAnd: 31) from: aStream.
	count <= self bignumBytes ifFalse: [ ^ self refuseBound: 'a bignum of more than ' , self bignumBytes printString , ' bytes' ].
	bytes := self readBytes: count from: aStream.
	sum := 0.
	digit := 0.
	1 to: count do: [ :i |
		digit := (digit bitShift: 8) + (bytes at: i).
		(count - i) \\ 7 = 0 ifTrue: [
			sum := (sum bitShift: 56) + digit.
			digit := 0 ] ].
	^ aTag = 2 ifTrue: [ sum ] ifFalse: [ -1 - sum ]
]

{ #category : #decoding }
TesseraTce class >> readBytes: aCount from: aStream [
	"A byte string's aCount bytes, taken in one copy (ReadStream >> next:, the collection's copyFrom:to:, ByteArray's primitive since H11), a ByteArray whatever the stream's collection."
	| bytes |
	aCount <= aStream tesseraLeft ifFalse: [ ^ self refuse: 'truncated' ].
	bytes := aStream next: aCount.
	^ bytes class == ByteArray ifTrue: [ bytes ] ifFalse: [ bytes asByteArray ]
]

{ #category : #decoding }
TesseraTce class >> readFrom: aStream owed: aCount depth: anInteger [
	"The next item, an array or a map of which would stand anInteger deep. aCount is how many bytes at least belong to what follows the item: one for each element that the arrays and maps around it still wait for."
	| initial major info count |
	aStream atEnd ifTrue: [ ^ self refuse: 'truncated' ].
	initial := aStream next.
	initial = 246 ifTrue: [ ^ nil ].
	initial < 24 ifTrue: [ ^ initial ].
	major := initial bitShift: -5.
	info := initial bitAnd: 31.
	major = 7 ifTrue: [ ^ self readSimple: info from: aStream ].
	count := self readArgument: info from: aStream.
	major = 0 ifTrue: [ ^ count ].
	major = 1 ifTrue: [ ^ -1 - count ].
	major = 2 ifTrue: [ ^ self readBytes: count from: aStream ].
	major = 3 ifTrue: [ ^ self refuse: 'a text string' ].
	major = 4 ifTrue: [ ^ self readArray: count from: aStream owed: aCount depth: anInteger ].
	major = 5 ifTrue: [ ^ self readMap: count from: aStream owed: aCount depth: anInteger ].
	^ self readBignum: count from: aStream
]

{ #category : #decoding }
TesseraTce class >> readMap: aCount from: aStream owed: anotherCount depth: anInteger [
	"A map of aCount entries, each at least two bytes long; anotherCount bytes at least belong to what follows it."
	| map |
	self checkDepth: anInteger.
	2 * aCount <= (aStream tesseraLeft - anotherCount) ifFalse: [ ^ self refuse: 'truncated' ].
	(aStream tesseraTake: 2 * aCount) ifFalse: [ ^ self refuse: 'more elements than such a message has' ].
	map := Dictionary new.
	1 to: aCount do: [ :i | | key owed |
		owed := anotherCount + (2 * (aCount - i)).
		key := self readFrom: aStream owed: owed + 1 depth: anInteger + 1.
		((key isInteger and: [ key >= 0 ]) and: [ (map includesKey: key) not ])
			ifFalse: [ ^ self refuse: 'a map key that is not an unsigned Integer, or repeated' ].
		map at: key put: (self readFrom: aStream owed: owed depth: anInteger + 1) ].
	^ map
]

{ #category : #decoding }
TesseraTce class >> readSimple: anInfo from: aStream [
	"Major type 7: false, true, null and the binary64 float alone."
	anInfo = 20 ifTrue: [ ^ false ].
	anInfo = 21 ifTrue: [ ^ true ].
	anInfo = 22 ifTrue: [ ^ nil ].
	anInfo = 27 ifTrue: [ ^ Float fromIeeeBytes: (self readBytes: 8 from: aStream) ].
	^ self refuse: 'a simple value other than false, true and null, or a float other than binary64'
]

{ #category : #decoding }
TesseraTce class >> refuse: aString [
	^ TesseraEncodingError new signal: 'TCE-1 refuses: ' , aString
]

{ #category : #bounds }
TesseraTce class >> refuseBound: aString [
	"One of R1's two bounds is passed."
	^ TesseraEncodingBoundError new signal: 'TCE-1 refuses: ' , aString
]

{ #category : #hex }
TesseraTce class >> bytesFromHex: aString [
	"The bytes a hex text writes, two lower-case digits a byte, as edition 18's vectors write them."
	| buffer |
	buffer := ByteBuffer new: aString size // 2.
	1 to: buffer size do: [ :i |
		buffer at: i put: (((self nibble: (aString at: 2 * i - 1)) bitShift: 4) + (self nibble: (aString at: 2 * i))) ].
	^ buffer asByteArray
]

{ #category : #hex }
TesseraTce class >> nibble: aCharacter [
	| value |
	value := ('0123456789abcdef' indexOf: aCharacter) - 1.
	value < 0 ifTrue: [ ^ self refuse: 'a hex text with the character ' , aCharacter printString ].
	^ value
]

{ #category : #hex }
TesseraTce class >> hexOf: aByteArray [
	"The hex text of aByteArray, two lower-case digits a byte, built in one pass (a StringBuilder: a large value, the result bound's, is written in linear time)."
	| digits out |
	digits := '0123456789abcdef'.
	out := StringBuilder new.
	aByteArray do: [ :byte |
		out nextPut: (digits at: (byte bitShift: -4) + 1); nextPut: (digits at: (byte bitAnd: 15) + 1) ].
	^ out contents
]
