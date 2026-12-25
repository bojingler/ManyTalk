"The Transcript service of ADR-014 §5 and ADR-017 J: the global Transcript forwards its writes as one-way messages to the TranscriptService actor the boot phase spawned and the image carries idle; output is written in order per sender, Transcript flush answers once everything written before has been handled, contents answers the recent output, and subscribers — a SharedQueue's reference or an actor — receive every later piece until they unsubscribe; anything else is refused before a message is sent. The service is the default reporter of actor failures (ADR-017 open question 9): a failed one-way turn of an actor spawned without a reporter reaches the transcript as one line. Every test that subscribes withdraws its subscription."
Class {
	#name : #TranscriptServiceTest,
	#superclass : #TestCase,
	#category : 'Kernel-Tests'
}

{ #category : #support }
TranscriptServiceTest >> drain: aSharedQueue [
	"Everything aSharedQueue holds, as an OrderedCollection."
	| pieces |
	pieces := OrderedCollection new.
	[ aSharedQueue isEmpty ] whileFalse: [ pieces add: aSharedQueue next ].
	^ pieces
]

{ #category : #support }
TranscriptServiceTest >> textOf: aCollection [
	| out |
	out := StringBuilder new.
	aCollection do: [ :each | out nextPutAll: each ].
	^ out contents
]

{ #category : #support }
TranscriptServiceTest >> entriesOf: aLog [
	"The entries a ServiceSubscriberFixture recorded."
	^ (1 to: (aLog at: 1)) collect: [ :i | aLog at: i + 1 ]
]

{ #category : #tests }
TranscriptServiceTest >> testTheServiceIsAnActorTheImageCarries [
	"The boot phase spawned the service and the build saved it idle (ADR-017 H): a named actor with a bounded mailbox that admits by waiting, bound to a sealed class variable (ADR-014)."
	| service row |
	service := Transcript service.
	self assert: (service isKindOf: ActorReference).
	self assert: service == TranscriptStream service.
	self assert: 'Transcript' equals: service name.
	self assert: service isAccepting.
	self assert: (RuntimeDiagnostics isSealed: TranscriptStream).
	row := RuntimeDiagnostics actors detect: [ :each | (each at: 9) = service identityHash ] ifNone: [ nil ].
	self assert: row notNil.
	self assert: TranscriptService mailboxCapacity equals: (row at: 5)
]

{ #category : #tests }
TranscriptServiceTest >> testWritesInOrderAndFlushWaitsForThem [
	"§15.3: the pieces one process writes reach a subscriber in the order written, and flush answers only once the service has handled every one of them."
	| queue var pieces |
	queue := SharedQueue new: 16.
	Transcript subscribe: queue reference.
	[ Transcript show: 'one'; show: ' two'; cr; print: 3.
	  Transcript flush.
	  pieces := self drain: queue ] ensure: [ Transcript unsubscribe: queue reference ].
	self assert: pieces asArray equals: { 'one'. ' two'. String cr. '3' }
]

{ #category : #tests }
TranscriptServiceTest >> testContentsKeepsTheRecentOutput [
	"contents answers the recent output, which includes what this process wrote before it asked (the request is handled after the write, §15.3). The buffer keeps up to bufferLimit characters of the whole session's output, so the marker is fresh at every run (an identity hash): an earlier run's marker cannot satisfy the assertion. The search runs through the whole buffer, a few milliseconds since String >> at: no longer copies the string and indexOfSubstring: no longer copies at every position (WS-K2: it took over a second once earlier tests had filled the buffer, and a soak grew quadratically with its seeds)."
	| marker |
	marker := 'a marker for contents ' , (Array new: 1) identityHash printString.
	Transcript show: marker.
	self assert: (Transcript contents includesSubstring: marker).
	self assert: (TranscriptService bufferLimit > 0)
]

{ #category : #tests }
TranscriptServiceTest >> testUnsubscribedQueuesReceiveNothingMore [
	| queue |
	queue := SharedQueue new: 4.
	Transcript subscribe: queue reference.
	Transcript show: 'heard'.
	Transcript unsubscribe: queue reference.
	Transcript show: 'not heard'; flush.
	self assert: (self drain: queue) asArray equals: #('heard') asArray
]

{ #category : #tests }
TranscriptServiceTest >> testAFullQueueMissesPiecesInsteadOfBlockingTheService [
	"The service never waits for a subscriber: a full queue misses what does not fit, and the service goes on writing."
	| queue |
	queue := SharedQueue new: 1.
	Transcript subscribe: queue reference.
	[ Transcript show: 'kept'; show: 'missed'; flush ] ensure: [ Transcript unsubscribe: queue reference ].
	self assert: (self drain: queue) asArray equals: #('kept') asArray.
	self assert: (Transcript service request: #droppedCount) value > 0
]

{ #category : #tests }
TranscriptServiceTest >> testActorSubscribersReceiveTranscriptOutput [
	| log subscriber |
	log := SharedStorage size: 8 initial: 0.
	subscriber := (Actor spawn: ServiceSubscriberFixture with: (ActorSpec build: [ :spec |
		spec name: 'transcriptSubscriber'; arguments: log ])) reference.
	Transcript subscribe: subscriber.
	[ Transcript show: 'to an actor'; flush ] ensure: [ Transcript unsubscribe: subscriber ].
	(subscriber request: #yourself) value.
	self assert: (self entriesOf: log) asArray equals: #('to an actor') asArray
]

{ #category : #tests }
TranscriptServiceTest >> testOnlyActorsAndQueuesSubscribe [
	"ADR-014 §5: subscriptions are actor references or SharedQueues, never blocks."
	self should: [ Transcript subscribe: [ :text | text ] ] raise: InvalidArgument.
	self should: [ Transcript subscribe: 3 ] raise: InvalidArgument.
	self should: [ Transcript subscribe: (SharedStorage size: 3 initial: 0) readOnly ] raise: InvalidArgument.
	self should: [ Transcript subscribe: (SharedStorage size: 2 initial: 0) ] raise: InvalidArgument
]

{ #category : #tests }
TranscriptServiceTest >> testTheServiceIsTheDefaultReporter [
	"ADR-017 open question 9: an actor spawned without a reporter reports to the Transcript service, which writes one line per failed one-way message (§15.4)."
	| queue var actor var pieces |
	self assert: Actor defaultReporter == Transcript service.
	queue := SharedQueue new: 16.
	Transcript subscribe: queue reference.
	[ actor := (Actor spawn: ActorTestRecorder with: (ActorSpec named: 'reportedToTheTranscript')) reference.
	  actor send: #fail.
	  (actor request: #yourself) value.
	  Transcript flush.
	  pieces := self drain: queue ] ensure: [ Transcript unsubscribe: queue reference ].
	self assert: ((self textOf: pieces) includesSubstring: 'actor ''reportedToTheTranscript'': #fail failed: Error: the turn failed')
]

{ #category : #tests }
TranscriptServiceTest >> testAnExplicitReporterIsKept [
	| log collector |
	log := SharedStorage size: 8 initial: 0.
	collector := (Actor spawn: ActorTestRecorder with: (ActorSpec build: [ :spec | spec name: 'explicitReporter'; arguments: log ])) reference.
	self assert: (Actor withDefaultReporter: (ActorSpec build: [ :spec | spec reporter: collector ])) reporter == collector.
	self assert: (Actor withDefaultReporter: nil) reporter == Transcript service.
	self assert: (Actor withDefaultReporter: (ActorSpec named: 'x')) name equals: 'x'
]
