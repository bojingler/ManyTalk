"Fixture of the restart offers' tests (§19.12.3): a value with an export projection. Where it cannot
cross as itself it is described by its two fields, kept as itself if the recipient may have it, and made,
usually an object of the transaction that fails."
Class {
	#name : #ConformanceProjectedValue,
	#superclass : #ValueObject,
	#kind : #value,
	#fields : [ #kept, #made ],
	#exportProjection : { #fields : { #kept : #survivingReference, #made : #projection } },
	#category : 'Conformance-Schemas'
}

{ #category : #'instance creation' }
ConformanceProjectedValue class >> kept: anObject made: another [
	^ self basicNew setKept: anObject made: another; complete
]

{ #category : #initialization }
ConformanceProjectedValue >> setKept: anObject made: another [
	kept := anObject.
	made := another
]
