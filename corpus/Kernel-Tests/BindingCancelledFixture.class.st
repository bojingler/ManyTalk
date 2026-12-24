"Fixture of DynamicBindingTest: a DynamicBinding whose process asks for its own cancellation, once,
as soon as the binding is made and before the block begins. A cancellation from outside is accepted
there now and then, when the block is sent ensure:, a scheduling safe point (§8.2); this one always
is: the fixture yields until then."
Class {
	#name : #BindingCancelledFixture,
	#superclass : #DynamicBinding,
	#instVars : [ 'cancellation' ],
	#category : 'Kernel-Tests'
}

{ #category : #accessing }
BindingCancelledFixture >> cancelNextWith: aCancellation [
	"Request aCancellation at the next binding, and at none after it, the restored one included."
	cancellation := aCancellation
]

{ #category : #private }
BindingCancelledFixture >> privateBind: anObject [
	| request |
	super privateBind: anObject.
	cancellation isNil ifTrue: [ ^ self ].
	request := cancellation.
	cancellation := nil.
	request cancel.
	[ true ] whileTrue: [ Processor yield ]
]
