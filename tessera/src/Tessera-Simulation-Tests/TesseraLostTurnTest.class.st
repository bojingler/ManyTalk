"A home's turn that ends in the middle, on a simulated group (TesseraHomeWarden, TesseraHome answerWhatWasLost): the kernel ends the process of an evaluation that asks for more memory than there is. Whoever waited for it hears that its outcome is unknown, whoever waits behind it is served, and nothing is recorded of it."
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
