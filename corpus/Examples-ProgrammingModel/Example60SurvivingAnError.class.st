"Example 60 of spec §33.6: a program that goes on after an error, with a handler, beside one that relies on
ifCurtailed: (§5.4, §10.8).

	[ self compute ] on: Error do: [ :e | e return: nil ]

	^ [ self compute ] ifCurtailed: [ ^ nil ]

Both answer nil where somebody further out handles the error of compute. Where nobody does, the first still
answers nil. The second does not save its process: ifCurtailed: and ensure: run their block because
something is on its way out, and they handle nothing. Once a process is ending, a ^ in such a block ends the
block, the cleanup blocks that remain run, and the process ends with its error. The program would go on
otherwise, and the error would be gone.

The body of a task scope is under the same rule as far as the scope. The owner is not ending, so a handler
around the scope takes its ScopeFailure and goes on. See docs/understand/programming-model/60-surviving-an-error.md."
Class {
	#name : #Example60SurvivingAnError,
	#superclass : #TestCase,
	#category : 'Examples-ProgrammingModel'
}

{ #category : #fixtures }
Example60SurvivingAnError class >> handled [
	^ [ 7 / 0 ] on: Error do: [ :e | e return: nil ]
]

{ #category : #fixtures }
Example60SurvivingAnError class >> curtailed [
	^ self curtailed: 0
]

{ #category : #fixtures }
Example60SurvivingAnError class >> curtailed: aNumber [
	^ [ 7 / aNumber ] ifCurtailed: [ ^ nil ]
]

{ #category : #examples }
Example60SurvivingAnError >> testAHandlerSavesTheProgram [
	<conforms: 'E-33.6-60'>
	self assert: #wentOn equals: [ Example60SurvivingAnError handled. #wentOn ] future value
]

{ #category : #examples }
Example60SurvivingAnError >> testABlockForWhatIsOnItsWayOutDoesNot [
	<conforms: 'E-33.6-60'>
	| outcome |
	self assert: 7 equals: (Example60SurvivingAnError curtailed: 1).
	outcome := [ Example60SurvivingAnError curtailed. #wentOn ] future awaitOutcome.
	self assert: outcome isFailed.
	self assert: #ZeroDivide equals: outcome failureDescription className.
	"Where a handler further out takes the error, the return is performed."
	self assert: #wentOn equals: ([ Example60SurvivingAnError curtailed. #wentOn ]
		on: ZeroDivide
		do: [ :e | e return: #handledOutside ])
]

{ #category : #examples }
Example60SurvivingAnError >> testAnOwnerSurvivesItsScope [
	<conforms: 'E-33.6-60'>
	"The handler stands around the scope; one in the body would leave the owner without its children."
	self assert: nil equals: ([ TaskScope run: [ :scope | Example60SurvivingAnError curtailed ] ]
		on: ScopeFailure
		do: [ :e | e return: nil ])
]
