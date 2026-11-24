"Spike (c) of TM0: TESSERA's canonical encoding TCE-1 (edition 16, R1), a subset of CBOR in which every value has exactly one encoding, written in ManyTalk, class side only and pure. encode: takes nil, false, true, an Integer (a bignum, tag 2 or 3, beyond 64 bits), a ByteArray (a byte string), an Array, or a Dictionary whose keys are unsigned Integers (sorted ascending), with the shortest head for every length and integer. decode: is strict as R1 asks: it rejects text strings, floats and other simple values, indefinite lengths, tags other than 2 and 3, a bad or repeated map key and trailing bytes while reading, and every other non-canonical form by encoding its result again and comparing the bytes, as the reference program does. TESSERA's typed values (R2) and records (R3 to R8) are arrays of these; the extension's own encoding comes in TM1."
Class {
	#name : #SpikeTce,
	#superclass : #ValueObject,
	#kind : #abstract,
	#category : 'Tessera-Spikes'
}

{ #category : #vectors }
SpikeTce class >> bytesFromHex: aString [
	"The bytes a vector's hex text writes."
	| buffer |
	buffer := ByteBuffer new: aString size // 2.
	1 to: buffer size do: [ :i |
		buffer at: i put: (((self nibble: (aString at: 2 * i - 1)) bitShift: 4) + (self nibble: (aString at: 2 * i))) ].
	^ buffer asByteArray
]

{ #category : #encoding }
SpikeTce class >> bytesOf: aPositiveInteger [
	"Its big-endian bytes, with no leading zero byte."
	| var count buffer |
	count := 0.
	[ (aPositiveInteger bitShift: count * -8) > 0 ] whileTrue: [ count := count + 1 ].
	buffer := ByteBuffer new: count.
	1 to: count do: [ :i | buffer at: i put: ((aPositiveInteger bitShift: (count - i) * -8) bitAnd: 255) ].
	^ buffer asByteArray
]

{ #category : #decoding }
SpikeTce class >> decode: aByteArray [
	"The value whose canonical TCE-1 bytes aByteArray is; an Error for anything else (R1)."
	| reader value |
	reader := ReadStream on: aByteArray.
	value := self readFrom: reader.
	reader atEnd ifFalse: [ ^ self reject: 'trailing bytes' ].
	(self encode: value) = aByteArray ifFalse: [ ^ self reject: 'not the canonical encoding of its value' ].
	^ value
]

{ #category : #encoding }
SpikeTce class >> encode: aValue [
	"The canonical TCE-1 bytes of aValue (edition 16, R1)."
	| stream |
	stream := WriteStream on: (ByteBuffer new: 64).
	self put: aValue on: stream.
	^ stream contents asByteArray
]

{ #category : #vectors }
SpikeTce class >> nibble: aCharacter [
	^ ('0123456789abcdef' indexOf: aCharacter) - 1
]

{ #category : #encoding }
SpikeTce class >> put: aValue on: aStream [
	aValue isNil ifTrue: [ ^ aStream nextPut: 246 ].
	aValue == false ifTrue: [ ^ aStream nextPut: 244 ].
	aValue == true ifTrue: [ ^ aStream nextPut: 245 ].
	aValue isInteger ifTrue: [ ^ self putInteger: aValue on: aStream ].
	aValue class == ByteArray ifTrue: [ ^ self putBytes: aValue on: aStream ].
	aValue isArray ifTrue: [
		self putHead: 4 count: aValue size on: aStream.
		^ aValue do: [ :each | self put: each on: aStream ] ].
	aValue class == Dictionary ifTrue: [ ^ self putMap: aValue on: aStream ].
	^ self error: 'TCE-1 has no encoding for a ' , aValue class name
]

{ #category : #encoding }
SpikeTce class >> putBytes: aByteArray on: aStream [
	self putHead: 2 count: aByteArray size on: aStream.
	aByteArray do: [ :byte | aStream nextPut: byte ]
]

{ #category : #encoding }
SpikeTce class >> putHead: aMajor count: anInteger on: aStream [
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
SpikeTce class >> putInteger: anInteger on: aStream [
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
SpikeTce class >> putMap: aDictionary on: aStream [
	"Keys are unsigned Integers, each once, in ascending order."
	| keys |
	aDictionary keysDo: [ :key |
		(key isInteger and: [ key >= 0 ]) ifFalse: [ ^ self error: 'TCE-1 map keys are unsigned Integers' ] ].
	keys := aDictionary keys asArray sorted.
	self putHead: 5 count: keys size on: aStream.
	keys do: [ :key |
		self put: key on: aStream.
		self put: (aDictionary at: key) on: aStream ]
]

{ #category : #decoding }
SpikeTce class >> readArgument: anInfo from: aStream [
	| var value |
	anInfo < 24 ifTrue: [ ^ anInfo ].
	anInfo > 27 ifTrue: [ ^ self reject: 'an indefinite length or a reserved head' ].
	value := 0.
	1 to: (1 bitShift: anInfo - 24) do: [ :i |
		aStream atEnd ifTrue: [ ^ self reject: 'truncated' ].
		value := (value bitShift: 8) + aStream next ].
	^ value
]

{ #category : #decoding }
SpikeTce class >> readArray: aCount from: aStream [
	| array |
	array := Array new: aCount.
	1 to: aCount do: [ :i | array at: i put: (self readFrom: aStream) ].
	^ array
]

{ #category : #decoding }
SpikeTce class >> readBytes: aCount from: aStream [
	| buffer |
	buffer := ByteBuffer new: aCount.
	1 to: aCount do: [ :i |
		aStream atEnd ifTrue: [ ^ self reject: 'truncated' ].
		buffer at: i put: aStream next ].
	^ buffer asByteArray
]

{ #category : #decoding }
SpikeTce class >> readFrom: aStream [
	| initial major info count |
	aStream atEnd ifTrue: [ ^ self reject: 'truncated' ].
	initial := aStream next.
	major := initial bitShift: -5.
	info := initial bitAnd: 31.
	major = 7 ifTrue: [
		info = 20 ifTrue: [ ^ false ].
		info = 21 ifTrue: [ ^ true ].
		info = 22 ifTrue: [ ^ nil ].
		^ self reject: 'a float or a simple value other than false, true and null' ].
	count := self readArgument: info from: aStream.
	major = 0 ifTrue: [ ^ count ].
	major = 1 ifTrue: [ ^ -1 - count ].
	major = 2 ifTrue: [ ^ self readBytes: count from: aStream ].
	major = 3 ifTrue: [ ^ self reject: 'a text string' ].
	major = 4 ifTrue: [ ^ self readArray: count from: aStream ].
	major = 5 ifTrue: [ ^ self readMap: count from: aStream ].
	^ self readTagged: count from: aStream
]

{ #category : #decoding }
SpikeTce class >> readMap: aCount from: aStream [
	| map |
	map := Dictionary new.
	1 to: aCount do: [ :i | | key |
		key := self readFrom: aStream.
		((key isInteger and: [ key >= 0 ]) and: [ (map includesKey: key) not ])
			ifFalse: [ ^ self reject: 'a map key that is not an unsigned Integer, or repeated' ].
		map at: key put: (self readFrom: aStream) ].
	^ map
]

{ #category : #decoding }
SpikeTce class >> readTagged: aTag from: aStream [
	| content magnitude |
	(aTag = 2 or: [ aTag = 3 ]) ifFalse: [ ^ self reject: 'a tag other than 2 and 3' ].
	content := self readFrom: aStream.
	content class == ByteArray ifFalse: [ ^ self reject: 'a bignum whose content is not a byte string' ].
	magnitude := content inject: 0 into: [ :sum :byte | (sum bitShift: 8) + byte ].
	^ aTag = 2 ifTrue: [ magnitude ] ifFalse: [ -1 - magnitude ]
]

{ #category : #decoding }
SpikeTce class >> reject: aString [
	^ self error: 'TCE-1 refuses: ' , aString
]
