"A Warning or Notification that is signalled again with signal inside a transaction (F-34.3-829; §18.1,
§5.5.5; ADR-019 L.1). signal forwards nothing: it is a new signal of the transaction. When no handler within the transaction
takes it, its default action runs at the signal expression, the handler goes on with the value, and the
transaction commits. That is so whoever established the handler, and wherever in it the signal is sent. pass
and outer forward, and take the exception out (ConformanceAbortBoundaryTest, F-34.3-230); so does an answer
plan see it with them, and not with signal. Every other exception crosses, signalled again or not.

The exception is a ConformanceAnsweringWarning, whose default action answers #default."
Class {
	#name : #ConformanceResignalTest,
	#superclass : #ConformanceTransactionCase,
	#category : 'Conformance-Transactions'
}

{ #category : #fixtures }
ConformanceResignalTest class >> signalAgain [
	"What a handler gets that signals its exception again. Class-side, so that a child need not capture the
	test case."
	^ [ ConformanceAnsweringWarning signal: 'again'. #late ]
		on: ConformanceAnsweringWarning
		do: [ :e | e signal ]
]

{ #category : #fixtures }
ConformanceResignalTest >> outside: aBlock [
	"The value of aBlock, or #outside when a handler around it receives the exception."
	^ aBlock on: ConformanceAnsweringWarning do: [ :e | e return: #outside ]
]

{ #category : #fixtures }
ConformanceResignalTest >> handledBy: aBlock [
	"What aBlock answers as the handler of a warning signalled in a transaction, which commits."
	| pair answer |
	pair := self pair.
	answer := self outside: [
		Transaction atomic: [
			pair left: #kept.
			[ ConformanceAnsweringWarning signal: 'again'. #late ] on: ConformanceAnsweringWarning do: aBlock ] ].
	self assert: #kept equals: pair left.
	^ answer
]

{ #category : #tests }
ConformanceResignalTest >> testTheHandlerGoesOnAndTheTransactionCommits [
	<conforms: 'F-34.3-829'>
	"§18.1: 'a Warning or Notification that no handler within the transaction accepts then has its default
	action at the signal expression'. The handler lies within the transaction, or beyond it and has entered
	it. The kernel's two classes answer nil."
	{ ConformanceAnsweringWarning -> #default. Warning -> nil. Notification -> nil } do: [ :row |
		#(#transaction #child) do: [ :way |
			#(#within #beyond) do: [ :place |
				| pair again protected answer |
				pair := self pair.
				again := [ :e | | value |
					pair left: #before.
					value := e signal.
					pair right: #after.
					{ #wentOn. value } ].
				protected := [ row key signal: 'again'. #late ].
				answer := [
					place == #within
						ifTrue: [ self run: [ protected on: row key do: again ] in: way ]
						ifFalse: [ protected on: row key do: [ :e | self run: [ again value: e ] in: way ] ] ]
					on: row key
					do: [ :e | e return: #outside ].
				self assert: { #wentOn. row value } equals: answer.
				self assert: { #before. #after } equals: { pair left. pair right } ] ] ]
]

{ #category : #tests }
ConformanceResignalTest >> testEveryOtherExceptionCrosses [
	"§18.1: 'every other exception crosses under §18.2', an Error and one that can be resumed alike."
	{ ConformanceCleanupFailure. ConformanceResumableSignal } do: [ :class |
		#(#transaction #child) do: [ :way |
			| pair answer |
			pair := self pair.
			answer := [
				self
					run: [
						pair left: #tentative.
						[ class signal: 'again'. #late ] on: class do: [ :e | e signal. self class note: #wentOn ] ]
					in: way ]
				on: class
				do: [ :e | e return: { e messageText. e isResumable } ].
			self assert: { 'again'. false } equals: answer.
			self assert: #entry equals: pair left ] ].
	self assert: 0 equals: (self arrivalsAt: #wentOn)
]

{ #category : #tests }
ConformanceResignalTest >> testWhereverInTheHandlerItIsSent [
	"Twice, in a cleanup block of the handler, and under a handler that the handler establishes around the
	expression, which takes it (§5.5.5)."
	self assert: { #default. #default } equals: (self handledBy: [ :e | { e signal. e signal } ]).
	self assert: #default equals: (self handledBy: [ :e | | var seen | [ #body ] ensure: [ seen := e signal ]. seen ]).
	self
		assert: { 3. #default }
		equals: (self handledBy: [ :e |
			{ [ e signal ] on: ConformanceAnsweringWarning do: [ :again | again resume: 3 ]. e signal } ])
]

{ #category : #tests }
ConformanceResignalTest >> testInACleanupBlockOfAnAbortiveExit [
	"§18.4, §18.1: an error leaves the transaction. The signal in the cleanup block has its value there, and
	the error goes on."
	| pair answer |
	pair := self pair.
	answer := [
		self outside: [
			Transaction atomic: [
				pair left: #tentative.
				[ ConformanceAnsweringWarning signal: 'again' ]
					on: ConformanceAnsweringWarning
					do: [ :e | [ ConformanceCleanupFailure signal: 'leaves' ] ensure: [ self class note: e signal ] ] ] ] ]
		on: ConformanceCleanupFailure
		do: [ :e | e return: e messageText ].
	self assert: 'leaves' equals: answer.
	self assert: 1 equals: (self arrivalsAt: #default).
	self assert: #entry equals: pair left
]

{ #category : #fixtures }
ConformanceResignalTest >> refusingAfterASignal [
	"A selector that takes no exception. The first time it is asked it signals the exception again and notes
	the value."
	| var asked |
	asked := false.
	^ ConformanceSelectingBlock selecting: [ :e |
		asked ifFalse: [
			asked := true.
			self class note: e signal ].
		false ]
]

{ #category : #tests }
ConformanceResignalTest >> testInASelectionPredicate [
	"While a handler is looked for, its predicate signals the exception again: a signal of its own. The
	search that asked goes on as it was begun, by a signal of the program or by a child's boundary, which
	delivers what a handler in the child has passed: that one leaves the transaction too."
	| pair var answer |
	pair := self pair.
	answer := self outside: [
		Transaction atomic: [
			pair left: #kept.
			[ ConformanceAnsweringWarning signal: 'again' ] on: self refusingAfterASignal do: [ :e | #notReached ] ] ].
	self assert: #default equals: answer.
	self assert: #kept equals: pair left.
	self assert: 1 equals: (self arrivalsAt: #default).
	answer := self outside: [
		Transaction atomic: [
			pair left: #tentative.
			[ Transaction atomicNested: [
				[ ConformanceAnsweringWarning signal: 'again' ] on: ConformanceAnsweringWarning do: [ :e | e pass ] ] ]
				on: self refusingAfterASignal
				do: [ :e | #notReached ] ] ].
	self assert: #outside equals: answer.
	self assert: #kept equals: pair left.
	self assert: 2 equals: (self arrivalsAt: #default)
]

{ #category : #tests }
ConformanceResignalTest >> testWhatWasForwardedOutOfAChild [
	"§18.5: pass or outer took the warning out of a closed child, from a handler in the child or from one
	that has entered it. A handler of the transaction receives the reconstruction and signals it again:
	a signal of the transaction, which stays in it."
	#(#pass #outer) do: [ :operation |
		#(#within #entered) do: [ :place |
			| pair child answer |
			pair := self pair.
			child := [ :body | Transaction atomicNested: [ pair right: #child. body value ] ].
			answer := self outside: [
				Transaction atomic: [
					pair left: #kept.
					[ place == #within
						ifTrue: [ child value: [
							[ ConformanceAnsweringWarning signal: 'again' ]
								on: ConformanceAnsweringWarning
								do: [ :e | self forward: e with: operation ] ] ]
						ifFalse: [
							[ ConformanceAnsweringWarning signal: 'again' ]
								on: ConformanceAnsweringWarning
								do: [ :e | child value: [ self forward: e with: operation ] ] ] ]
						on: ConformanceAnsweringWarning
						do: [ :e | { e isResumable. e signal. e signal } ] ] ].
			self assert: { false. #default. #default } equals: answer.
			self assert: { #kept. #entry } equals: { pair left. pair right } ] ]
]

{ #category : #tests }
ConformanceResignalTest >> testAnExceptionWhoseOwnSignalForwardsItLeavesATransaction [
	"§18.5: 'None that it established around the transaction', also if the class handles its own signal and
	hands it on: with the transaction or the child the same handlers are asked as without."
	#(#pass #outer) do: [ :own |
		#(#pass #outer) do: [ :how |
			#(#none #transaction #child) do: [ :way | | handled |
				handled := [
					[ [ ConformanceGuardedSignal signal: own ]
						on: ConformanceGuardedSignal
						do: [ :e | | leave |
							leave := [ self forward: e with: how ].
							[ way == #none ifTrue: leave ifFalse: [
								way == #child
									ifTrue: [ Transaction atomicNested: leave ]
									ifFalse: [ Transaction atomic: leave ] ] ]
										on: ConformanceGuardedSignal
										do: [ :between | between return: #between ] ] ]
											on: ConformanceGuardedSignal
											do: [ :e | e return: #outside ] ].
				self
					assert: #outside
					equals: (way == #child ifTrue: [ Transaction atomic: handled ] ifFalse: [ handled value ]) ] ] ]
]

{ #category : #tests }
ConformanceResignalTest >> testAPassInACleanupBlockGoesOnBelowTheForwardingHandler [
	"§18.5: the exception has left the transaction with pass or outer, and the handler that its class establishes in
	signal has it. That one signals it again, in a task scope whose body fails, and passes it in a cleanup block: the
	first signal, for the second one has ended. So the handler that the forwarding one has set up around the
	transaction is not asked, as it is not without the second signal. A signal in the cleanup block is another one
	and does ask it."
	#(#pass #outer) do: [ :how |
		#(#('passes' #outside) #('signals' #between)) do: [ :row |
			self
				assert: row last
				equals: ([ [ ConformanceInsistingSignal signal: row first ]
					on: ConformanceInsistingSignal
					do: [ :e |
						[ Transaction atomic: [ self forward: e with: how ] ]
							on: ConformanceInsistingSignal
							do: [ :between | between return: #between ] ] ]
								on: ConformanceInsistingSignal
								do: [ :e | e return: #outside ]) ] ]
]

{ #category : #tests }
ConformanceResignalTest >> testAPassDuringTheSecondSignalIsOneOfTheFirst [
	"§5.5.5: pass concerns 'the signal that the passing handler was handling', though the exception is in another one
	meanwhile. The search of that one asks a predicate, which passes the exception. The first signal expression has
	the value, that of the default action or of a resumption by an enclosing handler, and the handler does not go on.
	Nor does it after a transaction that the exception has left: that one is lost (§18.2)."
	| var passing var answer |
	{ [ :e | e pass ] -> #first. [ :e | Transaction atomic: [ e pass ] ] -> #lost } do: [ :leaving |
		answer := [ [ (ConformanceAnsweringWarning signal: 'again') -> #first ]
			on: ConformanceAnsweringWarning
			do: [ :e |
				[ e signal ]
					on: (ConformanceSelectingBlock selecting: [ :any | any == e ifTrue: [ leaving key value: e ]. false ])
					do: [ :n | nil ].
				#wentOn -> #handler ] ]
					on: TransactionFailure
					do: [ :e | e return: #default -> #lost ].
		self assert: #default -> leaving value equals: answer ].
	passing := false.
	answer := [ [ (ConformanceAnsweringWarning signal: 'again') -> #first ]
		on: ConformanceAnsweringWarning
		do: [ :e |
			[ e signal ] on: (ConformanceSelectingBlock selecting: [ :again | passing := true. e pass ]) do: [ :n | nil ].
			#wentOn -> #handler ] ]
				on: (ConformanceSelectingBlock selecting: [ :e | passing ])
				do: [ :e | e resume: 42 ].
	self assert: 42 -> #first equals: answer
]

{ #category : #tests }
ConformanceResignalTest >> testAnEnclosingHandlerResumesTheSignalThatADefaultActionPasses [
	"The default action of the second signal passes it, while the handler of the first runs further out. The enclosing
	handler, which has declined the second signal, is asked again and resumes that one: the handler goes on."
	| var asked |
	asked := 0.
	self
		assert: 42 -> #wentOn
		equals: ([ [ (ConformancePassingWarning signal: 'passed') -> #first ]
			on: ConformancePassingWarning
			do: [ :e | e signal -> #wentOn ] ]
				on: (ConformanceSelectingBlock selecting: [ :e | asked := asked + 1. asked = 2 ])
				do: [ :e | e resume: 42 ]).
	self assert: 2 equals: asked
]

{ #category : #tests }
ConformanceResignalTest >> testWhomASignalAgainAsksAfterAForwarding [
	"A handler leaves a child with pass or outer, under a handler that it has established around the child. That
	one is not asked, for it does not enclose the forwarding (§18.5). An outer handler receives the
	reconstruction, on top of all of it. Its pass does not ask the one between, nor does its signal, though
	'its handler search begins there' (§5.5.5): the one between lies outside the outer handler's block and
	inside its on:do:. The Warning then stays in the transaction. It is as it is without the child."
	{ ConformanceAnsweringWarning -> #default. ConformanceCleanupFailure -> #outside } do: [ :each | | class |
		class := each key.
		#(#pass #outer) do: [ :operation |
			{ #signal -> each value. #pass -> #outside } do: [ :row |
				#(#child #none) do: [ :way | | answer |
					answer := [ Transaction atomic: [
						[ [ class signal: 'again' ] on: class do: [ :e | | forwarding |
							forwarding := [ self forward: e with: operation ].
							[ way == #child ifTrue: [ Transaction atomicNested: forwarding ] ifFalse: forwarding ]
								on: class
								do: [ :between | between return: #between ] ] ]
							on: class
							do: [ :e | self forward: e with: row key ] ] ]
						on: class
						do: [ :e | e return: #outside ].
					self assert: row value equals: answer ] ] ] ]
]

{ #category : #tests }
ConformanceResignalTest >> testTheReplacementOfResignalAs [
	"§5.5.4: resignalAs: signals its argument at the signal point of the handled exception, here in the
	transaction, whose handler is gone by then."
	| pair answer |
	pair := self pair.
	answer := self outside: [
		Transaction atomic: [
			pair left: #kept.
			{ #wentOn.
				[ ZeroDivide signal ]
					on: ZeroDivide
					do: [ :e | e resignalAs: (ConformanceAnsweringWarning new messageText: 'instead'; yourself) ] } ] ].
	self assert: { #wentOn. #default } equals: answer.
	self assert: #kept equals: pair left
]

{ #category : #tests }
ConformanceResignalTest >> testAnAnswerPlanIsNotAsked [
	"§19.12.4: 'A Warning or Notification whose default action continues execution reaches no offer point
	(§18.1)': none at the boundary of a transaction or of a child, none at a flattened block. One that is
	forwarded leaves the block, and its plan is asked."
	| plan |
	plan := AnswerPlan onEveryExceptionChoose: #skip with: #() times: 9.
	{ #signal -> #default. #pass -> #skipped. #outer -> #skipped } do: [ :row |
		| body |
		body := [
			[ [ ConformanceAnsweringWarning signal: 'again' ]
				on: ConformanceAnsweringWarning
				do: [ :e | self forward: e with: row key ] ]
				withRestart: #skip
				offering: #()
				do: [ #skipped ] ].
		self assert: row value equals: (Transaction atomic: body answering: plan).
		self assert: row value equals: (Transaction atomic: [ Transaction atomicNested: body answering: plan ]).
		self assert: row value equals: (Transaction atomic: [ Transaction atomic: body answering: plan ]) ]
]

{ #category : #tests }
ConformanceResignalTest >> testInOtherBodies [
	"A callback of a transaction's collection is a closed child, with the same rule. The body of a process, a
	turn and a collection's callback outside a transaction end the search as they did, and a task scope,
	whose boundary stops an Error alone, lets it reach the handlers around the scope."
	| reference |
	self
		assert: #(#default #default) asArray
		equals: (self outside: [
			Transaction atomic: [ (#(1 2) parallelCollect: [ :i | ConformanceResignalTest signalAgain ]) asArray ] ]).
	self assert: #(#default #default) asArray equals: (#(1 2) parallelCollect: [ :i | ConformanceResignalTest signalAgain ]) asArray.
	self assert: #default equals: [ ConformanceResignalTest signalAgain ] future value.
	self assert: #outside equals: (self outside: [ TaskScope run: [ :scope | ConformanceResignalTest signalAgain ] ]).
	reference := (Actor spawn: ConformanceRuleActor with: (ActorSpec named: 'again')) reference.
	reference send: #signalAgain: with: ConformanceAnsweringWarning.
	self waitForArrivals: 1 at: #default
]
