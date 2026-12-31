"One request a durable ToolSession forwarded to its evaluator actor and has not answered yet (the owner's decision D42, slice WS-E9.0): the actor request's Task — owner-bound to the session's front process, which made it (ADR-011 C.5): its observation tells when the answer is ready, its cancel is how the session cancels its own evaluation —, the request's id and operation, the generation of the connection that asked (a reattach or a takeover starts a new one, so that an answer finds out whether its page is still the one attached) and, for an evaluation, the purpose the page gave it (do, print, inspect), which eval.completed carries back to a reloaded page. Since slice WS-LIM also when the session cancelled it (cancel, cancelledMillis), from which the session counts the grace it gives the turn to end. An evaluation with waitAtError (D243) has a number of the session's (waitKey) under which its turn posts, and I keep what it told of its wait (waiting:, waitingNow), which request's reply told it (wasToldBefore:) and whether a request of a client still waits for its reply (isCallOpen): the reply that tells of a wait closes the call, and eval.choose opens it anew with its own id (answers:generation:). Process-owned: it never leaves the front process."
Class {
	#name : #EvaluatorRequest,
	#superclass : #IdentityObject,
	#instVars : [ 'task', 'observation', 'id', 'operation', 'generation', 'purpose', 'cancelledMillis', 'waitKey', 'waiting', 'toldTo', 'callClosed' ],
	#category : 'Web-Tools'
}

{ #category : #'instance creation' }
EvaluatorRequest class >> task: aTask id: anId operation: aString generation: anInteger purpose: aStringOrNil [
	^ self basicNew setTask: aTask id: anId operation: aString generation: anInteger purpose: aStringOrNil
]

{ #category : #initialization }
EvaluatorRequest >> setTask: aTask id: anId operation: aString generation: anInteger purpose: aStringOrNil [
	task := aTask.
	"Slice WS-K89: the reply future taken once — isAnswered looks at it without allocating, and a session that waits for events watches it."
	observation := aTask observation.
	id := anId.
	operation := aString.
	generation := anInteger.
	purpose := aStringOrNil
]

{ #category : #accessing }
EvaluatorRequest >> task [
	"The Task the actor request answered; its observation is the reply future."
	^ task
]

{ #category : #accessing }
EvaluatorRequest >> observation [
	"The reply future (task observation), taken once."
	^ observation
]

{ #category : #accessing }
EvaluatorRequest >> id [
	"The request's id, as the page sent it."
	^ id
]

{ #category : #accessing }
EvaluatorRequest >> operation [
	^ operation
]

{ #category : #accessing }
EvaluatorRequest >> generation [
	"The generation of the session's connection that sent the request."
	^ generation
]

{ #category : #accessing }
EvaluatorRequest >> purpose [
	"The purpose the page gave an evaluation — 'do', 'print', 'inspect' — or nil."
	^ purpose
]

{ #category : #cancelling }
EvaluatorRequest >> cancel [
	"Cancel the turn through the request's Task, again when it was cancelled before; the time of the first cancel is kept (cancelledMillis)."
	cancelledMillis isNil ifTrue: [ cancelledMillis := SystemClock monotonicMillis ].
	task cancel
]

{ #category : #cancelling }
EvaluatorRequest >> cancelledMillis [
	"When the session first cancelled the request, on the monotonic clock, or nil."
	^ cancelledMillis
]

{ #category : #waiting }
EvaluatorRequest >> waitKey [
	"The session's number for an evaluation that may wait at its error (ToolSession >> forwardWaiting:id:), or nil."
	^ waitKey
]

{ #category : #waiting }
EvaluatorRequest >> waitKey: anIntegerOrNil [
	waitKey := anIntegerOrNil
]

{ #category : #waiting }
EvaluatorRequest >> waiting: aDictionary [
	"The evaluation has begun to wait at an error, which aDictionary describes (EvaluationQuestion). My id is that of the request whose reply tells it."
	waiting := aDictionary.
	toldTo := id
]

{ #category : #waiting }
EvaluatorRequest >> wasToldBefore: aRequestId [
	"Whether the reply that told of my wait is one to a request before aRequestId, so that aRequestId and what comes after it is no part of the evaluation until a choice makes it one. The ids of the asker are Integers that ascend (McpEndpoint)."
	^ waiting notNil and: [ toldTo < aRequestId ]
]


{ #category : #waiting }
EvaluatorRequest >> waitingNumber [
	"The number of the wait I know of, or nil."
	^ waiting isNil ifTrue: [ nil ] ifFalse: [ waiting at: 'number' ]
]

{ #category : #waiting }
EvaluatorRequest >> waitingNow [
	"What is told of the wait: its description, with secondsLeft in place of the moment on the monotonic clock at which its time is up."
	| told left |
	told := Dictionary new.
	waiting keysAndValuesDo: [ :key :value | key = 'deadline' ifFalse: [ told at: key put: value ] ].
	left := (waiting at: 'deadline') - SystemClock monotonicMillis.
	told at: 'secondsLeft' put: ((left max: 0) + 999) // 1000.
	^ told
]

{ #category : #waiting }
EvaluatorRequest >> endWait [
	"The evaluation waits no more, or nobody is to choose."
	waiting := nil
]

{ #category : #waiting }
EvaluatorRequest >> isWaiting [
	"Whether the evaluation waits and no choice is on its way: a choice opens a call, which the evaluation's next reply closes."
	^ waiting notNil and: [ self isCallOpen not ]
]

{ #category : #waiting }
EvaluatorRequest >> isCallOpen [
	"Whether a request of a client still waits for its reply: false after the reply that told of a wait, until eval.choose."
	^ callClosed ~~ true
]

{ #category : #waiting }
EvaluatorRequest >> closeCall [
	callClosed := true
]

{ #category : #waiting }
EvaluatorRequest >> answers: anId generation: anInteger [
	"My next reply answers the eval.choose anId of the connection's generation anInteger."
	id := anId.
	generation := anInteger.
	callClosed := false
]

{ #category : #testing }
EvaluatorRequest >> isEvaluation [
	^ operation = 'eval.evaluate'
]

{ #category : #testing }
EvaluatorRequest >> isTestRun [
	"A test run (test.run; slice WS-MC2): cancelled as an evaluation is, and keeping a detached session from retiring, while its answer is no evaluation's (no eval.completed)."
	^ operation = 'test.run'
]

{ #category : #testing }
EvaluatorRequest >> isAnswered [
	"Whether the evaluator's turn has ended — answered, failed or cancelled: a Level 0 observation of the reply future."
	^ observation isPending not
]

{ #category : #printing }
EvaluatorRequest >> printOn: aStream [
	aStream nextPutAll: 'an EvaluatorRequest('; nextPutAll: operation asString; nextPut: $)
]
