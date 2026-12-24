"I am TesseraDigestSuite with signatures and public keys as long as TS-1's (R9.1; Appendix A.2), so that a test meets the sizes that messages have with true keys, in any image, and with a deployment and machines whose names the runtime derives no secret for (TM7's slice 7o; TESSERA Appendix A, 'Channels and pending connections'). My digest stands first in a signature or a key and zeros fill it. TesseraTrustSizesTest compares my sizes with those of true pairs."
Class {
	#name : #TesseraSizedSuite,
	#superclass : #TesseraDigestSuite,
	#kind : #value,
	#category : 'Tessera-Trust-Tests'
}

{ #category : #private }
TesseraSizedSuite >> fill: aDigest to: aSize [
	^ aDigest , (ByteArray new: aSize - aDigest size)
]

{ #category : #signatures }
TesseraSizedSuite >> publicKeyOf: aKeyName [
	"48 bytes for the trust root's, 1,984 for any other."
	| key |
	key := super publicKeyOf: aKeyName.
	^ aKeyName = 'root' ifTrue: [ key ] ifFalse: [ self fill: key to: 1984 ]
]

{ #category : #signatures }
TesseraSizedSuite >> sign: aTbs context: aContextString key: aKeyName [
	^ self signatureOf: aTbs context: aContextString publicKey: (self publicKeyOf: aKeyName)
]

{ #category : #private }
TesseraSizedSuite >> signatureOf: aTbs context: aContextString publicKey: aPublicKey [
	"16,224 bytes for the trust root's over an issuer certificate, 3,373 for any other."
	^ self
		fill: (self markOf: aTbs context: aContextString publicKey: aPublicKey)
		to: (aContextString = (TesseraTrustRecords contextOfType: 41) ifTrue: [ 16224 ] ifFalse: [ 3373 ])
]

{ #category : #signatures }
TesseraSizedSuite >> verify: aSignature of: aTbs context: aContextString publicKey: aPublicKey [
	^ aSignature = (self signatureOf: aTbs context: aContextString publicKey: aPublicKey)
]
