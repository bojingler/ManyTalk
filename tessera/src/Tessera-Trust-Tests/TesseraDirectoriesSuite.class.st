"I am TesseraDigestSuite for one process with a directory of keys (TesseraKeyRingSuite) and one of enrollment secrets, so that a test can lose a master secret, copy a machine's or carry it to another machine (TM7's slice 7o; TESSERA §6.5.3, 'A new secret'). secrets is a Dictionary of the names that it holds and what is kept under each, the test's to change. A master secret that is made is never one that was there before, a derived secret follows from its master and its info alone (R9.5), and a code from its secret, so that one made under a lost master secret verifies nowhere, whatever number it names."
Class {
	#name : #TesseraDirectoriesSuite,
	#superclass : #TesseraKeyRingSuite,
	#kind : #value,
	#fields : [ #secrets ],
	#category : 'Tessera-Trust-Tests'
}

{ #category : #'instance creation' }
TesseraDirectoriesSuite class >> keys: aSet secrets: aDictionary [
	^ self basicNew setNumber: 1; setRing: aSet; setSecrets: aDictionary; complete
]

{ #category : #'enrollment codes' }
TesseraDirectoriesSuite >> codeOf: someBytes secret: aSecretName [
	^ self codeOf: someBytes under: (self secretNamed: aSecretName)
]

{ #category : #private }
TesseraDirectoriesSuite >> codeOf: someBytes under: aSecret [
	^ self digest: (TesseraTce encode: { aSecret. someBytes })
]

{ #category : #'enrollment codes' }
TesseraDirectoriesSuite >> deriveSecret: aSecretName from: aMasterName info: someBytes [
	self keep: aSecretName as: (self secretFrom: aMasterName info: someBytes)
]

{ #category : #'enrollment codes' }
TesseraDirectoriesSuite >> destroySecret: aSecretName [
	secrets removeKey: aSecretName ifAbsent: [ nil ]
]

{ #category : #'enrollment codes' }
TesseraDirectoriesSuite >> holdsSecret: aSecretName [
	^ secrets includesKey: aSecretName
]

{ #category : #'enrollment codes' }
TesseraDirectoriesSuite >> isCode: aCode of: someBytes secret: aMasterName info: moreBytes [
	^ aCode = (self codeOf: someBytes under: (self secretFrom: aMasterName info: moreBytes))
]

{ #category : #private }
TesseraDirectoriesSuite >> keep: aSecretName as: aSecret [
	self checkDirectory.
	(self holdsSecret: aSecretName) ifTrue: [ ^ TesseraTrustUnavailable new signal: 'there is a secret named ' , aSecretName ].
	secrets at: aSecretName put: aSecret
]

{ #category : #'key pairs' }
TesseraDirectoriesSuite >> makeRootKey: aKeyName [
	^ self makeKey: aKeyName
]

{ #category : #'enrollment codes' }
TesseraDirectoriesSuite >> makeSecret: aMasterName [
	"Never the same twice: how many I made is kept beside them, under a name that is no secret's."
	| count |
	count := (secrets at: #made ifAbsent: [ 0 ]) + 1.
	self keep: aMasterName as: (self digest: (TesseraTce encode: { 'a master secret' utf8Encoded. count })).
	secrets at: #made put: count
]

{ #category : #private }
TesseraDirectoriesSuite >> secretFrom: aMasterName info: someBytes [
	^ self digest: (TesseraTce encode: { self secretNamed: aMasterName. someBytes })
]

{ #category : #private }
TesseraDirectoriesSuite >> secretNamed: aSecretName [
	^ secrets at: aSecretName ifAbsent: [ TesseraTrustUnavailable new signal: 'no secret named ' , aSecretName ]
]

{ #category : #initialization }
TesseraDirectoriesSuite >> setSecrets: aDictionary [
	secrets := aDictionary
]
