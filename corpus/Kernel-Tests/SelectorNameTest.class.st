"Selectors that begin with any letter, or with _ (ADR-021's amendment on it): the number of their
arguments, which String >> numArgs answers in the image and mt_bytecode::selector_arity in the runtime,
and what asks for it — the installation, sends and sends to super, perform:, a request to an actor. The
methods are compiled in the image and installed while a test runs; the sends to them stand in this
class's own source, which mt_compiler has compiled. A restart's name is a Symbol like any other."
Class {
	#name : #SelectorNameTest,
	#superclass : #TestCase,
	#category : 'Kernel-Tests'
}

{ #category : #support }
SelectorNameTest >> installing: sources in: aBehavior during: aBlock [
	"Install the methods that sources spell in aBehavior while aBlock runs."
	| methods |
	methods := sources collect: [ :each | Compiler compile: each in: aBehavior classified: #probes ].
	^ [ methods do: [ :each | aBehavior addSelector: each selector withMethod: each ].
		aBlock value ]
		ensure: [ methods do: [ :each |
			(aBehavior includesSelector: each selector) ifTrue: [ aBehavior removeSelector: each selector ] ] ]
]

{ #category : #tests }
SelectorNameTest >> testCountsTheArgumentsOfASelector [
	"A letter or _ first: the colons. Anything else first: one. ± · × ÷ are operators."
	{
		#änder -> 0. #ändere: -> 1. #ändere:zu: -> 2. #größe -> 0. #Übersetze:nach: -> 2.
		#数える -> 0. #数える:から: -> 2.
		#_x -> 0. #_x: -> 1. #at:put: -> 2. #size -> 0.
		#+ -> 1. #-> -> 1. #× -> 1. #÷ -> 1. #'±' -> 1. #'·' -> 1.
		#'a b' -> 0. #'1x' -> 1. #'' -> -1 }
			do: [ :each | self assert: each value equals: each key numArgs ]
]

{ #category : #tests }
SelectorNameTest >> testAMethodIsInstalledSentAndPerformed [
	| object |
	object := SystemChangeFixture new.
	self
		installing: #('änder ^ #ohne' 'ändere: x ^ { #mit. x }' 'ändere: x zu: y ^ { x. y }' '数える ^ 3' '数える: x ^ x + 1' '_x ^ 5' '× x ^ { #mal. x }')
		in: SystemChangeFixture
		during: [
			self assert: #ohne equals: object änder.
			self assert: { #mit. 1 } equals: (object ändere: 1).
			self assert: #(1 2) asArray equals: (object ändere: 1 zu: 2).
			self assert: 3 equals: object 数える.
			self assert: 4 equals: (object 数える: 3).
			self assert: 5 equals: object _x.
			self assert: { #mal. 7 } equals: object × 7.
			self assert: #ohne equals: (object perform: #änder).
			self assert: #ohne equals: (#änder value: object).
			self assert: { #mit. 1 } equals: (object perform: #ändere: with: 1).
			self assert: #(1 2) asArray equals: (object perform: #ändere:zu: with: 1 with: 2).
			self assert: 3 equals: (object perform: #数える withArguments: #()).
			self assert: 4 equals: (object perform: #数える: withArguments: #(3)).
			self should: [ object perform: #änder with: 1 ] raise: Error.
			self should: [ object perform: #ändere: ] raise: Error.
			self assert: (object respondsTo: #änder).
			self assert: #ohne equals: [ SystemChangeFixture new änder ] future value.
			self assert: #ohne equals: [ SystemChangeFixture new perform: #änder ] future value ].
	self deny: (object respondsTo: #änder)
]

{ #category : #tests }
SelectorNameTest >> testAMethodIsInstalledOnlyWithItsSelectorsArguments [
	"The method has as many arguments as the selector it is installed under."
	| none one |
	none := Compiler compile: 'änder ^ 1' in: SystemChangeFixture classified: #probes.
	one := Compiler compile: 'ändere: x ^ x' in: SystemChangeFixture classified: #probes.
	{ #änder -> one. #ändere: -> none. #ändere:zu: -> one. #数える -> one. #_x -> one } do: [ :each |
		self should: [ SystemChangeFixture addSelector: each key withMethod: each value ] raise: Error.
		self deny: (SystemChangeFixture includesSelector: each key) ]
]

{ #category : #tests }
SelectorNameTest >> testASendToSuperFindsTheMethodAbove [
	self
		installing: #('änder ^ #oben' 'ändere: x ^ { #oben. x }')
		in: ClassSideFormsFixture
		during: [ self
			installing: #('änder ^ { super änder. #unten }' 'ändere: x ^ { super ändere: x. #unten }')
			in: ClassSideFormsFixtureChild
			during: [
				self assert: { #oben. #unten } equals: ClassSideFormsFixtureChild new änder.
				self assert: { { #oben. 4 }. #unten } equals: (ClassSideFormsFixtureChild new ändere: 4) ] ]
]

{ #category : #tests }
SelectorNameTest >> testAnActorTakesARequest [
	| control reference |
	control := Actor spawn: ActorTestRecorder with: (ActorSpec named: 'selector names').
	reference := control reference.
	[ self
		installing: #('änder ^ #ohne' 'ändere: x ^ x + 1' 'ändere: x zu: y ^ x + y' '数える ^ 3')
		in: ActorTestRecorder
		during: [
			self assert: #ohne equals: (reference request: #änder) value.
			self assert: 5 equals: (reference request: #ändere: with: 4) value.
			self assert: 9 equals: (reference request: #ändere:zu: withArguments: #(4 5)) value.
			self assert: 3 equals: (reference request: #数える) value.
			self should: [ (reference request: #änder with: 1) value ] raise: Error ] ]
		ensure: [ control close ]
]

{ #category : #tests }
SelectorNameTest >> testAMessageThatIsNotUnderstoodHasItsArguments [
	| unary keyword |
	unary := [ 3 änder ] on: MessageNotUnderstood do: [ :error | error return: error message ].
	self assert: #änder equals: unary selector.
	self assert: 0 equals: unary arguments size.
	keyword := [ 3 ändere: 1 zu: 2 ] on: MessageNotUnderstood do: [ :error | error return: error message ].
	self assert: #ändere:zu: equals: keyword selector.
	self assert: 2 equals: keyword arguments size
]

{ #category : #tests }
SelectorNameTest >> testARestartMayHaveSuchAName [
	self assert: #neu equals: ([ [ Error new signal ] withRestart: #änder offering: #() do: [ #neu ] ]
		on: Error do: [ :error | error invokeRestart: #änder ]).
	self assert: 4 equals: ([ [ Error new signal ] withRestart: #ändere: offering: { #wert -> #completedValue } do: [ :wert | wert + 1 ] ]
		on: Error do: [ :error | error invokeRestart: #ändere: with: 3 ])
]
