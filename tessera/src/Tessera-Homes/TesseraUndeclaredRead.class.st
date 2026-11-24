"I am signalled when a turn sends to an object of another home that its request did not declare (TESSERA §1.1.4, §1.2 rule 7): the turn aborts and the home records Rejected(UndeclaredRead), REJ reason 9 with the object's qualified reference (edition 16 R7). reference is the canonical bytes of that reference, [7, timeline, oid]. The router signals me for a forwarded message inside a turn (ADR-T01 D.5)."
Class {
	#name : #TesseraUndeclaredRead,
	#superclass : #Error,
	#instVars : [ 'reference' ],
	#escapeSchema : { #tag : #TesseraUndeclaredRead, #delivery : #typed, #fields : { #messageText : #immutableText, #reference : #immutableBytes }, #omitting : { #signalContext : nil } },
	#category : 'Tessera-Homes'
}

{ #category : #'instance creation' }
TesseraUndeclaredRead class >> timeline: aTimeline oid: anOid [
	^ self new setReference: (TesseraTce encode: { 7. aTimeline. anOid })
]

{ #category : #accessing }
TesseraUndeclaredRead >> reference [
	"The qualified reference of the object, a TesseraQualifiedReference."
	^ TesseraValues valueOf: (TesseraTce decode: reference)
]

{ #category : #initialization }
TesseraUndeclaredRead >> setReference: someBytes [
	reference := someBytes
]
