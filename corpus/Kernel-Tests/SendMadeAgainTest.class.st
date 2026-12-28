"A message that a primitive sends in place of its own, as perform:withArguments: does (ADR-011's amendment on a
send that a primitive makes): it may lead to such a primitive again, and so on. However many there are, the
last one is sent, and what it answers or signals comes back; where there is no last one, the process runs like
one in any other loop, so that it can be cancelled and others go on beside it."
Class {
	#name : #SendMadeAgainTest,
	#superclass : #TestCase,
	#category : 'Kernel-Tests'
}

{ #category : #support }
SendMadeAgainTest class >> chain: aCount to: aSymbol arguments: anArray [
	"The arguments of a perform:withArguments: that comes to a send of aSymbol after aCount others."
	^ (1 to: aCount) inject: { aSymbol. anArray } into: [ :inner :each | { #perform:withArguments:. inner } ]
]

{ #category : #support }
SendMadeAgainTest class >> circle [
	"The arguments of a perform:withArguments: that never comes to another send."
	| arguments |
	arguments := Array new: 2.
	arguments at: 1 put: #perform:withArguments:.
	arguments at: 2 put: arguments.
	^ arguments
]

{ #category : #support }
SendMadeAgainTest class >> standIn [
	^ RemoteStandIn for: RemoteStandInUnroutedFixture oid: #[0 1 2 3 4 5 6 7 8 9 10 11 12 13 14 15] timeline: 7
]

{ #category : #support }
SendMadeAgainTest class >> perform: aCount on: anObject to: aSymbol arguments: anArray [
	^ anObject perform: #perform:withArguments: withArguments: (self chain: aCount to: aSymbol arguments: anArray)
]

{ #category : #support }
SendMadeAgainTest class >> runInCirclesAs: aSymbol noting: aLog [
	"Without an end; aLog sees the cleanup that stands around it."
	| run |
	run := [ :receiver | receiver perform: #perform:withArguments: withArguments: self circle ].
	[ aLog at: 2 put: #begun.
	aSymbol == #integer ifTrue: [ run value: 3 ].
	aSymbol == #standIn ifTrue: [ run value: self standIn ].
	aSymbol == #transaction ifTrue: [ Transaction atomic: [ run value: 3 ] ].
	aSymbol == #scope ifTrue: [ TaskScope run: [ :scope | run value: 3 ] ].
	aSymbol == #restart ifTrue: [
		[ [ Error signal ] withRestart: #again do: [ run value: 3 ] ]
			on: Error do: [ :e | e invokeRestart: #again ] ] ]
		ensure: [ aLog at: 1 put: #cleaned ]
]

{ #category : #support }
SendMadeAgainTest >> cancelCirclesAs: aSymbol [
	"Others run beside them, this process too, and memory is collected."
	| log task |
	log := SharedStorage size: 2 initial: nil.
	task := Task execute: [ SendMadeAgainTest runInCirclesAs: aSymbol noting: log ].
	[ (log at: 2) isNil ] whileTrue: [ Processor yield ].
	10 timesRepeat: [ Processor yield ].
	self assert: (log at: 1) isNil.
	self assert: 42 equals: [ 6 * 7 ] future value.
	RuntimeDiagnostics collectGarbage.
	task cancel.
	self assert: task observation awaitOutcome isCancelled.
	self assert: #cleaned equals: (log at: 1)
]

{ #category : #support }
SendMadeAgainTest >> next: arguments [
	^ 1 perform: #perform:withArguments: withArguments: arguments
]

{ #category : #tests }
SendMadeAgainTest >> testTheLastSendOfAChainAnswers [
	"Of one and of many, for an object of every kind, and in a transaction and a child too."
	#(0 1 2 14 15 16 17 40 20000) do: [ :count |
		| same sum |
		same := self class chain: count to: #yourself arguments: #().
		{ 3. 'text'. OrderedCollection new. Object. self class standIn } do: [ :each |
			self assert: (each perform: #perform:withArguments: withArguments: same) == each ].
		sum := self class chain: count to: #+ arguments: #(4).
		self assert: 7 equals: (3 perform: #perform:withArguments: withArguments: sum).
		self assert: 7 equals: (Transaction atomic: [ 3 perform: #perform:withArguments: withArguments: sum ]).
		self assert: 7 equals: [ SendMadeAgainTest perform: count on: 3 to: #+ arguments: #(4) ] future value ]
]

{ #category : #tests }
SendMadeAgainTest >> testABlockAtTheEndOfAChainIsEvaluated [
	"The value forms are primitives as well, and their block runs."
	| var sum |
	sum := 0.
	#(0 1 14 15 16 17 40) do: [ :count |
		self assert: 5 equals: (self class perform: count on: [ :a :b | sum := sum + 1. a + b ] to: #valueWithArguments: arguments: #(#(2 3))).
		self assert: 5 equals: (self class perform: count on: [ sum := sum + 1. 5 ] to: #value arguments: #()) ].
	self assert: 14 equals: sum
]

{ #category : #tests }
SendMadeAgainTest >> testASendOfVeryManyArgumentsKeepsItsReceiver [
	"65536 of them and more, by one place that sends all: the message comes to the receiver with all its arguments, and
	takes them all from the stack. The 5 and the 6 lie around the answer."
	| receiver |
	receiver := SendMadeAgainFixture new.
	#(3 65535 65536 65537) do: [ :size |
		| selector arguments |
		selector := Symbol basicNew: 2 * size.
		1 to: size do: [ :i | selector basicAt: 2 * i - 1 put: 97; basicAt: 2 * i put: 58 ].
		selector complete.
		arguments := Array new: size.
		#(0 13 14 15 16 17 18 40) do: [ :count |
			| answers |
			answers := { 5. self class perform: count on: receiver to: selector arguments: arguments. 6 }.
			self assert: 5 equals: (answers at: 1).
			self assert: ((answers at: 2) at: 1) == receiver.
			self assert: size equals: ((answers at: 2) at: 2).
			self assert: 6 equals: (answers at: 3) ] ]
]

{ #category : #tests }
SendMadeAgainTest >> testWhatTheLastSendSignalsReachesTheHandler [
	#(0 1 14 15 16 17 40) do: [ :count |
		self assert: #zero equals: ([ self class perform: count on: 3 to: #/ arguments: #(0) ]
			on: ZeroDivide do: [ :e | e return: #zero ]).
		self assert: #notUnderstood equals: ([ self class perform: count on: 3 to: #nobodyHasThis arguments: #() ]
			on: MessageNotUnderstood do: [ :e | e return: #notUnderstood ]).
		self assert: #refused equals: ([ self class perform: count on: 3 to: #+ arguments: #() ]
			on: Error do: [ :e | e return: #refused ]).
		self assert: #readOnly equals: ([ self class perform: count on: #(1) to: #at:put: arguments: #(1 2) ]
			on: ImmutableError do: [ :e | e return: #readOnly ]) ]
]

{ #category : #tests }
SendMadeAgainTest >> testChainsInALoop [
	"One place that sends chains of every length, short ones after long ones, often enough to be compiled; under
	Level 0 what follows such a call can run ahead of it."
	| var sum chains |
	chains := (0 to: 40) collect: [ :count | self class chain: count to: #+ arguments: #(1) ].
	sum := 0.
	1 to: 4000 do: [ :i |
		sum := sum + (self next: (chains at: i * 7 \\ 41 + 1)) + (self next: (chains at: i \\ 3 + 1)) ].
	self assert: 16000 equals: sum
]

{ #category : #support }
SendMadeAgainTest class >> wait: aCount until: aLog at: anIndex [
	"In a task: a chain of aCount to a value that is not there before aLog holds something. Then one more."
	| value |
	value := self
		perform: aCount
		on: [ [ (aLog at: anIndex) isNil ] whileTrue: [ Processor yield ]. 6 ] future
		to: #value
		arguments: #().
	^ self perform: 100 on: value to: #+ arguments: #(1)
]

{ #category : #tests }
SendMadeAgainTest >> testAProcessWaitsAtTheEndOfAChain [
	"It waits within the sends that led there, and goes on later, on another worker perhaps. Others make such chains
	meanwhile, and wait as well."
	| log tasks |
	log := SharedStorage size: 1 initial: nil.
	tasks := #(0 13 14 15 16 17 40) collect: [ :count |
		Task execute: [ SendMadeAgainTest wait: count until: log at: 1 ] ].
	20 timesRepeat: [
		Processor yield.
		self assert: 7 equals: (self class perform: 100 on: 3 to: #+ arguments: #(4)) ].
	log at: 1 put: #go.
	tasks do: [ :each | self assert: 7 equals: each value ]
]

{ #category : #support }
SendMadeAgainTest class >> look: aCell [
	"In a transaction: the sum of two slots, with a stop between the looks."
	| first |
	first := aCell at: 1.
	Checkpoint reach: #sendMadeAgain.
	^ first + (aCell at: 2)
]

{ #category : #tests }
SendMadeAgainTest >> testATransactionIsRepeatedWithinAChain [
	"A chain leads to the transaction, and another within it to the look that finds the slots written since the
	first one. The attempt begins again, and the second one sees both."
	#(#(0 0) #(15 3) #(3 15) #(16 17) #(40 40)) do: [ :counts |
		| cell script var task |
		cell := SharedStorage size: 2 initial: 0.
		script := ScheduleScript named: #aChainIsRepeated.
		script checkpoint: #sendMadeAgain.
		script checkpoint: #written.
		script order: #written before: #sendMadeAgain.
		self runSchedule: script during: [
			task := Task execute: [
				SendMadeAgainTest
					perform: (counts at: 1)
					on: Transaction
					to: #atomic:
					arguments: { [ SendMadeAgainTest perform: (counts at: 2) on: SendMadeAgainTest to: #look: arguments: { cell } ] } ].
			Checkpoint await: #sendMadeAgain.
			cell at: 1 put: 10.
			cell at: 2 put: 20.
			Checkpoint reach: #written.
			self assert: 30 equals: task value ] ]
]

{ #category : #tests }
SendMadeAgainTest >> testAChainWithoutAnEndIsCancelled [
	#(integer standIn transaction scope restart) do: [ :kind | self cancelCirclesAs: kind ]
]

{ #category : #support }
SendMadeAgainTest >> atomic: aBlock [
	"The value of aBlock in a transaction, or #limit when a limit of steps ends that."
	^ [ Transaction atomic: aBlock ]
		on: TransactionFailure
		do: [ :e | e return: (e isStepLimit ifTrue: [ #limit ] ifFalse: [ e reason ]) ]
]

{ #category : #support }
SendMadeAgainTest >> evaluate: aBlock withinSteps: aCount [
	^ self atomic: [ Transaction stepLimit: aCount during: aBlock ]
]

{ #category : #tests }
SendMadeAgainTest >> testALimitOfStepsEndsAChainWithoutAnEnd [
	"One step makes up to 16 of the sends."
	self
		assert: #limit
		equals: (self evaluate: [ 3 perform: #perform:withArguments: withArguments: self class circle ] withinSteps: 1000).
	self
		assert: 7
		equals: (self evaluate: [ self class perform: 40 on: 3 to: #+ arguments: #(4) ] withinSteps: 5000)
]

{ #category : #support }
SendMadeAgainTest >> cleanUp: aCount with: anException [
	aCount = 0 ifTrue: [ ^ anException value ].
	^ [ self cleanUp: aCount - 1 with: anException ] ensure: anException
]

{ #category : #tests }
SendMadeAgainTest >> testCleanupsThatCompleteTheHandlerAround [
	"The cleanup of ensure: can be any object that answers value. Here it is the exception, and its value retries the
	protected block: the unwinding comes to the next cleanup within that primitive, which does the same."
	| method |
	method := Compiler
		compile: 'value <primitive: #exceptionRetry> ^ self error: ''not signalled'''
		in: SendMadeAgainError
		classified: #probes.
	SendMadeAgainError addSelector: #value withMethod: method.
	[ #(0 1 14 15 16 17 100 10000) do: [ :count |
		| var runs |
		runs := 0.
		self
			assert: #again
			equals: ([ runs := runs + 1. runs = 1 ifTrue: [ SendMadeAgainError new signal ] ifFalse: [ #again ] ]
				on: SendMadeAgainError
				do: [ :e | self cleanUp: count with: e ]).
		self assert: 2 equals: runs ] ]
		ensure: [ SendMadeAgainError removeSelector: #value ]
]

{ #category : #tests }
SendMadeAgainTest >> testALimitAtTheEndOfAChainHoldsForAHandler [
	"The block of the limit is one of a child that has ended, over a variable of its own, and is refused. The limit
	holds while the handler of that error runs, wherever in a chain it was set."
	| refused |
	refused := TaskScope run: [ :scope |
		| child |
		child := scope fork: [ | var count | count := 0. { [ count := count + 1 ] } ].
		scope join.
		child value first ].
	0 to: 40 do: [ :count |
		self
			assert: #limit
			equals: (self atomic: [
				[ self class perform: count on: Transaction to: #stepLimit:during: arguments: { 1000. refused } ]
					on: OwnershipError
					do: [ :e | 1 to: 20000 do: [ :i | i + 1 ]. e return: #ranOn ] ]) ]
]

{ #category : #tests }
SendMadeAgainTest >> testASignalThatIsRefusedByASignalEndsAtTheLimit [
	"The runtime sends signal itself. Here that is a primitive which a transaction refuses, with the same signal.
	Every round leaves an exception behind, so few steps are enough."
	| method |
	method := Compiler compile: 'signal <primitive: #leaseReturn> ^ self' in: TransactionEffectError classified: #probes.
	TransactionEffectError addSelector: #signal withMethod: method.
	[ self assert: #limit equals: (self evaluate: [ TransactionEffectError new signal ] withinSteps: 10) ]
		ensure: [ TransactionEffectError removeSelector: #signal ]
]
