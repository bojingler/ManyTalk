"The exhaustion row of a transfer that leaves a transaction (F-34.3-689; spec §18.5, 'Failure during an
abortive transfer'; ADR-040 F.3 and question 4). §18.5 lets an implementation secure at the point of call
what the reconstruction needs, and reports a shortage there. ManyTalk builds the operands themselves at
the point of call, so a reconstruction that fails after the rollback is a path it does not have. The two
tests show both halves: a shortage at any allocation of the extraction is signalled at the send, with
nothing unwound (#transferExtract); and the transfer makes no allocation between its first rollback and
the start of what it leads to, where a shortage could stop it (#transferPerform). A third shows that the
second would notice one.

Each runs under RuntimeFaultInjection failAt:class:operation:nth:during: and skips without the cargo
feature fault-injection."
Class {
	#name : #ConformanceTransferExhaustionTest,
	#superclass : #TestCase,
	#category : 'Conformance-Exhaustion'
}

{ #category : #injecting }
ConformanceTransferExhaustionTest >> failAt: pointSymbol operation: operationSymbol nth: anInteger during: aBlock [
	"Whether the injection fired; skip the test where the image has no fault hook."
	| fired |
	fired := RuntimeFaultInjection failAt: pointSymbol class: #application operation: operationSymbol nth: anInteger during: aBlock.
	fired == #notAvailable ifTrue: [ self skip: 'needs feature fault-injection' ].
	^ fired
]

{ #category : #fixtures }
ConformanceTransferExhaustionTest >> run: aBlock in: aSymbol [
	"Evaluate aBlock in a transaction, or in a closed child of one, which the transfer leaves too."
	^ aSymbol == #child
		ifTrue: [ Transaction atomic: [ Transaction atomicNested: aBlock ] ]
		ifFalse: [ Transaction atomic: aBlock ]
]

{ #category : #fixtures }
ConformanceTransferExhaustionTest >> leave: aCell in: aSymbol noting: aLog [
	"A handler enters a transaction, writes aCell and leaves with a replacement block that holds a value
	and another block. aLog has 1 when the handler's block goes on after the send, and in 2 what the
	ensure: block below the send saw of it."
	^ [ Error signal: 'outside' ] on: Error do: [ :e |
		self
			run: [ | text inner |
				aCell at: 1 put: #tentative.
				text := 'made ' , 'inside'.
				inner := [ text ].
				[ [ e retryUsing: [ inner value -> aCell ] ]
						on: ResourceExhausted
						do: [ :shortage | aLog at: 1 put: 1. shortage return: #shortage ] ]
					ensure: [ aLog at: 2 put: (aLog at: 1) ] ]
			in: aSymbol ]
]

{ #category : #tests }
ConformanceTransferExhaustionTest >> testEveryShortageOfAnExtractionIsReportedAtTheSend [
	<conforms: 'F-34.3-689'>
	"The n-th allocation of the extraction fails, for every n: ResourceExhausted reaches a handler inside
	the transaction, which goes on and commits. The first n beyond the last allocation fails nothing."
	#(#transaction #child) do: [ :way | | var fired var nth |
		fired := true.
		nth := 0.
		[ fired ] whileTrue: [ | cell log var answer |
			nth := nth + 1.
			cell := SharedStorage size: 1 initial: #entry.
			log := Array new: 2 withAll: 0.
			answer := nil.
			fired := self
				failAt: #beforeCompoundAcceptance
				operation: #transferExtract
				nth: nth
				during: [ answer := self leave: cell in: way noting: log ].
			fired
				ifTrue: [
					self assert: #shortage equals: answer.
					self assert: #tentative equals: (cell at: 1).
					self assert: { 1. 1 } equals: log ]
				ifFalse: [
					self assert: 'made inside' equals: answer key.
					self assert: #entry equals: (cell at: 1).
					self assert: { 0. 0 } equals: log ] ].
		"The value, the two blocks and the context of the transaction's block, at least."
		self assert: nth > 4 ]
]

{ #category : #tests }
ConformanceTransferExhaustionTest >> testATransferAllocatesNothingAfterItsFirstRollback [
	<conforms: 'F-34.3-689'>
	"The first allocation between the first rollback and the start of the replacement block would fail,
	and with it every one: none is made, and the transfer completes."
	#(#transaction #child) do: [ :way | | cell log var answer fired |
		cell := SharedStorage size: 1 initial: #entry.
		log := Array new: 2 withAll: 0.
		answer := nil.
		fired := self
			failAt: #duringFailureEncoding
			operation: #transferPerform
			nth: 1
			during: [ answer := self leave: cell in: way noting: log ].
		self deny: fired.
		self assert: 'made inside' equals: answer key.
		self assert: #entry equals: (cell at: 1).
		self assert: { 0. 0 } equals: log ]
]

{ #category : #tests }
ConformanceTransferExhaustionTest >> testAnAllocationOfACleanupAfterTheRollbackWouldFail [
	"What testATransferAllocatesNothingAfterItsFirstRollback watches is watched: an ensure: block that the
	handler made around the transaction runs after the rollback. Its allocation fails there, and that
	failure takes the transfer's place."
	| var answer fired |
	answer := nil.
	fired := self
		failAt: #duringFailureEncoding
		operation: #transferPerform
		nth: 1
		during: [
			answer := [ [ Error signal: 'outside' ] on: Error do: [ :e |
					[ Transaction atomic: [ e retryUsing: [ #replaced ] ] ] ensure: [ Array new: 3 ] ] ]
				on: ResourceExhausted
				do: [ :shortage | shortage return: #shortage ] ].
	self assert: fired.
	self assert: #shortage equals: answer
]
