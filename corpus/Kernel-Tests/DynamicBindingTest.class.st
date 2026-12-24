"value:during: of a DynamicBinding restores the previous binding on every exit (spec §5.2, §6.3): the
block's end, an exception and a cancellation, and where the block never runs, since what stands in
its place is none or a cancellation arrives between the binding and the block."
Class {
	#name : #DynamicBindingTest,
	#superclass : #TestCase,
	#category : 'Kernel-Tests'
}

{ #category : #tests }
DynamicBindingTest >> testWhatIsNoBlockLeavesNothingBound [
	"What is no block in the place of the block is refused, also if it understands value, and the
	variable is unbound after it, as before. The binding stayed until the process ended."
	| binding |
	binding := DynamicBinding default: #unbound.
	SelectedRegionTest noBlocks do: [ :noBlock |
		self assert: #ensure: equals: (SelectedRegionTest refusalOf: [ binding value: 7 during: noBlock ]).
		self deny: binding isBound.
		self assert: #unbound equals: binding value ]
]

{ #category : #tests }
DynamicBindingTest >> testABindingWithinABindingGivesTheOuterOneBack [
	"The outer value is bound again after the inner block, after an error in it, and after nil in
	its place."
	| binding log |
	binding := DynamicBinding default: #unbound.
	log := Array new: 5.
	binding value: #outer during: [
		binding value: #inner during: [ log at: 1 put: binding value ].
		log at: 2 put: binding value.
		[ binding value: #inner during: [ Error signal ] ]
			on: Error
			do: [ :e | log at: 3 put: binding value. e return: nil ].
		log at: 4 put: binding value.
		[ binding value: #inner during: nil ] on: MessageNotUnderstood do: [ :e | e return: nil ].
		log at: 5 put: binding value ].
	self assert: #(#inner #outer #inner #outer #outer) asArray equals: log.
	self deny: binding isBound
]

{ #category : #tests }
DynamicBindingTest >> testACancellationBetweenTheBindingAndTheBlockRestoresTheOuterOne [
	"A cancellation accepted when the inner value is bound and its block has not begun runs the
	cleanup further out with the outer value. BindingCancelledFixture is a DynamicBinding whose task
	asks for its own cancellation at that place. The task is spawned in a cleanup, so that a
	cancellation of the test does not leave it waiting (§8.4)."
	| log var task |
	log := SharedStorage size: 3 initial: nil.
	task := nil.
	[ [] ensure: [
		task := Task execute: [ | binding |
			CleanupCancellationTest startIn: log.
			binding := BindingCancelledFixture default: #unbound.
			binding value: #outer during: [
				binding cancelNextWith: (log at: 1).
				[ binding value: #inner during: [ log at: 2 put: #evaluated ] ]
					ensure: [ log at: 3 put: binding value ] ] ] ].
	log at: 1 put: task cancellation.
	self assert: task awaitOutcome isCancelled ] ensure: [ task ifNotNil: [ task cancel ] ].
	self assert: (log at: 2) isNil.
	self assert: #outer equals: (log at: 3)
]
