"Fixture of ExportProjectionTest (ADR-016 §3, §4): a failure delivered descriptively whose report
field is declared #described. Describers (ADR-016 §4) are not built and are off in conformance
runs, so #described encodes exactly as #projection: the program runs unchanged, and descriptive
delivery lists the ProjectedDescription among the FailureDescription's fields."
Class {
	#name : #ProjectionDescribedFailureFixture,
	#superclass : #Error,
	#instVars : [ 'report' ],
	#escapeSchema : { #tag : #ProjectionDescribedFailureFixture, #delivery : #descriptive, #fields : { #messageText : #immutableText, #report : #described } },
	#category : 'Kernel-Tests'
}

{ #category : #'instance creation' }
ProjectionDescribedFailureFixture class >> report: anObject [
	^ self new setReport: anObject
]

{ #category : #initialization }
ProjectionDescribedFailureFixture >> setReport: anObject [
	report := anObject
]
