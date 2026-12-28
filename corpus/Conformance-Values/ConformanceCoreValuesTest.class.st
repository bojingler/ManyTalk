"The core values (§1.1, §1.8.4, §1.11, §28.2; rows F-34.3-368 to F-34.3-370, F-34.3-379, F-34.3-605 and
F-34.3-888): numbers under max: and min:, integer literals with an exponent, the kinds of §1.11's table as values that are == to whatever has the same
representation, however and wherever each was made, and at every boundary; and a copy of a value.
ArrayLiteralTest and IdentityEqualityTest have the rows between, F-34.3-371 to F-34.3-378."
Class {
	#name : #ConformanceCoreValuesTest,
	#superclass : #TestCase,
	#category : 'Conformance-Values'
}

{ #category : #fixture }
ConformanceCoreValuesTest class >> coreValues [
	"Every kind of §1.11's table, with the ends of its range and its forms."
	^ {
		nil. true. false.
		$a. $ä. Character value: 16r1F600.
		#abc. #with:with:. #+. ('run' , 'Time') asSymbol.
		''. 'text'. 'Grüße'. 'run ' , 'time'.
		#[]. #[0 1 255]. ByteArray withAll: #(3 2 1).
		0. -7. SmallInteger maxVal. SmallInteger minVal. SmallInteger maxVal + 1. (1 bitShift: 200) negated.
		3/4. (1 bitShift: 70) / 3.
		1.5s2. (1 bitShift: 70) / 7s3.
		0.0. -0.0. 2.5. Float pi. Float infinity. Float nan.
		#(). #(1 'two' #three $4 #[5] nil true (6 (7.5))) }
]

{ #category : #fixture }
ConformanceCoreValuesTest >> crossingsOf: anObject over: anEchoActor [
	"anObject after it crossed each kind of boundary: as an argument of a parallel callback, as a capture
	of a safe callable, as a message and its reply, as the result of a future, and as a payload field
	of a failure."
	^ {
		({ anObject } parallelCollect: [ :each | each ]) at: 1.
		[ anObject ] asSafeCallable value.
		(anEchoActor request: #echo: with: anObject) value.
		[ anObject ] future value.
		[ [ (ConformanceCoreFailure payload: anObject) signal ] future value. #noFailure ]
			on: ConformanceCoreFailure
			do: [ :e | e return: e payload ] }
]

{ #category : #tests }
ConformanceCoreValuesTest >> testMaxAndMinAnswerAnOperand [
	<conforms: 'F-34.3-368'>
	"§1.8.4: the answer is one of the operands, never converted, and of two equal ones the argument."
	self assert: (1 max: 1.0) == 1.0.
	self assert: (1.0 max: 1) == 1.
	self assert: (1.0 min: 1) == 1.
	self assert: (1 min: 1.0) == 1.0.
	self assert: (-0.0 max: 0.0) == 0.0.
	self assert: (0.0 max: -0.0) == -0.0.
	self assert: (0.0 min: -0.0) == -0.0.
	self assert: (1/2 max: 0.5) == 0.5.
	self assert: (0.5 min: 1/2) == (1/2).
	self assert: (1.5s2 max: 3/2) == (3/2).
	self assert: (3 max: 2.5) == 3.
	self assert: (2.5 max: 3) == 3.
	self assert: (3 min: 2.5) == 2.5.
	self assert: ((1 bitShift: 70) max: 1.0) == (1 bitShift: 70)
]

{ #category : #tests }
ConformanceCoreValuesTest >> testCoreValuesBehaveAsValues [
	<conforms: 'F-34.3-369'>
	"§1.1, §1.10: the hash of a value is its identity hash, and no reflective store changes it. Each is
	refused before effect: afterwards the value is what a second one, made for the comparison, is."
	| before |
	before := self class coreValues.
	self class coreValues doWithIndex: [ :value :index |
		self assert: value identityHash = value hash.
		self should: [ value instVarAt: 1 put: 65 ] raise: Error.
		self should: [ value basicAt: 1 put: 65 ] raise: Error.
		self assert: value == (before at: index).
		self assert: value hash = (before at: index) hash ].
	self should: [ 'text' basicAt: 1 put: 65 ] raise: ImmutableError.
	self should: [ #abc basicAt: 1 put: 65 ] raise: ImmutableError.
	self should: [ #[1 2 3] basicAt: 1 put: 65 ] raise: ImmutableError.
	self should: [ (3/4) instVarAt: 1 put: 65 ] raise: ImmutableError
]

{ #category : #tests }
ConformanceCoreValuesTest >> testValuesMadeAtRunTimeAreTheLiterals [
	<conforms: 'F-34.3-370'>
	"§1.11: a string, a symbol and a byte sequence have no identity that would tell where they were made."
	| builder |
	builder := StringBuilder new.
	builder nextPutAll: 'as'; nextPutAll: 'sembled'.
	{
		builder contents -> 'assembled'.
		('assem' , 'bled') -> 'assembled'.
		('Grü' , 'ße') -> 'Grüße'.
		('at:' , 'put:') asSymbol -> #at:put:.
		builder contents asSymbol -> #assembled.
		(ByteArray withAll: #(1 2 3)) -> #[1 2 3].
		(#[1] , #[2 3]) -> (ByteArray with: 1 with: 2 with: 3) } do: [ :pair |
			self assert: pair key = pair value.
			self assert: pair value = pair key.
			self assert: pair key == pair value.
			self assert: pair key hash = pair value hash.
			self assert: pair key identityHash = pair value identityHash ]
]

{ #category : #tests }
ConformanceCoreValuesTest >> testIntegerLiteralsWithAnExponent [
	<conforms: 'F-34.3-888'>
	"§1.11: a negative exponent leaves an integer where the digits end in as many zeros, and otherwise the nearest
	Float, whose exponent has no bound. ManyTalk's bound for an integer is 10000, whatever the radix."
	self assert: 1e3 == 1000.
	self assert: 100e-2 == 1.
	self assert: 25e-1 == 2.5.
	self assert: 1e-10001 == 0.0.
	self assert: 0e-5 == 0.0.
	self assert: 0e-1 == 0.
	self assert: 0e-5 class == Float.
	self assert: 0e-1 isInteger.
	self assert: (Compiler evaluate: '0e-5') == 0.0.
	self assert: (Compiler evaluate: '0e-1') == 0.
	self assert: 1e1000 equals: (10 raisedTo: 1000).
	#('1e10001' '2r1e10001' '0e10001') do: [ :text |
		self should: [ Compiler evaluate: text ] raise: CompilationError ]
]

{ #category : #tests }
ConformanceCoreValuesTest >> testCoreValuesArriveAsThemselves [
	<conforms: 'F-34.3-379'>
	"§1.11, §7.5: each core value is admissible at every boundary and arrives == to what was sent."
	| echo |
	echo := (Actor spawn: ConformanceEcho) reference.
	self class coreValues do: [ :value |
		(self crossingsOf: value over: echo) do: [ :arrived | self assert: arrived == value ] ]
]

{ #category : #tests }
ConformanceCoreValuesTest >> testACopyOfAValueIsTheValue [
	<conforms: 'F-34.3-605'>
	"§28.2: a value and its copy are ==, and what the value refers to is not copied."
	| inside box |
	self class coreValues do: [ :value |
		self assert: value copy == value.
		self assert: value shallowCopy == value.
		self assert: value deepCopy == value ].
	inside := OrderedCollection with: 1.
	box := ConformanceBox around: inside.
	{ box copy. box shallowCopy. box deepCopy } do: [ :copy |
		self assert: copy == box.
		self assert: copy class == ConformanceBox.
		self assert: (copy instVarAt: 1) == inside ].
	inside add: 2.
	self assert: 2 equals: (box copy instVarAt: 1) size
]
