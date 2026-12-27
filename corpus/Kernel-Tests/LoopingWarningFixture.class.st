"Fixture of the step limits' tests (ADR-019 B.12): a Warning whose default action takes far more steps than the
limits there allow, and answers nil."
Class {
	#name : #LoopingWarningFixture,
	#superclass : #Warning,
	#escapeSchema : { #tag : #LoopingWarningFixture, #delivery : #typed, #fields : { #messageText : #immutableText }, #omitting : { #signalContext : nil } },
	#category : 'Kernel-Tests'
}

{ #category : #'handler control' }
LoopingWarningFixture >> defaultAction [
	1 to: 2000 do: [ :i | i + 1 ].
	^ nil
]
