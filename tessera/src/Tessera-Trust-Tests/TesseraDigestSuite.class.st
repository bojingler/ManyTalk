"I stand in for TS-1 in tests of what is built on a trust suite, under its number, 1. My signature is a digest over the public key, the context string and the signed bytes, so that a changed byte, another context or another key is refused as a true signature's would be, which TesseraOpenSuite's fixed mark cannot show. Anyone can make one: I secure nothing and belong to tests alone. A key pair has a name and no private half; its public key is a digest of the name (publicKeyOf:)."
Class {
	#name : #TesseraDigestSuite,
	#superclass : #TesseraTrustSuite,
	#kind : #value,
	#fields : [ #number ],
	#equalityKey : [ #number ],
	#category : 'Tessera-Trust-Tests'
}

{ #category : #'instance creation' }
TesseraDigestSuite class >> new [
	^ self basicNew setNumber: 1; complete
]

{ #category : #keys }
TesseraDigestSuite class >> publicKeyOf: aKeyName [
	"The public key of the key pair named aKeyName."
	^ TesseraSha384 digestOf: ('public key of ' , aKeyName) utf8Encoded
]

{ #category : #private }
TesseraDigestSuite >> markOf: aTbs context: aContextString publicKey: aPublicKey [
	^ self digest: (TesseraTce encode: { aPublicKey. aContextString utf8Encoded. aTbs })
]

{ #category : #initialization }
TesseraDigestSuite >> setNumber: aNumber [
	number := aNumber
]

{ #category : #signatures }
TesseraDigestSuite >> sign: aTbs context: aContextString key: aKeyName [
	^ self markOf: aTbs context: aContextString publicKey: (self class publicKeyOf: aKeyName)
]

{ #category : #identity }
TesseraDigestSuite >> suiteNumber [
	^ number
]

{ #category : #signatures }
TesseraDigestSuite >> verify: aSignature of: aTbs context: aContextString publicKey: aPublicKey [
	^ aSignature = (self markOf: aTbs context: aContextString publicKey: aPublicKey)
]

{ #category : #signatures }
TesseraDigestSuite >> publicKeyOf: aKeyName [
	^ self class publicKeyOf: aKeyName
]

{ #category : #keys }
TesseraDigestSuite class >> secretFrom: aMasterName info: someBytes [
	"The name of the enrollment secret that someBytes derive from the master secret aMasterName, as a file that provisioning carried to a machine would have: under the master name of the port the very name a trust store gives it."
	(TesseraTrustSuite isMasterSecretName: aMasterName) ifTrue: [ | record |
		record := TesseraTce decode: someBytes.
		^ TesseraTrustSuite secretNameOfMachine: (record at: 5) provisioning: (record at: 6) lineage: (record at: 4) ].
	^ (TesseraSha384 digestOf: someBytes) inject: aMasterName into: [ :name :each | name , '.' , each printString ]
]

{ #category : #'enrollment codes' }
TesseraDigestSuite >> codeOf: someBytes secret: aSecretName [
	^ self digest: (TesseraTce encode: { aSecretName utf8Encoded. someBytes })
]

{ #category : #'enrollment codes' }
TesseraDigestSuite >> isCode: aCode of: someBytes secret: aMasterName info: moreBytes [
	^ aCode = (self codeOf: someBytes secret: (self class secretFrom: aMasterName info: moreBytes))
]

{ #category : #'key pairs' }
TesseraDigestSuite >> makeKey: aKeyName [
	"A name is a pair here: nothing is made or kept."
	^ self publicKeyOf: aKeyName
]

{ #category : #'key pairs' }
TesseraDigestSuite >> makeRootKey: aKeyName [
	^ self publicKeyOf: aKeyName
]

{ #category : #'enrollment codes' }
TesseraDigestSuite >> holdsSecret: aSecretName [
	"Every name is a secret here."
	^ true
]

{ #category : #'enrollment codes' }
TesseraDigestSuite >> makeSecret: aMasterName [
	^ self
]

{ #category : #'enrollment codes' }
TesseraDigestSuite >> deriveSecret: aSecretName from: aMasterName info: someBytes [
	^ self
]

{ #category : #'enrollment codes' }
TesseraDigestSuite >> destroySecret: aSecretName [
	^ self
]

{ #category : #'enrollment codes' }
TesseraDigestSuite >> keepsSecrets [
	^ true
]
