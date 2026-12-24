"I am the issuer of a recovery lineage as the trust root certifies it (TESSERA §6.5.3; edition 16 R9.3, ISSUER): the signed object [tbs, signature] in which the trust root's key signs the issuer's public key for one lineage of one deployment. I keep exactly those bytes, which every opening message carries (R9.4), and answer the record's parts from them. fromSigned: refuses what is not a well-formed ISSUER; verifiedBy:rootKey: checks the trust root's signature under a suite. The key I name verifies the lineage's machine credentials and floors, and nothing else."
Class {
	#name : #TesseraIssuer,
	#superclass : #ValueObject,
	#kind : #value,
	#fields : [ #signed ],
	#equalityKey : [ #signed ],
	#category : 'Tessera-Trust'
}

{ #category : #'instance creation' }
TesseraIssuer class >> fromSigned: someBytes [
	"The issuer someBytes sign, or TesseraTrustRefused where they are not a well-formed ISSUER (R9.3)."
	| record |
	record := TesseraTrustRecords recordOfType: 41 size: 5 inSigned: someBytes.
	((TesseraTrustRecords isUnsigned: (record at: 2)) and: [ (record at: 3) class == ByteArray and: [ (TesseraTrustRecords isUnsigned: (record at: 4)) and: [ TesseraTrustRecords isPublicKey: (record at: 5) ] ] ])
		ifFalse: [ ^ TesseraTrustRefused new signal: 'malformed: an issuer without a suite, a deployment, a lineage or a key' ].
	^ self basicNew setSigned: someBytes; complete
]

{ #category : #accessing }
TesseraIssuer >> deployment [
	^ self record at: 3
]

{ #category : #accessing }
TesseraIssuer >> lineage [
	^ self record at: 4
]

{ #category : #accessing }
TesseraIssuer >> publicKey [
	"The key under which the lineage's machine credentials and floors verify."
	^ self record at: 5
]

{ #category : #accessing }
TesseraIssuer >> record [
	^ TesseraTce decode: (TesseraTrustRecords partsOfSigned: signed) first
]

{ #category : #initialization }
TesseraIssuer >> setSigned: someBytes [
	signed := someBytes
]

{ #category : #accessing }
TesseraIssuer >> signed [
	^ signed
]

{ #category : #accessing }
TesseraIssuer >> suiteNumber [
	^ self record at: 2
]

{ #category : #verifying }
TesseraIssuer >> verifiedBy: aSuite rootKey: aPublicKey [
	"Myself, once the trust root's signature verifies; TesseraTrustRefused otherwise."
	aSuite recordOfSigned: signed publicKey: aPublicKey.
	^ self
]
