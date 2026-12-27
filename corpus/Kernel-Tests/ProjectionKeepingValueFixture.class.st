"Fixture of ProjectedReportGraphTest (ADR-016 §3): a value with the fields and the projection of a
ProjectionKeepingFixture; several holders can share one."
Class {
	#name : #ProjectionKeepingValueFixture,
	#superclass : #ValueObject,
	#kind : #value,
	#fields : [ #kept, #made ],
	#exportProjection : { #fields : { #kept : #survivingReference, #made : #projection } },
	#category : 'Kernel-Tests'
}

{ #category : #'instance creation' }
ProjectionKeepingValueFixture class >> kept: anObject made: another [
	^ self basicNew setKept: anObject made: another; complete
]

{ #category : #initialization }
ProjectionKeepingValueFixture >> setKept: anObject made: another [
	kept := anObject.
	made := another
]
