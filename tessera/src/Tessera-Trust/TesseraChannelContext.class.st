"I am the context of a connection between two machines (TESSERA §6.5.4; edition 16 R9.4, CHCTX): the trust suite, the profile version in force, the deployment and lineage, and each side's machine with the role it speaks in, the initiator, who is the TLS client, first. I keep my canonical bytes, since both sides send the same ones and H of them is the context of the TLS exporter whose 48 bytes are the connection's binding (exporterContext). fromBytes: refuses what is not well formed: a role that is none, a responder that claims the enrollee's, and an enrollee whose responder is not the identity authority. A context whose initiator claims role 8 is an enrollment connection's (isEnrollment; R9.5, and R9.6 for a key rotation), any other a secure channel's, so the bindings of the two are never the same. Whether a side holds the role it claims is its credential's to show, and the caller's to check."
Class {
	#name : #TesseraChannelContext,
	#superclass : #ValueObject,
	#kind : #value,
	#fields : [ #bytes ],
	#equalityKey : [ #bytes ],
	#category : 'Tessera-Trust'
}

{ #category : #'instance creation' }
TesseraChannelContext class >> fromBytes: someBytes [
	"The context whose canonical encoding someBytes are, or TesseraTrustRefused."
	| record |
	record := someBytes class == ByteArray
		ifTrue: [ [ TesseraTce decode: someBytes ] on: TesseraEncodingError do: [ :e | e return: nil ] ]
		ifFalse: [ nil ].
	(self isContext: record) ifFalse: [ ^ TesseraTrustRefused new signal: 'malformed: not the context of a connection' ].
	^ self basicNew setBytes: someBytes; complete
]

{ #category : #checking }
TesseraChannelContext class >> isContext: aRecord [
	(aRecord isArray and: [ aRecord size = 7 and: [ aRecord first = 45 ] ]) ifFalse: [ ^ false ].
	((TesseraTrustRecords isUnsigned: (aRecord at: 2)) and: [ TesseraTrustRecords isUnsigned: (aRecord at: 5) ]) ifFalse: [ ^ false ].
	((aRecord at: 3) class == ByteArray and: [ (aRecord at: 4) class == ByteArray ]) ifFalse: [ ^ false ].
	((self isSide: (aRecord at: 6)) and: [ self isSide: (aRecord at: 7) ]) ifFalse: [ ^ false ].
	^ (((aRecord at: 6) at: 2) at: 1) = 8
		ifTrue: [ (((aRecord at: 7) at: 2) at: 1) = 2 ]
		ifFalse: [ (((aRecord at: 7) at: 2) at: 1) ~= 8 ]
]

{ #category : #checking }
TesseraChannelContext class >> isSide: aValue [
	"Whether aValue is one side of a context, [machineId, [role, scope]]."
	^ aValue isArray and: [ aValue size = 2 and: [ (aValue at: 1) class == ByteArray and: [ TesseraTrustRecords isRole: (aValue at: 2) ] ] ]
]

{ #category : #'instance creation' }
TesseraChannelContext class >> of: aStructure [
	"The context a CHCTX structure states (TesseraTrustRecords channelContextSuite:profile:deployment:lineage:initiator:responder:)."
	^ self fromBytes: (TesseraTce encode: aStructure)
]

{ #category : #accessing }
TesseraChannelContext >> bytes [
	"TCE(CHCTX), which both sides send (R9.4)."
	^ bytes
]

{ #category : #accessing }
TesseraChannelContext >> deployment [
	^ self record at: 4
]

{ #category : #binding }
TesseraChannelContext >> exporterContext [
	"The context of the TLS exporter, H(TCE(CHCTX)) (R9.4, 'Binding'); its label is TesseraTrustRecords exporterLabel."
	^ TesseraSha384 digestOf: bytes
]

{ #category : #accessing }
TesseraChannelContext >> initiator [
	"The machine ID of the side that opened the connection."
	^ (self record at: 6) at: 1
]

{ #category : #accessing }
TesseraChannelContext >> initiatorRole [
	^ (self record at: 6) at: 2
]

{ #category : #testing }
TesseraChannelContext >> isEnrollment [
	"Whether my connection serves an enrollment or a key rotation, its initiator in role 8 (R9.5, R9.6), and is no secure channel."
	^ self initiatorRole first = 8
]

{ #category : #accessing }
TesseraChannelContext >> lineage [
	^ self record at: 5
]

{ #category : #accessing }
TesseraChannelContext >> profile [
	"The profile version in force, a String."
	^ (self record at: 3) utf8Decoded
]

{ #category : #accessing }
TesseraChannelContext >> record [
	^ TesseraTce decode: bytes
]

{ #category : #accessing }
TesseraChannelContext >> responder [
	"The machine ID of the side that accepted the connection."
	^ (self record at: 7) at: 1
]

{ #category : #accessing }
TesseraChannelContext >> responderRole [
	^ (self record at: 7) at: 2
]

{ #category : #initialization }
TesseraChannelContext >> setBytes: someBytes [
	bytes := someBytes
]

{ #category : #accessing }
TesseraChannelContext >> suiteNumber [
	^ self record at: 2
]
