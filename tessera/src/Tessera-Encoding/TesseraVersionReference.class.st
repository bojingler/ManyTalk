"I am TESSERA's version reference (§1.2, Phase 2; edition 16 R2, value kind 8): a timeline, a 16-byte OID and a home revision, naming the object as it stood at that revision. Version references stay disabled until TESSERA's Phase 2; I exist so that every value of R2 has its form, and edition 16's vectors can be reproduced. My structure is [8, timeline, oid, revision]."
Class {
	#name : #TesseraVersionReference,
	#superclass : #ValueObject,
	#kind : #value,
	#fields : [ #timeline, #oid, #revision ],
	#equalityKey : [ #timeline, #oid, #revision ],
	#category : 'Tessera-Encoding'
}

{ #category : #'instance creation' }
TesseraVersionReference class >> timeline: anInteger oid: aByteArray revision: aRevision [
	(anInteger isInteger and: [ anInteger >= 0 ]) ifFalse: [ ^ TesseraEncodingError new signal: 'a timeline is an unsigned Integer' ].
	(aByteArray class == ByteArray and: [ aByteArray size = 16 ]) ifFalse: [ ^ TesseraEncodingError new signal: 'an OID is 16 bytes' ].
	(aRevision isInteger and: [ aRevision >= 0 ]) ifFalse: [ ^ TesseraEncodingError new signal: 'a revision is an unsigned Integer' ].
	^ self basicNew setTimeline: anInteger oid: aByteArray revision: aRevision; complete
]

{ #category : #accessing }
TesseraVersionReference >> oid [
	^ oid
]

{ #category : #accessing }
TesseraVersionReference >> revision [
	^ revision
]

{ #category : #initialization }
TesseraVersionReference >> setTimeline: anInteger oid: aByteArray revision: aRevision [
	timeline := anInteger.
	oid := aByteArray.
	revision := aRevision
]

{ #category : #encoding }
TesseraVersionReference >> tesseraStructure [
	^ { 8. timeline. oid. revision }
]

{ #category : #accessing }
TesseraVersionReference >> timeline [
	^ timeline
]
