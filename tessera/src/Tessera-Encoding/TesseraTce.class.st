"I am TESSERA's canonical encoding TCE-1 (edition 16, R1) with the port's float type (decision T12), class side only and pure. encode: takes nil, false, true, an Integer (a bignum, tag 2 or 3, beyond 64 bits), a Float, a ByteArray (a byte string), an Array, or a Dictionary whose keys are unsigned Integers (written in ascending order); every length and integer has the shortest head. A Float is CBOR's binary64 item, major type 7 with additional information 27 and its eight IEEE 754 bytes, and nothing else of floating point: never half or single precision, one NaN (7ff8000000000000, the one NaN ManyTalk has), the two zeros apart. decode: is strict: it refuses text strings, floats of other widths and simple values other than false, true and null, indefinite lengths, tags other than 2 and 3, a map key that is not an unsigned Integer or repeats, and trailing bytes while it reads, and every other non-canonical form — a longer head, keys out of order, a bignum that fits a head or has a leading zero, a NaN with another payload — by encoding its result again and comparing the bytes, as edition 16's reference program does. Refusals are TesseraEncodingError. TESSERA's typed values (R2) and records (R3 to R8) are arrays of these; TesseraValues maps ManyTalk's values onto them."
Class {
	#name : #TesseraTce,
	#superclass : #ValueObject,
	#kind : #abstract,
	#category : 'Tessera-Encoding'
}

{ #category : #encoding }
TesseraTce class >> bytesOf: aPositiveInteger [
	"Its big-endian bytes, with no leading zero byte."
	| var count buffer |
	count := 0.
	[ (aPositiveInteger bitShift: count * -8) > 0 ] whileTrue: [ count := count + 1 ].
	buffer := ByteBuffer new: count.
	1 to: count do: [ :i | buffer at: i put: ((aPositiveInteger bitShift: (count - i) * -8) bitAnd: 255) ].
	^ buffer asByteArray
]

{ #category : #decoding }
TesseraTce class >> decode: aByteArray [
	"The value whose canonical bytes aByteArray is; TesseraEncodingError for anything else."
	| reader value |
	reader := ReadStream on: aByteArray.
	value := self readFrom: reader.
	reader atEnd ifFalse: [ ^ self refuse: 'trailing bytes' ].
	(self encode: value) = aByteArray ifFalse: [ ^ self refuse: 'not the canonical encoding of its value' ].
	^ value
]

{ #category : #encoding }
TesseraTce class >> encode: aValue [
	"The canonical bytes of aValue."
	| writer |
	writer := TesseraByteWriter new.
	self put: aValue on: writer.
	^ writer contents
]

{ #category : #encoding }
TesseraTce class >> put: aValue on: aStream [
	aValue isNil ifTrue: [ ^ aStream nextPut: 246 ].
	aValue == false ifTrue: [ ^ aStream nextPut: 244 ].
	aValue == true ifTrue: [ ^ aStream nextPut: 245 ].
	aValue isInteger ifTrue: [ ^ self putInteger: aValue on: aStream ].
	(aValue isKindOf: Float) ifTrue: [ ^ self putFloat: aValue on: aStream ].
	aValue class == ByteArray ifTrue: [ ^ self putBytes: aValue on: aStream ].
	aValue isArray ifTrue: [
		self putHead: 4 count: aValue size on: aStream.
		^ aValue do: [ :each | self put: each on: aStream ] ].
	aValue class == Dictionary ifTrue: [ ^ self putMap: aValue on: aStream ].
	^ self refuse: 'no canonical encoding for a ' , aValue class name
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
	self putHead: 6 count: (anInteger > 0 ifTrue: [ 2 ] ifFalse: [ 3 ]) on: aStream.
	^ self putBytes: (self bytesOf: magnitude) on: aStream
]

{ #category : #encoding }
TesseraTce class >> putMap: aDictionary on: aStream [
	"Keys are unsigned Integers, each once, in ascending order."
	| keys |
	aDictionary keysDo: [ :key |
		(key isInteger and: [ key >= 0 ]) ifFalse: [ ^ self refuse: 'a map key that is not an unsigned Integer' ] ].
	keys := aDictionary keys asArray sorted.
	self putHead: 5 count: keys size on: aStream.
	keys do: [ :key |
		self put: key on: aStream.
		self put: (aDictionary at: key) on: aStream ]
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
TesseraTce class >> readArray: aCount from: aStream [
	| array |
	array := Array new: aCount.
	1 to: aCount do: [ :i | array at: i put: (self readFrom: aStream) ].
	^ array
]

{ #category : #decoding }
TesseraTce class >> readBytes: aCount from: aStream [
	"A byte string's aCount bytes, taken in one copy (ReadStream >> next:, the collection's copyFrom:to:, ByteArray's primitive since H11), a ByteArray whatever the stream's collection."
	| bytes |
	bytes := aStream next: aCount.
	bytes size = aCount ifFalse: [ ^ self refuse: 'truncated' ].
	^ bytes class == ByteArray ifTrue: [ bytes ] ifFalse: [ bytes asByteArray ]
]

{ #category : #decoding }
TesseraTce class >> readFrom: aStream [
	| initial major info count |
	aStream atEnd ifTrue: [ ^ self refuse: 'truncated' ].
	initial := aStream next.
	major := initial bitShift: -5.
	info := initial bitAnd: 31.
	major = 7 ifTrue: [ ^ self readSimple: info from: aStream ].
	count := self readArgument: info from: aStream.
	major = 0 ifTrue: [ ^ count ].
	major = 1 ifTrue: [ ^ -1 - count ].
	major = 2 ifTrue: [ ^ self readBytes: count from: aStream ].
	major = 3 ifTrue: [ ^ self refuse: 'a text string' ].
	major = 4 ifTrue: [ ^ self readArray: count from: aStream ].
	major = 5 ifTrue: [ ^ self readMap: count from: aStream ].
	^ self readTagged: count from: aStream
]

{ #category : #decoding }
TesseraTce class >> readMap: aCount from: aStream [
	| map |
	map := Dictionary new.
	1 to: aCount do: [ :i | | key |
		key := self readFrom: aStream.
		((key isInteger and: [ key >= 0 ]) and: [ (map includesKey: key) not ])
			ifFalse: [ ^ self refuse: 'a map key that is not an unsigned Integer, or repeated' ].
		map at: key put: (self readFrom: aStream) ].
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
TesseraTce class >> readTagged: aTag from: aStream [
	| content magnitude |
	(aTag = 2 or: [ aTag = 3 ]) ifFalse: [ ^ self refuse: 'a tag other than 2 and 3' ].
	content := self readFrom: aStream.
	content class == ByteArray ifFalse: [ ^ self refuse: 'a bignum whose content is not a byte string' ].
	magnitude := content inject: 0 into: [ :sum :byte | (sum bitShift: 8) + byte ].
	^ aTag = 2 ifTrue: [ magnitude ] ifFalse: [ -1 - magnitude ]
]

{ #category : #decoding }
TesseraTce class >> refuse: aString [
	^ TesseraEncodingError new signal: 'TCE-1 refuses: ' , aString
]

{ #category : #hex }
TesseraTce class >> bytesFromHex: aString [
	"The bytes a hex text writes, two lower-case digits a byte, as edition 16's vectors write them."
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
