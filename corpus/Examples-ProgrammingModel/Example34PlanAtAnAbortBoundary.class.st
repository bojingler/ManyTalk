"Example 34 of spec §33.6: an answer plan choosing an in-scope restart at an abort boundary, so that the
transaction continues and commits (§19.12.7).

	Transaction
		atomic: [ anOrder do: [ :item |
			[ self take: item from: aStock ] withRestart: #skipItem offering: #() do: [ nil ] ] ]
		answering: (AnswerPlan on: Error choose: #skipItem with: #())

An order is taken from the stock in one transaction. An item that is out signals an Error, for which the
transaction has no handler. A handler around the transaction would come too late: when it runs, all is
rolled back, and the restarts of the transaction are gone (§18.2). The plan is asked before that, at
the boundary. It chooses #skipItem, which runs where the item was missing; the order goes on with the
next one, and the transaction commits what it took.

Example 36 has the handler inside the transaction, which is code of the one who posts the order. Here
the caller decides, with data. How often is part of the decision: an entry applies once unless times:
says otherwise. The next missing item finds the entry used up, and the order is discarded as without a
plan. See docs/understand/programming-model/34-plan-at-an-abort-boundary.md."
Class {
	#name : #Example34PlanAtAnAbortBoundary,
	#superclass : #TestCase,
	#category : 'Examples-ProgrammingModel'
}

{ #category : #examples }
Example34PlanAtAnAbortBoundary >> take: anItem from: aStock [
	| left |
	left := aStock at: anItem.
	left = 0 ifTrue: [ Error signal: anItem , ' is out' ].
	aStock at: anItem put: left - 1
]

{ #category : #examples }
Example34PlanAtAnAbortBoundary >> post: anOrder from: aStock answering: aPlan [
	"Take the items of anOrder and answer #posted, or take none and answer what was missing."
	^ [ Transaction
			atomic: [
				anOrder do: [ :item |
					[ self take: item from: aStock ] withRestart: #skipItem offering: #() do: [ nil ] ].
				#posted ]
			answering: aPlan ]
		on: Error
		do: [ :missing | missing return: missing messageText ]
]

{ #category : #examples }
Example34PlanAtAnAbortBoundary >> testThePlanKeepsTheTransaction [
	<conforms: 'E-33.6-34'>
	| stock var plan |
	stock := Dictionary new.
	stock at: 'paper' put: 5; at: 'ink' put: 0.
	plan := AnswerPlan on: Error choose: #skipItem with: #().
	self
		assert: #posted
		equals: (self post: #('paper' 'ink' 'paper') from: stock answering: plan).
	self assert: 3 equals: (stock at: 'paper').
	"Two missing items, and an entry that applies once: nothing of the order is taken."
	self
		assert: 'ink is out'
		equals: (self post: #('paper' 'ink' 'ink') from: stock answering: plan).
	self assert: 3 equals: (stock at: 'paper').
	"Every transaction counts anew, and times: says how often."
	plan := AnswerPlan on: Error choose: #skipItem with: #() times: 2.
	self
		assert: #posted
		equals: (self post: #('paper' 'ink' 'ink') from: stock answering: plan).
	self assert: 2 equals: (stock at: 'paper')
]
