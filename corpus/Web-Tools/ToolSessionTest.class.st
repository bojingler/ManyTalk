"The tool protocol over a RecordingConnection: evaluation replies, error replies, unknown operations, malformed requests, the transcript fan-out of ADR-011 H.5 (the session as the consumer of a SharedQueue the test feeds in the server's role, from what Transcript privateTake answers), the read-only browsing operations code.packages, code.classes, code.class, code.protocols and code.source (happy path and notFound for each), lifecycle.self and the diagnostics of diag.processes. The evaluation tests are the first-light tests of M1: they need the compiler bridge."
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

{ #category : #support }
ToolSessionTest >> offer: aString through: aServerConnection [
	"The server's turn of ADR-011 H.5 for one piece of text: offered to the record, which takes it when its session is subscribed."
	^ aServerConnection offerTranscript: aString
]

{ #category : #tests }
ToolSessionTest >> testPushesTranscriptOutputWhileSubscribed [
	"The fan-out of ADR-011 H.5 driven step by step in one process: the session is the consumer
	of a SharedQueue and writes its subscription to the control cells; the test plays the
	server, taking what the host device accumulated (Transcript privateTake) and offering it
	through a ServerConnection record, which feeds the queue of a subscribed session only. One
	transcript.output event carries 'first light'; 'unheard' is written while unsubscribed."
	| serverQueue control record session replies events |
	serverQueue := SharedQueue new: 8.
	control := SharedStorage size: 2 initial: nil.
	record := ServerConnection onHandle: 0 queue: serverQueue control: control.
	session := ToolSession on: connection.
	session transcriptQueue: (SharedQueue on: serverQueue reference) control: control.
	Transcript privateTake.
	connection queue: '{"id": 1, "op": "transcript.subscribe", "args": {}}'.
	session step.
	self assert: record isSubscribed.
	connection queue: '{"id": 2, "op": "eval.evaluate", "args": {"source": "Transcript show: ''first light''"}}'.
	session step.
	self assert: (self offer: Transcript privateTake through: record).
	self assert: session pump.
	connection queue: '{"id": 3, "op": "transcript.unsubscribe", "args": {}}'.
	session step.
	self deny: record isSubscribed.
	connection queue: '{"id": 4, "op": "eval.evaluate", "args": {"source": "Transcript show: ''unheard''"}}'.
	session step.
	self deny: (self offer: Transcript privateTake through: record).
	self assert: session pump.
	self deny: session step.
	replies := connection sentObjects.
	self assert: ((replies at: 1) at: 'result') equals: true.
	events := replies select: [:each | each includesKey: 'event'].
	self assert: events size equals: 1.
	self assert: ((events at: 1) at: 'event') equals: 'transcript.output'.
	self assert: ((((events at: 1) at: 'data') at: 'text') includesSubstring: 'first light').
	self assert: (replies select: [:each | each includesKey: 'id']) size equals: 4
]

{ #category : #tests }
ToolSessionTest >> testDropsQueuedOutputOnceUnsubscribed [
	"Text queued before the session unsubscribed is dropped at the next pump, and a session whose connection is gone reports it from pump."
	| serverQueue control session |
	serverQueue := SharedQueue new: 4.
	control := SharedStorage size: 2 initial: nil.
	session := ToolSession on: connection.
	session transcriptQueue: (SharedQueue on: serverQueue reference) control: control.
	connection queue: '{"id": 1, "op": "transcript.subscribe", "args": {}}'.
	session step.
	serverQueue nextPut: 'late'.
	session unsubscribeTranscript.
	self assert: session pump.
	self assert: (connection sentObjects select: [:each | each includesKey: 'event']) isEmpty.
	session subscribeTranscript.
	serverQueue nextPut: 'gone'.
	connection close.
	self deny: session pump.
	self deny: session isSubscribed.
	self deny: ((control at: 2) == true)
]

{ #category : #tests }
ToolSessionTest >> testListsProcessesAsDiagnostics [
	"diag.processes answers what RuntimeDiagnostics answers, as the page expects it: one row per process with the seven keys, the running one being this test's process in the default pool, and the ten ledger counts under their names (section 31; ADR-011 H.10)."
	| result rows mine ledger |
	result := (self replyTo: '{"id": 1, "op": "diag.processes", "args": {}}') at: 'result'.
	rows := result at: 'processes'.
	self assert: rows size >= 1.
	mine := rows detect: [ :each | (each at: 'state') = 'running' ] ifNone: [ nil ].
	self assert: mine notNil.
	self assert: (mine at: 'pid') > 0.
	self assert: (mine at: 'steps') > 0.
	self assert: (mine at: 'waitKind') isNil.
	self assert: (mine at: 'band') isInteger.
	self assert: 'default' equals: (mine at: 'pool').
	self assert: (mine includesKey: 'name').
	self assert: 7 equals: mine size.
	ledger := result at: 'ledger'.
	self assert: ledger size equals: 10.
	self assert: (ledger at: 'children') >= 1.
	self assert: (ledger at: 'childrenCapacity') >= (ledger at: 'children').
	self assert: (ledger at: 'regions') >= 1.
	self assert: (ledger includesKey: 'sharedStorages')
]

{ #category : #tests }
ToolSessionTest >> testAnswersTheSessionsOwnLifecycleFacts [
	"lifecycle.self answers the name and priority of the session's own process and nothing else (section 8.11.7)."
	| result |
	result := (self replyTo: '{"id": 1, "op": "lifecycle.self", "args": {}}') at: 'result'.
	self assert: result size equals: 2.
	self assert: (result at: 'name') equals: Processor activeProcess name.
	self assert: (result at: 'priority') equals: Processor activeProcess priority
]

{ #category : #support }
ToolSessionTest >> replyTo: aRequestString [
	"The one reply to aRequestString, over a fresh connection (a RecordingConnection closes once its queue runs out)."
	connection := RecordingConnection new.
	connection queue: aRequestString.
	^ self runSession at: 1
]

{ #category : #support }
ToolSessionTest >> entryNamed: aName in: anArray [
	^ anArray detect: [ :each | (each at: 'name') = aName ] ifNone: [ nil ]
]

{ #category : #support }
ToolSessionTest >> assertNamesAscending: anArray [
	2 to: anArray size do: [ :index |
		self assert: ((anArray at: index - 1) at: 'name') < ((anArray at: index) at: 'name') ]
]

{ #category : #tests }
ToolSessionTest >> testListsPackagesSortedByName [
	| result numbers |
	result := (self replyTo: '{"id": 1, "op": "code.packages", "args": {}}') at: 'result'.
	self assert: result size > 10.
	self assertNamesAscending: result.
	numbers := self entryNamed: 'Kernel-Numbers' in: result.
	self assert: numbers notNil.
	self assert: (numbers at: 'classes') >= 6.
	self assert: (self entryNamed: 'Web-Tools' in: result) notNil
]

{ #category : #tests }
ToolSessionTest >> testListsTheClassesOfAPackage [
	| result integer fraction |
	result := (self replyTo: '{"id": 1, "op": "code.classes", "args": {"package": "Kernel-Numbers"}}') at: 'result'.
	self assertNamesAscending: result.
	integer := self entryNamed: 'Integer' in: result.
	self assert: (integer at: 'superclass') equals: 'Number'.
	self assert: (integer at: 'kind') equals: 'abstract'.
	self assert: (integer at: 'category') equals: 'Kernel-Numbers'.
	fraction := self entryNamed: 'Fraction' in: result.
	self assert: (fraction at: 'kind') equals: 'value'.
	self assert: (self entryNamed: 'ToolSession' in: result) isNil
]

{ #category : #tests }
ToolSessionTest >> testReportsUnknownPackagesAndMissingArguments [
	| replies |
	connection queue: '{"id": 1, "op": "code.classes", "args": {"package": "Nope-Nothing"}}'.
	connection queue: '{"id": 2, "op": "code.classes", "args": {}}'.
	connection queue: '{"id": 3, "op": "code.class", "args": {"name": 7}}'.
	connection queue: '{"id": 4, "op": "code.protocols", "args": {"class": "Integer", "side": "both"}}'.
	connection queue: '{"id": 5, "op": "code.source", "args": {"class": "Integer", "side": "instance"}}'.
	replies := self runSession.
	self assert: replies size equals: 5.
	self assert: (((replies at: 1) at: 'error') at: 'tag') equals: 'notFound'.
	self assert: (((replies at: 2) at: 'error') at: 'tag') equals: 'badRequest'.
	self assert: (((replies at: 3) at: 'error') at: 'tag') equals: 'badRequest'.
	self assert: (((replies at: 4) at: 'error') at: 'tag') equals: 'badRequest'.
	self assert: (((replies at: 5) at: 'error') at: 'tag') equals: 'badRequest'.
	self assert: ((replies at: 5) at: 'id') equals: 5
]

{ #category : #tests }
ToolSessionTest >> testDescribesAValueClass [
	| result |
	result := (self replyTo: '{"id": 1, "op": "code.class", "args": {"name": "Fraction"}}') at: 'result'.
	self assert: (result at: 'name') equals: 'Fraction'.
	self assert: (result at: 'superclass') equals: 'Number'.
	self assert: (result at: 'package') equals: 'Kernel-Numbers'.
	self assert: (result at: 'kind') equals: 'value'.
	self assert: (result at: 'comment') size > 0.
	self assert: (result at: 'fields') equals: #('numerator' 'denominator').
	self assert: (result at: 'equalityKey') equals: #('numerator' 'denominator').
	self assert: (result at: 'domain') equals: 'numeric'.
	self assert: ((result at: 'definition') includesSubstring: '#name : #Fraction').
	self assert: ((result at: 'definition') includesSubstring: '#fields : [ #numerator, #denominator ]').
	self assert: ((result at: 'definition') includesSubstring: '#category : ''Kernel-Numbers''').
	self deny: (result includesKey: 'escapeSchema')
]

{ #category : #tests }
ToolSessionTest >> testDescribesAnExceptionClass [
	| result schema |
	result := (self replyTo: '{"id": 1, "op": "code.class", "args": {"name": "ZeroDivide"}}') at: 'result'.
	self assert: (result at: 'kind') equals: 'identity'.
	self assert: (result at: 'instanceVariableNames') equals: #('dividend').
	self assert: (result at: 'classVariableNames') equals: #().
	schema := result at: 'escapeSchema'.
	self assert: (schema at: 'tag') equals: 'ZeroDivide'.
	self assert: (schema at: 'delivery') equals: 'typed'.
	self assert: ((schema at: 'fields') at: 'dividend') equals: 'completedValue'.
	self assert: ((schema at: 'omissions') at: 'signalContext') equals: 'nil'.
	self assert: ((result at: 'definition') includesSubstring: '#escapeSchema : { #tag : #ZeroDivide, #delivery : #typed').
	self deny: (result includesKey: 'fields')
]

{ #category : #tests }
ToolSessionTest >> testReportsUnknownClasses [
	| reply |
	reply := self replyTo: '{"id": 9, "op": "code.class", "args": {"name": "NoSuchClassAnywhere"}}'.
	self assert: (reply at: 'id') equals: 9.
	self assert: ((reply at: 'error') at: 'tag') equals: 'notFound'.
	self assert: (((self replyTo: '{"id": 10, "op": "code.protocols", "args": {"class": "NoSuchClassAnywhere"}}') at: 'error') at: 'tag') equals: 'notFound'
]

{ #category : #tests }
ToolSessionTest >> testListsProtocolsWithSortedSelectors [
	| result arithmetic classSide |
	result := (self replyTo: '{"id": 1, "op": "code.protocols", "args": {"class": "Integer", "side": "instance"}}') at: 'result'.
	self assertNamesAscending: result.
	arithmetic := self entryNamed: 'arithmetic' in: result.
	self assert: ((arithmetic at: 'selectors') includes: '+').
	self assert: ((arithmetic at: 'selectors') includes: 'gcd:').
	self assert: ((arithmetic at: 'selectors') indexOf: '+') < ((arithmetic at: 'selectors') indexOf: 'gcd:').
	classSide := (self replyTo: '{"id": 2, "op": "code.protocols", "args": {"class": "TestCase", "side": "class"}}') at: 'result'.
	self assert: (((self entryNamed: 'running' in: classSide) at: 'selectors') includes: 'run')
]

{ #category : #tests }
ToolSessionTest >> testAnswersMethodSources [
	| var result pragmas |
	result := (self replyTo: '{"id": 1, "op": "code.source", "args": {"class": "Integer", "side": "instance", "selector": "+"}}') at: 'result'.
	self assert: ((result at: 'source') beginsWith: '+ aNumber').
	self assert: (result at: 'category') equals: 'arithmetic'.
	self assert: (result at: 'primitive') equals: 'integerArithmetic'.
	self assert: (result at: 'pragmas') equals: #().
	result := (self replyTo: '{"id": 2, "op": "code.source", "args": {"class": "ValueEqualityTest", "side": "instance", "selector": "testIdenticalFieldsUnequal"}}') at: 'result'.
	self assert: (result at: 'primitive') isNil.
	pragmas := result at: 'pragmas'.
	self assert: pragmas size equals: 1.
	self assert: ((pragmas at: 1) at: 'selector') equals: 'conforms:'.
	self assert: ((pragmas at: 1) at: 'arguments') equals: #('''F-34.3-047''').
	result := (self replyTo: '{"id": 3, "op": "code.source", "args": {"class": "TestCase", "side": "class", "selector": "run"}}') at: 'result'.
	self assert: ((result at: 'source') beginsWith: 'run')
]

{ #category : #tests }
ToolSessionTest >> testReportsUnknownSelectors [
	| reply |
	reply := self replyTo: '{"id": 4, "op": "code.source", "args": {"class": "Integer", "side": "instance", "selector": "noSuchSelector"}}'.
	self assert: ((reply at: 'error') at: 'tag') equals: 'notFound'.
	self assert: (((reply at: 'error') at: 'text') includesSubstring: 'Integer')
]
