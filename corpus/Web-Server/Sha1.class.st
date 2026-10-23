"The SHA-1 message digest of RFC 3174 (FIPS 180-1) over a ByteArray, answering the 20-byte digest as a ByteArray. Every intermediate value is kept below 2^32 by masking before shifting, so the arithmetic never needs large integers. The WebSocket handshake (RFC 6455 section 4.2.2) is its only use in the image; it is not a general cryptographic facility."
Class {
	#name : #Sha1,
	#superclass : #IdentityObject,
	#instVars : [ 'h0', 'h1', 'h2', 'h3', 'h4' ],
	#category : 'Web-Server'
}

{ #category : #digesting }
Sha1 class >> digest: aByteArray [
	"The 20-byte SHA-1 digest of aByteArray."
	^ self basicNew digestOf: aByteArray
]

{ #category : #digesting }
Sha1 class >> hexDigest: aByteArray [
	"The digest as 40 lowercase hex digits."
	^ Hex encode: (self digest: aByteArray)
]

{ #category : #digesting }
Sha1 >> digestOf: aByteArray [
	| padded |
	self reset.
	padded := self pad: aByteArray.
	1 to: padded size // 64 do: [:block | self processBlock: padded startingAt: (block - 1) * 64 + 1].
	^ self digestBytes
]

{ #category : #private }
Sha1 >> reset [
	h0 := 16r67452301.
	h1 := 16rEFCDAB89.
	h2 := 16r98BADCFE.
	h3 := 16r10325476.
	h4 := 16rC3D2E1F0
]

{ #category : #private }
Sha1 >> pad: aByteArray [
	"The message, a single 1 bit, zero bits up to 56 modulo 64 bytes, then the bit length as a 64-bit big-endian integer (RFC 3174 section 4)."
	| writer |
	writer := ByteWriter new.
	writer nextPutAll: aByteArray.
	writer nextPut: 16r80.
	[ writer size \\ 64 = 56 ] whileFalse: [ writer nextPut: 0 ].
	writer nextPutUint64: aByteArray size * 8.
	^ writer contents
]

{ #category : #private }
Sha1 >> processBlock: bytes startingAt: start [
	"One 512-bit block (RFC 3174 section 6.1, method 1)."
	| w var a var b var c var d var e |
	w := Array new: 80.
	1 to: 16 do: [:index | | base |
		base := start + ((index - 1) * 4).
		w at: index put: ((((bytes at: base) bitShift: 24) bitOr: ((bytes at: base + 1) bitShift: 16)) bitOr: (((bytes at: base + 2) bitShift: 8) bitOr: (bytes at: base + 3)))].
	17 to: 80 do: [:index |
		w at: index put: (self rotateLeft: ((((w at: index - 3) bitXor: (w at: index - 8)) bitXor: (w at: index - 14)) bitXor: (w at: index - 16)) by: 1)].
	a := h0.
	b := h1.
	c := h2.
	d := h3.
	e := h4.
	1 to: 80 do: [:index | | var f var k temp |
		index <= 20
			ifTrue: [
				f := (b bitAnd: c) bitOr: ((b bitXor: 16rFFFFFFFF) bitAnd: d).
				k := 16r5A827999 ]
			ifFalse: [
				index <= 40
					ifTrue: [
						f := (b bitXor: c) bitXor: d.
						k := 16r6ED9EBA1 ]
					ifFalse: [
						index <= 60
							ifTrue: [
								f := ((b bitAnd: c) bitOr: (b bitAnd: d)) bitOr: (c bitAnd: d).
								k := 16r8F1BBCDC ]
							ifFalse: [
								f := (b bitXor: c) bitXor: d.
								k := 16rCA62C1D6 ] ] ].
		temp := ((self rotateLeft: a by: 5) + f + e + k + (w at: index)) bitAnd: 16rFFFFFFFF.
		e := d.
		d := c.
		c := self rotateLeft: b by: 30.
		b := a.
		a := temp].
	h0 := (h0 + a) bitAnd: 16rFFFFFFFF.
	h1 := (h1 + b) bitAnd: 16rFFFFFFFF.
	h2 := (h2 + c) bitAnd: 16rFFFFFFFF.
	h3 := (h3 + d) bitAnd: 16rFFFFFFFF.
	h4 := (h4 + e) bitAnd: 16rFFFFFFFF
]

{ #category : #private }
Sha1 >> rotateLeft: word by: count [
	"Circular left shift of a 32-bit word. The low bits are masked before shifting so the result and every intermediate stay below 2^32."
	| low high |
	low := (word bitAnd: (16rFFFFFFFF bitShift: 0 - count)) bitShift: count.
	high := word bitShift: count - 32.
	^ low bitOr: high
]

{ #category : #private }
Sha1 >> digestBytes [
	| writer |
	writer := ByteWriter new.
	writer nextPutUint32: h0; nextPutUint32: h1; nextPutUint32: h2; nextPutUint32: h3; nextPutUint32: h4.
	^ writer contents
]
