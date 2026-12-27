"Fixture of the step limits' tests (ADR-019 B.12, §18.2): a Warning whose default action runs a transaction that
meets its own step limit, and answers the reason of that failure. It leaves a transaction as itself."
Class {
	#name : #LimitedWarningFixture,
	#superclass : #Warning,
	#escapeSchema : { #tag : #LimitedWarningFixture, #delivery : #typed, #fields : { #messageText : #immutableText }, #omitting : { #signalContext : nil } },
	#category : 'Kernel-Tests'
}

{ #category : #'handler control' }
LimitedWarningFixture >> defaultAction [
	^ [ Transaction atomic: [ Transaction stepLimit: 300 during: [ 1 to: 2000 do: [ :i | i + 1 ] ] ] ]
		on: TransactionFailure
		do: [ :e | e return: e reason ]
]
