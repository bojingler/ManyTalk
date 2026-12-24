"I am TS-1, TESSERA's trust suite (§6.5.2, Appendix A.2; edition 17 R9.1, R9.2), over the runtime's primitives (SystemTrust; ADR-T01 F row H8): the suite of every process of a deployment, where TesseraOpenSuite is a simulated world's.

The trust root signs an issuer by its own scheme, SLH-DSA-SHA2-192s, and every other record is signed by the composite of ML-DSA-65 and Ed25519, both halves of which must hold. Which of the two it is follows from the context string alone, so that no caller chooses one and a key of one scheme never speaks for the other.

What a peer sent is judged by its bytes: a signature or a key that is malformed or of another length does not verify, and that is all a peer can bring about. Where this machine lacks a key, a secret or the suite itself, I signal TesseraTrustUnavailable, which refuses nobody.

Signing and coding are effects, refused inside a transaction; verifying is none, needs no key of this machine, and runs in a turn. I hold nothing, so any two of me are equal, and no private key or secret passes through me: the image knows them by name."
Class {
	#name : #TesseraSignedSuite,
	#superclass : #TesseraTrustSuite,
	#kind : #value,
	#category : 'Tessera-Trust'
}

{ #category : #private }
TesseraSignedSuite >> asking: aBlock [
	"What the runtime answers aBlock. An error of its own is this machine's failure and no refusal of a peer."
	^ [ aBlock value ] on: SystemTrustError do: [ :e | TesseraTrustUnavailable new signal: e messageText ]
]

{ #category : #'enrollment codes' }
TesseraSignedSuite >> codeOf: someBytes secret: aSecretName [
	"HMAC over SHA-384 of someBytes under the machine's enrollment secret named aSecretName (R9.5, 'Request')."
	^ self asking: [ SystemTrust macOf: someBytes with: aSecretName ]
]

{ #category : #'enrollment codes' }
TesseraSignedSuite >> isCode: aCode of: someBytes secret: aMasterName info: moreBytes [
	"Whether aCode is the code of someBytes under the secret that moreBytes derive from the master secret named aMasterName (R9.5), compared by the runtime in constant time. Anything but bytes is no code."
	aCode class == ByteArray ifFalse: [ ^ false ].
	^ self asking: [ SystemTrust isMac: aCode of: someBytes with: aMasterName info: moreBytes ]
]

{ #category : #signatures }
TesseraSignedSuite >> publicKeyOf: aKeyName [
	"The public key of the key pair named aKeyName; TesseraTrustUnavailable where this machine holds none."
	| publicKey |
	publicKey := self asking: [ SystemTrust publicKeyOf: aKeyName ].
	publicKey isNil ifTrue: [ ^ TesseraTrustUnavailable new signal: 'no key pair named ' , aKeyName ].
	^ publicKey
]

{ #category : #private }
TesseraSignedSuite >> schemeOf: aContextString [
	"The scheme that records of aContextString are signed by (R9.1): the trust root's for an issuer's, the composite for every other."
	^ aContextString = (TesseraTrustRecords contextOfType: 41) ifTrue: [ #root ] ifFalse: [ #composite ]
]

{ #category : #signatures }
TesseraSignedSuite >> sign: aTbs context: aContextString key: aKeyName [
	"The signature over aTbs by the private key named aKeyName. The runtime signs by the scheme of the pair, so a pair of the other scheme than aContextString asks for is refused here: what it signed would verify for nobody."
	| signature |
	signature := self asking: [ SystemTrust sign: aTbs context: aContextString utf8Encoded with: aKeyName ].
	signature size = (self signatureSizeOf: (self schemeOf: aContextString)) ifFalse: [
		^ TesseraTrustUnavailable new signal: 'the key ' , aKeyName , ' is of another scheme than ' , aContextString , ' is signed by' ].
	^ signature
]

{ #category : #private }
TesseraSignedSuite >> signatureSizeOf: aScheme [
	"The bytes of a signature of aScheme (R9.1)."
	^ aScheme == #root ifTrue: [ 16224 ] ifFalse: [ 3373 ]
]

{ #category : #identity }
TesseraSignedSuite >> suiteNumber [
	"TS-1 (Appendix A.2)."
	^ 1
]

{ #category : #signatures }
TesseraSignedSuite >> verify: aSignature of: aTbs context: aContextString publicKey: aPublicKey [
	"Whether aSignature is one of aTbs with aContextString under aPublicKey, by the context's scheme and in both of its halves. Anything but bytes, and a tbs over the runtime's bound, is signed by nobody."
	(aSignature class == ByteArray and: [ aPublicKey class == ByteArray and: [ aTbs size <= SystemTrust maxMessageSize ] ]) ifFalse: [ ^ false ].
	^ self asking: [ SystemTrust verify: aSignature of: aTbs context: aContextString utf8Encoded key: aPublicKey scheme: (self schemeOf: aContextString) ]
]

{ #category : #'instance creation' }
TesseraSignedSuite class >> new [
	^ self basicNew complete
]

{ #category : #'key pairs' }
TesseraSignedSuite >> makeKey: aKeyName [
	^ self asking: [ SystemTrust generateKey: aKeyName scheme: #composite ]
]

{ #category : #'key pairs' }
TesseraSignedSuite >> makeRootKey: aKeyName [
	^ self asking: [ SystemTrust generateKey: aKeyName scheme: #root ]
]

{ #category : #'key pairs' }
TesseraSignedSuite >> holdsKey: aKeyName [
	^ (self asking: [ SystemTrust publicKeyOf: aKeyName ]) notNil
]

{ #category : #'key pairs' }
TesseraSignedSuite >> destroyKey: aKeyName [
	self asking: [ SystemTrust destroyKey: aKeyName ]
]

{ #category : #'enrollment codes' }
TesseraSignedSuite >> holdsSecret: aSecretName [
	^ self asking: [ SystemTrust hasSecrets and: [ SystemTrust secretNames includes: aSecretName ] ]
]

{ #category : #'enrollment codes' }
TesseraSignedSuite >> makeSecret: aMasterName [
	self asking: [ SystemTrust generateSecret: aMasterName ]
]

{ #category : #'enrollment codes' }
TesseraSignedSuite >> deriveSecret: aSecretName from: aMasterName info: someBytes [
	self asking: [ SystemTrust deriveSecret: aSecretName from: aMasterName info: someBytes ]
]

{ #category : #'enrollment codes' }
TesseraSignedSuite >> destroySecret: aSecretName [
	self asking: [ SystemTrust destroySecret: aSecretName ]
]

{ #category : #'enrollment codes' }
TesseraSignedSuite >> keepsSecrets [
	^ SystemTrust hasSecrets
]
