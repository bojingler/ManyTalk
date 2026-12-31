"Example 36 of spec §33.6: a restart beyond an abort boundary chosen from inside the transaction,
abandoning its tentative work (§18.5).

	[ Transaction atomic: [
		[ anOrder do: [ :item |
			[ self take: item from: aStock ] withRestart: #skipItem do: [ nil ] ].
		#posted ]
			on: Error
			do: [ :missing | … ] ] ]
		withRestart: #refuseOrder
		do: [ :reason | reason ]

An order is posted as a whole or not at all, so its items are taken in a transaction. Two recoveries
are offered to the handler, which runs inside it. #skipItem lies in the transaction: choosing it is
ordinary control flow, and the order goes on with the next item. #refuseOrder lies outside: choosing
it abandons the transaction. Everything the order has taken is back before the restart's block
runs, and the block receives the reason, which the choice carried out. The descriptions tell the two
apart (abandonsTransaction).

A ^ out of the transaction would commit what was taken so far. return: of a handler that stands
outside comes after the failure has discarded the transaction already, and cannot skip one item. See
docs/understand/programming-model/36-restart-out-of-a-transaction.md."
Class {
	#name : #Example36RestartOutOfATransaction,
	#superclass : #TestCase,
	#category : 'Examples-ProgrammingModel'
}

{ #category : #examples }
Example36RestartOutOfATransaction >> take: anItem from: aStock [
	| left |
	left := aStock at: anItem.
	left = 0 ifTrue: [ Error signal: anItem , ' is out' ].
	aStock at: anItem put: left - 1
]

{ #category : #examples }
Example36RestartOutOfATransaction >> post: anOrder from: aStock optional: items [
	"Take every item of anOrder and answer #posted, or take none and answer the reason. An item that
	is out is skipped when it is optional."
	^ [ Transaction atomic: [
		[ anOrder do: [ :item |
			[ self take: item from: aStock ] withRestart: #skipItem do: [ nil ] ].
		#posted ]
			on: Error
			do: [ :missing |
				(items anySatisfy: [ :each | missing messageText beginsWith: each ])
					ifTrue: [ missing invokeRestart: #skipItem ]
					ifFalse: [ missing invokeRestart: #refuseOrder with: missing messageText ] ] ] ]
		withRestart: #refuseOrder
		do: [ :reason | reason ]
]

{ #category : #examples }
Example36RestartOutOfATransaction >> testAnOrderIsPostedOrRefusedAsAWhole [
	<conforms: 'E-33.6-36'>
	| stock |
	stock := Dictionary new.
	stock at: 'paper' put: 5; at: 'ink' put: 1; at: 'ribbon' put: 0.
	self
		assert: #posted
		equals: (self post: #('paper' 'ribbon' 'paper') from: stock optional: #('ribbon')).
	self assert: 3 equals: (stock at: 'paper').
	self
		assert: 'ink is out'
		equals: (self post: #('paper' 'ink' 'ink') from: stock optional: #('ribbon')).
	self assert: 3 equals: (stock at: 'paper').
	self assert: 1 equals: (stock at: 'ink')
]

{ #category : #examples }
Example36RestartOutOfATransaction >> testADescriptionTellsWhatAChoiceAbandons [
	| told |
	told := [ Transaction atomic: [
		[ [ Error signal ] withRestart: #skipItem do: [ nil ] ] on: Error do: [ :e |
			e return: (e restarts inject: '' into: [ :text :each |
				text , each name , ' ' , each abandonsTransaction printString , ' ' ]) ] ] ]
		withRestart: #refuseOrder
		do: [ :reason | reason ].
	self assert: 'skipItem false refuseOrder true ' equals: told
]
