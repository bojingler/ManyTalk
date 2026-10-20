"Fixture (F-34.3-196): the Error an in-scope ensure: block signals while the final abort unwinds
the attempt. Its typed schema makes its reconstruction an instance of this class, so the outside
handler can tell it from the exception it replaced (§19.11.8; ADR-019 B.7, L.4)."
Class {
	#name : #ConformanceCleanupFailure,
	#superclass : #Error,
	#escapeSchema : { #tag : #ConformanceCleanupFailure, #delivery : #typed, #fields : { #messageText : #immutableText }, #omitting : { #signalContext : nil } },
	#category : 'Conformance-Transactions'
}
