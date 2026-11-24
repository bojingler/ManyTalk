"A Float's eight IEEE 754 bytes (ADR-T01 E.2, F row H9; the branch's decision T12; slice
tessera-hood-tx-float): Float >> ieeeBytes answers the binary64 most significant byte first, as
CBOR's binary64 item carries it in TESSERA's encoding, and Float class >> fromIeeeBytes: builds
the Float back. Round trips for 0.0, -0.0, 1.5, the largest and the smallest normal, the smallest
subnormal and both infinities; the one canonical NaN, whose bytes are 7FF8000000000000 — T12's
NaN —, built from the bytes of every NaN; and the refusals of anything but a ByteArray of eight
bytes. The primitives are pure and admitted in Level 0's speculative attempts, so these tests run
under --level0 and --level0=broad as well as under both executors."
Class {
	#name : #FloatIeeeBytesTest,
	#superclass : #TestCase,
	#category : 'Kernel-Tests'
}

{ #category : #fixture }
FloatIeeeBytesTest >> cases [
	"Pairs of a Float and its bytes, most significant first."
	^ {
		{ 0.0. #[0 0 0 0 0 0 0 0] }.
		{ -0.0. #[16r80 0 0 0 0 0 0 0] }.
		{ 1.5. #[16r3F 16rF8 0 0 0 0 0 0] }.
		{ 1.7976931348623157e308. #[16r7F 16rEF 16rFF 16rFF 16rFF 16rFF 16rFF 16rFF] }.
		{ 2.2250738585072014e-308. #[16r00 16r10 0 0 0 0 0 0] }.
		{ 5e-324. #[0 0 0 0 0 0 0 1] }.
		{ Float infinity. #[16r7F 16rF0 0 0 0 0 0 0] }.
		{ Float negativeInfinity. #[16rFF 16rF0 0 0 0 0 0 0] } }
]

{ #category : #tests }
FloatIeeeBytesTest >> testTheBytesAreTheBinary64MostSignificantFirst [
	"Each case's bytes, as a ByteArray of eight bytes: a completed value, read-only, which ==
	compares by its bytes as it compares every value by its representation."
	self cases do: [ :case | | bytes |
		bytes := (case at: 1) ieeeBytes.
		self assert: (bytes isKindOf: ByteArray).
		self assert: 8 equals: bytes size.
		self assert: (case at: 2) equals: bytes.
		self assert: bytes isReadOnly ]
]

{ #category : #tests }
FloatIeeeBytesTest >> testEveryCaseRoundTrips [
	"The bytes build the Float back, representation for representation: == on Floats compares
	representations, so -0.0 comes back as -0.0, not 0.0."
	self cases do: [ :case | | built |
		built := Float fromIeeeBytes: (case at: 2).
		self assert: (built isKindOf: Float).
		self assert: (case at: 1) == built.
		self assert: (case at: 2) equals: built ieeeBytes ].
	self assert: (Float fromIeeeBytes: -0.0 ieeeBytes) isNegativeZero.
	self deny: (Float fromIeeeBytes: 0.0 ieeeBytes) isNegativeZero.
	self assert: (Float fromIeeeBytes: 5e-324 ieeeBytes) > 0.0.
	self assert: (Float fromIeeeBytes: 1.5 ieeeBytes) + 1.0 = 2.5
]

{ #category : #tests }
FloatIeeeBytesTest >> testTheNaNsBytesAreTheCanonicalNaNsWhichEveryNaNBuilds [
	"Every NaN is the one canonical NaN (Float's class comment): its bytes are 7FF8000000000000,
	T12's NaN, and the bytes of any NaN — the other sign, a signalling NaN, a payload — build it."
	| canonical |
	canonical := #[16r7F 16rF8 0 0 0 0 0 0].
	self assert: canonical equals: Float nan ieeeBytes.
	self assert: canonical equals: (Float infinity - Float infinity) ieeeBytes.
	{ canonical.
		#[16rFF 16rF8 0 0 0 0 0 0].
		#[16r7F 16rF0 0 0 0 0 0 1].
		#[16r7F 16rF4 0 0 0 0 0 0].
		#[16rFF 16rFF 16rFF 16rFF 16rFF 16rFF 16rFF 16rFF] } do: [ :bytes | | built |
			built := Float fromIeeeBytes: bytes.
			self assert: built isNaN.
			self assert: Float nan == built.
			self assert: canonical equals: built ieeeBytes ]
]

{ #category : #tests }
FloatIeeeBytesTest >> testAnythingButEightBytesOfAByteArrayIsRefused [
	"The primitive fails for anything but a ByteArray of eight bytes, and the method signals
	InvalidArgument: seven or nine bytes, a ByteBuffer, an Array, a String, nil."
	{ #[0 0 0 0 0 0 0].
		#[0 0 0 0 0 0 0 0 0].
		#[] .
		(ByteBuffer new: 8).
		(Array new: 8).
		'12345678'.
		nil } do: [ :each |
			self should: [ Float fromIeeeBytes: each ] raise: InvalidArgument ]
]
