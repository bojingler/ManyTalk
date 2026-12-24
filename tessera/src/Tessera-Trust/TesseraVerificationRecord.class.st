"I am what staging keeps once a supplier's statement has verified (TESSERA §1.2, rule 5, 'Verification records'): the credential identity and epoch of the signer, and the lineage, timeline and position the statement gave. Staging keeps no statement and no signature; rule 4 compares me at the evaluation, and a rise of the floor past my credential drops what I describe (TesseraFloor refusesRecord:). I keep the number of the signer's suite besides, which rule 5 does not name: a floor refuses a credential by its epoch, its identity or its suite (§6.5.3, §6.5.6; R9.3), and without the suite a floor that retires one would leave standing what was verified under it (TM7's slice 7b). I am the leader's memory, encoded nowhere."
Class {
	#name : #TesseraVerificationRecord,
	#superclass : #ValueObject,
	#kind : #value,
	#fields : [ #credential, #suite, #epoch, #lineage, #timeline, #position ],
	#equalityKey : [ #credential, #suite, #epoch, #lineage, #timeline, #position ],
	#category : 'Tessera-Trust'
}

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

{ #category : #accessing }
TesseraVerificationRecord >> timeline [
	^ timeline
]

{ #category : #'instance creation' }
TesseraVerificationRecord class >> credential: anIdentity suite: aSuite epoch: anEpoch lineage: aLineage timeline: aTimeline position: aPosition [
	^ self basicNew setCredential: anIdentity suite: aSuite epoch: anEpoch lineage: aLineage timeline: aTimeline position: aPosition; complete
]

{ #category : #initialization }
TesseraVerificationRecord >> setCredential: anIdentity suite: aSuite epoch: anEpoch lineage: aLineage timeline: aTimeline position: aPosition [
	credential := anIdentity.
	suite := aSuite.
	epoch := anEpoch.
	lineage := aLineage.
	timeline := aTimeline.
	position := aPosition
]

{ #category : #accessing }
TesseraVerificationRecord >> suiteNumber [
	"The number of the suite under which the credential I name was issued (R9.3)."
	^ suite
]
