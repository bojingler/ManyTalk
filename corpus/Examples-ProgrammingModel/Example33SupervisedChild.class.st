"Example 33 of spec §33.6: a child of a task scope waits where it signalled while the owner of the scope
answers its offer (§19.12.8, §19.12.9).

	TaskScope run: [ :scope |
		| total |
		total := scope forkSupervised: [ self totalOf: #(3 nil 4) ].
		[ scope join ] on: RestartOffered do: [ :offered |
			offered answer: #useValue with: 5 ].
		total value ]

The child adds amounts and finds one missing. It knows what could be done, a value in its place, but not
which value. Nobody in the child handles the error, and it does not end the child: the restart declares
what its block takes, so it is offered to the owner. The owner is asked in its join. It sees the class
and the text of the error and the names of the restarts, and chooses one with its argument.

The child has kept everything meanwhile: its stack, its partial sum, its open cleanup blocks. The answer
unwinds to the restart in the child's own loop, and the loop goes on with the next amount. The other child
notices nothing.

Without an answer, or when the handler sends decline, the child fails with its first error, as an
unsupervised one does at once: its siblings are cancelled and the join signals ScopeFailure. See
docs/understand/programming-model/33-supervised-child.md."
Class {
	#name : #Example33SupervisedChild,
	#superclass : #TestCase,
	#category : 'Examples-ProgrammingModel'
}

{ #category : #child }
Example33SupervisedChild class >> totalOf: amounts log: aLog [
	"The sum of amounts. For one that is missing, whoever supervises may give a value. aLog counts the
	amounts added in 1, and in 2 the times that the whole loop was left."
	| var sum |
	sum := 0.
	[ amounts do: [ :each |
		sum := sum + ([ each ifNil: [ Error signal: 'an amount is missing' ] ]
			withRestart: #useValue
			offering: { #value -> #scalar }
			do: [ :value | value ]).
		aLog at: 1 put: (aLog at: 1) + 1 ] ]
			ensure: [ aLog at: 2 put: (aLog at: 2) + 1 ].
	^ sum
]

{ #category : #owner }
Example33SupervisedChild class >> totalAnswering: aBlock log: aLog [
	"Fork the sum and a sibling, and let aBlock handle what the child offers. Answer both results."
	^ TaskScope run: [ :scope |
		| total sibling |
		total := scope forkSupervised: [ self totalOf: #(3 nil 4) log: aLog ].
		sibling := scope fork: [ #done ].
		[ scope join ] on: RestartOffered do: aBlock.
		{ total value. sibling value } ]
]

{ #category : #examples }
Example33SupervisedChild >> testTheOwnerAnswersAndTheChildGoesOn [
	<conforms: 'E-33.6-33'>
	| log |
	log := SharedStorage size: 2 initial: 0.
	self
		assert: { 12. #done }
		equals: (Example33SupervisedChild
			totalAnswering: [ :offered |
				"Suspended at the signal: one amount added, nothing unwound."
				self assert: 1 equals: (log at: 1).
				self assert: 0 equals: (log at: 2).
				self assert: 'an amount is missing' equals: offered description summary messageText.
				self assert: (offered includes: #useValue).
				offered answer: #useValue with: 5 ]
			log: log).
	self assert: 3 equals: (log at: 1).
	self assert: 1 equals: (log at: 2)
]

{ #category : #examples }
Example33SupervisedChild >> testTheOwnerDeclinesAndTheChildFails [
	<conforms: 'E-33.6-33'>
	| log |
	log := SharedStorage size: 2 initial: 0.
	self
		assert: 'an amount is missing'
		equals: ([ Example33SupervisedChild totalAnswering: [ :offered | offered decline ] log: log ]
			on: ScopeFailure
			do: [ :failure | failure return: failure failures first messageText ]).
	self assert: 1 equals: (log at: 1).
	self assert: 1 equals: (log at: 2)
]
