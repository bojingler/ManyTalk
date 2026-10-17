"Fixture (F-34.3-183): a typed failure with #causalLimit : 2, so that a deeper cause chain is
truncated and marked, and a cyclic chain is cut by identity (ADR-011 F.2)."
Class {
	#name : #ConformanceChainFailure,
	#superclass : #Error,
	#escapeSchema : { #tag : #ConformanceChainFailure, #delivery : #typed, #fields : { #messageText : #immutableText }, #causalLimit : 2 },
	#category : 'Conformance-Schemas'
}
