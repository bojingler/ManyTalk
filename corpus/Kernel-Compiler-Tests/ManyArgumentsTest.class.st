"Messages of thousands of arguments, and methods of thousands of temporaries. How many there are is the
source's choice, up to 65535. In compiled code a send that is linked to its method takes the number off in
an instruction, and the one of arm64 holds 12 bits: at 4097 arguments the compiler of that code gave up, and
the whole program with it. The methods are installed while a test runs, and each is sent three times from
one place: the second send is linked."
Class {
	#name : #ManyArgumentsTest,
	#superclass : #TestCase,
	#category : 'Kernel-Compiler-Tests'
}

{ #category : #support }
ManyArgumentsTest >> installing: sources during: aBlock [
	| methods |
	methods := sources collect: [ :each | Compiler primCompile: each in: SystemChangeFixture classified: #probes ].
	^ [ methods do: [ :each | SystemChangeFixture addSelector: each selector withMethod: each ].
		aBlock value: SystemChangeFixture new ]
		ensure: [ methods do: [ :each |
			(SystemChangeFixture includesSelector: each selector) ifTrue: [ SystemChangeFixture removeSelector: each selector ] ] ]
]

{ #category : #support }
ManyArgumentsTest >> join: anInteger with: aBlock [
	"What aBlock answers for each number up to anInteger, one after another."
	| stream |
	stream := WriteStream on: String new.
	1 to: anInteger do: [ :i | stream nextPutAll: (aBlock value: i printString) ].
	^ stream contents
]

{ #category : #tests }
ManyArgumentsTest >> testMessagesOfThousandsOfArguments [
	"Beside the arguments the method has two temporaries, which the send fills with nil."
	#(4095 4096 4097 5000) do: [ :n |
		self
			installing: {
				(self join: n with: [ :i | 'k: a' , i , ' ' ]) , '| var x var y | x isNil & y isNil ifFalse: [ ^ nil ]. x := a1. y := a' , n printString , '. ^ { x. a2. a4000. y }'.
				'ask ^ (1 to: 3) collect: [ :i | self ' , (self join: n with: [ :i | 'k: ' , i , ' ' ]) , ']'.
				'askHere | var last | 1 to: 3 do: [ :i | last := self ' , (self join: n with: [ :i | 'k: ' , i , ' ' ]) , ']. ^ last' }
			during: [ :object | | expected |
				expected := { 1. 2. 4000. n }.
				self assert: object askHere equals: expected.
				self assert: object ask asArray equals: { expected. expected. expected }.
				self assert: (Transaction atomic: [ object askHere ]) equals: expected ] ]
]

{ #category : #tests }
ManyArgumentsTest >> testMethodsOfThousandsOfTemporaries [
	#(4095 4096 4097 5000) do: [ :n |
		self
			installing: {
				'many: a | ' , (self join: n with: [ :i | 'var t' , i , ' ' ]) , '| t1 := a. t' , n printString , ' := a + 1. ^ { t1. t2. t4000. t' , n printString , ' }'.
				'askHere | var last | 1 to: 3 do: [ :i | last := self many: i ]. ^ last' }
			during: [ :object |
				self assert: object askHere equals: { 3. nil. nil. 4 }.
				self assert: (Transaction atomic: [ object askHere ]) equals: { 3. nil. nil. 4 } ] ]
]
