"I compute the SHA-384 message digest of FIPS 180-4 (section 6.5: SHA-512's computation from
SHA-384's own initial hash value, the first 384 bits of its result) over a ByteArray, as a
primitive (sha384Digest). Sha384 digest: aByteArray answers the 48-byte digest as a fresh
ByteArray, most significant byte first; Sha384 hexDigest: aByteArray answers it as 96 lowercase
hexadecimal digits. Anything but a ByteArray signals InvalidArgument; a String is hashed by its
UTF-8 bytes, Sha384 digest: aString asByteArray. One call hashes the whole message, 1 MiB in
about 1.7 ms in a release build, and runs inside a transaction's attempt and in Level 0's
speculative attempts as it does outside.
I am the digest H of TESSERA's encoding (edition 16 R0; ADR-T01 F row H6), which hashes the code
of a block request, receipts, bindings and entries. I am a digest and nothing more, not a general
cryptographic facility: no keyed hash (HMAC), no incremental (streaming) form, no other member of
the SHA-2 family. I have no instances."
Class {
	#name : #Sha384,
	#superclass : #ValueObject,
	#kind : #abstract,
	#category : 'Kernel-Text'
}

{ #category : #digesting }
Sha384 class >> digest: aByteArray [
	"The 48-byte SHA-384 digest (FIPS 180-4) of aByteArray's bytes, a fresh ByteArray, most
	significant byte first. Anything but a ByteArray signals InvalidArgument before any effect."
	<primitive: #sha384Digest>
	^ InvalidArgument signal: 'Sha384 digest: takes a ByteArray'
]

{ #category : #digesting }
Sha384 class >> hexDigest: aByteArray [
	"The digest of aByteArray as 96 lowercase hexadecimal digits, two per byte, most significant
	first."
	| digest digits builder |
	digest := self digest: aByteArray.
	digits := '0123456789abcdef'.
	builder := StringBuilder new.
	digest do: [ :byte |
		builder
			nextPut: (digits at: (byte bitShift: -4) + 1);
			nextPut: (digits at: (byte bitAnd: 15) + 1) ].
	^ builder contents
]
