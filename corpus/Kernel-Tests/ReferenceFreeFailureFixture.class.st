"Fixture of ReferenceFreeValueTest (ADR-016 §2): a typed failure whose payload is declared
#completedValue. A reference-free payload is exported by reference in O(1), however deep; a
payload deeper than the boundary walk's bound that embeds an identity reference is inadmissible,
and the export falls back to descriptive delivery with the field omitted (§19.11.6)."
Class {
	#name : #ReferenceFreeFailureFixture,
	#superclass : #Error,
	#instVars : [ 'payload' ],
	#escapeSchema : { #tag : #ReferenceFreeFailureFixture, #delivery : #typed, #fields : { #messageText : #immutableText, #payload : #completedValue } },
	#category : 'Kernel-Tests'
}

{ #category : #'instance creation' }
ReferenceFreeFailureFixture class >> payload: aValue [
	^ self new setPayload: aValue
]

{ #category : #initialization }
ReferenceFreeFailureFixture >> setPayload: aValue [
	payload := aValue
]

{ #category : #accessing }
ReferenceFreeFailureFixture >> payload [
	^ payload
]
