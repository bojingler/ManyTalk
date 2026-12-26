"TesseraTce against TESSERA's reproducibility part, edition 18 (spec/TESSERA-A1-edition-18-vectors.json): TCE-01 to TCE-16 encoded byte for byte, their SHA-384 digests as the vector file states them, decoded back; TCE-BAD-01 to TCE-BAD-12 refused, each for its own reason. And the port's float type (decision T12), whose vectors are the port's own: CBOR's binary64 item for 1.5, 0.0, -0.0, infinity and the one NaN, decoded back; half and single precision and a NaN of another payload refused. The float tests skip while Float lacks ieeeBytes (hood item H9)."
Class {
	#name : #TesseraTceTest,
	#superclass : #TestCase,
	#category : 'Tessera-Tests'
}

{ #category : #helpers }
TesseraTceTest >> assertRefused: aHexString named: anId [
	| outcome |
	outcome := [ TesseraTce decode: (self bytes: aHexString). 'accepted' ]
		on: TesseraEncodingError
		do: [ :e | e return: e messageText ].
	self assert: (outcome beginsWith: 'TCE-1 refuses: ') description: anId , ': ' , outcome
]

{ #category : #vectors }
TesseraTceTest >> badVectors [
	"TCE-BAD-01 to TCE-BAD-10: inputs a decoder must refuse."
	^ #('1817' 'a203040102' '6161' 'f93c00' '9f01ff' 'c24101' 'c2420001' 'a201020103' 'c101' '0000')
]

{ #category : #helpers }
TesseraTceTest >> bytes: aHexString [
	^ TesseraTce bytesFromHex: aHexString
]

{ #category : #helpers }
TesseraTceTest >> skipWithoutIeeeBytes [
	(Float canUnderstand: #ieeeBytes)
		ifFalse: [ self skip: 'needs Float >> ieeeBytes and Float class >> fromIeeeBytes: (ADR-T01 H9)' ]
]

{ #category : #vectors }
TesseraTceTest >> tceVectors [
	"TCE-01 to TCE-14: id, value, hex, SHA-384 of the hex's bytes."
	| map |
	map := Dictionary new.
	map at: 3 put: 4; at: 1 put: 2.
	^ {
		{ 'TCE-01'. 0. '00'. 'bec021b4f368e3069134e012c2b4307083d3a9bdd206e24e5f0d86e13d6636655933ec2b413465966817a9c208a11717' }.
		{ 'TCE-02'. 23. '17'. 'e9d93fbaf0a1b2a426fa5deb8ddfda2a79ea8bc59de5617c12614727fe75973a18ff5bcfa20c4b001af77d64771c31ba' }.
		{ 'TCE-03'. 24. '1818'. '36e5d1f4342895f57a3baa9af5369a58bc69f682597f7161b09e09ccb435c448f087e33211c0a206c60f459052ad2399' }.
		{ 'TCE-04'. -1. '20'. '588016eb10045dd85834d67d187d6b97858f38c58c690320c4a64e0c2f92eebd9f1bd74de256e8268815905159449566' }.
		{ 'TCE-05'. (1 bitShift: 64) - 1. '1bffffffffffffffff'. '9fc3e9ec47a5e34c1f8b74e0321384d27f2b0ea95893505b447f01d0f4792b9162593208b79c86bb40edf44bd4ff451c' }.
		{ 'TCE-06'. 1 bitShift: 64. 'c249010000000000000000'. '97cda515521f9bde942b97883eb88867bd6fa1812b7954306ab164febfbde238bae334542dace87f2af483b55ac0eeb6' }.
		{ 'TCE-07'. (1 bitShift: 64) negated. '3bffffffffffffffff'. '817876637a42f4ef718a946b2abfc566a94baf9fb7cd039ee2d21ee24078f1f290097550828bfc3af6d1fc60b11c062b' }.
		{ 'TCE-08'. (1 bitShift: 64) negated - 1. 'c349010000000000000000'. '727cd4d6dc675ca6b3a677f0aa6ed6531f71a664e750dcccd41cf881e42bb3b95965a21a78ac4b28609a22a49aa97f2c' }.
		{ 'TCE-09'. nil. 'f6'. '30ca31901978f4e90ec93f0dbfd04c087e8ff367ae0ca991df9631290133f9ca633efbf5fbb667bdc9c3888165a7a6b4' }.
		{ 'TCE-10'. false. 'f4'. '98e2f9f75893f2238afd48c7a087ba9ec70ea6a6308853066b970fbdd8c665619180bec81ec8484b22bac423e85e8e60' }.
		{ 'TCE-11'. true. 'f5'. 'd4446f8e23ca22e0a59747452d32a1bee70081405c25b16be1208804233712048227001f37b675e55f76c3680a27ec96' }.
		{ 'TCE-12'. #[]. '40'. '0d7bd85ff682db03ea1a3d64ace8a89d5cc253a350ed7ab0de6b3db08d20e8d675c21e9ee402a3e224bfee2f4303cb0d' }.
		{ 'TCE-13'. { 1. { 2. 3 } }. '8201820203'. '28e161672ce8ab8e6bde0aef86dcc41c39ea27c131a0e4e05e2a8e2a0ea475cb373047f4c832f694bd42398f6c41677b' }.
		{ 'TCE-14'. map. 'a201020304'. '27d51883651b4f9305a56a4f9b173b510a9eed73de082fd9c562263d87005fe03f410d7fccc4aa5e9752ed749c1fae97' } }
]

{ #category : #tests }
TesseraTceTest >> testANanOfAnotherPayloadIsRefused [
	"T12: one NaN; a NaN of another payload decodes to the one NaN, whose bytes differ, so it is not canonical."
	self skipWithoutIeeeBytes.
	self assertRefused: 'fb7ff8000000000001' named: 'a NaN with another payload'.
	self assertRefused: 'fbfff8000000000000' named: 'a negative NaN'
]

{ #category : #tests }
TesseraTceTest >> testFloatsAreBinary64Items [
	"T12, the port's own vectors."
	self skipWithoutIeeeBytes.
	{ { 1.5. 'fb3ff8000000000000' }. { 0.0. 'fb0000000000000000' }. { -0.0. 'fb8000000000000000' }.
	  { Float infinity. 'fb7ff0000000000000' }. { Float nan. 'fb7ff8000000000000' } }
		do: [ :vector |
			self
				assert: (TesseraTce encode: (vector at: 1)) = (self bytes: (vector at: 2))
				description: (vector at: 2) , ' is not reproduced' ].
	self assert: (TesseraTce decode: (self bytes: 'fb3ff8000000000000')) = 1.5.
	self assert: (TesseraTce decode: (self bytes: 'fb8000000000000000')) isNegativeZero.
	self deny: (TesseraTce decode: (self bytes: 'fb0000000000000000')) isNegativeZero.
	self assert: (TesseraTce decode: (self bytes: 'fb7ff8000000000000')) isNaN
]

{ #category : #tests }
TesseraTceTest >> testHalfAndSinglePrecisionAreRefused [
	"T12: the binary64 item alone."
	self assertRefused: 'f93c00' named: 'half precision'.
	self assertRefused: 'fa3fc00000' named: 'single precision'
]

{ #category : #tests }
TesseraTceTest >> testTheDecoderRefusesWhatIsNotCanonical [
	self badVectors doWithIndex: [ :hex :index |
		self assertRefused: hex named: 'TCE-BAD-' , index printString ]
]

{ #category : #tests }
TesseraTceTest >> testTheTceVectorsAreReproduced [
	self tceVectors do: [ :vector | | bytes |
		bytes := TesseraTce encode: (vector at: 2).
		self assert: bytes = (self bytes: (vector at: 3)) description: (vector at: 1) , ' is not reproduced'.
		self
			assert: (TesseraSha384 digestOf: bytes) = (self bytes: (vector at: 4))
			description: (vector at: 1) , ': its SHA-384 is not the vector file''s' ]
]

{ #category : #tests }
TesseraTceTest >> testTheTceVectorsDecodeToTheirValues [
	self tceVectors do: [ :vector |
		self
			assert: (TesseraTce decode: (self bytes: (vector at: 3))) = (vector at: 2)
			description: (vector at: 1) , ' does not decode to its value' ]
]

{ #category : #tests }
TesseraTceTest >> testTheByteWriterJoinsPartsInOrder [
	"TesseraByteWriter join: answers its parts' bytes in order as one ByteArray, ByteArrays and ByteBuffers and empty parts among them, and an empty ByteArray when there are no bytes: a store's records, its whole-file reads and a memory disk's appends are joined so, each part copied by one primitive, where ByteArray's , adds byte by byte (2026-12-08)."
	| joined |
	joined := TesseraByteWriter join: { #[1 2 3]. #[]. #[7 8] asByteBuffer. #[9] }.
	self assert: joined isByteArray.
	self assert: joined equals: #[1 2 3 7 8 9].
	self assert: (TesseraByteWriter join: #()) equals: #[].
	self assert: (TesseraByteWriter join: { #[]. #[] }) equals: #[].
	self assert: (TesseraByteWriter join: (OrderedCollection with: #[4] with: #[5 6])) equals: #[4 5 6]
]

{ #category : #'tests - bytes from outside' }
TesseraTceTest >> testACountBeyondTheBytesIsRefused [
	"Nothing a head claims is reserved before the bytes that are left were asked: an array of 2^32 elements in nine bytes, of 2^63, a map and a byte string of as many; nor where each of 26,000 arrays in each other claims nearly all that is left."
	| buffer count |
	#('9b0000000100000000' '9b8000000000000000' '9bffffffffffffffff' 'bb0000000100000000' 'bbffffffffffffffff' '5b8000000000000000' '8181' '830101' '820182' 'a101' 'a2010203' '9a00000002' '42ff' 'c2' 'c258')
		do: [ :hex | self assertRefused: hex named: hex ].
	count := 26000.
	buffer := ByteBuffer new: count * 5 withAll: 246.
	0 to: count - 1 do: [ :i | | left |
		left := count - i * 5 - 5.
		buffer at: i * 5 + 1 put: 16r9A; at: i * 5 + 2 put: 0; at: i * 5 + 3 put: (left bitShift: -16); at: i * 5 + 4 put: ((left bitShift: -8) bitAnd: 255); at: i * 5 + 5 put: (left bitAnd: 255) ].
	self should: [ TesseraTce decode: buffer asByteArray ] raise: TesseraEncodingError
]

{ #category : #'tests - bytes from outside' }
TesseraTceTest >> testABignumIsAsWideAsAnIntegerMayBe [
	"512 bytes, for a magnitude below 2^4096 (R2), and not one more, read or written; a long one is refused before it is read."
	| widest buffer |
	widest := (1 bitShift: 4096) - 1.
	{ widest. widest negated. 1 bitShift: 64. (1 bitShift: 64) negated - 1. (1 bitShift: 448) - 1. 1 bitShift: 448. (1 bitShift: 4088) + 255 } do: [ :each |
		self assert: (TesseraTce decode: (TesseraTce encode: each)) = each description: 'an Integer of ' , each printString size printString , ' digits does not come back' ].
	self should: [ TesseraTce encode: widest + 1 ] raise: TesseraEncodingError.
	self should: [ TesseraTce encode: widest negated - 2 ] raise: TesseraEncodingError.
	self assertRefused: 'c2590201' , (TesseraTce hexOf: (ByteBuffer new: 513 withAll: 1) asByteArray) named: '513 bytes'.
	buffer := ByteBuffer new: 131060 withAll: 255.
	buffer at: 1 put: 16rC2; at: 2 put: 16r5A; at: 3 put: 0; at: 4 put: 1; at: 5 put: 255; at: 6 put: 238.
	self should: [ TesseraTce decode: buffer asByteArray ] raise: TesseraEncodingError
]

{ #category : #'tests - bytes from outside' }
TesseraTceTest >> testNestingHasABound [
	"As deep as nestingBound both ways and no deeper (edition 18, R1), whatever arrays, maps and a tag before a tag are nested."
	| nested bound |
	bound := TesseraTce nestingBound.
	nested := [ :depth | (ByteBuffer new: depth withAll: 16r81) asByteArray , #[1] ].
	self assert: (TesseraTce encode: (TesseraTce decode: (nested value: bound))) equals: (nested value: bound).
	self should: [ TesseraTce decode: (nested value: bound + 1) ] raise: TesseraEncodingError.
	self should: [ TesseraTce encode: { TesseraTce decode: (nested value: bound) } ] raise: TesseraEncodingError.
	self should: [ TesseraTce decode: (ByteBuffer new: 131072 withAll: 16r81) asByteArray ] raise: TesseraEncodingError.
	self should: [ TesseraTce decode: (ByteBuffer new: 131072 withAll: 16rC2) asByteArray ] raise: TesseraEncodingError.
	self should: [ TesseraTce decode: ((1 to: 20000) inject: (ByteBuffer new: 40000 withAll: 0) into: [ :all :i | all at: 2 * i - 1 put: 16rA1. all ]) asByteArray ] raise: TesseraEncodingError
]

{ #category : #vectors }
TesseraTceTest >> testTheVectorsAtTheBounds [
	"TCE-15, TCE-16, TCE-BAD-11 and TCE-BAD-12 of edition 18: a bignum of 512 bytes and arrays nested 4,096 deep come back as they are, a bignum of 513 bytes and arrays one level deeper are refused. The nested ones are 81 repeated, then 80."
	| widest nested deepest |
	widest := TesseraTce encode: (1 bitShift: 4096) - 1.
	self assert: widest equals: #[16rC2 16r59 2 0] , (ByteBuffer new: 512 withAll: 255) asByteArray.
	self assert: (TesseraTce hexOf: (TesseraSha384 digestOf: widest)) equals: '52557564affdfaee934e839e02b6647016174c892e6037f9f84f5b07ee8bb2f0a50e2ee50977322cc7daa55d22db953b'.
	self assert: (TesseraTce decode: widest) equals: (1 bitShift: 4096) - 1.
	nested := [ :count | (ByteBuffer new: count withAll: 16r81) asByteArray , #[16r80] ].
	deepest := nested value: 4095.
	self assert: (TesseraTce hexOf: (TesseraSha384 digestOf: deepest)) equals: '28c1d88dd90124436523d1b9ce6210b7be68e3af5eb28930594b76896b25079cce45f6d2549c23ade37c772251773a7e'.
	self assert: (TesseraTce encode: (TesseraTce decode: deepest)) equals: deepest.
	self should: [ TesseraTce decode: #[16rC2 16r59 2 1 1] , (ByteBuffer new: 512 withAll: 0) asByteArray ] raise: TesseraEncodingBoundError.
	self should: [ TesseraTce decode: (nested value: 4096) ] raise: TesseraEncodingBoundError
]

{ #category : #vectors }
TesseraTceTest >> testAValueThatRecordsHoldLeavesThemRoom [
	"encode:under: and decode:under: take a value nested nestingBound deep less the levels around it and none deeper, so that the record that holds it so far down is within R1's bound (TESSERA §1.3)."
	| nested |
	nested := [ :depth | (1 to: depth - 1) inject: #() asArray into: [ :inner :i | { inner } ] ].
	#(0 1 3) do: [ :levels | | exact |
		exact := nested value: TesseraTce nestingBound - levels.
		self assert: (TesseraTce encode: exact under: levels) equals: (TesseraTce encode: exact).
		self assert: (TesseraTce encode: (TesseraTce decode: (TesseraTce encode: exact) under: levels)) equals: (TesseraTce encode: exact).
		self assert: (TesseraTce encode: ((1 to: levels) inject: exact into: [ :inner :i | { inner } ])) size equals: TesseraTce nestingBound.
		self should: [ TesseraTce encode: { exact } under: levels ] raise: TesseraEncodingBoundError.
		levels > 0 ifTrue: [ self should: [ TesseraTce decode: (TesseraTce encode: { exact }) under: levels ] raise: TesseraEncodingBoundError ] ]
]

{ #category : #'tests - bytes from outside' }
TesseraTceTest >> testNoFalsificationIsTakenIll [
	"A decoder answers or refuses, whatever stands where."
	| map |
	map := Dictionary new.
	map at: 1 put: { 1. #[1 2]. nil }; at: 300 put: (1 bitShift: 70).
	self
		assert: (TesseraFalsifier
			refutationsOf: { { 'a structure'. TesseraTce encode: { 1. -5. 1.5. #[1 2 3]. { true. false. nil }. map. { { { 1 bitShift: 200 } } } } } }
			refusing: { TesseraEncodingError }
			do: [ :bytes | TesseraTce decode: bytes ])
		equals: ''
]
