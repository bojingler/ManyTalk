"The rows of §34.3 on the cleanup blocks of a transaction's abortive exit (spec §18.4; ADR-003's notes
of slice NF1): once a failure crosses the abort boundary of a transaction or of a closed child, or the
completion of a handler beyond it leaves (ConformanceHandlerTransferTest), its scope is discarded, and a cleanup block changes what leaves it and never whether it is kept. A
non-local return out of a cleanup block is not performed, wherever its home lies (F-34.3-662,
F-34.3-663), one whose home was entered while the cleanup block ran is (F-34.3-664); a handler of the
scope outside the cleanup block has ended (F-34.3-665, F-34.3-671), one within it has not
(F-34.3-666); and an enclosing transaction that handles the failure of a closed child goes on without
the child's changes (F-34.3-672).

A cleanup block of the exit writes tentatively, so it reports through a note:, which no rollback
takes back; every test runs in a process of its own, so that arrivalsAt: counts the test's alone."
Class {
	#name : #ConformanceAbortiveExitTest,
	#superclass : #ConformanceTransactionCase,
	#category : 'Conformance-Transactions'
}

{ #category : #fixtures }
ConformanceAbortiveExitTest >> pair [
	^ ConformanceTransactionalPair left: #entry right: #entry
]

{ #category : #fixtures }
ConformanceAbortiveExitTest >> deadReturn [
	"A block whose non-local return has no home any more: evaluated in the ordinary way it signals
	CannotReturn."
	^ [ ^ #dead ]
]

{ #category : #fixtures }
ConformanceAbortiveExitTest >> firstOf: aCollection above: aNumber [
	"A method that ends through a non-local return."
	aCollection do: [ :each | each > aNumber ifTrue: [ ^ each ] ].
	^ nil
]

{ #category : #fixtures }
ConformanceAbortiveExitTest >> run: aBlock in: aSymbol [
	"Evaluate aBlock in a transaction, or in a closed child of one."
	^ aSymbol == #child
		ifTrue: [ Transaction atomic: [ Transaction atomicNested: aBlock ] ]
		ifFalse: [ Transaction atomic: aBlock ]
]

{ #category : #fixtures }
ConformanceAbortiveExitTest >> returnFromACleanupOf: aPair in: aSymbol [
	"The home of the return lies outside the transaction."
	self
		run: [
			aPair left: #tentative.
			[ [ Error signal: 'crossing' ] ensure: [ self class note: #inner. ^ #returned ] ]
				ensure: [ self class note: #outer ] ]
		in: aSymbol.
	^ #late
]

{ #category : #fixtures }
ConformanceAbortiveExitTest >> returnInsideTheTransaction [
	"The home of the return is this activation, inside the transaction that calls it."
	[ Error signal: 'crossing' ] ensure: [ self class note: #inner. ^ #returned ].
	^ #late
]

{ #category : #tests }
ConformanceAbortiveExitTest >> testANonLocalReturnOutOfACleanupKeepsNothing [
	<conforms: 'F-34.3-662'>
	"§18.4: the return of the inner cleanup block would answer from the method and commit what the
	transaction did. It is not performed: the pair keeps its entry value, the outer cleanup block runs
	once, and the failure reaches the handler beyond the boundary."
	#(#transaction #child) do: [ :way | | pair caught |
		pair := self pair.
		caught := [ self returnFromACleanupOf: pair in: way ]
			on: Error
			do: [ :e | e return: e messageText ].
		self assert: 'crossing' equals: caught.
		self assert: #entry equals: pair left ].
	self assert: 2 equals: (self arrivalsAt: #inner).
	self assert: 2 equals: (self arrivalsAt: #outer)
]

{ #category : #fixtures }
ConformanceAbortiveExitTest >> returnFromACleanupOfTheSecondFailureOf: aPair in: aSymbol [
	"The cleanup block of the first failure signals another, which runs a cleanup block of its own on
	its way out."
	self
		run: [
			aPair left: #tentative.
			[ Error signal: 'the first' ] ensure: [
				[ ConformanceCleanupFailure signal: 'the second' ]
					ensure: [ self class note: #second. ^ #returned ] ] ]
		in: aSymbol.
	^ #late
]

{ #category : #tests }
ConformanceAbortiveExitTest >> testAReturnDoesNotBringTheReplacedFailureBack [
	"§18.4: the failure that escapes the cleanup block has replaced the first one when the return is
	executed, so the exit that continues is the second failure's."
	#(#transaction #child) do: [ :way | | pair caught |
		pair := self pair.
		caught := [ self returnFromACleanupOfTheSecondFailureOf: pair in: way ]
			on: Error
			do: [ :e | e return: e messageText ].
		self assert: 'the second' equals: caught.
		self assert: #entry equals: pair left ].
	self assert: 2 equals: (self arrivalsAt: #second)
]

{ #category : #tests }
ConformanceAbortiveExitTest >> testAReturnWithAnInnerOrADeadHomeIsNotPerformedEither [
	<conforms: 'F-34.3-663'>
	"§18.4: a home inside the transaction would keep the transaction running, and a home that has
	returned makes a return invalid; neither is looked at. No CannotReturn is signalled, also not to a
	handler in the cleanup block."
	#(#inside #dead) do: [ :way | | pair dead caught |
		pair := self pair.
		dead := self deadReturn.
		caught := [ Transaction atomic: [
				pair left: #tentative.
				[ way == #inside
					ifTrue: [ self returnInsideTheTransaction ]
					ifFalse: [ [ Error signal: 'crossing' ] ensure: [
						self class note: #inner.
						dead on: CannotReturn do: [ :e | self class note: #cannotReturn. e return: nil ].
						self class note: #afterTheReturn ] ] ]
							ensure: [ self class note: #outer ].
				self class note: #wentOn ] ]
			on: Error
			do: [ :e | e return: e messageText ].
		self assert: 'crossing' equals: caught.
		self assert: #entry equals: pair left ].
	self assert: 2 equals: (self arrivalsAt: #inner).
	self assert: 2 equals: (self arrivalsAt: #outer).
	self assert: 0 equals: (self arrivalsAt: #cannotReturn).
	self assert: 0 equals: (self arrivalsAt: #afterTheReturn).
	self assert: 0 equals: (self arrivalsAt: #wentOn)
]

{ #category : #tests }
ConformanceAbortiveExitTest >> testAReturnWithinTheCleanupIsPerformed [
	<conforms: 'F-34.3-664'>
	"§18.4: firstOf:above: is entered while the cleanup block runs, so its return is control flow
	within the block: performed when its home lives, CannotReturn when it has returned."
	| pair caught |
	pair := self pair.
	caught := [ Transaction atomic: [
			pair left: #tentative.
			[ Error signal: 'crossing' ] ensure: [
				(self firstOf: #(1 5 7) above: 3) = 5 ifTrue: [ self class note: #five ].
				[ self deadReturn value ]
					on: CannotReturn
					do: [ :e | self class note: #cannotReturn. e return: nil ].
				self class note: #cleanupEnded ] ] ]
		on: Error
		do: [ :e | e return: e messageText ].
	self assert: 'crossing' equals: caught.
	self assert: #entry equals: pair left.
	self assert: 1 equals: (self arrivalsAt: #five).
	self assert: 1 equals: (self arrivalsAt: #cannotReturn).
	self assert: 1 equals: (self arrivalsAt: #cleanupEnded)
]

{ #category : #tests }
ConformanceAbortiveExitTest >> testAHandlerOfTheScopeIsNotAskedForACleanupsSignal [
	<conforms: 'F-34.3-665'>
	"§18.4: the scope's handler for the cleanup's signal ended as the exit began. The signal crosses
	the boundary in the first failure's place, and nothing is published."
	#(#transaction #child) do: [ :way | | pair caught |
		pair := self pair.
		caught := [ self
				run: [
					pair left: #tentative.
					[ [ Error signal: 'the first' ]
						ensure: [ ConformanceCleanupFailure signal: 'the cleanup' ] ]
							on: ConformanceCleanupFailure
							do: [ :e | self class note: #scopeHandler. e return: #handled ] ]
				in: way ]
			on: Error
			do: [ :e | e return: { e class. e messageText } ].
		self assert: { ConformanceCleanupFailure. 'the cleanup' } equals: caught.
		self assert: #entry equals: pair left ].
	self assert: 0 equals: (self arrivalsAt: #scopeHandler)
]

{ #category : #tests }
ConformanceAbortiveExitTest >> testAHandlerWithinTheCleanupHandlesItsSignal [
	<conforms: 'F-34.3-666'>
	"§18.4: what the cleanup block establishes itself works as everywhere; the exit goes on with the
	first failure."
	#(#transaction #child) do: [ :way | | pair caught |
		pair := self pair.
		caught := [ self
				run: [
					pair left: #tentative.
					[ Error signal: 'the first' ] ensure: [
						[ ConformanceCleanupFailure signal: 'the cleanup' ]
							on: ConformanceCleanupFailure
							do: [ :e | self class note: #cleanupHandler. e return: nil ].
						self class note: #cleanupEnded ] ]
				in: way ]
			on: Error
			do: [ :e | e return: { e class. e messageText } ].
		self assert: { Error. 'the first' } equals: caught.
		self assert: #entry equals: pair left ].
	self assert: 2 equals: (self arrivalsAt: #cleanupHandler).
	self assert: 2 equals: (self arrivalsAt: #cleanupEnded)
]

{ #category : #tests }
ConformanceAbortiveExitTest >> testACompletionOfAnEndedHandlerTransfersNoControl [
	<conforms: 'F-34.3-671'>
	"§18.4, first row: a handler of the scope is running when the exit begins, with a failure or with the
	completion of a handler beyond the boundary, and a cleanup block of the handler completes the
	handler's exception. The handler has ended, so every completion signals CannotReturn at the send
	and moves nothing. The failure crosses, or the pending completion arrives."
	#(#failure #completion) do: [ :pending |
		#(#return #retry #retryUsing #resume) do: [ :way | | pair answer |
			pair := self pair.
			answer := [ Error signal: 'outside' ] on: Error do: [ :outside |
				[ Transaction atomic: [
					pair left: #tentative.
					[ Warning signal: 'handled in the scope'. self class note: #wentOn ]
						on: Warning
						do: [ :w |
							[ pending == #failure
								ifTrue: [ Error signal: 'crossing' ]
								ifFalse: [ outside return: 'the completion' ] ]
								ensure: [
									[ way == #return ifTrue: [ w return: 1 ].
									  way == #retry ifTrue: [ w retry ].
									  way == #retryUsing ifTrue: [ w retryUsing: [ 1 ] ].
									  way == #resume ifTrue: [ w resume: 1 ].
									  self class note: #wentOn ]
										on: CannotReturn
										do: [ :e | self class note: #cannotReturn. e return: nil ].
									self class note: #cleanupEnded ] ].
					self class note: #wentOn ] ]
					on: Error
					do: [ :e | e return: e messageText ] ].
			self
				assert: (pending == #failure ifTrue: [ 'crossing' ] ifFalse: [ 'the completion' ])
				equals: answer.
			self assert: #entry equals: pair left ] ].
	self assert: 8 equals: (self arrivalsAt: #cannotReturn).
	self assert: 8 equals: (self arrivalsAt: #cleanupEnded).
	self assert: 0 equals: (self arrivalsAt: #wentOn)
]

{ #category : #tests }
ConformanceAbortiveExitTest >> testAnEnclosingTransactionGoesOnWithoutTheChild [
	<conforms: 'F-34.3-672'>
	| pair handled |
	"§18.4, enclosing scopes: the exit of the closed child ends the child alone. The return out of its
	cleanup block is not performed; the enclosing transaction handles the child's failure and commits
	its own change without the child's."
	pair := self pair.
	handled := Transaction atomic: [
		pair right: #parent.
		[ Transaction atomicNested: [ pair left: #child. self returnInsideTheTransaction ] ]
			on: Error
			do: [ :e | e return: e messageText ] ].
	self assert: 'crossing' equals: handled.
	self assert: #entry equals: pair left.
	self assert: #parent equals: pair right.
	self assert: 1 equals: (self arrivalsAt: #inner)
]
