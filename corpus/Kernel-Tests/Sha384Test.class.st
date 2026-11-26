"The SHA-384 digest of a ByteArray (FIPS 180-4; ADR-T01 F row H6, slice tessera-hood-sha384 of
the branch TESSERA): Sha384 digest: answers a fresh read-only ByteArray of 48 bytes and
hexDigest: its 96 lowercase hexadecimal digits. FIPS 180-4's examples — the empty message, abc,
the 896-bit two-block message, one million a's —, the padding's boundaries at 111, 112, 127, 128,
239 and 240 bytes and a mebibyte of zeros against a second implementation's digests (Python's
hashlib), every call answering its own digest, the refusal of anything but a ByteArray with
InvalidArgument, and the digests inside Transaction atomic:. The primitive is pure and admitted
in Level 0's speculative attempts, so these tests run under --level0 and --level0=broad as well
as under both executors."
Class {
	#name : #Sha384Test,
	#superclass : #TestCase,
	#category : 'Kernel-Tests'
}

{ #category : #fixture }
Sha384Test >> counting: aCount [
	"aCount bytes counting up from 0 modulo 256, the messages of the padding's boundaries."
	^ ByteArray withAll: ((0 to: aCount - 1) collect: [ :i | i \\ 256 ])
]

{ #category : #fixture }
Sha384Test >> millionAs [
	"One million bytes of $a, a thousand appends of a thousand."
	| row thousand rows |
	row := StringBuilder new.
	1 to: 1000 do: [ :i | row nextPut: $a ].
	thousand := row contents.
	rows := StringBuilder new.
	1 to: 1000 do: [ :i | rows nextPutAll: thousand ].
	^ rows contents asByteArray
]

{ #category : #fixture }
Sha384Test >> boundaryCases [
	"Pairs of a message length and the digest of that many counting bytes (hashlib.sha384)."
	^ {
		{ 111. 'f5f9fe110d809d34029de262a01b208356caec6e054c7f926b2591f6c9780579d4b59f5578c6f531a84f158a33660cef' }.
		{ 112. '33ba080ec0ccb378e4e95fed3b26c23aa1a280476e007519ee47f60cd9c5c8a65d627259a9aa2fd33ca06d3c14ee5548' }.
		{ 127. 'd5fcfe2fcf6b3ef375ede37c8123d9b78065fecc1d55197e2f7721e6e9a93d0ba4d7fd15f9b96dea2744df24141ba2ef' }.
		{ 128. 'ca2385773319124534111a36d0581fc3f00815e907034b90cff9c3a861e126a741d5dfcff65a417b6d7296863ac0ec17' }.
		{ 239. '2556cf077a788c49bb6d600f4a3cee635c4443832d169f761537afee2980742b9f34afbc87f598dd0aedc4a826ed6a73' }.
		{ 240. 'd64769ad58f5a338669b935f3431e5bef31667d0a2437bff78f1e5275075f434fff675f9833ea04ac4e5c2e2c2c99b8c' } }
]

{ #category : #fixture }
Sha384Test >> abcDigest [
	^ 'cb00753f45a35e8bb5a03d699ac65007272c32ab0eded1631a8b605a43ff5bed8086072ba1e7cc2358baeca134c825a7'
]

{ #category : #tests }
Sha384Test >> testTheFipsExamplesHashToTheirDigests [
	"FIPS 180-4's SHA-384 examples: the empty message, abc (one block), the 896-bit message (two
	blocks) and one million a's."
	self
		assert: '38b060a751ac96384cd9327eb1b1e36a21fdb71114be07434c0cc7bf63f6e1da274edebfe76f65fbd51ad2f14898b95b'
		equals: (Sha384 hexDigest: #[]).
	self assert: self abcDigest equals: (Sha384 hexDigest: 'abc' asByteArray).
	self
		assert: '09330c33f71147e83d192fc782cd1b4753111b173b3b05d22fa08086e3b0f712fcc7c71a557e2db966c3e9fa91746039'
		equals: (Sha384 hexDigest: 'abcdefghbcdefghicdefghijdefghijkefghijklfghijklmghijklmnhijklmnoijklmnopjklmnopqklmnopqrlmnopqrsmnopqrstnopqrstu' asByteArray).
	self
		assert: '9d0e1809716474cb086e834e310a4a1ced149e9c00f248527972cec5704c2a5b07b8b3dc38ecc4ebae97ddd87f3d8985'
		equals: (Sha384 hexDigest: self millionAs)
]

{ #category : #tests }
Sha384Test >> testThePaddingsBoundariesHashToASecondOpinionsDigests [
	"FIPS 180-4 5.1.2: 111 bytes are the most that end in one padded block and 112 the fewest that
	need a second; 127 and 128 straddle a whole block, 239 and 240 the same boundaries one block
	later."
	self boundaryCases do: [ :case | | message |
		message := self counting: (case at: 1).
		self assert: (case at: 1) equals: message size.
		self assert: (case at: 2) equals: (Sha384 hexDigest: message) ]
]

{ #category : #tests }
Sha384Test >> testAMebibyteHashesInOneCall [
	"The largest message a turn hands the digest, an entry of at most 1 MiB: 2^20 zero bytes."
	| message |
	message := ByteArray new: 1048576.
	self assert: 1048576 equals: message size.
	self
		assert: '3164673a8ac27576ab5fc06b9adc4ce0aca5bd3025384b1cf2128a8795e747c431e882785a0bf8dc70b42995db388575'
		equals: (Sha384 hexDigest: message)
]

{ #category : #tests }
Sha384Test >> testTheDigestIsAReadOnlyByteArrayOf48BytesAndItsHexForm [
	"digest: answers a completed ByteArray, read-only as every value is; hexDigest: spells it with
	two lowercase digits per byte, most significant first."
	| digest hex |
	digest := Sha384 digest: 'abc' asByteArray.
	self assert: (digest isKindOf: ByteArray).
	self assert: 48 equals: digest size.
	self assert: digest isReadOnly.
	self assert: 16rCB equals: digest first.
	self assert: 16rA7 equals: digest last.
	hex := Sha384 hexDigest: 'abc' asByteArray.
	self assert: (hex isKindOf: String).
	self assert: 96 equals: hex size.
	self assert: self abcDigest equals: hex.
	self assert: (hex allSatisfy: [ :each | '0123456789abcdef' includes: each ])
]

{ #category : #tests }
Sha384Test >> testEveryCallAnswersItsOwnDigest [
	"A digest answered once is not changed by a later call: no buffer is shared between calls.
	Two digests of one message are equal, and as values with equal bytes they are also ==."
	| first second third |
	first := Sha384 digest: 'abc' asByteArray.
	second := Sha384 digest: #[].
	third := Sha384 digest: 'abc' asByteArray.
	self assert: self abcDigest equals: (Sha384 hexDigest: 'abc' asByteArray).
	self assert: 16rCB equals: first first.
	self assert: 16r38 equals: second first.
	self deny: first = second.
	self assert: first equals: third.
	self assert: first == third
]

{ #category : #tests }
Sha384Test >> testAnythingButAByteArrayIsRefused [
	"The primitive fails for anything but a ByteArray, and the method signals InvalidArgument: a
	String or Symbol (hashed by its bytes only through asByteArray), a ByteBuffer, an Array of
	bytes, an Integer, nil."
	{ 'abc'. #abc. (ByteBuffer new: 3). #(97 98 99). 42. nil } do: [ :each |
		self should: [ Sha384 digest: each ] raise: InvalidArgument.
		self should: [ Sha384 hexDigest: each ] raise: InvalidArgument ]
]

{ #category : #tests }
Sha384Test >> testTheDigestRunsInsideATransaction [
	"Pure, hence transactional: a turn hashes inside its transaction, a message built there or
	before it, and the digest it answers is the transaction's value; a refusal inside aborts the
	transaction with InvalidArgument."
	| digest hex |
	digest := Transaction atomic: [ Sha384 digest: 'abc' asByteArray ].
	self assert: (Sha384 digest: 'abc' asByteArray) equals: digest.
	hex := Transaction atomic: [ Sha384 hexDigest: (self counting: 240) ].
	self assert: (self boundaryCases last at: 2) equals: hex.
	self
		assert: '3164673a8ac27576ab5fc06b9adc4ce0aca5bd3025384b1cf2128a8795e747c431e882785a0bf8dc70b42995db388575'
		equals: (Transaction atomic: [ Sha384 hexDigest: (ByteArray new: 1048576) ]).
	self should: [ Transaction atomic: [ Sha384 digest: 'abc' ] ] raise: InvalidArgument
]
