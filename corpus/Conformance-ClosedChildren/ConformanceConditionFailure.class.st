"Fixture (R-20.11-01, F-34.3-003, F-34.3-064; spec §20.11): the ConditionFailure of §20.11's
required stale-failure example, which C1 signals when it finds the shared condition false. Typed,
so that an established one is recognisable in the aggregate by its class name."
Class {
	#name : #ConformanceConditionFailure,
	#superclass : #Error,
	#escapeSchema : { #tag : #ConformanceConditionFailure, #delivery : #typed, #fields : { #messageText : #immutableText }, #omitting : { #signalContext : nil } },
	#category : 'Conformance-ClosedChildren'
}
