"I am the answer of an observation of publication (TESSERA §2.3; TM5's slice 5e1), a value that the leader of the home that made the observation sends to the requester (TesseraObservationRequest): for each OID it named, read from the home's state at the observation's revision, #published where an object is published under it, #spent where nothing is and the OID is spent (§1.1.1, 'Spent OIDs': it lies in a block committed in a term earlier than that of the entry applied last), #unpublished otherwise.

home, lineage, timeline and revision are the observing home's, its lineage and timeline, and the revision its observation entry (OBP, TesseraHomeEntries publicationHome:revision:) recorded; answers is { oid. code } for each OID named, in the request's order; credential is the signed credential of the machine that answered, whose identity and epoch the requester keeps in the record of the answer (§1.2 rule 5, 'Records of answers'; L449-L451). An answer verifies at the requester under its floor, with its lineage and timeline, from a voter of the observed home's group (TM5's slice 5e2)."
Class {
	#name : #TesseraObservationAnswer,
	#superclass : #ValueObject,
	#kind : #value,
	#fields : [ #home, #lineage, #timeline, #revision, #answers, #credential ],
	#equalityKey : [ #home, #lineage, #timeline, #revision, #answers, #credential ],
	#category : 'Tessera-Homes'
}

{ #category : #'instance creation' }
TesseraObservationAnswer class >> home: aHome lineage: aLineage timeline: aTimeline revision: aRevision answers: somePairs credential: someCredentialBytes [
	^ self basicNew
		setHome: aHome lineage: aLineage timeline: aTimeline revision: aRevision answers: (somePairs asArray collect: [ :each | each asArray asReadOnlyCopy ]) asReadOnlyCopy credential: someCredentialBytes;
		complete
]

{ #category : #accessing }
TesseraObservationAnswer >> answers [
	^ answers
]

{ #category : #accessing }
TesseraObservationAnswer >> codeOf: anOid [
	"#published, #unpublished or #spent for an OID the answer names, nil for one it does not."
	^ (answers detect: [ :each | each first = anOid ] ifNone: [ ^ nil ]) last
]

{ #category : #accessing }
TesseraObservationAnswer >> credential [
	^ credential
]

{ #category : #accessing }
TesseraObservationAnswer >> home [
	^ home
]

{ #category : #accessing }
TesseraObservationAnswer >> kind [
	"As a response's kind, so that a caller's history names what it received."
	^ #observed
]

{ #category : #accessing }
TesseraObservationAnswer >> lineage [
	^ lineage
]

{ #category : #accessing }
TesseraObservationAnswer >> revision [
	^ revision
]

{ #category : #private }
TesseraObservationAnswer >> setHome: aHome lineage: aLineage timeline: aTimeline revision: aRevision answers: somePairs credential: someCredentialBytes [
	home := aHome.
	lineage := aLineage.
	timeline := aTimeline.
	revision := aRevision.
	answers := somePairs.
	credential := someCredentialBytes
]

{ #category : #accessing }
TesseraObservationAnswer >> timeline [
	^ timeline
]

{ #category : #copying }
TesseraObservationAnswer >> withCredential: someCredentialBytes [
	"A copy of this answer carrying the signed credential of the machine that answered, as the answer travels to the requester (TesseraWorld reply:delivery:replica:incarnation:, as a supplier's statement is signed on its way)."
	^ self class home: home lineage: lineage timeline: timeline revision: revision answers: answers credential: someCredentialBytes
]
