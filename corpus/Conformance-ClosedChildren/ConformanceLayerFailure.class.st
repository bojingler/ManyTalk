"Fixture (F-34.3-219, F-34.3-220, F-34.3-222, F-34.3-223; spec §20.14, §18.1, §18.3): the
exception a closed child's block signals. A resumable Error — isResumable answers true — so that
what a boundary does to resumability is observable: a flattened atomic: hands its handler the
original object, still resumable (§18.1, F-34.3-220), while atomicNested: hands the enclosing
attempt a fresh typed reconstruction whose resume: signals TransactionBoundaryError (§20.14,
F-34.3-222). Its typed schema keeps the class and the message text (§19.11.8)."
Class {
	#name : #ConformanceLayerFailure,
	#superclass : #Error,
	#escapeSchema : { #tag : #ConformanceLayerFailure, #delivery : #typed, #fields : { #messageText : #immutableText }, #omitting : { #signalContext : nil } },
	#category : 'Conformance-ClosedChildren'
}

{ #category : #testing }
ConformanceLayerFailure >> isResumable [
	"Resumable where it was signalled, unlike Error: a handler on the signalling side may resume
	it. A reconstruction across a closed child's boundary refuses resumption whatever this
	answers (ADR-019 L.5: Exception >> resume: asks the runtime first)."
	^ true
]
