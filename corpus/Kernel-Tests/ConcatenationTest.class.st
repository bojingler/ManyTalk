"The concatenation of two value sequences, slice WS-K68 in WS-L1c: String >> , joins two strings
through the builder's primitives in a constant number of interpreter steps (it took about 105 a
character through ValueSequence's ,), ByteArray >> , joins two byte arrays through a ByteBuffer
(16 steps a byte, where it took about 118), and an empty side answers the other. The answer's
class and contents are pinned: a String — also for a Symbol receiver or argument — and a
ByteArray; other sequences still join through ValueSequence."
Class {
	#name : #ConcatenationTest,
	#superclass : #TestCase,
	#category : 'Kernel-Tests'
}

{ #category : #tests }
ConcatenationTest >> testStrings [
	self assert: 'abcdef' equals: 'abc' , 'def'.
	self assert: String equals: ('abc' , 'def') class.
	self assert: 'aé€😀b' equals: 'aé' , '€😀b'.
	self assert: 5 equals: ('aé' , '€😀b') size.
	self assert: 'foobar' equals: #foo , 'bar'.
	self assert: String equals: (#foo , 'bar') class.
	self assert: String equals: ('foo' , #bar) class
]

{ #category : #tests }
ConcatenationTest >> testAnEmptySideAnswersTheOther [
	self assert: 'abc' equals: 'abc' , ''.
	self assert: 'abc' equals: '' , 'abc'.
	self assert: '' equals: '' , ''.
	self assert: String equals: (#abc , '') class.
	self assert: String equals: ('' , #abc) class.
	self assert: #[1 2] equals: #[1 2] , #[].
	self assert: #[1 2] equals: #[] , #[1 2].
	self assert: ByteArray equals: (#[] , #[]) class
]

{ #category : #tests }
ConcatenationTest >> testByteArrays [
	| big |
	self assert: #[1 2 3 255] equals: #[1 2] , #[3 255].
	self assert: ByteArray equals: (#[1 2] , #[3]) class.
	big := (ByteBuffer new: 1000) asByteArray.
	self assert: 1003 equals: (big , #[7 8 9]) size.
	self assert: 9 equals: (big , #[7 8 9]) last.
	self assert: 0 equals: (big , #[7 8 9]) first
]

{ #category : #tests }
ConcatenationTest >> testOtherSequencesJoinAsBefore [
	self assert: 'abc' equals: 'ab' , (Array with: $c).
	self assert: #[1 2 3] equals: #[1 2] , #(3).
	self assert: #(1 2 3) asArray equals: (1 to: 2) , #(3)
]

{ #category : #tests }
ConcatenationTest >> testWhatIsNoSequenceIsNamed [
	| textOf |
	textOf := [ :block | block on: InvalidArgument do: [ :e | e return: e messageText ] ].
	self assert: '#, takes a String, not a SmallInteger: send it printString first' equals: (textOf value: [ 'pen' , 3 ]).
	self assert: '#, takes a String, not nil: send it printString first' equals: (textOf value: [ #pen , nil ]).
	self assert: '#, takes a String, not a Character: send it asString first' equals: (textOf value: [ 'pen' , $s ]).
	self assert: '#, takes a collection, not a SmallInteger' equals: (textOf value: [ #(1 2) , 3 ])
]

{ #category : #tests }
ConcatenationTest >> testASequenceThatForwardsIsJoined [
	| to |
	to := [ :target | ForwardingFixture to: target ].
	self assert: 'pencil' equals: 'pen' , (to value: 'cil').
	self assert: 'pencil' equals: #pen , (to value: #cil).
	self assert: #(1 2 3) asArray equals: (1 to: 2) , (to value: #(3)).
	self assert: 3 equals: (#(1 2) , (to value: (OrderedCollection with: 3))) last
]
