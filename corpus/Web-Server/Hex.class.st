"Lowercase hexadecimal text for byte arrays: digests in tests and the session token."
Class {
	#name : #Hex,
	#superclass : #ValueObject,
	#kind : #abstract,
	#category : 'Web-Server'
}

{ #category : #encoding }
Hex class >> encode: aByteArray [
	"Two lowercase hex digits per byte."
	| digits writer |
	digits := '0123456789abcdef'.
	writer := ByteWriter new.
	1 to: aByteArray size do: [:index | | byte |
		byte := aByteArray at: index.
		writer nextPut: (digits at: (byte bitShift: -4) + 1) asInteger.
		writer nextPut: (digits at: (byte bitAnd: 15) + 1) asInteger].
	^ writer contents utf8Decoded
]

