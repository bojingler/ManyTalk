"I am TesseraDigestSuite for one machine that has a directory of keys, so that a test sees which key pairs it made and destroyed (TM7's slice 7h; TESSERA §6.5.3, 'Key rotation'). ring is a Set of the names that it holds, the test's to look at; #secretless in it says that the machine holds no enrollment secret, #broken that its directory makes and destroys nothing. As under the runtime's directory a name holds one pair, and a pair that is not held neither signs nor tells its public key (TesseraTrustUnavailable). Whoever has a copy of the ring has the machine's keys."
Class {
	#name : #TesseraKeyRingSuite,
	#superclass : #TesseraDigestSuite,
	#kind : #value,
	#fields : [ #ring ],
	#category : 'Tessera-Trust-Tests'
}

{ #category : #'instance creation' }
TesseraKeyRingSuite class >> over: aSet [
	^ self basicNew setNumber: 1; setRing: aSet; complete
]

{ #category : #'key pairs' }
TesseraKeyRingSuite >> destroyKey: aKeyName [
	self checkDirectory.
	ring remove: aKeyName ifAbsent: [ nil ]
]

{ #category : #'key pairs' }
TesseraKeyRingSuite >> holdsKey: aKeyName [
	^ ring includes: aKeyName
]

{ #category : #'enrollment codes' }
TesseraKeyRingSuite >> holdsSecret: aSecretName [
	^ (ring includes: #secretless) not
]

{ #category : #'key pairs' }
TesseraKeyRingSuite >> makeKey: aKeyName [
	self checkDirectory.
	(self holdsKey: aKeyName) ifTrue: [ ^ TesseraTrustUnavailable new signal: 'there is a key pair named ' , aKeyName ].
	ring add: aKeyName.
	^ self publicKeyOf: aKeyName
]

{ #category : #signatures }
TesseraKeyRingSuite >> publicKeyOf: aKeyName [
	(self holdsKey: aKeyName) ifFalse: [ ^ TesseraTrustUnavailable new signal: 'no key pair named ' , aKeyName ].
	^ super publicKeyOf: aKeyName
]

{ #category : #initialization }
TesseraKeyRingSuite >> setRing: aSet [
	ring := aSet
]

{ #category : #signatures }
TesseraKeyRingSuite >> sign: aTbs context: aContextString key: aKeyName [
	(self holdsKey: aKeyName) ifFalse: [ ^ TesseraTrustUnavailable new signal: 'no key pair named ' , aKeyName ].
	^ super sign: aTbs context: aContextString key: aKeyName
]

{ #category : #private }
TesseraKeyRingSuite >> checkDirectory [
	(ring includes: #broken) ifTrue: [ ^ TesseraTrustUnavailable new signal: 'the directory of keys fails' ]
]
