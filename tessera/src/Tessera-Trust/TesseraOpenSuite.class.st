"I am TS-0, the open stub of TESSERA's trust suite (ADR-T01 H), for the milestones before the security layer: I compute H and C for real, check structure and identities, and sign nothing — my signature is a fixed mark, which I verify — so I secure nothing and must never serve a deployment. What I exist for is that every path on which trust is refused runs from the first day: refusing: answers a suite like me that also refuses the signatures of one more public key, and a floor refuses credentials as it will under TS-1. I am a value (refusedKeys, the canonical bytes of the sorted keys I refuse), so a node hands me to its homes and a refusal is a new suite, not a change behind anyone's back. TesseraOpenSuite open answers one that refuses nobody."
Class {
	#name : #TesseraOpenSuite,
	#superclass : #TesseraTrustSuite,
	#kind : #value,
	#fields : [ #refusedKeys ],
	#equalityKey : [ #refusedKeys ],
	#category : 'Tessera-Trust'
}

{ #category : #'instance creation' }
TesseraOpenSuite class >> open [
	^ self withRefusedKeys: #()
]

{ #category : #signatures }
TesseraOpenSuite class >> unsignedMark [
	"What TS-0 writes where a signature would stand."
	^ 'TS-0: not signed' utf8Encoded
]

{ #category : #'instance creation' }
TesseraOpenSuite class >> withRefusedKeys: someKeys [
	^ self basicNew setRefusedKeys: (TesseraTce encode: (TesseraTrustRecords sortedByEncoding: someKeys)); complete
]

{ #category : #refusing }
TesseraOpenSuite >> refusedKeyList [
	^ TesseraTce decode: refusedKeys
]

{ #category : #refusing }
TesseraOpenSuite >> refusing: aPublicKey [
	"A suite like me that refuses aPublicKey's signatures too."
	^ self class withRefusedKeys: (self refusedKeyList copyWith: aPublicKey)
]

{ #category : #initialization }
TesseraOpenSuite >> setRefusedKeys: someBytes [
	refusedKeys := someBytes
]

{ #category : #identity }
TesseraOpenSuite >> suiteNumber [
	^ 0
]

{ #category : #signatures }
TesseraOpenSuite >> verify: aSignature of: aTbs context: aContextString publicKey: aPublicKey [
	^ aSignature = self class unsignedMark and: [ (self refusedKeyList includes: aPublicKey) not ]
]

{ #category : #signatures }
TesseraOpenSuite >> sign: aTbs context: aContextString key: aKeyName [
	"The fixed mark: I hold no keys, and look for none under aKeyName."
	^ self class unsignedMark
]
