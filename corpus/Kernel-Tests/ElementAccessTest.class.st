"at: and at:put: of an Array, a LiteralArray, a ByteArray and a ByteBuffer have a primitive, which
answers where the send of basicAt: or basicAt:put: in their body would answer at once (D276). A
program cannot tell: an error comes from the same methods on the stack, and a class that defines
basicAt: for itself is asked."
Class {
	#name : #ElementAccessTest,
	#superclass : #TestCase,
	#category : 'Kernel-Tests'
}

{ #category : #support }
ElementAccessTest class >> rounds [
	"Sends enough for compiled code."
	^ 3000
]

{ #category : #support }
ElementAccessTest >> stackOf: aBlock [
	^ self class stackOf: aBlock
]

{ #category : #support }
ElementAccessTest class >> stackOf: aBlock [
	"The first three activations on the stack where aBlock signals, after those of the error's own classes."
	^ aBlock on: Error do: [ :e | | var context names |
		context := e signalContext.
		[ context printString beginsWith: e class name ] whileTrue: [ context := context sender ].
		names := OrderedCollection new.
		[ names size < 3 ] whileTrue: [
			names add: context printString.
			context := context sender ].
		e return: names asArray ]
]

{ #category : #support }
ElementAccessTest >> installing: aSource during: aBlock [
	| method |
	method := Compiler compile: aSource in: ElementAccessFixture classified: #probes.
	^ [ ElementAccessFixture addSelector: method selector withMethod: method.
		aBlock value ]
		ensure: [ ElementAccessFixture removeSelector: method selector ]
]

{ #category : #tests }
ElementAccessTest >> testTheElementsOfEachClass [
	| array buffer |
	array := Array with: 1 with: 2.
	buffer := ByteBuffer new: 2.
	self class rounds timesRepeat: [
		(array at: 2 put: #(4 5)) = #(4 5) ifFalse: [ self fail ].
		(array at: 2) = #(4 5) ifFalse: [ self fail ].
		(buffer at: 1 put: 255) = 255 ifFalse: [ self fail ].
		(buffer at: 1) = 255 ifFalse: [ self fail ].
		(#(7 8) at: 2) = 8 ifFalse: [ self fail ].
		(#[7 8] at: 1) = 7 ifFalse: [ self fail ] ].
	self assert: 0 equals: (buffer at: 2)
]

{ #category : #tests }
ElementAccessTest >> testAnErrorHasBothMethodsOnItsStack [
	| array |
	array := Array with: 1.
	{ 0. 2. nil. 1.0. 2 raisedTo: 70. SmallInteger maxVal } do: [ :index |
		self assert: #('Array>>basicAt:' 'Array>>at:') asArray equals: ((self stackOf: [ array at: index ]) first: 2).
		self assert: #('Array>>basicAt:put:' 'Array>>at:put:') asArray equals: ((self stackOf: [ array at: index put: 3 ]) first: 2) ].
	self assert: #('Array>>basicAt:' 'Array>>at:' 'Array>>perform:with:') asArray equals: (self stackOf: [ array perform: #at: with: 2 ]).
	self assert: #('LiteralArray>>basicAt:' 'LiteralArray>>at:') asArray equals: ((self stackOf: [ #(1) at: 2 ]) first: 2).
	self assert: #('ByteArray>>basicAt:' 'ByteArray>>at:') asArray equals: ((self stackOf: [ #[1] at: 2 ]) first: 2).
	self assert: #('ByteBuffer>>error:' 'ByteBuffer>>basicAt:put:' 'ByteBuffer>>at:put:') asArray equals: (self stackOf: [ (ByteBuffer new: 1) at: 1 put: 256 ])
]

{ #category : #tests }
ElementAccessTest >> testARefusalComesFromTheAccess [
	"The primitive of basicAt:put: refuses, so the access stands first on the stack."
	self assert: 'Array>>at:put:' equals: (self stackOf: [ (Array with: 1) asReadOnlyCopy at: 1 put: 2 ]) first.
	self should: [ (Array with: 1) asReadOnlyCopy at: 1 put: 2 ] raise: ImmutableError
]

{ #category : #tests }
ElementAccessTest >> testARefusedReadComesFromTheAccess [
	"A child that borrows an Array reaches another one through it, which nobody lent."
	| region holder part own first test |
	test := self class.
	region := OwnedRegion create.
	own := Array with: 5.
	holder := region allocateDuring: [ Array with: own ].
	part := region registerSubregionContaining: { holder }.
	first := TaskScope run: [ :scope |
		(scope
			fork: [ (test stackOf: [ (holder at: 1) at: 1 ]) first ]
			under: (BorrowRequest exclusive: part)) value ].
	self assert: 'Array>>at:' equals: first.
	self assert: 5 equals: (own at: 1)
]

{ #category : #tests }
ElementAccessTest >> testAClassWithAnAccessOfItsOwnIsAsked [
	"At once when it gets one, and no longer when it loses it."
	| array |
	array := ElementAccessFixture with: 1 with: 2.
	3 timesRepeat: [
		self assert: 1 equals: (array at: 1).
		self installing: 'basicAt: index ^ { super basicAt: index }' during: [
			self assert: { 1 } equals: (array at: 1).
			self assert: { 2 } equals: array second.
			self assert: { 1 } equals: (array perform: #at: with: 1) ].
		self assert: 2 equals: array second.
		self installing: 'basicAt: index put: anObject ^ super basicAt: index put: { anObject }' during: [
			array at: 1 put: 5.
			self assert: { 5 } equals: (array at: 1) ].
		array at: 1 put: 1 ]
]

{ #category : #tests }
ElementAccessTest >> testAStoreInATransactionIsUndone [
	| array |
	array := Array with: 1 with: 2.
	self assert: 6 equals: (Transaction atomic: [ array at: 1 put: 4. (array at: 1) + (array at: 2) ]).
	[ Transaction atomic: [ array at: 2 put: 9. Error signal: 'undone' ] ] on: Error do: [ :e | e return: nil ].
	self assert: { 4. 2 } equals: array
]
