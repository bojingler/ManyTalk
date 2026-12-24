"I am one side's proof on a connection (TESSERA §6.5.4; edition 16 R9.4, CHPROOF): signed by the side's machine, it names the side, 0 the initiator and 1 the responder, the connection's binding, the credential the side presents and the one it was presented. I keep the signed object's bytes. verifiedWith:side:binding:credential:peer: is the check of the side that receives me: I am the other side's, of this very connection, over the credential given and the one I presented myself, and that credential's key signed me. The peer's credential is nil only in the responder's proof to an enrollee, which presents none (R9.5)."
Class {
	#name : #TesseraChannelProof,
	#superclass : #ValueObject,
	#kind : #value,
	#fields : [ #signed ],
	#equalityKey : [ #signed ],
	#category : 'Tessera-Trust'
}

{ #category : #'instance creation' }
TesseraChannelProof class >> fromSigned: someBytes [
	"The proof someBytes sign, or TesseraTrustRefused where they are not a well-formed CHPROOF."
	| record |
	record := TesseraTce decode: (TesseraTrustRecords partsOfSigned: someBytes) first.
	(record isArray and: [ record size = 5 and: [ record first = 46 ] ]) ifFalse: [ ^ TesseraTrustRefused new signal: 'malformed: not a channel proof' ].
	((record at: 2) = 0 or: [ (record at: 2) = 1 ]) ifFalse: [ ^ TesseraTrustRefused new signal: 'malformed: a proof of neither side' ].
	((TesseraTrustRecords isIdentity: (record at: 3)) and: [ TesseraTrustRecords isIdentity: (record at: 4) ])
		ifFalse: [ ^ TesseraTrustRefused new signal: 'malformed: a proof without a binding or a credential' ].
	((TesseraTrustRecords isIdentity: (record at: 5)) or: [ (record at: 5) isNil and: [ (record at: 2) = 1 ] ])
		ifFalse: [ ^ TesseraTrustRefused new signal: 'malformed: a proof without the peer''s credential' ].
	^ self basicNew setSigned: someBytes; complete
]

{ #category : #accessing }
TesseraChannelProof >> binding [
	^ self record at: 3
]

{ #category : #accessing }
TesseraChannelProof >> ownCredential [
	"The identity of the credential that the side which signed me presents."
	^ self record at: 4
]

{ #category : #accessing }
TesseraChannelProof >> peerCredential [
	"The identity of the credential that side was presented, or nil."
	^ self record at: 5
]

{ #category : #accessing }
TesseraChannelProof >> record [
	^ TesseraTce decode: (TesseraTrustRecords partsOfSigned: signed) first
]

{ #category : #initialization }
TesseraChannelProof >> setSigned: someBytes [
	signed := someBytes
]

{ #category : #accessing }
TesseraChannelProof >> side [
	"0 the initiator's, 1 the responder's."
	^ self record at: 2
]

{ #category : #accessing }
TesseraChannelProof >> signed [
	^ signed
]

{ #category : #verifying }
TesseraChannelProof >> verifiedWith: aSuite side: aSide binding: aBinding credential: aCredential peer: anIdentityOrNil [
	"Myself, once I verify as the proof of side aSide, which presented aCredential, on the connection whose exporter gave aBinding, to a side that presented the credential of anIdentityOrNil (nil an enrollee, R9.5); TesseraTrustRefused otherwise. That aCredential verifies and stands is checked before (R9.4, 'Order of checks')."
	| record |
	record := self record.
	(record at: 2) = aSide ifFalse: [ ^ TesseraTrustRefused new signal: 'a proof of the other side' ].
	(record at: 3) = aBinding ifFalse: [ ^ TesseraTrustRefused new signal: 'a proof bound to another connection' ].
	(record at: 4) = aCredential identity ifFalse: [ ^ TesseraTrustRefused new signal: 'a proof under another credential than the one presented' ].
	(record at: 5) = anIdentityOrNil ifFalse: [ ^ TesseraTrustRefused new signal: 'a proof to a side with another credential' ].
	aSuite recordOfSigned: signed publicKey: aCredential publicKey.
	^ self
]
