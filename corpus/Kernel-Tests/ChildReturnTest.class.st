"A ^ in a block that a child's body makes: the block of a do:, the receiver of an on:do:, a
handler, a cleanup, the block of a transaction or of a scope (spec §5.4, §6.8.8, §11.5, §18.4).
The home of such a block is the method that made the child's block, an activation of another
process, so the ^ signals CannotReturn in the child, as a ^ in the body itself does: the child
handles it or fails (but for one that leaves a cleanup of a cancellation, which is not performed:
§8.3). In 0.9.2 and before, the child's body took itself for the home: the ^ ended the child as if
it had answered the value, what followed was skipped without a word, and a transaction committed
what was written before it.

A ^ whose home is a method that the child itself calls returns from that method, and one in a doit,
an actor's turn or its initializer is an ordinary return.

The children write into a SharedStorage of zeros: a cell before the ^ and a cell after it."
Class {
	#name : #ChildReturnTest,
	#superclass : #TestCase,
	#category : 'Kernel-Tests'
}

{ #category : #fixture }
ChildReturnTest class >> firstAbove: aNumber in: anArray [
	"A method with a return from a nested block, for a child to call."
	anArray do: [ :each | each > aNumber ifTrue: [ ^ each ] ].
	^ nil
]

{ #category : #fixture }
ChildReturnTest class >> homeIsMine [
	"Whether a method's activation, and a block made in it, have that activation as their home."
	| mine |
	mine := thisContext.
	^ mine home == mine and: [ (#(1) collect: [ :x | thisContext home == mine ]) first ]
]

{ #category : #support }
ChildReturnTest >> newLog [
	^ SharedStorage size: 3 initial: 0
]

{ #category : #support }
ChildReturnTest >> contentsOf: aLog [
	^ (1 to: 3) asArray collect: [ :i | aLog at: i ]
]

{ #category : #support }
ChildReturnTest >> endOf: aBlock [
	"What aBlock ends with: the class name of its failure — of its first child's, where the failure
	of a structured operation holds its children's — or the value it answers, which a failing
	assertion then shows."
	^ aBlock
		on: Error
		do: [ :e |
			e return: ((e respondsTo: #failures)
				ifTrue: [ e failures first className ]
				ifFalse: [ e class name ]) ]
]

{ #category : #support }
ChildReturnTest >> endOfCancelled: aTask log: aLog [
	"Cancel aTask once it has written cell 1: whether it completed, was cancelled, failed, and the
	log."
	| outcome |
	[ (aLog at: 1) = 0 ] whileTrue: [ Processor yield ].
	aTask cancel.
	outcome := aTask observation awaitOutcome.
	^ { outcome isCompleted. outcome isCancelled. outcome isFailed. self contentsOf: aLog }
]

{ #category : #support }
ChildReturnTest >> ledgerAfter: aBlock [
	"What aBlock adds to the live endpoint records and to the managed discards (RuntimeDiagnostics
	ledgerCounts, elements 3 and 8)."
	| before after |
	before := RuntimeDiagnostics ledgerCounts.
	aBlock value.
	after := RuntimeDiagnostics ledgerCounts.
	^ { (after at: 3) - (before at: 3). (after at: 8) - (before at: 8) }
]

{ #category : #tests }
ChildReturnTest >> testEveryKindOfChildFails [
	"Each writes cell 1, returns from the block of a do: and would write cell 2."
	{
		[ :log | [ log at: 1 put: 1. #(1 2) do: [ :x | ^ 5 ]. log at: 2 put: 1. 6 ] future value ].
		[ :log | (Task execute: [ log at: 1 put: 1. #(1 2) do: [ :x | ^ 5 ]. log at: 2 put: 1. 6 ]) value ].
		[ :log | TaskScope run: [ :scope | (scope fork: [ log at: 1 put: 1. #(1 2) do: [ :x | ^ 5 ]. log at: 2 put: 1. 6 ]) value ] ].
		[ :log | TaskScope run: [ :scope | (scope forkAll: { [ log at: 1 put: 1. #(1 2) do: [ :x | ^ 5 ]. log at: 2 put: 1. 6 ] }) first value ] ].
		[ :log | #(1 2 3) parallelDo: [ :m | log at: 1 put: 1. #(1 2) do: [ :x | ^ 5 ]. log at: 2 put: 1 ] ].
		[ :log | (1 to: 3) parallelCollect: [ :m | log at: 1 put: 1. #(1 2) do: [ :x | ^ 5 ]. log at: 2 put: 1. 6 ] ].
		[ :log | #(1 2) parallelReduceFixed: [ :a :b | log at: 1 put: 1. #(1 2) do: [ :x | ^ 5 ]. log at: 2 put: 1. a + b ] initial: 0 ].
		[ :log | #(1 2) parallelReduce: [ :a :b | log at: 1 put: 1. #(1 2) do: [ :x | ^ 5 ]. log at: 2 put: 1. a + b ] initial: 0 ] }
		do: [ :operation |
			| log |
			log := self newLog.
			self assert: #CannotReturn equals: (self endOf: [ operation value: log ]).
			self assert: #(1 0 0) asArray equals: (self contentsOf: log) ]
]

{ #category : #tests }
ChildReturnTest >> testEveryPlaceOfTheBlockFails [
	"The receiver of an on:do:, a handler, the receiver of an ensure:, whose cleanup runs, a
	cleanup, a block two deep, one that captures a binding of the child's maker, valueWithArguments:,
	and the block of a scope the child runs, whose failure is a structured one."
	| log bound |
	log := self newLog.
	bound := 7.
	self assert: #CannotReturn equals: (self endOf: [ [ [ ^ 5 ] on: ZeroDivide do: [ :e | 0 ] ] future value ]).
	self assert: #CannotReturn equals: (self endOf: [ [ [ Error signal ] on: Error do: [ :e | ^ 5 ]. 6 ] future value ]).
	self assert: #CannotReturn equals: (self endOf: [ [ [ ^ 5 ] ensure: [ log at: 1 put: 1 ]. 6 ] future value ]).
	self assert: 1 equals: (log at: 1).
	self assert: #CannotReturn equals: (self endOf: [ [ [ 1 ] ensure: [ ^ 5 ]. 6 ] future value ]).
	self assert: #CannotReturn equals: (self endOf: [ [ #(1 2) do: [ :x | #(3 4) do: [ :y | ^ y ] ]. 6 ] future value ]).
	self assert: #CannotReturn equals: (self endOf: [ [ #(1 2) do: [ :x | ^ bound ]. 6 ] future value ]).
	self assert: #CannotReturn equals: (self endOf: [ [ [ :x | ^ x ] valueWithArguments: #(5). 6 ] future value ]).
	self assert: [ TaskScope run: [ :scope | ^ 5 ]. 6 ] future awaitOutcome isFailed
]

{ #category : #tests }
ChildReturnTest >> testTheChildHandlesIt [
	"The child's own handler takes the CannotReturn, and the child goes on: where the ^ is in the
	receiver of the on:do:, and where it lies deeper; in a transaction's member as well."
	| log |
	log := self newLog.
	self assert: #refused equals: [ [ ^ 5 ] on: CannotReturn do: [ :e | e return: #refused ] ] future value.
	self assert: 6 equals: [ [ #(1 2) do: [ :x | ^ 5 ] ] on: CannotReturn do: [ :e | e return: nil ]. 6 ] future value.
	self assert: #(6 6) asArray equals: ((1 to: 2) parallelCollect: [ :m | [ #(1 2) do: [ :x | ^ 5 ] ] on: CannotReturn do: [ :e | e return: nil ]. 6 ]) asArray.
	Transaction atomic: [ #(1 2) parallelDo: [ :m |
			[ #(1 2) do: [ :x | ^ 5 ] ] on: CannotReturn do: [ :e | e return: nil ].
			log at: m put: 1 ] ].
	self assert: #(1 1 0) asArray equals: (self contentsOf: log)
]

{ #category : #tests }
ChildReturnTest >> testAFamilyCommitsNothing [
	"§18.4: a parallel operation inside a transaction whose callbacks write, return and would write
	again: the transaction fails, and nothing of it is stored."
	{
		[ :log | (1 to: 2) parallelCollect: [ :m | log at: m put: 1. #(1 2) do: [ :x | ^ 5 ]. log at: m put: 2 ] ].
		[ :log | #(1 2) parallelDo: [ :m | log at: m put: 1. #(1 2) do: [ :x | ^ 5 ]. log at: m put: 2 ] ].
		[ :log | #(1 2) parallelReduceFixed: [ :a :b | log at: 1 put: 1. #(1 2) do: [ :x | ^ 5 ]. a + b ] initial: 0 ].
		[ :log | #(1 2) parallelReduce: [ :a :b | log at: 1 put: 1. #(1 2) do: [ :x | ^ 5 ]. a + b ] initial: 0 ] }
		do: [ :operation |
			| log |
			log := self newLog.
			self should: [ Transaction atomic: [ log at: 3 put: 1. operation value: log ] ] raise: TransactionFailure.
			self assert: #(0 0 0) asArray equals: (self contentsOf: log) ]
]

{ #category : #tests }
ChildReturnTest >> testATransactionOfAChildAborts [
	"§18.4: the ^ out of a transaction in the child's body is an invalid return: it signals
	CannotReturn and forces no commit, in a nested transaction neither. One in an afterCommit: block
	comes after the commit, which stays."
	| log |
	log := self newLog.
	self assert: #CannotReturn equals: (self endOf: [ [ Transaction atomic: [ log at: 1 put: 1. #(1 2) do: [ :x | ^ 5 ]. 6 ] ] future value ]).
	self assert: #CannotReturn equals: (self endOf: [ [ Transaction atomic: [ log at: 1 put: 1. ^ 5 ] ] future value ]).
	self assert: #CannotReturn equals: (self endOf: [ [ Transaction atomic: [
				log at: 1 put: 1.
				Transaction atomicNested: [ log at: 2 put: 1. #(1 2) do: [ :x | ^ 5 ] ].
				6 ] ] future value ]).
	self assert: #(0 0 0) asArray equals: (self contentsOf: log).
	self assert: #CannotReturn equals: (self endOf: [ [ Transaction atomic: [
				log at: 1 put: 1.
				Transaction afterCommit: [ ^ 5 ] ].
			6 ] future value ]).
	self assert: #(1 0 0) asArray equals: (self contentsOf: log)
]

{ #category : #tests }
ChildReturnTest >> testACleanupAfterACancellation [
	"§8.3, §18.4: a ^ that leaves a cleanup of a cancellation is not performed, wherever its home
	lies, and signals no CannotReturn: that cleanup ends there, the one around it runs, and the child
	ends cancelled. So it is for a ^ in a block of the cleanup and for one in the cleanup itself. A
	ZeroDivide at the same place escapes the cleanup, and the child fails (§8.5)."
	self assert: { false. true. false. #(1 1 1) asArray } equals: (self endOfCleanup: #nestedReturn).
	self assert: { false. true. false. #(1 1 1) asArray } equals: (self endOfCleanup: #return).
	self assert: { false. false. true. #(1 1 1) asArray } equals: (self endOfCleanup: #division).
	self assert: { false. true. false. #(1 1 2) asArray } equals: (self endOfCleanup: #completion)
]

{ #category : #support }
ChildReturnTest >> endOfCleanup: aSymbol [
	"The end of a child that is cancelled inside two cleanups. The inner one writes cell 2 and leaves
	as aSymbol says; cell 3 is 1 when the outer one alone wrote it, 2 when the inner one went on."
	| log |
	log := self newLog.
	^ self
		endOfCancelled: (Task execute: [
				[ [ log at: 1 put: 1. [ true ] whileTrue: [ Processor yield ] ] ensure: [
						log at: 2 put: 1.
						aSymbol == #nestedReturn ifTrue: [ #(1 2) do: [ :x | ^ 5 ] ].
						aSymbol == #return ifTrue: [ ^ 5 ].
						aSymbol == #division ifTrue: [ 1 / 0 ].
						log at: 3 put: 1 ] ] ensure: [ log at: 3 put: (log at: 3) + 1 ].
				6 ])
		log: log
]

{ #category : #tests }
ChildReturnTest >> testACleanupOfAnAbandonedTransaction [
	"§18.4: the same in a cleanup that runs while a failure leaves a transaction of the child: the
	pending failure stays, no CannotReturn takes its place, that cleanup ends at the ^, the one around
	it runs once, and nothing is stored. The checkpoints' trace is what no rollback takes back."
	| log passed before |
	log := self newLog.
	passed := [ #(#childReturnBegun #childReturnSkipped #childReturnOuter) collect: [ :name |
			RuntimeDiagnostics checkpointTrace count: [ :each | each == name ] ] ].
	before := passed value.
	self assert: #ZeroDivide equals: (self endOf: [ [
				Transaction atomic: [
					[ [ log at: 1 put: 1. 1 / 0 ]
						ensure: [
							Checkpoint reach: #childReturnBegun.
							#(1 2) do: [ :x | ^ 5 ].
							Checkpoint reach: #childReturnSkipped ] ]
						ensure: [ Checkpoint reach: #childReturnOuter ] ] ] future value ]).
	self assert: #(0 0 0) asArray equals: (self contentsOf: log).
	self assert: #(1 0 1) asArray equals: ((1 to: 3) asArray collect: [ :i | (passed value at: i) - (before at: i) ])
]

{ #category : #tests }
ChildReturnTest >> testATransferringChildFails [
	"§4.18, §4.19.3: the TransferResult that a ^ names is no result of the producer, nor is the one
	after it: the receiver fails with the producer's CannotReturn, which its claim signals, and no
	unit is claimed. The endpoint and the unit are settled as after a ZeroDivide at the same place."
	| var ends |
	ends := {
		[ :receiver | Task execute: [ #(1 2) do: [ :x | ^ TransferResult build: [ Array new: 3 ] ]. TransferResult build: [ Array new: 4 ] ] transferTo: receiver ].
		[ :receiver | [ #(1 2) do: [ :x | ^ TransferResult build: [ Array new: 3 ] ]. TransferResult build: [ Array new: 4 ] ] futureTransferTo: receiver ].
		[ :receiver | [ #(1 2) do: [ :x | TransferResult build: [ Array new: 3 ]. 1 / 0 ]. TransferResult build: [ Array new: 4 ] ] futureTransferTo: receiver ] }
		collect: [ :start |
			| receiver |
			receiver := TransferReceiver new.
			self ledgerAfter: [
				start value: receiver.
				[ receiver isPending ] whileTrue: [ Processor yield ].
				self assert: receiver isFailed ] ].
	self assert: (ends at: 3) equals: (ends at: 1).
	self assert: (ends at: 3) equals: (ends at: 2).
	ends := {
		[ :receiver | [ #(1 2) do: [ :x | ^ TransferResult build: [ Array new: 3 ] ]. TransferResult build: [ Array new: 4 ] ] futureTransferTo: receiver ].
		[ :receiver | [ 1 / 0. TransferResult build: [ Array new: 4 ] ] futureTransferTo: receiver ] }
		collect: [ :start |
			| receiver |
			receiver := TransferReceiver new.
			start value: receiver.
			self endOf: [ receiver claim ] ].
	self assert: #(#CannotReturn #ZeroDivide) asArray equals: ends asArray
]

{ #category : #tests }
ChildReturnTest >> testATransferCollectionFails [
	"§11.9.4: position 2 of three returns a unit from a nested block, the others' units being in
	escrow. The collection fails at that position, no unit reaches the invoker, the two are
	discarded, and no endpoint record is left."
	| var failure change |
	change := self ledgerAfter: [
		failure := [ (1 to: 3) parallelCollectTransfer: [ :i |
					i = 2 ifTrue: [
						[ (RuntimeDiagnostics ledgerCounts at: 6) < 2 ] whileTrue: [ Processor yield ].
						#(1 2) do: [ :x | ^ TransferResult build: [ Array new: 3 ] ] ].
					TransferResult build: [ Array new: 4 ] ] ]
				on: CollectionFailure
				do: [ :f | f return: f ] ].
	self assert: #(2) asArray equals: failure positions.
	self assert: #CannotReturn equals: failure failures first className.
	self assert: #(0 2) asArray equals: change
]

{ #category : #tests }
ChildReturnTest >> testAReturnFromAMethodTheChildCallsIsValid [
	"The home is an activation of the child itself: a method of the class, the collections' own
	enumerations with a return, and a doit the child evaluates. A doit's own nested ^ answers it,
	in a transaction too, which commits (§18.4)."
	self assert: 3 equals: [ ChildReturnTest firstAbove: 2 in: #(1 2 3 4) ] future value.
	self assert: 4 equals: [ #(3 4 5) detect: [ :x | x = 4 ] ifNone: [ 0 ] ] future value.
	self assert: #(3 4) asArray equals: (#(2 3) parallelCollect: [ :m | ChildReturnTest firstAbove: m in: #(1 2 3 4) ]) asArray.
	self assert: 1 equals: [ Compiler evaluate: '#(1 2) do: [ :x | ^ x ]. 6' ] future value.
	self assert: 1 equals: (Compiler evaluate: '#(1 2) do: [ :x | ^ x ]. 6').
	self assert: 5 equals: (Compiler evaluate: 'Transaction atomic: [ #(1 2) do: [ :x | ^ 5 ]. 6 ]')
]

{ #category : #tests }
ChildReturnTest >> testAnActorsTurnReturnsFromItsMethod [
	"The control: a turn, the initializer's included, runs a method, the home of its blocks. The
	child that a turn starts has none, and its CannotReturn is the request's failure."
	| reference |
	reference := (Actor spawn: ChildReturnActor) reference.
	#(#returnFromDo #returnFromHandler #returnFromCleanup) do: [ :selector |
		self assert: 5 equals: (reference request: selector) value ].
	self assert: (reference request: #returnFromAChild) awaitOutcome isFailed
]

{ #category : #tests }
ChildReturnTest >> testTheHomeOfAChildsBody [
	"Context >> home is a HomeDescriptor for the body of a child or of a safe callable's invocation and for the
	blocks made in it, all of them block activations. A method that the child calls is its own."
	self assert: [ (thisContext home isKindOf: HomeDescriptor) and: [ thisContext isBlockContext ] ] future value.
	self assert: [ (#(1) collect: [ :x | (thisContext home isKindOf: HomeDescriptor) and: [ thisContext isBlockContext ] ]) first ] future value.
	self assert: (#(1) parallelCollect: [ :x | (thisContext home isKindOf: HomeDescriptor) ]) first.
	self assert: ([ (thisContext home isKindOf: HomeDescriptor) and: [ thisContext isBlockContext ] ] asSafeCallable) value.
	self assert: [ ChildReturnTest homeIsMine ] future value.
	self assert: ChildReturnTest homeIsMine
]

{ #category : #tests }
ChildReturnTest >> testABlockThatOutlivesItsChild [
	"§6.8.1, §4.21.5: a block that a structured child made and left in the storage it answers stays
	bound to that child. The invoker evaluates it after the child has ended, and its ^ signals
	CannotReturn there; so it did in 0.9.2."
	| blocks |
	blocks := {
		(TaskScope run: [ :scope | (scope fork: [ Array with: [ :x | x > 1 ifTrue: [ ^ x ]. 0 ] ]) value ]) first.
		((1 to: 1) parallelCollect: [ :m | Array with: [ :x | x > 1 ifTrue: [ ^ x ]. 0 ] ]) first first.
		(Transaction atomic: [ (1 to: 1) parallelCollect: [ :m | Array with: [ :x | x > 1 ifTrue: [ ^ x ]. 0 ] ] ]) first first }.
	blocks do: [ :block | self should: [ block value: 2 ] raise: CannotReturn ]
]
