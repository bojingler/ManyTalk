"Fixture of ChildFailureExportTest and of mt-interp's tests/executor.rs (§19.11.5): a failure with two
fields declared #projection, so that the second is read after the first has been described."
Class {
	#name : #ProjectionPairFailureFixture,
	#superclass : #Error,
	#instVars : [ 'first', 'second' ],
	#escapeSchema : { #tag : #ProjectionPairFailureFixture, #delivery : #typed, #fields : { #messageText : #immutableText, #first : #projection, #second : #projection } },
	#category : 'Kernel-Tests'
}

{ #category : #'instance creation' }
ProjectionPairFailureFixture class >> first: anObject second: anotherObject [
	^ self new setFirst: anObject second: anotherObject
]

{ #category : #initialization }
ProjectionPairFailureFixture >> setFirst: anObject second: anotherObject [
	first := anObject.
	second := anotherObject
]
