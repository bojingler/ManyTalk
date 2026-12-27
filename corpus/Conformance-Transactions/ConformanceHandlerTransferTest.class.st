"The rows of §34.3 on a handler that has entered a transaction or a closed child (spec §18.5, 'Handler
completion from inside a transaction'; §18.4; ADR-040 F): return:, retry, retryUsing: and resume: of the
exception it handles abandon every scope they leave (F-34.3-390, F-34.3-391, F-34.3-404), what they carry is
extracted at the send or refused there (F-34.3-392, F-34.3-395), and pass and outer cross the boundary
to the handlers that enclose the forwarding one (F-34.3-398, F-34.3-399). In a cleanup block of a scope whose exit
has begun each of them takes the exit's place (F-34.3-668 to F-34.3-670).

The tests without an ID show what the text says beyond the rows. Restarts beyond the boundary are
ConformanceRestartTransferTest's, and the blocks that such an operation carries out
ConformanceTransferredBlockTest's. What an abandoned transaction did is discarded, so a cleanup block
reports through a note:, which no rollback takes back."
Class {
	#name : #ConformanceHandlerTransferTest,
	#superclass : #ConformanceTransactionCase,
	#classVars : [
		'Handled'
	],
	#category : 'Conformance-Transactions'
}

{ #category : #fixtures }
ConformanceHandlerTransferTest class >> initialize [
	"The exception that a rule completes: a rule captures no exception, so it finds it here."
	Handled := DynamicBinding default: nil
]

{ #category : #fixtures }
ConformanceHandlerTransferTest class >> handled [
	^ Handled
]

{ #category : #tests }
ConformanceHandlerTransferTest >> testReturnInsideATransactionAbandonsIt [
	<conforms: 'F-34.3-390'>
	"§18.5: the handler was established beyond the boundary, so return: leaves the transaction and none
	of its writes — an owned slot, a shared cell, a captured temporary — is kept. Each cleanup block
	runs once. A handler that lets the transaction complete first keeps the work."
	#(#transaction #child) do: [ :way | | pair shared var cell var answer |
		pair := self pair.
		shared := SharedStorage size: 1 initial: #entry.
		cell := #entry.
		answer := [ Error signal: 'outside'. #late ] on: Error do: [ :e |
			self
				run: [
					[ [ pair left: #tentative.
						shared at: 1 put: #tentative.
						cell := #tentative.
						e return: 7.
						self class note: #wentOn ]
							ensure: [ self class note: #inner ] ]
								ensure: [ self class note: #outer ] ]
				in: way.
			self class note: #wentOn ].
		self assert: 7 equals: answer.
		self assert: #entry equals: pair left.
		self assert: #entry equals: (shared at: 1).
		self assert: #entry equals: cell.
		answer := [ Error signal: 'outside'. #late ] on: Error do: [ :e | | value |
			value := self
				run: [
					pair left: #kept.
					shared at: 1 put: #kept.
					cell := #kept.
					7 ]
				in: way.
			e return: value ].
		self assert: 7 equals: answer.
		self assert: #kept equals: pair left.
		self assert: #kept equals: (shared at: 1).
		self assert: #kept equals: cell ].
	self assert: 2 equals: (self arrivalsAt: #inner).
	self assert: 2 equals: (self arrivalsAt: #outer).
	self assert: 0 equals: (self arrivalsAt: #wentOn)
]

{ #category : #tests }
ConformanceHandlerTransferTest >> testRetryAndResumeInsideATransactionAbandonIt [
	<conforms: 'F-34.3-391'>
	"§18.5: the protected block runs again, the replacement block runs in its place, the signal point
	has the value, which invokeRestart: #resume gives it as resume: does; nothing of the transaction
	is kept. The replacement block was made before the transaction (F-34.3-396)."
	#(#transaction #child) do: [ :way |
		#(#(#retry #second) #(#retryUsing #replaced) #(#resume #(#resumed 5)) #(#invokeRestart #(#resumed 5))) do: [ :row |
			| pair var runs var answer replacement |
			pair := self pair.
			runs := 0.
			replacement := [ #replaced ].
			answer := [
					runs := runs + 1.
					runs = 1 ifTrue: [ #resumed -> (Warning signal: 'outside') ] ifFalse: [ #second ] ]
				on: Warning
				do: [ :w |
					self
						run: [
							[ pair left: #tentative.
								row first == #retry ifTrue: [ w retry ].
								row first == #retryUsing ifTrue: [ w retryUsing: replacement ].
								row first == #resume ifTrue: [ w resume: 5 ].
								w invokeRestart: #resume with: 5 ]
									ensure: [ self class note: #cleanup ].
							self class note: #wentOn ]
						in: way.
					self class note: #wentOn ].
			(answer isKindOf: Association) ifTrue: [ answer := { answer key. answer value } asLiteralArray ].
			self assert: row last equals: answer.
			self assert: (row first == #retry ifTrue: [ 2 ] ifFalse: [ 1 ]) equals: runs.
			self assert: #entry equals: pair left ] ].
	self assert: 8 equals: (self arrivalsAt: #cleanup).
	self assert: 0 equals: (self arrivalsAt: #wentOn)
]

{ #category : #tests }
ConformanceHandlerTransferTest >> testAnObjectOfTheTransactionCannotBeReturned [
	<conforms: 'F-34.3-392'>
	"§18.5: the value is extracted at the point of call. An identity object that the transaction
	allocated cannot leave it, by itself or in a value; the refusal is an ordinary error there, before
	any unwinding, and the transaction goes on and commits."
	#(#transaction #child) do: [ :way | | pair refusals |
		pair := self pair.
		refusals := [ Error signal: 'outside'. #late ] on: Error do: [ :e |
			self
				run: [ | fresh |
					fresh := self pair.
					pair left: #kept.
					{ self refusalOf: [ e return: fresh ].
					  self refusalOf: [ e return: 1 -> (2 -> fresh) ] } ]
				in: way ].
		self
			assert: { { #TransactionBoundaryError. false }. { #TransactionBoundaryError. false } }
			equals: refusals.
		self assert: #kept equals: pair left ]
]

{ #category : #tests }
ConformanceHandlerTransferTest >> testAReplacementBlockOverAnObjectOfTheTransactionIsRefused [
	<conforms: 'F-34.3-395'>
	"§18.5, 'Blocks in an abortive transfer': the block reads a temporary that holds an object the
	transaction allocated."
	| pair answer |
	pair := self pair.
	answer := [ Error signal: 'outside'. #late ] on: Error do: [ :e |
		Transaction atomic: [ | fresh |
			fresh := self pair.
			pair left: #kept.
			self refusalOf: [ e retryUsing: [ fresh left ] ] ] ].
	self assert: { #TransactionBoundaryError. false } equals: answer.
	self assert: #kept equals: pair left
]

{ #category : #tests }
ConformanceHandlerTransferTest >> testAValueOfTheTransactionLeavesWithTheTransfer [
	"§18.5, §§19.3-19.4: a completed value is carried whole, each component once, however deep it is; an
	object older than the transaction goes as itself."
	#(#transaction #child) do: [ :way | | older var answer var depth |
		older := self pair.
		answer := [ Error signal: 'outside' ] on: Error do: [ :e |
			self
				run: [ | text var chain |
					text := 'made ' , 'inside'.
					chain := text.
					1 to: 2000 do: [ :i | chain := i -> chain ].
					e return: (text -> text) -> (older -> chain) ]
				in: way ].
		RuntimeDiagnostics collectGarbage.
		self assert: 'made inside' equals: answer key key.
		self assert: answer key key == answer key value.
		self assert: answer value key == older.
		answer := answer value value.
		depth := 0.
		[ answer isKindOf: Association ] whileTrue: [
			self assert: 2000 - depth equals: answer key.
			depth := depth + 1.
			answer := answer value ].
		self assert: 2000 equals: depth.
		self assert: 'made inside' equals: answer ]
]

{ #category : #tests }
ConformanceHandlerTransferTest >> testReturnLeavesSeveralScopesInTurn [
	"§18.5: the innermost scope first, each with its own cleanup blocks; the value was extracted before
	the first of them ran."
	| pair answer |
	pair := self pair.
	answer := [ Error signal: 'outside' ] on: Error do: [ :e |
		Transaction atomic: [
			[ pair left: #parent.
				Transaction atomicNested: [
					[ pair right: #child. e return: 'made ' , 'inside' ]
						ensure: [
							self class note: (#inner , pair left , pair right) asSymbol.
							pair left: #cleanup ] ] ]
				ensure: [ self class note: (#outer , pair left , pair right) asSymbol ] ] ].
	self assert: 'made inside' equals: answer.
	self assert: #(#innerparentchild #outerparententry) asArray
		equals: (self notesBeginningWith: 'inner') , (self notesBeginningWith: 'outer').
	self assert: #entry equals: pair left.
	self assert: #entry equals: pair right
]

{ #category : #tests }
ConformanceHandlerTransferTest >> testAHandlerOfTheTransactionAbandonsTheChildAlone [
	<conforms: 'F-34.3-404'>
	"§18.5: the handler lies beyond the child's boundary and within the transaction's. The value goes to
	the enclosing transaction, which goes on without the child's writes and commits its own."
	| pair answer |
	pair := self pair.
	answer := Transaction atomic: [ | value |
		pair left: #parent.
		value := [ Error signal: 'in the transaction'. #late ] on: Error do: [ :e |
			Transaction atomicNested: [
				pair right: #child.
				e return: 'made ' , 'in the child'.
				self class note: #wentOn ] ].
		self class note: pair right.
		pair left: value.
		value ].
	self assert: 'made in the child' equals: answer.
	self assert: 'made in the child' equals: pair left.
	self assert: #entry equals: pair right.
	self assert: 1 equals: (self arrivalsAt: #entry).
	self assert: 0 equals: (self arrivalsAt: #wentOn)
]

{ #category : #tests }
ConformanceHandlerTransferTest >> testRetryInAChildAbandonsTheChildAlone [
	"§18.5, as F-34.3-404 with retry: the protected block runs again in the enclosing transaction."
	| pair answer |
	pair := self pair.
	answer := Transaction atomic: [ | var runs |
		runs := 0.
		pair left: #parent.
		[ runs := runs + 1. runs = 1 ifTrue: [ Error signal: 'in the transaction' ]. runs ]
			on: Error
			do: [ :e | Transaction atomicNested: [ pair right: #child. e retry ] ] ].
	self assert: 2 equals: answer.
	self assert: #parent equals: pair left.
	self assert: #entry equals: pair right
]

{ #category : #tests }
ConformanceHandlerTransferTest >> testPassAndOuterInsideATransactionDiscardIt [
	<conforms: 'F-34.3-398'>
	"§18.5: the transaction is gone when the enclosing handler is selected. That handler receives a
	reconstruction, signalled at the entry of the transaction: a binding the forwarding handler made
	around the transaction is visible and one made inside is not, and the forwarding handler's cleanup
	block has not run. A Warning, resumable where it was signalled, can no more be resumed, and outer
	does not return."
	#(#pass #outer) do: [ :operation |
		#(#transaction #child) do: [ :way | | pair binding var original var seen var cleaned |
			pair := self pair.
			binding := DynamicBinding default: #none.
			cleaned := false.
			original := nil.
			seen := [ [ Warning signal: 'forwarded'. #late ]
				on: Warning
				do: [ :w |
					original := w.
					[ binding value: #around during: [
						self
							run: [
								binding value: #inside during: [
									pair left: #tentative.
									[ self forward: w with: operation. self class note: #wentOn ]
										ensure: [ self class note: #cleanup ] ] ]
							in: way ] ]
						ensure: [ cleaned := true ].
					self class note: #wentOn ] ]
				on: Warning
				do: [ :w |
					w return: {
						pair left.
						w class.
						w messageText.
						w == original.
						binding value.
						cleaned.
						(self refusalOf: [ w resume: 1 ]) first } ].
			self
				assert: { #entry. Warning. 'forwarded'. false. #around. false. #TransactionBoundaryError }
				equals: seen.
			self assert: cleaned ] ].
	self assert: 4 equals: (self arrivalsAt: #cleanup).
	self assert: 0 equals: (self arrivalsAt: #wentOn)
]

{ #category : #tests }
ConformanceHandlerTransferTest >> testOnlyASignalReachesAHandlerAroundTheTransaction [
	<conforms: 'F-34.3-399'>
	"§18.5: the handler that the forwarding handler established around the transaction does not enclose
	it, so pass and outer do not ask it; a re-signal is a signal of the transaction, whose search
	begins there. The restart that it established at the same place is visible to the reconstruction
	in each case: the signal point, the entry of the transaction, decides that."
	#(#(#pass #enclosing) #(#outer #enclosing) #(#signal #around)) do: [ :row |
		#(#transaction #child) do: [ :way | | pair seen answer |
			pair := self pair.
			seen := [ :e :place | { place. e messageText. e restarts collect: [ :each | each name ] } ].
			answer := [ [ ConformanceCleanupFailure signal: 'forwarded'. #late ]
				on: ConformanceCleanupFailure
				do: [ :e |
					[ [ self run: [ pair left: #tentative. self forward: e with: row first ] in: way ]
						on: ConformanceCleanupFailure
						do: [ :inner | inner return: (seen value: inner value: #around) ] ]
						withRestart: #use
						do: [ :given | given ] ] ]
				on: Error
				do: [ :outer |
					self deny: outer isResumable.
					outer invokeRestart: #use with: (seen value: outer value: #enclosing) ].
			self assert: { row last. 'forwarded'. #(#use) asArray } equals: answer.
			self assert: #entry equals: pair left ] ]
]

{ #category : #tests }
ConformanceHandlerTransferTest >> testAForwardedNotificationThatNobodyTakes [
	"§18.2, §18.5: the reconstruction is signalled at the entry of the transaction and has its default action
	there. The action returns, its value is discarded, and that expression signals a TransactionFailure with the
	Notification as its cause, after outer as after pass. The search for its handler begins there, so one that the
	forwarding handler has set up around the transaction takes it, though pass and outer skip that one. Up to
	0.10.0 the transaction had the value nil after outer, and after pass the signal that was passed."
	#(#outer #pass) do: [ :operation |
		#(#transaction #child) do: [ :way | | pair start answer |
			pair := self pair.
			start := self markTraceStart.
			answer := [ { #afterTheSignal. Notification signal: 'forwarded' } ] on: Notification do: [ :n | | value |
				value := [ self
					run: [
						pair left: #tentative.
						self forward: n with: operation.
						self class note: #returned ]
					in: way ] on: Error do: [ :e | e return: { e class. e reason. e cause class. e cause messageText } ].
				self class note: #wentOn.
				value ].
			self assert: { TransactionFailure. #defaultActionReturned. Notification. 'forwarded' } equals: answer.
			self assert: 1 equals: (self arrivalsAt: #wentOn since: start).
			self assert: #entry equals: pair left ] ].
	self assert: 0 equals: (self arrivalsAt: #returned)
]

{ #category : #tests }
ConformanceHandlerTransferTest >> testANotificationThatEveryHandlerPassesOutOfATransaction [
	"§18.2, §18.5: the second handler passes the reconstruction out of a transaction of its own. Nobody takes that
	one either. Its default action returns, and the second transaction's expression signals what has happened. No
	handler goes on, and their cleanup blocks run. Up to 0.10.0 the value went back through both signals."
	| answer |
	answer := [ [ [ { #late. Notification signal: 'forwarded' } ]
		on: Notification
		do: [ :n | [ Transaction atomic: [ n pass ]. self class note: #wentOn ] ensure: [ self class note: #cleanup ] ] ]
		on: Notification
		do: [ :n | [ Transaction atomic: [ n pass ]. self class note: #wentOn ] ensure: [ self class note: #cleanup ] ] ]
		on: TransactionFailure
		do: [ :e | e return: { e reason. e cause class. e cause messageText } ].
	self assert: { #defaultActionReturned. Notification. 'forwarded' } equals: answer.
	self assert: 2 equals: (self arrivalsAt: #cleanup).
	self assert: 0 equals: (self arrivalsAt: #wentOn)
]

{ #category : #tests }
ConformanceHandlerTransferTest >> testAWarningForwardedOutOfAChildLeavesTheTransactionToo [
	"§18.1, §18.5: the handler lies in the transaction and forwards from a child that it has entered. The
	search goes on where it goes on without the child: no further handler of the transaction takes the
	Warning, which a handler has forwarded, so it crosses the transaction's boundary as well."
	#(#pass #outer) do: [ :operation |
		#(#here #child) do: [ :place | | pair answer |
			pair := self pair.
			answer := [ Transaction atomic: [
				pair left: #parent.
				[ Warning signal: 'forwarded' ] on: Warning do: [ :w |
					place == #child
						ifTrue: [ Transaction atomicNested: [ self forward: w with: operation ] ]
						ifFalse: [ self forward: w with: operation ] ].
				#wentOn ] ]
				on: Warning
				do: [ :w | w return: w messageText ].
			self assert: 'forwarded' equals: answer.
			self assert: #entry equals: pair left ] ]
]

{ #category : #tests }
ConformanceHandlerTransferTest >> testRestartsForAWarningThatAChildForwarded [
	"§18.1, §18.5, §5.5.8: a handler in the child forwards the Warning. A handler outside the transaction
	finds the restart there and no other. One in the transaction, around the child, finds that of the
	transaction as well: with it the transaction goes on, and with the one outside it is abandoned."
	#(#pass #outer) do: [ :operation |
		#(#(#inside #inside #parent) #(#inside #outside #entry) #(#outside #outside #entry)) do: [ :row | | pair answer choose |
			pair := self pair.
			choose := [ :place :w |
				(row at: 1) == place ifTrue: [
					self class note: (w restarts collect: [ :each | each name ]) asArray printString asSymbol.
					w invokeRestart: (row at: 2) with: (row at: 2) ].
				w pass ].
			answer := [ [ Transaction atomic: [
				pair left: #parent.
				[ [ Transaction atomicNested: [
						pair right: #child.
						[ [ Warning signal: 'forwarded' ] on: Warning do: [ :w | self forward: w with: operation ] ]
							withRestart: #inTheChild
							do: [ :given | given ] ] ]
					withRestart: #inside
					do: [ :given | given ] ]
					on: Warning
					do: [ :w | choose value: #inside value: w ] ] ]
				withRestart: #outside
				do: [ :given | given ] ]
				on: Warning
				do: [ :w | choose value: #outside value: w ].
			self assert: (row at: 2) equals: answer.
			self assert: { row at: 3. #entry } equals: { pair left. pair right } ] ].
	self assert: 4 equals: (self arrivalsAt: #(#inside #outside) asArray printString asSymbol).
	self assert: 2 equals: (self arrivalsAt: #(#outside) asArray printString asSymbol)
]

{ #category : #tests }
ConformanceHandlerTransferTest >> testAPlanWithoutAnAnswerLetsAForwardedWarningGo [
	"§18.1, §19.12.6: 'otherwise the exception leaves the block as it does without me'. The plans that
	govern the child, the transaction or both name a restart that nobody offers."
	| plan |
	plan := AnswerPlan onEveryExceptionChoose: #nobodyOffersIt with: #().
	#(#pass #outer) do: [ :operation |
		#(#(true false) #(false true) #(true true)) do: [ :governed | | pair child body answer |
			pair := self pair.
			child := [
				pair right: #child.
				[ Warning signal: 'forwarded' ] on: Warning do: [ :w | self forward: w with: operation ] ].
			body := [
				pair left: #parent.
				(governed at: 1)
					ifTrue: [ Transaction atomicNested: child answering: plan ]
					ifFalse: [ Transaction atomicNested: child ].
				self class note: #wentOn ].
			answer := [ (governed at: 2)
					ifTrue: [ Transaction atomic: body answering: plan ]
					ifFalse: [ Transaction atomic: body ] ]
				on: Warning
				do: [ :w | w return: w messageText ].
			self assert: 'forwarded' equals: answer.
			self assert: { #entry. #entry } equals: { pair left. pair right } ] ].
	self assert: 0 equals: (self arrivalsAt: #wentOn)
]

{ #category : #tests }
ConformanceHandlerTransferTest >> testAnExceptionForwardedOutOfAChildKeepsTheTransaction [
	"§18.5 at a closed child's boundary: a handler of the enclosing transaction receives the
	reconstruction, and the transaction commits what it did itself."
	#(#pass #outer) do: [ :operation | | pair answer |
		pair := self pair.
		answer := Transaction atomic: [
			pair left: #parent.
			[ [ Error signal: 'forwarded'. #late ]
				on: Error
				do: [ :e |
					[ Transaction atomicNested: [ pair right: #child. self forward: e with: operation ] ]
						on: Error
						do: [ :inner | inner return: #around ] ] ]
				on: Error
				do: [ :outer | outer return: outer messageText , pair right ] ].
		self assert: 'forwardedentry' equals: answer.
		self assert: #parent equals: pair left.
		self assert: #entry equals: pair right ]
]

{ #category : #tests }
ConformanceHandlerTransferTest >> testAHandlerForwardsThroughSeveralScopes [
	"§18.5: the exception crosses the child's boundary and the transaction's before any handler is
	asked, and the handlers established in between are not among those that enclose the forwarding one."
	#(#pass #outer) do: [ :operation | | pair answer |
		pair := self pair.
		answer := [ [ Error signal: 'forwarded'. #late ]
			on: Error
			do: [ :e |
				[ Transaction atomic: [
					pair left: #parent.
					[ Transaction atomicNested: [ pair right: #child. self forward: e with: operation ] ]
						on: Error
						do: [ :inner | inner return: #between ] ] ]
					on: Error
					do: [ :inner | inner return: #around ] ] ]
			on: Error
			do: [ :outer | outer return: { outer messageText. pair left. pair right } ].
		self assert: { 'forwarded'. #entry. #entry } equals: answer ]
]

{ #category : #fixtures }
ConformanceHandlerTransferTest >> leave: aPair in: aSymbol pendingWith: aPending cleanup: aBlock [
	"A handler enters a transaction, writes, and leaves it with a failure or with its own completion. The
	first cleanup block evaluates aBlock with the exception; the second one notes that it ran."
	^ [ Warning signal: 'outside' ] on: Warning do: [ :w |
		self
			run: [
				aPair left: #tentative.
				[ [ aPending == #failure
						ifTrue: [ Error signal: 'crossing' ]
						ifFalse: [ w return: #first ] ]
					ensure: [ aBlock value: w. self class note: #wentOn ] ]
						ensure: [ self class note: #second ] ]
			in: aSymbol ]
]

{ #category : #tests }
ConformanceHandlerTransferTest >> testAReturnInACleanupReplacesTheCrossingFailure [
	<conforms: 'F-34.3-668'>
	"§18.4, 'Handler completion in a cleanup block': the completion takes the place of the failure,
	which reaches no handler, and the transaction is discarded all the same."
	#(#transaction #child) do: [ :way | | pair answer |
		pair := self pair.
		answer := [ self leave: pair in: way pendingWith: #failure cleanup: [ :w | w return: 7 ] ]
			on: Error
			do: [ :e | e return: #theFailure ].
		self assert: 7 equals: answer.
		self assert: #entry equals: pair left ].
	self assert: 2 equals: (self arrivalsAt: #second).
	self assert: 0 equals: (self arrivalsAt: #wentOn)
]

{ #category : #tests }
ConformanceHandlerTransferTest >> testACompletionInACleanupPassesOverAnEndedHandler [
	"§18.4, the same table: the handler has signalled its exception again in the transaction, and a handler
	there has it as an error leaves both. That one has ended with the exit; the first one, beyond the
	boundary, 'Stays active'. The completion in the cleanup block is the first one's, and the transaction
	publishes nothing."
	#(#transaction #child) do: [ :way |
		#(#(#return #given) #(#retry #again) #(#retryUsing #replaced) #(#pass #outside) #(#outer #outside))
			do: [ :row | | pair var runs complete answer |
				pair := self pair.
				runs := 0.
				complete := [ :e |
					row first == #return ifTrue: [ e return: #given ].
					row first == #retry ifTrue: [ e retry ].
					row first == #retryUsing ifTrue: [ e retryUsing: [ #replaced ] ].
					row first == #pass ifTrue: [ e pass ].
					e outer ].
				answer := [ [ runs := runs + 1. runs = 1 ifTrue: [ Error signal: 'first' ]. #again ]
					on: Error
					do: [ :e |
						self
							run: [
								pair left: #tentative.
								[ e signal ] on: Error do: [ :again |
									[ ZeroDivide signal ] ensure: [ complete value: e. self class note: #wentOn ] ] ]
							in: way.
						self class note: #wentOn ] ]
							on: Error
							do: [ :e | e return: #outside ].
				self assert: (row at: 2) equals: answer.
				self assert: #entry equals: pair left ] ].
	self assert: 0 equals: (self arrivalsAt: #wentOn)
]

{ #category : #tests }
ConformanceHandlerTransferTest >> testEveryCompletionInACleanupReplacesTheExit [
	<conforms: 'F-34.3-669'>
	"§18.4, second row of 'Handler completion in a cleanup block': retry, retryUsing: and resume: as
	return:, while a failure is pending, a completion, or the transfer to a restart outside, whose
	block does not run. Each arrives where it leads outside a transaction; the cleanup block's end
	would let the pending exit go on instead."
	#(#failure #completion #restart) do: [ :pending |
		#(#transaction #child) do: [ :way |
			#(#(#return #given 1) #(#retry #again 2) #(#retryUsing #replaced 1) #(#resume #(#given) 1)
				#(#invokeRestart #(#given) 1)) do: [ :row |
				| pair var runs replacement complete answer |
				pair := self pair.
				runs := 0.
				replacement := [ #replaced ].
				complete := [ :w |
					row first == #return ifTrue: [ w return: #given ].
					row first == #retry ifTrue: [ w retry ].
					row first == #retryUsing ifTrue: [ w retryUsing: replacement ].
					row first == #resume ifTrue: [ w resume: #given ].
					row first == #invokeRestart ifTrue: [ w invokeRestart: #resume with: #given ] ].
				answer := [ [ [
						runs := runs + 1.
						runs = 1 ifTrue: [ { Warning signal: 'outside' } asLiteralArray ] ifFalse: [ #again ] ]
					on: Warning
					do: [ :w |
						self
							run: [
								pair left: #tentative.
								[ [ pending == #failure ifTrue: [ Error signal: 'crossing' ].
									pending == #completion ifTrue: [ w return: #first ].
									w invokeRestart: #outside with: #first ]
										ensure: [ complete value: w. self class note: #wentOn ] ]
											ensure: [ self class note: #second ] ]
							in: way.
						self class note: #wentOn ] ]
					withRestart: #outside
					do: [ :given | self class note: #blockRan. given ] ]
					on: Error
					do: [ :e | e return: #theFailure ].
				self assert: (row at: 2) equals: answer.
				self assert: (row at: 3) equals: runs.
				self assert: #entry equals: pair left ] ] ].
	self assert: 30 equals: (self arrivalsAt: #second).
	self assert: 0 equals: (self arrivalsAt: #blockRan).
	self assert: 0 equals: (self arrivalsAt: #wentOn)
]

{ #category : #tests }
ConformanceHandlerTransferTest >> testPassInACleanupReplacesTheExit [
	<conforms: 'F-34.3-670'>
	"§18.4: the forwarded exception crosses in place of the pending failure, or of the pending
	completion, and goes to the handlers that enclose the forwarding one."
	#(#failure #completion) do: [ :pending |
		#(#pass #outer) do: [ :operation |
			#(#transaction #child) do: [ :way | | pair answer |
				pair := self pair.
				answer := [ self
						leave: pair
						in: way
						pendingWith: pending
						cleanup: [ :w | self forward: w with: operation ] ]
					on: Warning , Error
					do: [ :e | e return: { e class. e messageText. pair left } ].
				self assert: { Warning. 'outside'. #entry } equals: answer.
				self assert: #entry equals: pair left ] ] ].
	self assert: 8 equals: (self arrivalsAt: #second).
	self assert: 0 equals: (self arrivalsAt: #wentOn)
]

{ #category : #fixtures }
ConformanceHandlerTransferTest >> returnFromTheCleanupOf: aPair in: aSymbol [
	"The first cleanup block returns from this method while the completion abandons the scope."
	| answer |
	answer := self leave: aPair in: aSymbol pendingWith: #completion cleanup: [ :w | ^ #returned ].
	^ { answer }
]

{ #category : #tests }
ConformanceHandlerTransferTest >> testACleanupCannotKeepWhatACompletionAbandons [
	"§18.4: the exit of the scope begins with the completion's unwinding, as with a failure's. A return
	out of a cleanup block is not performed, and a signal that no handler within the block accepts
	crosses in the completion's place."
	#(#transaction #child) do: [ :way | | pair var answer |
		pair := self pair.
		answer := self returnFromTheCleanupOf: pair in: way.
		self assert: { #first } equals: answer.
		self assert: #entry equals: pair left.
		answer := [ self
				leave: pair
				in: way
				pendingWith: #completion
				cleanup: [ :w | ConformanceCleanupFailure signal: 'the cleanup' ] ]
			on: Error
			do: [ :e | e return: { e class. e messageText. pair left } ].
		self assert: { ConformanceCleanupFailure. 'the cleanup'. #entry } equals: answer ].
	self assert: 4 equals: (self arrivalsAt: #second).
	self assert: 0 equals: (self arrivalsAt: #wentOn)
]

{ #category : #tasks }
ConformanceHandlerTransferTest class >> returnWhatIsReadIn: aCell log: aLog [
	"The task of testACompletionOfAnInvalidAttemptIsRetried: the handler's transaction reads aCell, is
	held at #heldTransfer, and completes the handler with what it read."
	| answer |
	Processor activeProcess name: 'transfer'.
	answer := [ Error signal: 'outside' ] on: Error do: [ :e |
		Transaction atomic: [ | read |
			read := aCell at: 1.
			Checkpoint reach: #heldTransfer.
			e return: read ] ].
	ConformanceTransactionCase logEntry: answer in: aLog.
	^ #done
]

{ #category : #tests }
ConformanceHandlerTransferTest >> testACompletionOfAnInvalidAttemptIsRetried [
	| cell log script var task |
	"§18.5, §16.7.13, order completionOfAnInvalidAttempt: the task's transaction has read the cell when
	the test writes it, so what the completion carries has no valid execution behind it. The attempt is
	retried and the completion goes with it; the second attempt's completion is performed."
	cell := SharedStorage size: 1 initial: #stale.
	log := self newLog.
	script := ScheduleScript named: #completionOfAnInvalidAttempt.
	script checkpoint: #heldTransfer for: 'transfer' occurrence: 1.
	script checkpoint: #cellWritten.
	script order: #cellWritten before: #heldTransfer.
	self runSchedule: script during: [
		task := Task execute: [ ConformanceHandlerTransferTest returnWhatIsReadIn: cell log: log ].
		self waitUntil: [ self isProcessNamed: 'transfer' waitingOn: #checkpoint ].
		cell at: 1 put: #current.
		Checkpoint reach: #cellWritten.
		self assert: #done equals: task observation value ].
	self assert: { #current } equals: (self entriesOf: log).
	self assert: 2 equals: (self arrivalsAt: #atomicEntered).
	self assert: 1 equals: (self arrivalsAt: #atomicRetrying).
	self assert: 1 equals: (self arrivalsAt: #atomicRolledBack)
]

{ #category : #tests }
ConformanceHandlerTransferTest >> testACompletionOutOfARuleEndsTheRule [
	"§18.5, §4.9.5: the transaction reads a write-once binding, whose rule completes the exception of the
	handler that entered the transaction. The evaluation is over with the transaction: the binding is
	unbound, and the process is held to a rule's restriction no longer."
	#(#(#return #completed) #(#retry #again) #(#resume #resumed)) do: [ :row | | binding operation var runs answer |
		operation := row first.
		binding := WriteOnce rule: [ | handled |
			Checkpoint reach: #rule.
			handled := ConformanceHandlerTransferTest handled value.
			operation == #return ifTrue: [ handled return: #completed ].
			operation == #retry ifTrue: [ handled retry ].
			handled resume: #resumed ].
		runs := 0.
		answer := [ runs := runs + 1. runs = 1 ifTrue: [ Warning signal: 'outside' ] ifFalse: [ #again ] ]
			on: Warning
			do: [ :w |
				self class handled value: w during: [ Transaction atomic: [ binding value ] ].
				self class note: #wentOn ].
		self assert: row last equals: answer.
		self deny: Transaction restrictsEffects.
		self assert: 3 equals: [ 3 ] future value.
		self deny: binding isBound ].
	self assert: 3 equals: (self arrivalsAt: #rule).
	self assert: 0 equals: (self arrivalsAt: #wentOn)
]

{ #category : #tests }
ConformanceHandlerTransferTest >> testARuleGoesOnAfterItsHandlerLeftATransaction [
	"§18.5, §4.9.5: here the handler and the transaction are the rule's. The completion abandons the
	transaction, and the rule, whose evaluation goes on, is held to its restriction as before."
	| cell binding |
	cell := SharedStorage size: 1 initial: #entry.
	binding := WriteOnce rule: [ | answer |
		answer := [ Error signal: 'in the rule' ] on: Error do: [ :e |
			Transaction atomic: [ cell at: 1 put: #tentative. e return: #completed ] ].
		{ answer. Transaction restrictsEffects } asReadOnlyCopy ].
	self assert: #(#completed true) asArray equals: binding value.
	self deny: Transaction restrictsEffects.
	self assert: #entry equals: (cell at: 1)
]
