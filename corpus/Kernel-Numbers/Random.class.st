"I am a pseudorandom generator (decision 4 of the library audit; slice WS-L1a): xoshiro128** 1.1
of Blackman and Vigna, four 32-bit words of state, every step in SmallInteger arithmetic, so that
Random seed: 42 answers the same values on every platform and under both executors.

Seeding: seed: anInteger takes its low 64 bits in two's complement as two words, lo (bits 0-31)
and hi (bits 32-63); state word i, for i from 1 to 4, is fmix32(((lo + i × 16r9E3779B9) mod 2^32)
bitXor: hi), fmix32 being MurmurHash3's finalizer (h ^= h >> 16; h *= 16r85EBCA6B; h ^= h >> 13;
h *= 16rC2B2AE35; h ^= h >> 16, products modulo 2^32). fmix32 is a bijection and the four inputs
differ, so the state is never all zero. Random new seeds from the operating system's entropy (8
bytes, entropyBytes; §30.4): an external effect, refused inside a transaction before any effect
(§30.1, TransactionEffectError) — inside one, use a generator made outside it or seed: one.

Draws: nextWord is the generator's 32-bit output; next a Float in [0, 1) from 53 bits (the top 27
of one output, the top 26 of the next, over 2^53); nextInt: n an Integer from 1 to n, uniformly,
by rejection over as many 32-bit outputs as n - 1 needs; next: n an Array of n next values.

I am an ordinary identity object, owned by my creator's region: a draw writes my state, so an
aborted attempt that drew from me rolls my state back with its other writes (§17.4), and another
process reaches me only as any owned object (§4.1). Random default is the current process's own
generator (a local class variable, ADR-021 F.1), made at its first use (newDefault) from Random
new — outside a transaction, for the entropy —; in the process that runs a test under manytalk
test, a runCase on its stack, from the run's seed instead (RuntimeDiagnostics seed, --seed, a
LargeInteger from 2^62 on, of which seed: takes the low 64 bits; decision D174 (4)), so that a
test's atRandom and shuffled repeat with it. A process the test forks
has a default of its own, made at its first use from Random new, from entropy: inside a
transaction its first atRandom is refused with Random new, so such a process seeds one first
(Random seedDefault:) or draws from a generator made outside the transaction. Integer >> atRandom,
SequenceableCollection >> atRandom and shuffled draw from it."
Class {
	#name : #Random,
	#superclass : #IdentityObject,
	#instVars : [ 's0', 's1', 's2', 's3' ],
	#classVars : [ 'local Default' ],
	#category : 'Kernel-Numbers'
}

{ #category : #'instance creation' }
Random class >> new [
	"A generator seeded from 8 bytes of the operating system's entropy; refused inside a
	transaction (§30.1)."
	| bytes var seed |
	bytes := self entropyBytes: 8.
	seed := 0.
	bytes do: [ :each | seed := (seed bitShift: 8) + each ].
	^ self seed: seed
]

{ #category : #'instance creation' }
Random class >> seed: anInteger [
	"A generator whose draws are the same for the same anInteger everywhere."
	^ self basicNew seed: anInteger
]

{ #category : #'default generator' }
Random class >> default [
	"The current process's generator, made at its first use (newDefault)."
	^ Default ifNil: [ Default := self newDefault ]
]

{ #category : #'default generator' }
Random class >> newDefault [
	"The current process's first default generator (decision D174 (4)): seeded from the run's seed
	where the process runs a test — a runCase on its stack, TestCase's under manytalk test —, so
	that the test's atRandom and shuffled repeat with the seed; from the operating system's entropy
	otherwise (Random new). Made at the first use rather than before every test: TestCase's store
	into the process-local default at the start of every test moved restricted Level 0's
	schedules from the reference executor's (0.8.1's release gate: seven family tests' traces in
	the stage-7 differential check), while only the tests that draw from the default use it."
	| var context |
	context := thisContext sender.
	[ context isNil ] whileFalse: [
		"A block's activation has a CompiledBlock, without a selector: its method's frame follows."
		((context method respondsTo: #selector) and: [ context method selector == #runCase ])
			ifTrue: [ ^ self seed: RuntimeDiagnostics seed ].
		context := context sender ].
	^ self new
]

{ #category : #'default generator' }
Random class >> seedDefault: anInteger [
	"Give the current process a fresh default generator seeded with anInteger and answer it."
	^ Default := self seed: anInteger
]

{ #category : #private }
Random class >> entropyBytes: count [
	"A ByteArray of count bytes of the operating system's entropy (§30.4)."
	<primitive: #entropyBytes>
	^ self error: 'no entropy source is available'
]

{ #category : #private }
Random class >> multiply: a by: b [
	"a × b modulo 2^32 for two 32-bit words, through 16-bit halves of b so that no product
	leaves the SmallIntegers."
	^ ((a * (b bitAnd: 16rFFFF)) + (((a * (b bitShift: -16)) bitAnd: 16rFFFF) bitShift: 16))
		bitAnd: 16rFFFFFFFF
]

{ #category : #private }
Random class >> fmix32: aWord [
	"MurmurHash3's 32-bit finalizer."
	| var h |
	h := aWord bitXor: (aWord bitShift: -16).
	h := self multiply: h by: 16r85EBCA6B.
	h := h bitXor: (h bitShift: -13).
	h := self multiply: h by: 16rC2B2AE35.
	^ h bitXor: (h bitShift: -16)
]

{ #category : #private }
Random class >> rotate: aWord left: count [
	"aWord rotated left by count bits within 32."
	^ ((aWord bitShift: count) bitOr: (aWord bitShift: count - 32)) bitAnd: 16rFFFFFFFF
]

{ #category : #seeding }
Random >> seed: anInteger [
	"Start the sequence of anInteger again (the class comment's seeding)."
	| lo hi |
	lo := anInteger bitAnd: 16rFFFFFFFF.
	hi := (anInteger bitShift: -32) bitAnd: 16rFFFFFFFF.
	s0 := self class fmix32: (((lo + 16r9E3779B9) bitAnd: 16rFFFFFFFF) bitXor: hi).
	s1 := self class fmix32: (((lo + (2 * 16r9E3779B9)) bitAnd: 16rFFFFFFFF) bitXor: hi).
	s2 := self class fmix32: (((lo + (3 * 16r9E3779B9)) bitAnd: 16rFFFFFFFF) bitXor: hi).
	s3 := self class fmix32: (((lo + (4 * 16r9E3779B9)) bitAnd: 16rFFFFFFFF) bitXor: hi)
]

{ #category : #accessing }
Random >> nextWord [
	"The next 32-bit output of xoshiro128**: rotl(s1 × 5, 7) × 9, then the state's step."
	| result t |
	result := (self class multiply: (self class rotate: ((s1 * 5) bitAnd: 16rFFFFFFFF) left: 7) by: 9).
	t := (s1 bitShift: 9) bitAnd: 16rFFFFFFFF.
	s2 := s2 bitXor: s0.
	s3 := s3 bitXor: s1.
	s1 := s1 bitXor: s2.
	s0 := s0 bitXor: s3.
	s2 := s2 bitXor: t.
	s3 := self class rotate: s3 left: 11.
	^ result
]

{ #category : #accessing }
Random >> next [
	"A Float in [0, 1), from 53 random bits."
	| high low |
	high := self nextWord bitShift: -5.
	low := self nextWord bitShift: -6.
	^ ((high bitShift: 26) + low) asFloat / 9007199254740992.0
]

{ #category : #accessing }
Random >> nextInt: anInteger [
	"An Integer from 1 to anInteger, each as likely: as many 32-bit outputs as anInteger - 1 needs
	make a draw below the largest multiple of anInteger that fits, any draw above it drawn again."
	| words range limit var draw |
	(anInteger isInteger and: [ anInteger > 0 ])
		ifFalse: [ ^ InvalidArgument signal: 'nextInt: needs a positive Integer' ].
	words := ((anInteger - 1) highBit + 31) // 32 max: 1.
	range := 1 bitShift: 32 * words.
	limit := range - (range \\ anInteger).
	[ draw := 0.
	  words timesRepeat: [ draw := (draw bitShift: 32) + self nextWord ].
	  draw < limit ] whileFalse.
	^ draw \\ anInteger + 1
]

{ #category : #accessing }
Random >> next: anInteger [
	"An Array of anInteger next values."
	| values |
	values := Array new: anInteger.
	1 to: anInteger do: [ :index | values at: index put: self next ].
	^ values
]
