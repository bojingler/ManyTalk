"I am signalled when a turn sends to a mutable object of another home that its request declared (TESSERA §1.1.4, §1.2 rule 7, 'A declared mutable object'; TM5's slice 5b4): staging found the object mutable and staged its fact alone, so the turn cannot read it, and the home records Rejected(CrossHomeTransaction), REJ reason 3 with the object's qualified reference (edition 16 R7), whether or not the application catches me (TesseraTurn violation). reference is the canonical bytes of that reference, [7, timeline, oid]. The home signals me for a send its staging answers (TesseraHome stagedRead:in:)."
Class {
	#name : #TesseraCrossHomeTransaction,
	#superclass : #Error,
	#instVars : [ 'reference' ],
	#escapeSchema : { #tag : #TesseraCrossHomeTransaction, #delivery : #typed, #fields : { #messageText : #immutableText, #reference : #immutableBytes }, #omitting : { #signalContext : nil } },
	#category : 'Tessera-Homes'
}

{ #category : #'instance creation' }
TesseraCrossHomeTransaction class >> timeline: aTimeline oid: anOid [
	^ self new setReference: (TesseraTce encode: { 7. aTimeline. anOid })
]

{ #category : #accessing }
TesseraCrossHomeTransaction >> reference [
	"The qualified reference of the object, a TesseraQualifiedReference."
	^ TesseraValues valueOf: (TesseraTce decode: reference)
]

{ #category : #initialization }
TesseraCrossHomeTransaction >> setReference: someBytes [
	reference := someBytes
]
