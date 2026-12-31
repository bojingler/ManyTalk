"A key, a pause and a charge on a step limit (ADR-019 B.12 as amended again for ADR-T01 H3, the
decision T47; TESSERA's slice tessera-hood-stepcharge): Transaction stepLimit: aCount
key: aKey during: aBlock opens a limit only the holder of aKey can pause or charge; uncounted:
aBlock key: aKey runs aBlock without the limits carrying aKey counting its steps, and they count
again from where they stood when it ends, by a return, a non-local return, an unwinding or a
handler search that leaves it; chargeSteps: aCount key: aKey counts aCount further steps against
them and ends the transaction as at the limit when that reaches one; privateKeep:key: has it
keep a value past that end, for privateKeptKey: aKey. A limit without the key —
an inner one the code opened itself, one of another key — counts throughout; the refusal of
transaction-compatible collections stays while a paused limit is live; a key anyone can name is
refused with InvalidArgument. The sibling of TransactionStepLimitTest, which tests the limit
itself. The tests run under both executors. The exactness of a pause's end on every exit, the
quantum boundaries pauses and charges keep, the keys' tracing and the refusals' mutations are
checked in Rust (crates/mt-interp/tests/transactions.rs)."
Class {
	#name : #TransactionStepChargeTest,
	#superclass : #TestCase,
	#category : 'Kernel-Tests'
}

{ #category : #fixture }
TransactionStepChargeTest >> markTraceStart [
	"Pass a checkpoint named fresh for this run and answer its name, from which arrivalsAt:since:
	counts (as TransactionStepLimitTest's)."
	| marker |
	marker := ('traceStart' , (Array new: 1) objectId printString) asSymbol.
	Checkpoint reach: marker.
	^ marker
]

{ #category : #fixture }
TransactionStepChargeTest >> arrivalsAt: aSymbol since: aMarker [
	"How many times the checkpoint aSymbol was passed after aMarker, by any process: an arrival
	is never rolled back, so it counts what an aborted transaction did too."
	| trace start |
	trace := RuntimeDiagnostics checkpointTrace.
	start := trace indexOf: aMarker.
	self assert: start > 0 description: 'the trace kept no pass of ' , aMarker printString.
	^ (trace copyFrom: start + 1 to: trace size) count: [ :each | each == aSymbol ]
]

{ #category : #fixture }
TransactionStepChargeTest >> freshName: aString [
	"A checkpoint name never used before in this image (an object ID in it, §2.1)."
	^ (aString , (Array new: 1) objectId printString) asSymbol
]

{ #category : #fixture }
TransactionStepChargeTest >> failureOf: aBlock [
	"The TransactionFailure that evaluating aBlock delivers, or #none."
	^ [ aBlock value. #none ] on: TransactionFailure do: [ :e | e return: e ]
]

{ #category : #fixture }
TransactionStepChargeTest >> outcomeOf: aBlock [
	"The reason of the TransactionFailure evaluating aBlock delivers, or aBlock's value."
	^ [ aBlock value ] on: TransactionFailure do: [ :e | e return: e reason ]
]

{ #category : #fixture }
TransactionStepChargeTest >> spin: aCount [
	"Take a few steps aCount times."
	1 to: aCount do: [ :i | i + 1 ]
]

{ #category : #fixture }
TransactionStepChargeTest >> pauseAndLeave: aKey [
	"Leave a pause by a non-local return after a long walk inside it."
	Transaction uncounted: [ self spin: 2000. ^ #left ] key: aKey.
	^ #notLeft
]

{ #category : #tests }
TransactionStepChargeTest >> testAPauseOfTheKeyRunsPastTheLimit [
	"Inside a limit of 300 steps, a pause of its key runs a walk of far more steps, answers the
	walk's value, and the transaction commits."
	| key owned answer |
	key := IdentityObject new.
	owned := Array new: 1.
	answer := Transaction atomic: [
		owned at: 1 put: #written.
		Transaction stepLimit: 300 key: key during: [
			Transaction uncounted: [ self spin: 2000. 7 ] key: key ] ].
	self assert: 7 equals: answer.
	self assert: #written equals: (owned at: 1)
]

{ #category : #tests }
TransactionStepChargeTest >> testTheStepsAfterAPauseAreCounted [
	"After the pause the limit counts again from where it stood: a loop after it ends the
	transaction with #stepLimit, everything rolled back."
	| key owned after start failure |
	key := IdentityObject new.
	owned := Array with: #entry.
	after := self freshName: 'stepchargeAfter'.
	start := self markTraceStart.
	failure := self failureOf: [
		Transaction atomic: [
			owned at: 1 put: #tentative.
			Transaction stepLimit: 300 key: key during: [
				Transaction uncounted: [ self spin: 2000 ] key: key.
				Checkpoint reach: after.
				[ true ] whileTrue: [ owned at: 1 put: #looping ] ] ] ].
	self assert: failure isStepLimit.
	self assert: #entry equals: (owned at: 1).
	self assert: 1 equals: (self arrivalsAt: after since: start)
]

{ #category : #tests }
TransactionStepChargeTest >> testASelectorOutsideAPauseIsCounted [
	"A search for a handler that leaves a pause ends it, and so does isNested, which asks in the same way: the walk of
	an exception selector outside the pause meets the limit. That of one inside doesn't."
	#(#outer #isNested) do: [ :asking |
		| key walks ask |
		key := IdentityObject new.
		walks := ConformanceSelectingBlock selecting: [ :e | self spin: 2000. true ].
		ask := [ [ Notification signal ] on: Notification do: [ :e | e perform: asking. e return: #asked ] ].
		self assert: #stepLimit equals: (self outcomeOf: [
			Transaction atomic: [
				Transaction stepLimit: 300 key: key during: [
					[ Transaction uncounted: ask key: key ] on: walks do: [ :e | e return: #own ] ] ] ]).
		self assert: (asking == #outer ifTrue: [ #own ] ifFalse: [ #asked ]) equals: (self outcomeOf: [
			Transaction atomic: [
				Transaction stepLimit: 300 key: key during: [
					Transaction uncounted: [ ask on: walks do: [ :e | e return: #own ] ] key: key ] ] ]) ]
]

{ #category : #tests }
TransactionStepChargeTest >> testAPauseOfAnotherKeyIsCounted [
	"A pause lifts only the limits carrying its key: under another key the walk meets the limit."
	| key other |
	key := IdentityObject new.
	other := IdentityObject new.
	self
		assert: #stepLimit
		equals: (self outcomeOf: [
			Transaction atomic: [
				Transaction stepLimit: 300 key: key during: [
					Transaction uncounted: [ self spin: 2000. #walked ] key: other ] ] ])
]

{ #category : #tests }
TransactionStepChargeTest >> testLimitsWithoutTheKeyCountInsideAPause [
	"An inner limit without a key, opened inside the pause, counts; so does an outer limit of
	another key around the paused one."
	| key other |
	key := IdentityObject new.
	other := IdentityObject new.
	self
		assert: #stepLimit
		equals: (self outcomeOf: [
			Transaction atomic: [
				Transaction stepLimit: 300 key: key during: [
					Transaction uncounted: [
						Transaction stepLimit: 100 during: [ [ true ] whileTrue: [ ] ] ] key: key ] ] ]).
	self
		assert: #stepLimit
		equals: (self outcomeOf: [
			Transaction atomic: [
				Transaction stepLimit: 400 key: other during: [
					Transaction stepLimit: 100000 key: key during: [
						Transaction uncounted: [ self spin: 2000. #walked ] key: key ] ] ] ])
]

{ #category : #tests }
TransactionStepChargeTest >> testANonLocalReturnEndsThePause [
	"A non-local return out of the pause ends it: the value arrives, and the steps after it are
	counted."
	| key |
	key := IdentityObject new.
	self
		assert: #stepLimit
		equals: (self outcomeOf: [
			Transaction atomic: [
				Transaction stepLimit: 300 key: key during: [
					self pauseAndLeave: key.
					[ true ] whileTrue: [ ] ] ] ]).
	self
		assert: #left
		equals: (Transaction atomic: [
			Transaction stepLimit: 300 key: key during: [ self pauseAndLeave: key ] ])
]

{ #category : #tests }
TransactionStepChargeTest >> testAHandlerOutsideThePauseIsCounted [
	"An exception signalled inside the pause and handled outside it ends the pause when the
	handler search leaves it: the handler runs counted, and so does a block a handler resumes. A
	handler inside the pause leaves it in force."
	| key |
	key := IdentityObject new.
	self
		assert: #stepLimit
		equals: (self outcomeOf: [
			Transaction atomic: [
				Transaction stepLimit: 300 key: key during: [
					[ Transaction uncounted: [ Error signal. #notReturned ] key: key ]
						on: Error
						do: [ :e | self spin: 2000. e return: #handled ] ] ] ]).
	self
		assert: #stepLimit
		equals: (self outcomeOf: [
			Transaction atomic: [
				Transaction stepLimit: 300 key: key during: [
					[ Transaction uncounted: [ Warning signal: 'w'. self spin: 2000. #resumed ] key: key ]
						on: Warning
						do: [ :e | e resume: nil ] ] ] ]).
	self
		assert: #handledInside
		equals: (self outcomeOf: [
			Transaction atomic: [
				Transaction stepLimit: 300 key: key during: [
					Transaction uncounted: [
						[ Error signal ] on: Error do: [ :e | self spin: 2000. e return: nil ].
						#handledInside ] key: key ] ] ])
]

{ #category : #tests }
TransactionStepChargeTest >> testPausesNest [
	"Two pauses of one key nest: the limit counts again only when the outer one ends."
	| key |
	key := IdentityObject new.
	self
		assert: #both
		equals: (self outcomeOf: [
			Transaction atomic: [
				Transaction stepLimit: 300 key: key during: [
					Transaction uncounted: [
						Transaction uncounted: [ self spin: 1000 ] key: key.
						self spin: 1000.
						#both ] key: key ] ] ]).
	self
		assert: #stepLimit
		equals: (self outcomeOf: [
			Transaction atomic: [
				Transaction stepLimit: 300 key: key during: [
					Transaction uncounted: [
						Transaction uncounted: [ self spin: 1000 ] key: key ] key: key.
					self spin: 1000.
					#after ] ] ])
]

{ #category : #tests }
TransactionStepChargeTest >> testAChargeReachingTheLimitEndsTheTransaction [
	"A charge that reaches the limit ends the transaction at once, as the limit does: reason
	#stepLimit, everything rolled back, no handler, ensure: or ifCurtailed: block inside run, no
	retry."
	| key owned handler cleanup start failure |
	key := IdentityObject new.
	owned := Array with: #entry.
	handler := self freshName: 'stepchargeHandler'.
	cleanup := self freshName: 'stepchargeCleanup'.
	start := self markTraceStart.
	failure := self failureOf: [
		Transaction atomic: [
			owned at: 1 put: #tentative.
			Transaction stepLimit: 1000 key: key during: [
				[ [ [ Transaction chargeSteps: 5000 key: key. #charged ]
						on: Error do: [ :e | Checkpoint reach: handler ] ]
					ensure: [ Checkpoint reach: cleanup ] ]
					ifCurtailed: [ Checkpoint reach: cleanup ] ] ] ].
	self assert: failure isStepLimit.
	self assert: #StepLimitExceeded equals: failure tag.
	self assert: #entry equals: (owned at: 1).
	self assert: 0 equals: (self arrivalsAt: handler since: start).
	self assert: 0 equals: (self arrivalsAt: cleanup since: start).
	self assert: 0 equals: (self arrivalsAt: #atomicRetrying since: start)
]

{ #category : #tests }
TransactionStepChargeTest >> testAChargeCountsInsideAPauseAndLowersTheLimit [
	"A charge counts inside a pause of its key all the same; a charge below the limit lowers it,
	so that fewer steps remain."
	| key |
	key := IdentityObject new.
	self
		assert: #stepLimit
		equals: (self outcomeOf: [
			Transaction atomic: [
				Transaction stepLimit: 1000 key: key during: [
					Transaction uncounted: [ Transaction chargeSteps: 1000 key: key. #charged ] key: key ] ] ]).
	self
		assert: #walked
		equals: (self outcomeOf: [
			Transaction atomic: [
				Transaction stepLimit: 3000 key: key during: [ self spin: 200. #walked ] ] ]).
	self
		assert: #stepLimit
		equals: (self outcomeOf: [
			Transaction atomic: [
				Transaction stepLimit: 3000 key: key during: [
					Transaction chargeSteps: 2900 key: key.
					self spin: 200.
					#walked ] ] ])
]

{ #category : #tests }
TransactionStepChargeTest >> testAChargeOfAnotherKeyOrOutsideDoesNothing [
	"A charge of a key no live limit carries, or outside a transaction, changes nothing and
	answers nil."
	| key other |
	key := IdentityObject new.
	other := IdentityObject new.
	self assert: (Transaction chargeSteps: 5000 key: key) isNil.
	self assert: (Transaction atomic: [ Transaction chargeSteps: 5000 key: key ]) isNil.
	self
		assert: #uncharged
		equals: (self outcomeOf: [
			Transaction atomic: [
				Transaction stepLimit: 1000 key: key during: [
					(Transaction chargeSteps: 5000 key: other) isNil
						ifTrue: [ #uncharged ]
						ifFalse: [ #wrong ] ] ] ])
]

{ #category : #tests }
TransactionStepChargeTest >> testAKeptValueOutlivesTheEndAtALimit [
	"ADR-019 B.12 (privateKeep:key:): the last value kept, also in a child that was discarded, is answered
	once where the limit ended the transaction, and no handler or cleanup inside ran."
	| key owned ran failure |
	key := IdentityObject new.
	owned := Array with: #entry.
	ran := self markTraceStart.
	failure := self failureOf: [
		Transaction atomic: [
			owned at: 1 put: #tentative.
			Transaction stepLimit: 1000000 key: key during: [
				[ [ Transaction privateKeep: 7 key: key.
					self assert: (Transaction privateKeptKey: key) = 7.
					[ Transaction atomicNested: [
						Transaction privateKeep: #[1 2 3] key: key.
						Error signal: 'discarded' ] ] on: Error do: [ :e | e return: nil ].
					self assert: (Transaction privateKeptKey: key) = #[1 2 3].
					Transaction chargeSteps: SmallInteger maxVal key: key.
					#charged ]
					on: Exception do: [ :e | Checkpoint reach: #stepKeptHandler. e return: nil ] ]
					ensure: [ Checkpoint reach: #stepKeptCleanup ] ] ] ].
	self assert: failure isStepLimit.
	self assert: (owned at: 1) = #entry.
	self assert: (self arrivalsAt: #stepKeptHandler since: ran) = 0.
	self assert: (self arrivalsAt: #stepKeptCleanup since: ran) = 0.
	self assert: (Transaction privateKeptKey: IdentityObject new) isNil description: 'another key reads nothing'.
	self assert: (Transaction privateKeptKey: key) = #[1 2 3].
	self assert: (Transaction privateKeptKey: key) isNil description: 'answered once'
]

{ #category : #tests }
TransactionStepChargeTest >> testAKeyOfTheTransactionsOwnKeepsNothingPastIt [
	"A key made inside the transaction goes with it: nobody outside can name it, so what was kept under
	it goes too, and a collection finds nothing of it. An earlier value is replaced."
	| key failure |
	key := IdentityObject new.
	self failureOf: [ Transaction atomic: [ Transaction stepLimit: 100000 key: key during: [
		Transaction privateKeep: 1 key: key.
		Transaction chargeSteps: SmallInteger maxVal key: key ] ] ].
	failure := self failureOf: [ Transaction atomic: [ | inner |
		inner := IdentityObject new.
		Transaction stepLimit: 100000 key: inner during: [
			Transaction privateKeep: 2 key: inner.
			Transaction chargeSteps: SmallInteger maxVal key: inner ] ] ].
	self assert: failure isStepLimit.
	1 to: 200 do: [ :i | Array new: 1000 ].
	self assert: (Transaction privateKeptKey: key) isNil
]

{ #category : #tests }
TransactionStepChargeTest >> testAKeyOfADiscardedChildKeepsNothingPastIt [
	"A child transaction that made the key itself takes it and the value with it when it is discarded:
	a collection afterwards, inside the transaction or past a limit that ends it, finds nothing of the
	key. One that is merged leaves the value to the transaction."
	| outer failure |
	outer := IdentityObject new.
	failure := self failureOf: [ Transaction atomic: [
		self keepUnderAKeyOfADiscardedChild.
		RuntimeDiagnostics collectGarbage.
		self keepUnderAKeyOfADiscardedChild.
		Transaction stepLimit: 10000000 key: outer during: [ Transaction chargeSteps: SmallInteger maxVal key: outer ] ] ].
	self assert: failure isStepLimit.
	RuntimeDiagnostics collectGarbage.
	self assert: (Transaction privateKeptKey: outer) isNil.
	self failureOf: [ Transaction atomic: [ Transaction stepLimit: 10000000 key: outer during: [
		Transaction atomicNested: [ Transaction privateKeep: 4 key: outer ].
		Transaction chargeSteps: SmallInteger maxVal key: outer ] ] ].
	self assert: (Transaction privateKeptKey: outer) = 4
]

{ #category : #fixture }
TransactionStepChargeTest >> keepUnderAKeyOfADiscardedChild [
	[ Transaction atomicNested: [ | inner |
		inner := IdentityObject new.
		Transaction stepLimit: 100000 key: inner during: [
			Transaction privateKeep: 3 key: inner.
			self assert: (Transaction privateKeptKey: inner) = 3 ].
		Error signal: 'discarded' ] ]
		on: Error
		do: [ :e | self assert: e messageText = 'discarded'. e return: nil ]
]

{ #category : #tests }
TransactionStepChargeTest >> testTheOuterLimitsKeyWinsOverAnInnerOnes [
	"Code inside a limit that opens one of its own, with a key of its own, takes nothing from the holder
	of the outer key; the outer key takes the place of an inner one's value, and once the inner limit
	has ended, or was the first, its value stands until then."
	| outer inner |
	outer := IdentityObject new.
	inner := IdentityObject new.
	Transaction atomic: [ Transaction stepLimit: 10000000 key: outer during: [
		Transaction stepLimit: 100000 key: inner during: [
			Transaction privateKeep: 1 key: inner.
			self assert: (Transaction privateKeptKey: inner) = 1.
			Transaction privateKeep: 2 key: outer.
			Transaction privateKeep: 3 key: inner.
			self assert: (Transaction privateKeptKey: inner) isNil.
			self assert: (Transaction privateKeptKey: outer) = 2 ].
		Transaction privateKeep: 4 key: outer.
		self assert: (Transaction privateKeptKey: outer) = 4 ] ]
]

{ #category : #tests }
TransactionStepChargeTest >> testNothingIsKeptWithoutTheKeysLimit [
	"Outside a transaction, without a live limit of the key, past a commit, and past an exception that
	leaves the transaction, nothing is kept; another value and a key anyone can name are refused."
	| key other |
	key := IdentityObject new.
	other := IdentityObject new.
	self assert: (Transaction privateKeep: 1 key: key) isNil.
	self assert: (Transaction privateKeptKey: key) isNil.
	Transaction atomic: [
		Transaction privateKeep: 1 key: key.
		self assert: (Transaction privateKeptKey: key) isNil.
		Transaction stepLimit: 100000 key: key during: [
			Transaction privateKeep: 1 key: other.
			self assert: (Transaction privateKeptKey: other) isNil.
			Transaction privateKeep: 2 key: key ] ].
	self assert: (Transaction privateKeptKey: key) isNil description: 'a commit'.
	[ Transaction atomic: [
		Transaction stepLimit: 100000 key: key during: [
			Transaction privateKeep: 3 key: key.
			Error signal: 'left' ] ] ] on: Error do: [ :e | e return: nil ].
	self assert: (Transaction privateKeptKey: key) isNil description: 'an exception'.
	self should: [ Transaction privateKeep: 'text' key: key ] raise: InvalidArgument.
	self should: [ Transaction privateKeep: (ByteArray new: 2097153) key: key ] raise: InvalidArgument.
	self should: [ Transaction privateKeep: (ByteArray basicNew: 3) key: key ] raise: InvalidArgument.
	self should: [ Transaction privateKeep: 1 key: #anyone ] raise: InvalidArgument.
	self should: [ Transaction privateKeptKey: nil ] raise: InvalidArgument
]

{ #category : #tests }
TransactionStepChargeTest >> testOutsideALimitAPauseJustEvaluates [
	"Outside a transaction, and inside one with no limit carrying the key, uncounted:key:
	evaluates its block and answers its value; the bracket's end with a token naming no pause,
	or nil, does nothing."
	| key |
	key := IdentityObject new.
	self assert: 7 equals: (Transaction uncounted: [ 3 + 4 ] key: key).
	self assert: 7 equals: (Transaction atomic: [ Transaction uncounted: [ 3 + 4 ] key: key ]).
	self assert: (Transaction privatePauseSteps: key) isNil.
	self assert: (Transaction privateResumeSteps: 12345) isNil.
	self assert: (Transaction privateResumeSteps: nil) isNil
]

{ #category : #tests }
TransactionStepChargeTest >> testAKeyedLimitOutsideATransactionSignalsTransactionEffectError [
	"Outside a transaction a keyed limit has no attempt to end, as an unkeyed one: the block
	never runs."
	| ran key |
	ran := SharedStorage size: 1 initial: 0.
	key := IdentityObject new.
	self
		should: [ Transaction stepLimit: 10 key: key during: [ ran at: 1 put: 1 ] ]
		raise: TransactionEffectError.
	self assert: 0 equals: (ran at: 1)
]

{ #category : #tests }
TransactionStepChargeTest >> testKeysAnyoneCanNameAreRefused [
	"A key is a capability: nil, a Boolean, a SmallInteger, a Character, a Symbol, a String, a
	Float, a literal Array and a class are refused with InvalidArgument by each message that takes
	a key, inside a transaction and outside one."
	{ nil. true. 3. $a. #sym. 'text'. 1.5. #(1 2). Object } do: [ :key |
		self
			should: [ Transaction atomic: [ Transaction stepLimit: 10 key: key during: [ 1 ] ] ]
			raise: InvalidArgument.
		self should: [ Transaction uncounted: [ 1 ] key: key ] raise: InvalidArgument.
		self
			should: [ Transaction atomic: [ Transaction uncounted: [ 1 ] key: key ] ]
			raise: InvalidArgument.
		self should: [ Transaction chargeSteps: 1 key: key ] raise: InvalidArgument ]
]

{ #category : #tests }
TransactionStepChargeTest >> testTheOtherArgumentsAreChecked [
	"A limit's count is a positive SmallInteger, a charge's a non-negative one, and the blocks
	take no argument: InvalidArgument otherwise."
	| key |
	key := IdentityObject new.
	#(0 -1 1.5 nil #ten) do: [ :count |
		self
			should: [ Transaction atomic: [ Transaction stepLimit: count key: key during: [ 1 ] ] ]
			raise: InvalidArgument ].
	#(-1 1.5 nil #ten) do: [ :count |
		self should: [ Transaction chargeSteps: count key: key ] raise: InvalidArgument ].
	self assert: (Transaction chargeSteps: 0 key: key) isNil.
	self
		should: [ Transaction atomic: [ Transaction stepLimit: 10 key: key during: [ :x | x ] ] ]
		raise: InvalidArgument.
	self should: [ Transaction uncounted: [ :x | x ] key: key ] raise: InvalidArgument.
	self should: [ Transaction uncounted: 3 key: key ] raise: InvalidArgument
]

{ #category : #tests }
TransactionStepChargeTest >> testFamiliesAreRefusedWhileAPausedLimitIsLive [
	"The refusal of transaction-compatible collections inside a limit stays while the limit is
	paused: their members' steps are counted by no limit."
	| key answer |
	key := IdentityObject new.
	answer := Transaction atomic: [
		Transaction stepLimit: 100000 key: key during: [
			Transaction uncounted: [
				[ #(1 2) parallelCollect: [ :x | x ] ]
					on: TransactionEffectError do: [ :e | e return: #refused ] ] key: key ] ].
	self assert: #refused equals: answer
]

{ #category : #tests }
TransactionStepChargeTest >> testADefaultActionIsCounted [
	"§18.1: nobody takes the Warning, and it stays in the transaction. Its default action runs at the signal, inside the
	pause's frames, and is counted, for the search has ended the pause. What follows the signal is counted as well."
	| key |
	key := IdentityObject new.
	{ [ LoopingWarningFixture new signal. #answered ].
	[ Warning signal: 'counted'. self spin: 2000. #answered ] } do: [ :each |
		self assert: #stepLimit equals: (self outcomeOf: [
			Transaction atomic: [
				Transaction stepLimit: 300 key: key during: [ Transaction uncounted: each key: key ] ] ]) ]
]

{ #category : #tests }
TransactionStepChargeTest >> testAPassEndsAPauseInTheHandlerBlock [
	"§5.5.5: the handler block pauses and passes. The search goes below the pause, so the handler further out is
	counted."
	| key |
	key := IdentityObject new.
	self assert: #stepLimit equals: (self outcomeOf: [
		Transaction atomic: [
			Transaction stepLimit: 600 key: key during: [
				[ [ Warning signal ] on: Warning do: [ :w | Transaction uncounted: [ w pass ] key: key ] ]
					on: Warning
					do: [ :w | self spin: 2000. w resume: #answered ] ] ] ])
]

{ #category : #tests }
TransactionStepChargeTest >> testTheLimitInACleanupThatATransferRuns [
	"A handler leaves with return:, and the cleanup block that this runs meets the limit. The transaction ends, and the
	handler's value is not delivered."
	self assert: #stepLimit equals: (self outcomeOf: [
		Transaction atomic: [
			Transaction stepLimit: 600 during: [
				[ [ Error signal ] ensure: [ self spin: 2000 ] ] on: Error do: [ :e | e return: #answered ] ] ] ])
]

{ #category : #tests }
TransactionStepChargeTest >> testALimitInTheDefaultActionOfWhatHasCrossed [
	"§18.2: the Warning's default action runs outside the transaction that it has left, and there a transaction of its own
	meets its limit, which the action handles. The first transaction is lost all the same and says so: each failure
	has its own reservation and reason."
	self assert: #defaultActionReturned equals: (self outcomeOf: [
		Transaction atomic: [ [ LimitedWarningFixture new signal ] on: Warning do: [ :w | w pass ] ] ])
]
