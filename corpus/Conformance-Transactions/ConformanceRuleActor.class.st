"Fixture of the initialization rules' tests: an actor behaviour whose message rule: notes that it
arrived, so that ConformanceInitializationRuleTest sees whether a send from a rule took place
(Foundation §4.9.5), whose message readTwice: reads a process-local binding twice in one turn (§6.4;
ConformanceProcessLocalTest), and whose message signalAgain: signals an exception again in its handler
(§18.1; ConformanceResignalTest)."
Class {
	#name : #ConformanceRuleActor,
	#superclass : #IdentityObject,
	#category : 'Conformance-Transactions'
}

{ #category : #turns }
ConformanceRuleActor >> rule: aSymbol [
	ConformanceTransactionCase note: aSymbol
]

{ #category : #turns }
ConformanceRuleActor >> readTwice: aProcessLocal [
	"Notes #sameTwice501 when both reads of this turn answer the same object."
	| first |
	first := aProcessLocal value.
	first == aProcessLocal value ifTrue: [ ConformanceTransactionCase note: #sameTwice501 ]
]

{ #category : #turns }
ConformanceRuleActor >> signalAgain: anExceptionClass [
	"Notes the value of the second signal, a Symbol."
	[ anExceptionClass signal ] on: anExceptionClass do: [ :e | ConformanceTransactionCase note: e signal ]
]
