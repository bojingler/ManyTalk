"Fixture (F-34.3-177, F-34.3-178): a typed failure with a scalar payload (code) and an explicitly
omitted working object (#omitting : { #workingObject : nil }), which the encoder never reads and
the reconstruction installs as its default nil."
Class {
	#name : #ConformanceValidationFailure,
	#superclass : #Error,
	#instVars : [ 'code', 'workingObject' ],
	#escapeSchema : { #tag : #ConformanceValidationFailure, #delivery : #typed, #fields : { #messageText : #immutableText, #code : #scalar }, #omitting : { #workingObject : nil } },
	#category : 'Conformance-Schemas'
}

{ #category : #initialization }
ConformanceValidationFailure >> setCode: anInteger [
	code := anInteger
]

{ #category : #initialization }
ConformanceValidationFailure >> setCode: anInteger working: anObject [
	code := anInteger.
	workingObject := anObject
]

{ #category : #accessing }
ConformanceValidationFailure >> code [
	^ code
]

{ #category : #accessing }
ConformanceValidationFailure >> workingObject [
	^ workingObject
]
