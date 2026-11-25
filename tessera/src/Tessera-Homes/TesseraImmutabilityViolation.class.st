"I am signalled when a turn breaks TESSERA §1.1.3's rules: publishDeeplyImmutable sent to a published mutable object, a frozen graph that references a published mutable object, a store into a frozen temporary or into a published deeply immutable object. The turn aborts and the home records Rejected(ImmutabilityViolation), REJ reason 4 with the object's qualified reference, or null for a temporary (edition 16 R7); the turn records the violation before it signals me, so that a handler of the application that swallows me does not keep the turn from aborting. reference is the canonical bytes of [7, timeline, oid], or of null."
Class {
	#name : #TesseraImmutabilityViolation,
	#superclass : #Error,
	#instVars : [ 'reference' ],
	#escapeSchema : { #tag : #TesseraImmutabilityViolation, #delivery : #typed, #fields : { #messageText : #immutableText, #reference : #immutableBytes }, #omitting : { #signalContext : nil } },
	#category : 'Tessera-Homes'
}

{ #category : #'instance creation' }
TesseraImmutabilityViolation class >> reference: aReferenceOrNil [
	"aReferenceOrNil is a TesseraQualifiedReference, or nil for a temporary."
	^ self new setReference: (TesseraTce encode: (TesseraValues structureOf: aReferenceOrNil))
]

{ #category : #accessing }
TesseraImmutabilityViolation >> reference [
	"The qualified reference of the object, a TesseraQualifiedReference, or nil for a temporary."
	^ TesseraValues valueOf: (TesseraTce decode: reference)
]

{ #category : #initialization }
TesseraImmutabilityViolation >> setReference: someBytes [
	reference := someBytes
]
