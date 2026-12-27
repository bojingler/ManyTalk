"Fixture of ProjectedReportGraphTest (ADR-016 §3): an identity object whose projection has a field of every kind."
Class {
	#name : #ProjectionEveryKindFixture,
	#superclass : #IdentityObject,
	#instVars : [ 'source', 'items', 'value', 'number', 'other', 'bytes', 'kept', 'made' ],
	#exportProjection : { #fields : { #source : #immutableText, #items : #boundedSequence, #value : #completedValue, #number : #scalar, #other : #optional, #bytes : #immutableBytes, #kept : #survivingReference, #made : #projection } },
	#category : 'Kernel-Tests'
}

{ #category : #initialization }
ProjectionEveryKindFixture >> setAll: anArray [
	"One of eight for each field, whether it is of the field's kind or not."
	source := anArray at: 1.
	items := anArray at: 2.
	value := anArray at: 3.
	number := anArray at: 4.
	other := anArray at: 5.
	bytes := anArray at: 6.
	kept := anArray at: 7.
	made := anArray at: 8
]
