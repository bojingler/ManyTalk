"A home's turn that ends in the middle, on a simulated group (TesseraHomeWarden, TesseraHome answerWhatWasLost): the kernel ends the process of an evaluation that asks for more memory than there is, where the bound on what a turn allocates lies above that. Whoever waited for it hears that its outcome is unknown, whoever waits behind it is served, and nothing is recorded of it. At the bound itself the home ends the turn, and says so."
Class {
	#name : #TesseraLostTurnTest,
	#superclass : #TesseraGroupCase,
	#category : 'Tessera-Simulation-Tests'
}

{ #category : #running }
TesseraLostTurnTest >> isOutsideTheFormat [
	"A block is no operation of the history format."
	^ true
]

{ #category : #running }
TesseraLostTurnTest >> configure: aConfiguration [
	"A bound above what any heap has, where the heap is to run out."
	^ self selector == #testATurnThatRunsOutOfMemoryHoldsNobodyUp
		ifTrue: [ aConfiguration withPrivateHeap: (1 bitShift: 42) ]
		ifFalse: [ aConfiguration ]
]

{ #category : #helpers }
TesseraLostTurnTest >> greedy: anInteger [
	"alice's request whose block asks for a tebibyte, as attempt anInteger under one key."
	^ Tessera attemptOn: target requestId: (alice requestId: 'greedy') provided: #() do: [ (ByteArray new: 1099511627776) size ] attempt: anInteger
]

{ #category : #tests }
TesseraLostTurnTest >> testATurnThatRunsOutOfMemoryHoldsNobodyUp [
	"Four deliveries at one time: the greedy request twice, which one evaluation serves, and two of bob's behind it. All are answered without any further delivery."
	| node greedy again first second |
	node := self leader.
	greedy := self deliver: (self greedy: 1) operation: #submit: at: node after: 10.
	again := self deliver: (self greedy: 2) operation: #submit: at: node after: 10.
	first := self deliver: (self attempt: #replenish: with: #(2) token: 'b1' session: bob attempt: 1) operation: #submit: at: node after: 10.
	second := self deliver: (self attempt: #replenish: with: #(3) token: 'b2' session: bob attempt: 1) operation: #submit: at: node after: 10.
	self runFor: 3000.
	self assert: (self responseOn: greedy) kind equals: #outcomeUnknown.
	self assert: (self responseOn: again) kind equals: #outcomeUnknown.
	self assert: (self responseOn: first) result equals: 2.
	self assert: (self responseOn: second) result equals: 5.
	self assert: (self lookUp: (self greedy: 3) at: node) kind equals: #unrecorded.
	self assert: (self queryAt: node selector: #count with: #()) result equals: 5.
	self assert: self digests asSet size equals: 1
]

{ #category : #tests }
TesseraLostTurnTest >> testATurnPastTheHeapBoundHoldsNobodyUp [
	"The same four deliveries, under the bound of the profile: both of the greedy request hear which bound it passed, and so does a third that comes later."
	| node greedy again first second |
	node := self leader.
	greedy := self deliver: (self greedy: 1) operation: #submit: at: node after: 10.
	again := self deliver: (self greedy: 2) operation: #submit: at: node after: 10.
	first := self deliver: (self attempt: #replenish: with: #(2) token: 'b1' session: bob attempt: 1) operation: #submit: at: node after: 10.
	second := self deliver: (self attempt: #replenish: with: #(3) token: 'b2' session: bob attempt: 1) operation: #submit: at: node after: 10.
	self runFor: 3000.
	self assert: (self responseOn: greedy) text equals: #'LimitExceeded(privateAllocation)'.
	self assert: (self responseOn: again) text equals: #'LimitExceeded(privateAllocation)'.
	self assert: (self responseOn: first) result equals: 2.
	self assert: (self responseOn: second) result equals: 5.
	self assert: (self lookUp: (self greedy: 3) at: node) kind equals: #unrecorded.
	self assert: (self queryAt: node selector: #count with: #()) result equals: 5.
	self assert: self digests asSet size equals: 1
]
