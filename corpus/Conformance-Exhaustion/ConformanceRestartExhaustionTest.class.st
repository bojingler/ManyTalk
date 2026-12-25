"The exhaustion of an offerable restart's establishment (spec §5.5.2, §19.12.2; ADR-041 D). Its
declaration is copied into array literals before the protected block runs. A shortage at any of these
allocations is signalled at the send, and nothing is established: neither the restart nor a part of
the copy, and the program's own Arrays are as they were. No row of the specification asks for it.

It runs under RuntimeFaultInjection failAt:class:operation:nth:during: with #restartDeclare, and skips
without the cargo feature fault-injection."
Class {
	#name : #ConformanceRestartExhaustionTest,
	#superclass : #TestCase,
	#category : 'Conformance-Exhaustion'
}

{ #category : #tests }
ConformanceRestartExhaustionTest >> testAShortageInTheCopyOfADeclarationEstablishesNothing [
	"The n-th allocation of the copy fails, for every n, until one is beyond the last. The copy is five
	array literals: the sequence's kind, the optional one around it, the two pairs and the whole."
	| kind declaration expected var nth var fired |
	kind := { #boundedSequence. #scalar. 3 }.
	declaration := { #first -> { #optional. kind }. #second -> #completedValue }.
	expected := #(#(first #(optional #(boundedSequence scalar 3))) #(second completedValue)).
	nth := 0.
	fired := true.
	[ fired ] whileTrue: [ | var held var answer |
		nth := nth + 1.
		held := #notRun.
		answer := nil.
		fired := RuntimeFaultInjection
			failAt: #beforeCompoundAcceptance
			class: #application
			operation: #restartDeclare
			nth: nth
			during: [
				answer := [ [ held := #run. Warning signal ]
					withRestart: #use
					offering: declaration
					do: [ :first :second | first -> second ] ]
						on: Warning, ResourceExhausted
						do: [ :e |
							(e isKindOf: Warning) ifTrue: [ held := (e restarts at: 2) parameters ].
							e return: e class name ] ].
		fired == #notAvailable ifTrue: [ self skip: 'needs feature fault-injection' ].
		fired
			ifTrue: [
				self assert: answer == #ResourceExhausted description: nth printString.
				self assert: held == #notRun description: nth printString ]
			ifFalse: [
				self assert: answer == #Warning.
				self assert: held equals: expected ] ].
	self assert: nth equals: 6.
	self assert: kind equals: { #boundedSequence. #scalar. 3 }.
	self assert: (declaration at: 1) value first == #optional
]
