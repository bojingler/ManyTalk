"I am SHA-384 (FIPS 180-4, section 6.5: SHA-512's compression with its own initial hash, the first six words of the result), the digest H of TESSERA edition 16 (R0) under trust suite TS-1. TesseraSha384 digestOf: aByteArray answers the 48-byte digest by the kernel's primitive, Sha384 digest: (ADR-T01 F, H6: 1 MiB in about 1.7 ms), and every caller of the port goes through it. TesseraSha384 computedDigestOf: aByteArray answers the same digest computed here in ManyTalk's Integers, 64-bit words masked to their width, about a block of 128 bytes per millisecond: the tests' second opinion, compared with the primitive. An instance holds the eight hash words of one computation. My constants are those of FIPS 180-4 section 4.2.3 and 5.3.4: the first 64 bits of the fractional parts of the cube roots of the first eighty primes, and of the square roots of the ninth to the sixteenth; the class side derives them by integer Newton iteration (derivedRoundConstants, derivedInitialHash), and the literals roundConstants and initialHash hold what that derivation gave, which a test compares."
Class {
	#name : #TesseraSha384,
	#superclass : #IdentityObject,
	#instVars : [ 'words' ],
	#category : 'Tessera-Encoding'
}

{ #category : #constants }
TesseraSha384 class >> derivedInitialHash [
	"H(0) of SHA-384 (FIPS 180-4, 5.3.4): square roots of the ninth to the sixteenth primes."
	^ (((self firstPrimes: 16) copyFrom: 9 to: 16) collect: [ :p | self fraction64OfRoot: 2 of: p ]) asArray
]

{ #category : #constants }
TesseraSha384 class >> derivedRoundConstants [
	"K0 to K79 of SHA-512 (FIPS 180-4, 4.2.3): cube roots of the first eighty primes."
	^ ((self firstPrimes: 80) collect: [ :p | self fraction64OfRoot: 3 of: p ]) asArray
]

{ #category : #constants }
TesseraSha384 class >> firstPrimes: aCount [
	"The first aCount primes, in order."
	| primes var candidate |
	primes := OrderedCollection new.
	candidate := 2.
	[ primes size < aCount ] whileTrue: [
		(primes allSatisfy: [ :p | candidate \\ p ~= 0 ]) ifTrue: [ primes add: candidate ].
		candidate := candidate + 1 ].
	^ primes asArray
]

{ #category : #constants }
TesseraSha384 class >> fraction64OfRoot: aDegree of: aPrime [
	"The first 64 bits of the fractional part of the aDegree-th root of aPrime."
	^ (self integerRoot: aDegree of: (aPrime bitShift: 64 * aDegree)) bitAnd: self mask
]

{ #category : #constants }
TesseraSha384 class >> integerRoot: aDegree of: anInteger [
	"The largest x with x raised to aDegree at most anInteger, by Newton's iteration."
	| var x var y var bits |
	anInteger < 2 ifTrue: [ ^ anInteger ].
	bits := 0.
	[ (anInteger bitShift: bits negated) > 0 ] whileTrue: [ bits := bits + 1 ].
	x := 1 bitShift: bits // aDegree + 1.
	[ y := ((aDegree - 1) * x + (anInteger // (self power: aDegree - 1 of: x))) // aDegree.
	  y < x ] whileTrue: [ x := y ].
	^ x
]

{ #category : #constants }
TesseraSha384 class >> mask [
	^ 18446744073709551615
]

{ #category : #constants }
TesseraSha384 class >> power: anExponent of: anInteger [
	| var result |
	result := 1.
	anExponent timesRepeat: [ result := result * anInteger ].
	^ result
]

{ #category : #constants }
TesseraSha384 class >> roundConstants [
	"K0 to K79 (FIPS 180-4, 4.2.3), as derivedRoundConstants computes them."
	^ #(16r428A2F98D728AE22 16r7137449123EF65CD 16rB5C0FBCFEC4D3B2F 16rE9B5DBA58189DBBC 16r3956C25BF348B538 16r59F111F1B605D019 16r923F82A4AF194F9B 16rAB1C5ED5DA6D8118 16rD807AA98A3030242 16r12835B0145706FBE 16r243185BE4EE4B28C 16r550C7DC3D5FFB4E2 16r72BE5D74F27B896F 16r80DEB1FE3B1696B1 16r9BDC06A725C71235 16rC19BF174CF692694 16rE49B69C19EF14AD2 16rEFBE4786384F25E3 16rFC19DC68B8CD5B5 16r240CA1CC77AC9C65 16r2DE92C6F592B0275 16r4A7484AA6EA6E483 16r5CB0A9DCBD41FBD4 16r76F988DA831153B5 16r983E5152EE66DFAB 16rA831C66D2DB43210 16rB00327C898FB213F 16rBF597FC7BEEF0EE4 16rC6E00BF33DA88FC2 16rD5A79147930AA725 16r6CA6351E003826F 16r142929670A0E6E70 16r27B70A8546D22FFC 16r2E1B21385C26C926 16r4D2C6DFC5AC42AED 16r53380D139D95B3DF 16r650A73548BAF63DE 16r766A0ABB3C77B2A8 16r81C2C92E47EDAEE6 16r92722C851482353B 16rA2BFE8A14CF10364 16rA81A664BBC423001 16rC24B8B70D0F89791 16rC76C51A30654BE30 16rD192E819D6EF5218 16rD69906245565A910 16rF40E35855771202A 16r106AA07032BBD1B8 16r19A4C116B8D2D0C8 16r1E376C085141AB53 16r2748774CDF8EEB99 16r34B0BCB5E19B48A8 16r391C0CB3C5C95A63 16r4ED8AA4AE3418ACB 16r5B9CCA4F7763E373 16r682E6FF3D6B2B8A3 16r748F82EE5DEFB2FC 16r78A5636F43172F60 16r84C87814A1F0AB72 16r8CC702081A6439EC 16r90BEFFFA23631E28 16rA4506CEBDE82BDE9 16rBEF9A3F7B2C67915 16rC67178F2E372532B 16rCA273ECEEA26619C 16rD186B8C721C0C207 16rEADA7DD6CDE0EB1E 16rF57D4F7FEE6ED178 16r6F067AA72176FBA 16rA637DC5A2C898A6 16r113F9804BEF90DAE 16r1B710B35131C471B 16r28DB77F523047D84 16r32CAAB7B40C72493 16r3C9EBE0A15C9BEBC 16r431D67C49C100D4C 16r4CC5D4BECB3E42B6 16r597F299CFC657E2A 16r5FCB6FAB3AD6FAEC 16r6C44198C4A475817)
]

{ #category : #constants }
TesseraSha384 class >> initialHash [
	"H(0) of SHA-384 (FIPS 180-4, 5.3.4), as derivedInitialHash computes it."
	^ #(16rCBBB9D5DC1059ED8 16r629A292A367CD507 16r9159015A3070DD17 16r152FECD8F70E5939 16r67332667FFC00B31 16r8EB44A8768581511 16rDB0C2E0D64F98FA7 16r47B5481DBEFA4FA4)
]

{ #category : #digesting }
TesseraSha384 class >> digestOf: aByteArray [
	"The 48-byte SHA-384 digest of aByteArray, by the kernel's primitive (Sha384, ADR-T01 F row H6). computedDigestOf: answers the same digest computed here, the tests' second opinion."
	^ Sha384 digest: aByteArray
]

{ #category : #initialization }
TesseraSha384 >> setUp [
	| initial |
	initial := self class initialHash.
	words := Array new: 8.
	1 to: 8 do: [ :i | words at: i put: (initial at: i) ]
]

{ #category : #digesting }
TesseraSha384 >> digestOf: aByteArray [
	| padded |
	padded := self pad: aByteArray.
	0 to: padded size - 1 by: 128 do: [ :start | self processBlock: padded startingAt: start + 1 ].
	^ self digestBytes
]

{ #category : #digesting }
TesseraSha384 >> pad: aByteArray [
	"The message, 0x80, zeros, and its length in bits as 16 big-endian bytes, to a multiple of 128 bytes (FIPS 180-4, 5.1.2)."
	| length total buffer bits |
	length := aByteArray size.
	total := length + 17 + 127 // 128 * 128.
	buffer := ByteBuffer new: total.
	1 to: length do: [ :i | buffer at: i put: (aByteArray at: i) ].
	buffer at: length + 1 put: 128.
	bits := length * 8.
	1 to: 16 do: [ :i | buffer at: total - 16 + i put: ((bits bitShift: (16 - i) * -8) bitAnd: 255) ].
	^ buffer
]

{ #category : #digesting }
TesseraSha384 >> processBlock: aBuffer startingAt: aStart [
	"One 128-byte block (FIPS 180-4, 6.4.2): the message schedule, eighty rounds, the hash words updated."
	| mask k schedule var a var b var c var d var e var f var g var h |
	mask := TesseraSha384 mask.
	k := TesseraSha384 roundConstants.
	schedule := Array new: 80.
	1 to: 16 do: [ :t | | var word |
		word := 0.
		0 to: 7 do: [ :j | word := (word bitShift: 8) + (aBuffer at: aStart + (t - 1 * 8) + j) ].
		schedule at: t put: word ].
	17 to: 80 do: [ :t |
		schedule at: t put: ((self smallSigma1: (schedule at: t - 2)) + (schedule at: t - 7)
			+ (self smallSigma0: (schedule at: t - 15)) + (schedule at: t - 16) bitAnd: mask) ].
	a := words at: 1. b := words at: 2. c := words at: 3. d := words at: 4.
	e := words at: 5. f := words at: 6. g := words at: 7. h := words at: 8.
	1 to: 80 do: [ :t | | t1 t2 |
		t1 := h + (self bigSigma1: e) + ((e bitAnd: f) bitXor: ((e bitXor: mask) bitAnd: g))
			+ (k at: t) + (schedule at: t) bitAnd: mask.
		t2 := (self bigSigma0: a) + (((a bitAnd: b) bitXor: (a bitAnd: c)) bitXor: (b bitAnd: c)) bitAnd: mask.
		h := g. g := f. f := e.
		e := d + t1 bitAnd: mask.
		d := c. c := b. b := a.
		a := t1 + t2 bitAnd: mask ].
	words at: 1 put: ((words at: 1) + a bitAnd: mask).
	words at: 2 put: ((words at: 2) + b bitAnd: mask).
	words at: 3 put: ((words at: 3) + c bitAnd: mask).
	words at: 4 put: ((words at: 4) + d bitAnd: mask).
	words at: 5 put: ((words at: 5) + e bitAnd: mask).
	words at: 6 put: ((words at: 6) + f bitAnd: mask).
	words at: 7 put: ((words at: 7) + g bitAnd: mask).
	words at: 8 put: ((words at: 8) + h bitAnd: mask)
]

{ #category : #functions }
TesseraSha384 >> rotate: aWord right: aCount [
	^ (aWord bitShift: aCount negated) bitOr: ((aWord bitShift: 64 - aCount) bitAnd: TesseraSha384 mask)
]

{ #category : #functions }
TesseraSha384 >> smallSigma0: aWord [
	^ ((self rotate: aWord right: 1) bitXor: (self rotate: aWord right: 8)) bitXor: (aWord bitShift: -7)
]

{ #category : #functions }
TesseraSha384 >> smallSigma1: aWord [
	^ ((self rotate: aWord right: 19) bitXor: (self rotate: aWord right: 61)) bitXor: (aWord bitShift: -6)
]

{ #category : #functions }
TesseraSha384 >> bigSigma0: aWord [
	^ ((self rotate: aWord right: 28) bitXor: (self rotate: aWord right: 34)) bitXor: (self rotate: aWord right: 39)
]

{ #category : #functions }
TesseraSha384 >> bigSigma1: aWord [
	^ ((self rotate: aWord right: 14) bitXor: (self rotate: aWord right: 18)) bitXor: (self rotate: aWord right: 41)
]

{ #category : #digesting }
TesseraSha384 >> digestBytes [
	"The first six hash words, big-endian: SHA-384's 48 bytes."
	| buffer |
	buffer := ByteBuffer new: 48.
	1 to: 6 do: [ :i |
		1 to: 8 do: [ :j | buffer at: i - 1 * 8 + j put: (((words at: i) bitShift: 8 - j * -8) bitAnd: 255) ] ].
	^ buffer asByteArray
]

{ #category : #digesting }
TesseraSha384 class >> computedDigestOf: aByteArray [
	"The 48-byte SHA-384 digest of aByteArray, computed in Smalltalk from FIPS 180-4: about a block of 128 bytes per millisecond, so only the tests call it, beside digestOf:."
	^ self new setUp digestOf: aByteArray
]
