"I am signalled when a turn sends to, or tests, an object under whose OID nothing is published in the turn's timeline (TESSERA §1.2 rule 5, 'The decision'; TM5's slice 5e2): the turn aborts and the home records Rejected(ObjectGone) where the OID is spent, Rejected(NotYetPublished) otherwise — REJ reasons 11 and 10, detail [qualified reference, homeId, position] (edition 16 R7) —, decided from the answer of an observation of publication staged for the attempt, or for an OID of the turn's own home from its applied state. No turn answers false for a flag test of such an object (§7.2 L2224). reference is the canonical bytes of the object's qualified reference, [7, timeline, oid]."
Class {
	#name : #TesseraUnpublishedRead,
	#superclass : #Error,
	#instVars : [ 'reference' ],
	#escapeSchema : { #tag : #TesseraUnpublishedRead, #delivery : #typed, #fields : { #messageText : #immutableText, #reference : #immutableBytes }, #omitting : { #signalContext : nil } },
	#category : 'Tessera-Homes'
}

{ #category : #'instance creation' }
TesseraUnpublishedRead class >> timeline: aTimeline oid: anOid [
	^ self new setReference: (TesseraTce encode: { 7. aTimeline. anOid })
]

{ #category : #accessing }
TesseraUnpublishedRead >> reference [
	"The qualified reference of the object, a TesseraQualifiedReference."
	^ TesseraValues valueOf: (TesseraTce decode: reference)
]

{ #category : #initialization }
TesseraUnpublishedRead >> setReference: someBytes [
	reference := someBytes
]
