"I stand before the port of a home and count what the home sends it, as long as a token lies in armed (TesseraSteppedAddress). Before the message numbered at goes on, what the address says happens. A message sent inside a transaction counts for nothing: nobody else can do anything there, and where a turn ends in it, it ends as before it.

Where a turn may end, a tick counts twice: once before its voter appends it, and once after, before the home has noted where. The one-replica log's own port appends none, and I do, as a voter of a group does."
Class {
	#name : #TesseraSteppedPort,
	#superclass : #IdentityObject,
	#instVars : [ 'port', 'kind', 'at', 'works', 'armed', 'hits', 'asked', 'count' ],
	#category : 'Tessera-Homes-Tests'
}

{ #category : #initialization }
TesseraSteppedPort >> setPort: aPort kind: aKind at: anInteger works: someWorks armed: aQueue hits: anotherQueue asked: aThirdQueue [
	port := aPort.
	kind := aKind.
	at := anInteger.
	works := someWorks.
	armed := aQueue.
	hits := anotherQueue.
	asked := aThirdQueue.
	count := 0
]

{ #category : #forwarding }
TesseraSteppedPort >> doesNotUnderstand: aMessage [
	| selector isCounted answer |
	selector := aMessage selector.
	isCounted := Transaction isActive not and: [ armed isEmpty not ].
	isCounted ifTrue: [ self stepBefore: selector ].
	answer := self answerTo: selector arguments: aMessage arguments.
	(isCounted and: [ selector = #proposeTickFor: and: [ self endsTurns ] ]) ifTrue: [ self stepBefore: selector ].
	^ answer
]

{ #category : #forwarding }
TesseraSteppedPort >> endsTurns [
	^ kind = #end or: [ kind = #leadThenEnd ]
]

{ #category : #forwarding }
TesseraSteppedPort >> stepBefore: aSelector [
	"#leadThenEnd: the other leader's work comes before my first contact, and the turn ends at a later one, which may be while the home is made ready anew."
	(kind = #leadThenEnd and: [ count = 0 ]) ifTrue: [ self workOfOthers ].
	count := count + 1.
	count = at ifFalse: [ ^ self ].
	hits nextPut: aSelector.
	self endsTurns ifTrue: [ ByteArray new: 1099511627776 ].
	kind = #lead ifTrue: [ ^ self workOfOthers ].
	(aSelector asString beginsWith: 'propose:') ifTrue: [ ^ TesseraLogExhausted new signal: 'as the test has it' ]
]

{ #category : #forwarding }
TesseraSteppedPort >> workOfOthers [
	"What the other leader answers itself with does not cross, and is no matter here."
	works do: [ :each |
		[ (each first request: (each at: 2) withArguments: each last) observation value ] on: BoundaryViolation do: [ :e | e return: nil ] ]
]

{ #category : #forwarding }
TesseraSteppedPort >> answerTo: aSelector arguments: someArguments [
	aSelector = #wantDispatch: ifTrue: [ ^ asked nextPut: someArguments first ].
	aSelector = #reading ifTrue: [ ^ SystemClock continuousMicros ].
	(aSelector = #reply:delivery: and: [ someArguments last isNil ]) ifTrue: [ ^ nil ].
	aSelector = #proposeTickFor: ifTrue: [ ^ self tickOf: someArguments first ].
	^ port perform: aSelector withArguments: someArguments
]

{ #category : #forwarding }
TesseraSteppedPort >> tickOf: aHome [
	"Where the tick stands, as a voter that leads appends it."
	| log |
	log := port instVarNamed: 'log'.
	^ (log request: #propose:home:payload: withArguments: {
		#tick.
		aHome.
		TesseraTce encode: (TesseraHomeEntries tickHome: aHome committed: (log request: #committedIndex) observation value reading: SystemClock continuousMicros) } asReadOnlyCopy) observation value
]
