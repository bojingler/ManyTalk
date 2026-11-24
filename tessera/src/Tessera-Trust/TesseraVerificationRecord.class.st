"I am what staging keeps once a supplier's statement has verified (TESSERA §1.2, rule 5): the credential identity and epoch of the signer, and the lineage, timeline and position the statement gave. Staging keeps no statement and no signature; rule 4 compares me at the evaluation, and a rise of the floor past my credential drops what I describe."
Class {
	#name : #TesseraVerificationRecord,
	#superclass : #ValueObject,
	#kind : #value,
	#fields : [ #credential, #epoch, #lineage, #timeline, #position ],
	#equalityKey : [ #credential, #epoch, #lineage, #timeline, #position ],
	#category : 'Tessera-Trust'
}

{ #category : #'instance creation' }
TesseraVerificationRecord class >> credential: anIdentity epoch: anEpoch lineage: aLineage timeline: aTimeline position: aPosition [
	^ self basicNew setCredential: anIdentity epoch: anEpoch lineage: aLineage timeline: aTimeline position: aPosition; complete
]

{ #category : #accessing }
TesseraVerificationRecord >> credential [
	^ credential
]

{ #category : #accessing }
TesseraVerificationRecord >> epoch [
	^ epoch
]

{ #category : #accessing }
TesseraVerificationRecord >> lineage [
	^ lineage
]

{ #category : #accessing }
TesseraVerificationRecord >> position [
	^ position
]

{ #category : #initialization }
TesseraVerificationRecord >> setCredential: anIdentity epoch: anEpoch lineage: aLineage timeline: aTimeline position: aPosition [
	credential := anIdentity.
	epoch := anEpoch.
	lineage := aLineage.
	timeline := aTimeline.
	position := aPosition
]

{ #category : #accessing }
TesseraVerificationRecord >> timeline [
	^ timeline
]
