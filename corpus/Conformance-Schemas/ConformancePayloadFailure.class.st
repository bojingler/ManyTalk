"Fixture (F-34.3-179, §19.11.4): a typed failure with one field of each reference-carrying kind —
a #completedValue, a #survivingReference and a #boundedSequence — so that the admissibility of
embedded identity references, surviving references and sequence elements is observable: a
violation makes the whole export descriptive with the field omitted (§19.11.6)."
Class {
	#name : #ConformancePayloadFailure,
	#superclass : #Error,
	#instVars : [ 'payload', 'reference', 'items' ],
	#escapeSchema : { #tag : #ConformancePayloadFailure, #delivery : #typed, #fields : { #messageText : #immutableText, #payload : #completedValue, #reference : #survivingReference, #items : #boundedSequence } },
	#category : 'Conformance-Schemas'
}

{ #category : #initialization }
ConformancePayloadFailure >> setPayload: aValue reference: anObject items: aSequence [
	payload := aValue.
	reference := anObject.
	items := aSequence
]

{ #category : #accessing }
ConformancePayloadFailure >> payload [
	^ payload
]

{ #category : #accessing }
ConformancePayloadFailure >> reference [
	^ reference
]

{ #category : #accessing }
ConformancePayloadFailure >> items [
	^ items
]
