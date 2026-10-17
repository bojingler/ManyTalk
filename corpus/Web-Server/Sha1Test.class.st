"The SHA-1 test vectors of RFC 3174 (its sha1test.c) and FIPS 180-1, plus the digest the WebSocket handshake example of RFC 6455 section 1.3 relies on. The million-byte vector is omitted because it is slow in an interpreter."
Class {
	#name : #Sha1Test,
	#superclass : #TestCase,
	#category : 'Web-Server'
}

{ #category : #tests }
Sha1Test >> testEmptyMessage [
	self assert: (Sha1 hexDigest: #[]) equals: 'da39a3ee5e6b4b0d3255bfef95601890afd80709'
]

{ #category : #tests }
Sha1Test >> testAbc [
	self assert: (Sha1 hexDigest: 'abc' utf8Encoded) equals: 'a9993e364706816aba3e25717850c26c9cd0d89d'
]

{ #category : #tests }
Sha1Test >> testFiftySixBytesPadToTwoBlocks [
	self assert: (Sha1 hexDigest: 'abcdbcdecdefdefgefghfghighijhijkijkljklmklmnlmnomnopnopq' utf8Encoded) equals: '84983e441c3bd26ebaae4aa1f95129e5e54670f1'
]

{ #category : #tests }
Sha1Test >> testTenRepetitionsOfSixtyFourBytes [
	| var text |
	text := ''.
	10 timesRepeat: [ text := text, '0123456701234567012345670123456701234567012345670123456701234567' ].
	self assert: text size equals: 640.
	self assert: (Sha1 hexDigest: text utf8Encoded) equals: 'dea356a2cddd90c7a7ecedc5ebb563934f460452'
]

{ #category : #tests }
Sha1Test >> testQuickBrownFox [
	self assert: (Sha1 hexDigest: 'The quick brown fox jumps over the lazy dog' utf8Encoded) equals: '2fd4e1c67a2d28fced849ee1bb76e7391b93eb12'
]

{ #category : #tests }
Sha1Test >> testWebSocketHandshakeDigest [
	"RFC 6455 section 1.3: the client key concatenated with the GUID."
	| digest |
	digest := Sha1 digest: 'dGhlIHNhbXBsZSBub25jZQ==258EAFA5-E914-47DA-95CA-C5AB0DC85B11' utf8Encoded.
	self assert: digest size equals: 20.
	self assert: digest equals: #[179 122 79 44 192 98 79 22 144 246 70 6 207 56 89 69 178 190 196 234].
	self assert: (Hex encode: digest) equals: 'b37a4f2cc0624f1690f64606cf385945b2bec4ea'
]

{ #category : #tests }
Sha1Test >> testRotateKeepsThirtyTwoBits [
	| sha |
	sha := Sha1 basicNew.
	self assert: (sha rotateLeft: 16r80000000 by: 1) equals: 1.
	self assert: (sha rotateLeft: 1 by: 31) equals: 16r80000000.
	self assert: (sha rotateLeft: 16r12345678 by: 8) equals: 16r34567812.
	self assert: (sha rotateLeft: 16rFFFFFFFF by: 5) equals: 16rFFFFFFFF
]
