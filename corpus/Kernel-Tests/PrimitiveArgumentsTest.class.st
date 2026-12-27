"Methods that declare a primitive which takes more arguments than they have (ADR-011's amendment on a
primitive's arguments): the primitive does not run, and the method's body does, however the method is
sent. The markers of on:do:, ensure:, a restart and an answer plan are primitives too. More arguments
than the primitive takes are no matter. The methods are compiled and installed while a test runs."
Class {
	#name : #PrimitiveArgumentsTest,
	#superclass : #TestCase,
	#category : 'Kernel-Tests'
}

{ #category : #support }
PrimitiveArgumentsTest class >> rounds [
	"Sends enough for the method cache and for compiled code."
	^ 3000
]

{ #category : #support }
PrimitiveArgumentsTest >> installing: sources in: aBehavior during: aBlock [
	"Install the methods that sources spell in aBehavior while aBlock runs."
	| methods |
	methods := sources collect: [ :each | Compiler compile: each in: aBehavior classified: #probes ].
	^ [ methods do: [ :each | aBehavior addSelector: each selector withMethod: each ].
		aBlock value ]
		ensure: [ methods do: [ :each |
			(aBehavior includesSelector: each selector) ifTrue: [ aBehavior removeSelector: each selector ] ] ]
]

{ #category : #support }
PrimitiveArgumentsTest >> install: aSource in: aBehavior [
	"Put the method that aSource spells in the place of the one that is there."
	| method |
	method := Compiler compile: aSource in: aBehavior classified: #probes.
	aBehavior addSelector: method selector withMethod: method
]

{ #category : #tests }
PrimitiveArgumentsTest >> testAMethodWithFewerArgumentsRunsItsBody [
	"basicAt:put: takes two: nothing is stored, in any kind of execution."
	self
		installing: #('probeNone <primitive: #basicAtPut> ^ #body' 'probeOne: x <primitive: #basicAtPut> ^ { #body. x }' 'probePerform <primitive: #performWithArguments> ^ #body')
		in: Array
		during: [ | array expected |
			array := Array with: 7 with: 8.
			expected := Array with: #body with: { #body. 1 } with: #body.
			self assert: expected equals: { array probeNone. array probeOne: 1. array probePerform }.
			self assert: expected equals: { array perform: #probeNone. array perform: #probeOne: with: 1. array perform: #probePerform }.
			self assert: #body equals: [ (Array with: 7) probeNone ] future value.
			self assert: #body equals: (Transaction atomic: [ array probeNone ]).
			self assert: { #body. 1 } equals: (Transaction atomic: [ Transaction atomicNested: [ array probeOne: 1 ] ]).
			self assert: #(#body #body #body) asArray equals: (Transaction atomic: [ (1 to: 3) parallelCollect: [ :i | (Array with: i) probeNone ] ]) asArray.
			self class rounds timesRepeat: [ array probeNone == #body ifFalse: [ self fail ] ].
			self assert: (Array with: 7 with: 8) equals: array ]
]

{ #category : #tests }
PrimitiveArgumentsTest >> testMoreArgumentsThanThePrimitiveTakes [
	self
		installing: #('probe: i put: v and: x <primitive: #basicAtPut> ^ #body' 'probeSize: x <primitive: #basicSize> ^ #body')
		in: Array
		during: [ | array |
			array := Array new: 2.
			array probe: 2 put: #stored and: 5.
			self assert: #stored equals: (array at: 2).
			self assert: 2 equals: (array probeSize: 9) ]
]

{ #category : #tests }
PrimitiveArgumentsTest >> testAMarkerWithMoreArgumentsThanItsMethod [
	"The activation is no handler's, no cleanup's, no restart's and no plan's: the error reaches the
	handler outside, and the search for it ends."
	self
		installing: #(
			'probeHandler <primitive: #handlerMarker> ^ 1 / 0' 'probeHandler: a <primitive: #handlerMarker> ^ 1 / 0'
			'probeUnwind <primitive: #unwindMarker> ^ 1 / 0'
			'probeRestart <primitive: #restartMarker> ^ 1 / 0' 'probeRestart: a <primitive: #restartMarker> ^ 1 / 0'
			'probeRestart: a b: b <primitive: #restartMarker> ^ 1 / 0' 'probeRestart: a b: b c: c <primitive: #restartMarker> ^ 1 / 0'
			'probePlan <primitive: #planMarker> ^ 1 / 0' )
		in: SystemChangeFixture
		during: [
			{ #probeHandler. #probeHandler:. #probeUnwind. #probeRestart. #probeRestart:. #probeRestart:b:. #probeRestart:b:c:. #probePlan } do: [ :selector |
				| arguments |
				arguments := #(1 2 3) copyFrom: 1 to: selector numArgs.
				self assert: #outside equals: ([ SystemChangeFixture new perform: selector withArguments: arguments ]
					on: ZeroDivide do: [ :error | error return: #outside ]).
				self assert: #outside equals: ([ [ SystemChangeFixture new perform: selector withArguments: arguments ] future value ]
					on: Error do: [ :error | error return: #outside ]) ] ]
]

{ #category : #tests }
PrimitiveArgumentsTest >> testAMethodIsReplacedWhileItIsCached [
	"From a primitive that has its arguments to one that takes more, and back."
	| runs |
	runs := [ :array :expected |
		self class rounds timesRepeat: [
			(array probe: 1 with: #stored) == expected ifFalse: [ self fail ] ] ].
	self
		installing: #('probe: i with: v <primitive: #basicAtPut> ^ #body')
		in: Array
		during: [ | array |
			array := Array new: 1.
			runs value: array value: #stored.
			self assert: #stored equals: (array at: 1).
			array at: 1 put: 0.
			self install: 'probe: i with: v <primitive: #compilerCompile> ^ #body' in: Array.
			runs value: array value: #body.
			self assert: 0 equals: (array at: 1).
			self install: 'probe: i with: v <primitive: #basicAtPut> ^ #body' in: Array.
			runs value: array value: #stored.
			self assert: #stored equals: (array at: 1) ]
]
