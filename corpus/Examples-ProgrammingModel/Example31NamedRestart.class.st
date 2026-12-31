"Example 31 of spec §33.6: a handler choosing a named restart within one process, with ensure: cleanup
running during the transfer (§5.5.1, §5.5.4).

	[ [ self rateIn: aTable for: aName ]
		ensure: [ self close: aTable ] ]
			withRestart: #useValue
			do: [ :value | value ]

The code that looks up a rate knows how it could go on without one, with a value given to it, but not
which value the program wants. It says so with a restart and signals the error as usual. The handler
stands where the program knows, around the whole invoice, and chooses:

	on: Error do: [ :missing | missing invokeRestart: #useValue with: 0 ]

The handler runs while the signal point is still there. Its choice then unwinds to the
withRestart:do: expression, no further: the table is closed on the way, the restart's block answers
the value of the expression, and the invoice goes on with the next line. return: could only give the
whole invoice a value, and an Error cannot be resumed. A program that wants no such recovery writes
another handler, or none; the lookup stays as it is. See docs/understand/programming-model/31-named-restart.md."
Class {
	#name : #Example31NamedRestart,
	#superclass : #TestCase,
	#category : 'Examples-ProgrammingModel'
}

{ #category : #examples }
Example31NamedRestart >> rateFor: aName from: rates noting: aLog [
	"The rate of aName, a cleanup following the lookup, with a recovery for whoever handles its
	absence."
	^ [ [ aLog add: #open.
	      rates at: aName ifAbsent: [ Error signal: 'no rate for ' , aName ] ]
		ensure: [ aLog add: #closed ] ]
			withRestart: #useValue
			report: 'Go on with a given rate'
			do: [ :value | aLog add: #recovered. value ]
]

{ #category : #examples }
Example31NamedRestart >> testAHandlerChoosesHowTheLookupGoesOn [
	<conforms: 'E-33.6-31'>
	| rates log total |
	rates := Dictionary new.
	rates at: 'paper' put: 7; at: 'ink' put: 19.
	log := OrderedCollection new.
	total := [ #('paper' 'stamps' 'ink') inject: 0 into: [ :sum :each |
			sum + (self rateFor: each from: rates noting: log) ] ]
		on: Error
		do: [ :missing |
			log add: #chosen.
			self assert: 'Go on with a given rate' equals: (missing restarts at: 1) reportText.
			missing invokeRestart: #useValue with: 100 ].
	self assert: 126 equals: total.
	self
		assert: #(#open #closed #open #chosen #closed #recovered #open #closed) asArray
		equals: log asArray
]
