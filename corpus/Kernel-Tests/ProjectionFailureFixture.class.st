"Fixture of ExportProjectionTest (ADR-016 §3): a typed failure whose report field is declared
#projection, as ADR-016's ParseFailure. Typed reconstruction installs the ProjectedDescription the
encoder produced in the report field of a fresh instance; descriptive delivery would list it.
Reading the field runs no method of the report (F-34.3-175) and reconstruction no constructor of
this class (F-34.3-176): the noise counters below stay at zero."
Class {
	#name : #ProjectionFailureFixture,
	#superclass : #Error,
	#instVars : [ 'report' ],
	#escapeSchema : { #tag : #ProjectionFailureFixture, #delivery : #typed, #fields : { #messageText : #immutableText, #report : #projection } },
	#category : 'Kernel-Tests'
}

{ #category : #'instance creation' }
ProjectionFailureFixture class >> report: anObject [
	^ self new setReport: anObject
]

{ #category : #initialization }
ProjectionFailureFixture >> setReport: anObject [
	report := anObject
]

{ #category : #accessing }
ProjectionFailureFixture >> report [
	^ report
]
