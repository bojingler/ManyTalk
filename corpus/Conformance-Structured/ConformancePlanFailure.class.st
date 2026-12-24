"Fixture of ConformanceAnswerPlanTest (§19.12.6): the first of three failures below one another, of
which this one and the last, ConformancePlanLeafFailure, have an escape schema and so a tag, and
ConformancePlanSubfailure between them has none."
Class {
	#name : #ConformancePlanFailure,
	#superclass : #Error,
	#escapeSchema : { #tag : #ConformancePlanFailure, #delivery : #typed, #fields : { #messageText : #immutableText }, #omitting : { #signalContext : nil } },
	#category : 'Conformance-Structured'
}
