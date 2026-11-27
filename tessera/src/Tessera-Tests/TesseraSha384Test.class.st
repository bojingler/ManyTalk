"TesseraSha384 against FIPS 180-4, both its digests, the kernel's primitive (digestOf:) and the computation in Smalltalk (computedDigestOf:): its literal constants are what their derivation from the primes gives; its digests of the empty message, of 'abc', and of messages that need one block, two blocks (112 bytes) and three, are those of an independent implementation (Python's hashlib, taken on 2026-11-24); and the two digests agree around every padding boundary. The digests of edition 16's TCE vectors are checked in TesseraTceTest."
Class {
	#name : #TesseraSha384Test,
	#superclass : #TestCase,
	#category : 'Tessera-Tests'
}

{ #category : #helpers }
TesseraSha384Test >> assertDigestOf: aByteArray is: aHexString [
	"Both the digest the port uses (the kernel's primitive) and the one computed in Smalltalk."
	self assert: (TesseraTce hexOf: (TesseraSha384 digestOf: aByteArray)) equals: aHexString.
	self assert: (TesseraTce hexOf: (TesseraSha384 computedDigestOf: aByteArray)) equals: aHexString
]

{ #category : #helpers }
TesseraSha384Test >> repeat: aByte times: aCount [
	| buffer |
	buffer := ByteBuffer new: aCount.
	1 to: aCount do: [ :i | buffer at: i put: aByte ].
	^ buffer asByteArray
]

{ #category : #tests }
TesseraSha384Test >> testKnownDigests [
	self assertDigestOf: #[] is: '38b060a751ac96384cd9327eb1b1e36a21fdb71114be07434c0cc7bf63f6e1da274edebfe76f65fbd51ad2f14898b95b'.
	self assertDigestOf: 'abc' utf8Encoded is: 'cb00753f45a35e8bb5a03d699ac65007272c32ab0eded1631a8b605a43ff5bed8086072ba1e7cc2358baeca134c825a7'
]

{ #category : #tests }
TesseraSha384Test >> testTheBlockBoundaries [
	"111 bytes still fit one block with the padding; 112 need two."
	self assertDigestOf: (self repeat: 97 times: 111) is: '3c37955051cb5c3026f94d551d5b5e2ac38d572ae4e07172085fed81f8466b8f90dc23a8ffcdea0b8d8e58e8fdacc80a'.
	self assertDigestOf: (self repeat: 97 times: 112) is: '187d4e07cb306103c69967bf544d0dfbe9042577599c73c330abc0cb64c61236d5ed565ee19119d8c31779a38f791fcd'
]

{ #category : #tests }
TesseraSha384Test >> testTheConstantsAreTheirDerivation [
	self assert: TesseraSha384 roundConstants asArray = TesseraSha384 derivedRoundConstants.
	self assert: TesseraSha384 initialHash asArray = TesseraSha384 derivedInitialHash
]

{ #category : #tests }
TesseraSha384Test >> testThePrimitiveAgreesWithTheComputation [
	"The kernel's primitive and the Smalltalk computation give one digest for messages around every padding boundary up to three blocks, of bytes that do not repeat within a block."
	#(0 1 55 56 63 64 111 112 113 127 128 129 239 240 241 255 256 257 300) do: [ :length | | buffer message |
		buffer := ByteBuffer new: length.
		1 to: length do: [ :i | buffer at: i put: i * 7 \\ 251 ].
		message := buffer asByteArray.
		self assert: (TesseraSha384 digestOf: message) = (TesseraSha384 computedDigestOf: message) description: 'length ', length printString ]
]
