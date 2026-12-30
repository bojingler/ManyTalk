"Fixture of StagedConformanceTest (row R-21.1-05; ADR-016 §3, §4): a failure delivered
descriptively whose report field is declared #described. Describers are not part of ManyTalk 0.11
(nor were they of 0.1 to 0.8), so #described encodes exactly as #projection: the report crosses as the
ProjectedDescription its class's projection produces, and the report's describeForExport is never
sent."
Class {
	#name : #StatementDescribedFailure,
	#superclass : #Error,
	#instVars : [ 'report' ],
	#escapeSchema : { #tag : #StatementDescribedFailure, #delivery : #descriptive, #fields : { #messageText : #immutableText, #report : #described } },
	#category : 'Conformance-Statement'
}

{ #category : #'instance creation' }
StatementDescribedFailure class >> report: aReport [
	^ self new setReport: aReport
]

{ #category : #initialization }
StatementDescribedFailure >> setReport: aReport [
	report := aReport
]
