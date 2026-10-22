"Fixture of ChildFailureExportTest (ADR-020 F.2, F.5, G.4; slice WS-X2.1): a typed failure whose
one payload is a #survivingReference, so that the object it carries across a transaction's abort
boundary keeps its identity when it lies outside the aborted attempt's chunks and makes the
delivery descriptive, the field omitted, when the aborted attempt owns it (§19.4-19.5, §19.9)."
Class {
	#name : #ChildFailureCarrierFixture,
	#superclass : #Error,
	#instVars : [ 'reference' ],
	#escapeSchema : { #tag : #ChildFailureCarrierFixture, #delivery : #typed, #fields : { #messageText : #immutableText, #reference : #survivingReference }, #omitting : { #signalContext : nil } },
	#category : 'Kernel-Tests'
}

{ #category : #accessing }
ChildFailureCarrierFixture >> reference [
	^ reference
]

{ #category : #initialization }
ChildFailureCarrierFixture >> reference: anObject [
	reference := anObject
]
