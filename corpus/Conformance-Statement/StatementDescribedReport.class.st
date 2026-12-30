"Fixture of StagedConformanceTest (row R-21.1-05; ADR-016 §3, §4; ADR-021 A.2): a report-like
identity object with a declarative export projection over its source text, and a would-be
describer, describeForExport, which records every run in the shared probe cell it was given.
Describers are an extension 0.11 leaves out, as 0.1 to 0.10 did: a failure field declared #described is
exported through this projection, and the probe shows the describer was never sent. The probe is
not named by the projection, so the encoder never reads it."
Class {
	#name : #StatementDescribedReport,
	#superclass : #IdentityObject,
	#instVars : [ 'source', 'probe' ],
	#exportProjection : { #fields : { #source : #immutableText }, #limits : { #depth : 4, #nodes : 64, #bytes : 4096 } },
	#category : 'Conformance-Statement'
}

{ #category : #'instance creation' }
StatementDescribedReport class >> source: aString probe: aSharedReference [
	^ self new setSource: aString probe: aSharedReference
]

{ #category : #initialization }
StatementDescribedReport >> setSource: aString probe: aSharedReference [
	source := aString.
	probe := aSharedReference
]

{ #category : #describing }
StatementDescribedReport >> describeForExport [
	"The describer a class would name under #exportDescriber (ADR-016 §4): it counts its runs in
	the probe cell and answers a description. ManyTalk never sends it (R-21.1-05)."
	probe at: 1 put: (probe at: 1) + 1.
	^ 'described: ' , source
]
