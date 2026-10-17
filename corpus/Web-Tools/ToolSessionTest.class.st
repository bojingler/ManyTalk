"The tool protocol over a RecordingConnection: evaluation replies, error replies, unknown operations, malformed requests, and transcript events. The evaluation tests are the first-light tests of M1: they need the compiler bridge and the Transcript listener protocol."
Class {
	#name : #ToolSessionTest,
	#superclass : #TestCase,
	#instVars : [ 'connection' ],
	#category : 'Web-Tools'
}

{ #category : #running }
ToolSessionTest >> setUp [
	connection := RecordingConnection new
]

{ #category : #support }
ToolSessionTest >> runSession [
	(ToolSession on: connection) run.
	^ connection sentObjects
]

{ #category : #tests }
ToolSessionTest >> testEvaluatesAndAnswersThePrintString [
	| replies reply |
	connection queue: '{"id": 1, "op": "eval.evaluate", "args": {"source": "3 + 4"}}'.
	replies := self runSession.
	self assert: replies size equals: 1.
	reply := replies at: 1.
	self assert: (reply at: 'id') equals: 1.
	self assert: ((reply at: 'result') at: 'printString') equals: '7'.
	self assert: ((reply at: 'result') at: 'className') size > 0.
	self deny: (reply includesKey: 'error')
]

{ #category : #tests }
ToolSessionTest >> testReportsFailedEvaluations [
	| reply |
	connection queue: '{"id": 2, "op": "eval.evaluate", "args": {"source": "1 / 0"}}'.
	reply := self runSession at: 1.
	self assert: (reply at: 'id') equals: 2.
	self assert: ((reply at: 'error') at: 'tag') equals: 'evaluationFailed'.
	self assert: ((reply at: 'error') at: 'text') size > 0.
	self deny: (reply includesKey: 'result')
]

{ #category : #tests }
ToolSessionTest >> testReportsUnknownOperationsAndBadRequests [
	| replies |
	connection queue: '{"id": 3, "op": "nope.nothing", "args": {}}'.
	connection queue: 'this is not JSON'.
	connection queue: '{"id": 5, "op": 7}'.
	connection queue: '{"id": 6, "op": "eval.evaluate", "args": {}}'.
	connection queue: '[1, 2]'.
	replies := self runSession.
	self assert: replies size equals: 5.
	self assert: (((replies at: 1) at: 'error') at: 'tag') equals: 'unknownOperation'.
	self assert: ((replies at: 1) at: 'id') equals: 3.
	self assert: (((replies at: 2) at: 'error') at: 'tag') equals: 'badRequest'.
	self assert: ((replies at: 2) at: 'id') isNil.
	self assert: (((replies at: 3) at: 'error') at: 'tag') equals: 'badRequest'.
	self assert: ((replies at: 3) at: 'id') equals: 5.
	self assert: (((replies at: 4) at: 'error') at: 'tag') equals: 'badRequest'.
	self assert: (((replies at: 5) at: 'error') at: 'tag') equals: 'badRequest'
]

{ #category : #tests }
ToolSessionTest >> testAnswersPings [
	connection queue: '{"id": 4, "op": "session.ping", "args": {}}'.
	self assert: ((self runSession at: 1) at: 'result') equals: 'pong'
]

{ #category : #tests }
ToolSessionTest >> testPushesTranscriptOutputWhileSubscribed [
	| replies events |
	connection queue: '{"id": 1, "op": "transcript.subscribe", "args": {}}'.
	connection queue: '{"id": 2, "op": "eval.evaluate", "args": {"source": "Transcript show: ''first light''"}}'.
	connection queue: '{"id": 3, "op": "transcript.unsubscribe", "args": {}}'.
	connection queue: '{"id": 4, "op": "eval.evaluate", "args": {"source": "Transcript show: ''unheard''"}}'.
	replies := self runSession.
	self assert: ((replies at: 1) at: 'result') equals: true.
	events := replies select: [:each | each includesKey: 'event'].
	self assert: events size equals: 1.
	self assert: ((events at: 1) at: 'event') equals: 'transcript.output'.
	self assert: (((events at: 1) at: 'data') at: 'text') equals: 'first light'.
	self assert: (replies select: [:each | each includesKey: 'id']) size equals: 4
]
