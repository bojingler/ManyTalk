"Fixture of ConformanceInitializationRuleTest (Foundation §4.9.5): an actor behaviour whose message
rule: notes that it arrived, so that the test sees whether a send from an initialization rule took
place."
Class {
	#name : #ConformanceRuleActor,
	#superclass : #IdentityObject,
	#category : 'Conformance-Transactions'
}

{ #category : #turns }
ConformanceRuleActor >> rule: aSymbol [
	ConformanceTransactionCase note: aSymbol
]
