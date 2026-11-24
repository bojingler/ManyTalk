"I am TESSERA's qualified reference (§1.1.1; edition 16 R2, value kind 7): a timeline and a 16-byte OID, the form a reference has wherever it leaves object state — in a request's key and binding, a result, an outbox instruction. I am a value of two value fields, so I cross every boundary and two of me with the same fields are ==. My structure is [7, timeline, oid]."
Class {
	#name : #TesseraQualifiedReference,
	#superclass : #ValueObject,
	#kind : #value,
	#fields : [ #timeline, #oid ],
	#equalityKey : [ #timeline, #oid ],
	#category : 'Tessera-Encoding'
}

{ #category : #'instance creation' }
TesseraQualifiedReference class >> timeline: anInteger oid: aByteArray [
	(anInteger isInteger and: [ anInteger >= 0 ]) ifFalse: [ ^ TesseraEncodingError new signal: 'a timeline is an unsigned Integer' ].
	(aByteArray class == ByteArray and: [ aByteArray size = 16 ]) ifFalse: [ ^ TesseraEncodingError new signal: 'an OID is 16 bytes' ].
	^ self basicNew setTimeline: anInteger oid: aByteArray; complete
]

{ #category : #accessing }
TesseraQualifiedReference >> oid [
	^ oid
]

{ #category : #printing }
TesseraQualifiedReference >> printOn: aStream [
	aStream nextPutAll: 'a TesseraQualifiedReference ('; print: timeline; nextPutAll: ', '; nextPutAll: (TesseraTce hexOf: oid); nextPutAll: ')'
]

{ #category : #initialization }
TesseraQualifiedReference >> setTimeline: anInteger oid: aByteArray [
	timeline := anInteger.
	oid := aByteArray
]

{ #category : #encoding }
TesseraQualifiedReference >> tesseraStructure [
	^ { 7. timeline. oid }
]

{ #category : #accessing }
TesseraQualifiedReference >> timeline [
	^ timeline
]
