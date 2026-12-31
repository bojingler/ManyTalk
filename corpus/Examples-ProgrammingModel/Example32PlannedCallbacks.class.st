"Example 32 of spec §33.6: an answer plan completing failed callbacks of a parallel collection without
cancelling their siblings (§19.12.6).

	lines
		parallelCollect: [ :line | Example32PlannedCallbacks amountIn: line ]
		answering: (AnswerPlan on: Error choose: #useValue with: { 0 })

Every line is read in a process of its own, where no handler of the program stands: a restart that a
handler could choose is out of reach (§5.5.6). The plan is the choice made in advance. It goes along as
data. Where a line is no amount, the first entry that fits answers there, at the signal: the restart's
block runs in the callback, which completes with 0. The others know nothing of it, and the program that
waits for the collection is asked nothing.

Without the plan the first bad line fails the whole operation and cancels what still runs.

The restart says what its block takes, #replacement -> #scalar. That is its consent to be chosen from
outside; a restart established with withRestart:do: is not on offer. An entry applies once in each
callback, so one entry serves any number of bad lines. See
docs/understand/programming-model/32-planned-callbacks.md."
Class {
	#name : #Example32PlannedCallbacks,
	#superclass : #TestCase,
	#category : 'Examples-ProgrammingModel'
}

{ #category : #examples }
Example32PlannedCallbacks class >> amountIn: aLine [
	"The amount that aLine spells, with a recovery for whoever knows what another line is worth."
	^ [ (aLine notEmpty and: [ aLine allSatisfy: [ :each | each isDigit ] ])
			ifFalse: [ Error signal: 'no amount: ' , aLine ].
		aLine asInteger ]
			withRestart: #useValue
			offering: { #replacement -> #scalar }
			do: [ :replacement | replacement ]
]

{ #category : #examples }
Example32PlannedCallbacks >> testThePlanCompletesTheCallbacksThatFail [
	<conforms: 'E-33.6-32'>
	| lines plan asked var amounts |
	lines := #('12' 'twelve' '30' '' '7').
	plan := AnswerPlan on: Error choose: #useValue with: { 0 }.
	asked := OrderedCollection new.
	amounts := [ lines
			parallelCollect: [ :line | Example32PlannedCallbacks amountIn: line ]
			answering: plan ]
		on: Error
		do: [ :failure | asked add: failure class. failure return: #() ].
	self assert: #(12 0 30 0 7) asArray equals: amounts.
	self assert: asked isEmpty.
	"Without the plan nobody chooses: the operation fails, and there is no result for the good lines."
	amounts := [ lines parallelCollect: [ :line | Example32PlannedCallbacks amountIn: line ] ]
		on: CollectionFailure
		do: [ :failure | asked add: failure class. failure return: nil ].
	self assert: nil equals: amounts.
	self assert: { CollectionFailure } equals: asked asArray
]
