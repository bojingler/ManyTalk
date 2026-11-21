"One MCP workspace as the endpoint keeps it (ADR-035 C.4, the administrator's decision D119 question 10; slice WS-MC1a): a durable tool session (D42's two processes) whose connection is an in-image channel (McpChannel), opened and closed by handle. I am the endpoint's side of it, process-owned: the handle (w and 16 hex digits of operating-system entropy: a name, not a capability), the name, the session's number, the queues — the inbox the endpoint puts the tool protocol's requests on, the outbox it takes the replies from, the request queue it hands the session SessionRequests through (the cancel of its evaluation) — and the control cell (cell 1 the state, 2 the front process's pid, 3 the pid of the running evaluation, which the evaluator records, 4 the handle, the evaluator's origin, and since slice WS-MC2 a test run's progress, which the evaluator writes while it runs one — 5 the tests done, 6 the tests selected, 7 the running test's name, 8 to 11 the tests passed, failed, erred and skipped so far, the partial counts of a run its cap or a cancel ends; the endpoint clears them before it sends a run (clearTestProgress); ADR-035 E.4; since slice WS-K31 the evaluator writes the tests done after the name — at a test's end the next test's — and the endpoint reads them before it), and what the endpoint keeps of the front process's Task: its observation and its cancellation capability, which any later process of the endpoint may use (as ServerConnection keeps them).

The front process is spawned as a Task (serveNumber:handle:name:inbox:outbox:requests:control:sourcesWriter:): named 'session <number> mcp <name>' (ToolSession class >> processNameFor:role:name:), it records its pid, builds the channel and a ToolSession made a workspace (beWorkspace:named:) and durable (serveAs:token:queue:control:, which spawns the evaluator actor 'session <number> evaluations'), with no grace period: once the channel ends, the session retires as soon as no evaluation runs. Only values, shared references and the sources writer's reference cross into it.

The calls. One call at a time is in the session (current): the evaluator answers one request at a time anyway, so a second evaluate waits for the first (E.4), and a call still queued is cancelled by dropping it. A call is sent as one to four requests (the inspect tool reads four operations), each with an id of the endpoint's, and is answered when all their replies are back. lastUsed is the monotonic time of the last call naming me, from which the idle close counts; changes are the change records made elsewhere since my last reply (C.4), at most changesLimit, the oldest dropped and counted."
Class {
	#name : #McpWorkspace,
	#superclass : #IdentityObject,
	#instVars : [ 'handle', 'name', 'number', 'inbox', 'outbox', 'requests', 'control', 'observation', 'cancellation', 'lastUsed', 'queue', 'current', 'changes', 'droppedChanges', 'closed', 'opened' ],
	#category : 'Mcp-Server'
}

{ #category : #constants }
McpWorkspace class >> endMark [
	"What the endpoint puts on the inbox to end the channel: an Integer, which is no request text (a Symbol would be one: Symbol is a String)."
	^ 0
]

{ #category : #constants }
McpWorkspace class >> changesLimit [
	"How many change records made elsewhere a workspace keeps for its next reply."
	^ 100
]

{ #category : #constants }
McpWorkspace class >> nameLimit [
	"The longest workspace name kept, in characters."
	^ 40
]

{ #category : #'instance creation' }
McpWorkspace class >> newHandle [
	"A fresh handle: w and 16 hex digits of operating-system entropy (ADR-035 C.4)."
	^ 'w', (Hex encode: (SystemEntropy bytes: 8))
]

{ #category : #'instance creation' }
McpWorkspace class >> safeName: aStringOrNil number: anInteger [
	"The name a workspace keeps: the caller's, its characters outside letters, digits, space, '-', '_' and '.' replaced by '_', cut at nameLimit — or the number when none is given (ADR-035 C.4: the name the caller gave or a number). It becomes part of a process name, so it carries nothing else."
	| text |
	(aStringOrNil isNil or: [ aStringOrNil trimmed isEmpty ]) ifTrue: [ ^ anInteger printString ].
	text := aStringOrNil trimmed collect: [ :each |
		(each isLetter or: [ each isDigit or: [ ' -_.' includes: each ] ]) ifTrue: [ each ] ifFalse: [ $_ ] ].
	^ text size > self nameLimit ifTrue: [ text copyFrom: 1 to: self nameLimit ] ifFalse: [ text ]
]

{ #category : #'instance creation' }
McpWorkspace class >> open: aNumber named: aName sourcesWriter: aWriterOrNil [
	"Open a workspace: its queues and control cell, its handle, and the Task of its front process (serveNumber:...), spawned by the calling process — the endpoint's."
	^ self basicNew setNumber: aNumber name: aName; spawnWith: aWriterOrNil
]

{ #category : #serving }
McpWorkspace class >> serveNumber: aNumber handle: aHandle name: aName inbox: anInbox outbox: anOutbox requests: aRequestQueue control: aControl sourcesWriter: aWriterOrNil [
	"The body of a workspace's front process (ADR-035 C.4): name the process, record its pid in the control cell, and run a ToolSession over the channel as an MCP workspace's durable session until it retires."
	| session |
	Processor activeProcess name: (ToolSession processNameFor: aNumber role: #mcp name: aName).
	aControl at: 1 put: #session.
	aControl at: 2 put: ConnectionTask activeProcessPid.
	session := ToolSession on: (McpChannel inbox: anInbox outbox: anOutbox).
	session beWorkspace: aHandle named: aName.
	session sourcesWriter: aWriterOrNil.
	session graceMillis: 0.
	session serveAs: aNumber token: SessionToken generate queue: (SharedQueue on: aRequestQueue) control: aControl.
	session run.
	^ nil
]

{ #category : #initialization }
McpWorkspace >> setNumber: aNumber name: aName [
	number := aNumber.
	name := aName.
	handle := self class newHandle.
	queue := OrderedCollection new.
	changes := OrderedCollection new.
	droppedChanges := 0.
	closed := false.
	opened := SystemClock monotonicMillis.
	lastUsed := opened
]

{ #category : #initialization }
McpWorkspace >> spawnWith: aWriterOrNil [
	"Make the queues and the control cell, and spawn the front process's Task, keeping its observation and cancellation capability."
	| task inboxReference outboxReference requestsReference controlReference sessionNumber sessionHandle sessionName |
	inbox := SharedQueue new: 64.
	outbox := SharedQueue new: 256.
	requests := SharedQueue new: 16.
	control := SharedStorage size: 11 initial: nil.
	control at: 1 put: #request.
	control at: 4 put: handle.
	inboxReference := inbox reference.
	outboxReference := outbox reference.
	requestsReference := requests reference.
	controlReference := control.
	sessionNumber := number.
	sessionHandle := handle.
	sessionName := name.
	task := Task execute: [
		McpWorkspace
			serveNumber: sessionNumber
			handle: sessionHandle
			name: sessionName
			inbox: inboxReference
			outbox: outboxReference
			requests: requestsReference
			control: controlReference
			sourcesWriter: aWriterOrNil ].
	observation := task observation.
	cancellation := task cancellation
]

{ #category : #accessing }
McpWorkspace >> handle [
	^ handle
]

{ #category : #accessing }
McpWorkspace >> name [
	^ name
]

{ #category : #accessing }
McpWorkspace >> number [
	"The session's number, which the Processes view shows."
	^ number
]

{ #category : #accessing }
McpWorkspace >> processName [
	"The front process's name: the session row of the Processes view."
	^ ToolSession processNameFor: number role: #mcp name: name
]

{ #category : #accessing }
McpWorkspace >> evaluatorName [
	"The evaluator actor's name, as a tab's evaluator is named."
	^ ToolSession evaluatorNameFor: number
]

{ #category : #accessing }
McpWorkspace >> outbox [
	"The endpoint's side of the outbox: the replies and pushes of the session."
	^ outbox
]

{ #category : #accessing }
McpWorkspace >> evaluationPid [
	"The pid of the process running the workspace's evaluation now, as its evaluator recorded it, or nil."
	^ control at: 3
]

{ #category : #'test runs' }
McpWorkspace >> testsDone [
	"How many tests the running test run has done, as its evaluator wrote it (control cell 5), or nil."
	^ control at: 5
]

{ #category : #'test runs' }
McpWorkspace >> testsSelected [
	"How many tests the running test run selected (control cell 6), or nil."
	^ control at: 6
]

{ #category : #'test runs' }
McpWorkspace >> testCounts [
	"{ passed. failed. errors. skipped } of the running or the last test run so far (control cells 8 to 11), or nil before its first test ended."
	(control at: 8) isNil ifTrue: [ ^ nil ].
	^ Array with: (control at: 8) with: (control at: 9) with: (control at: 10) with: (control at: 11)
]

{ #category : #'test runs' }
McpWorkspace >> clearTestProgress [
	"Before a test run is sent: the progress cells of an earlier run cleared (5 to 11), so that what the endpoint reads is this run's."
	5 to: 11 do: [ :index | control at: index put: nil ]
]

{ #category : #'test runs' }
McpWorkspace >> runningTest [
	"The name of the test the running test run runs now (control cell 7), Package.Class>>selector, or nil."
	^ control at: 7
]

{ #category : #accessing }
McpWorkspace >> control [
	"The control cell, a SharedStorage, from whose third cell the listener of browser tabs on this image reads the running evaluation's pid (McpEndpoint >> announce:; slice WS-MC1b)."
	^ control
]

{ #category : #accessing }
McpWorkspace >> sessionPid [
	"The front process's pid, once it recorded it."
	^ control at: 2
]

{ #category : #accessing }
McpWorkspace >> lastUsed [
	^ lastUsed
]

{ #category : #accessing }
McpWorkspace >> touch [
	"A call named me: the idle time starts again."
	lastUsed := SystemClock monotonicMillis
]

{ #category : #accessing }
McpWorkspace >> queue [
	"The calls waiting for the session, oldest first."
	^ queue
]

{ #category : #accessing }
McpWorkspace >> current [
	"The call in the session now, or nil."
	^ current
]

{ #category : #accessing }
McpWorkspace >> current: aCallOrNil [
	current := aCallOrNil
]

{ #category : #testing }
McpWorkspace >> isClosed [
	^ closed
]

{ #category : #testing }
McpWorkspace >> isBusy [
	"Whether a call of mine is in the session or waits for it, or an evaluation runs."
	^ current notNil or: [ queue notEmpty or: [ self evaluationPid notNil ] ]
]

{ #category : #testing }
McpWorkspace >> isIdleFor: milliseconds [
	"Whether no call named me and nothing of mine ran for milliseconds."
	^ self isBusy not and: [ SystemClock monotonicMillis - lastUsed >= milliseconds ]
]

{ #category : #testing }
McpWorkspace >> hasEnded [
	"Whether the front process has ended — closed, retired or failed."
	^ observation isPending not
]

{ #category : #requests }
McpWorkspace >> send: aRequestText [
	"Put one request of the tool protocol on the inbox."
	inbox nextPut: aRequestText
]

{ #category : #requests }
McpWorkspace >> cancelEvaluationIn: aPid [
	"Hand the session the cancel of its evaluation running in aPid, as the listener hands a tab's session one (SessionRequest #cancelEvaluation): the session cancels it through the request it made. Answers whether it was handed (false while the queue is full)."
	requests isFull ifTrue: [ ^ false ].
	requests nextPut: (SessionRequest cancelEvaluation: aPid).
	^ true
]

{ #category : #changes }
McpWorkspace >> noteChange: aDescription [
	"Keep a change made elsewhere for my next reply, dropping the oldest beyond changesLimit."
	changes addLast: aDescription.
	changes size > self class changesLimit ifTrue: [
		changes removeFirst.
		droppedChanges := droppedChanges + 1 ]
]

{ #category : #changes }
McpWorkspace >> takeChanges [
	"The changes made elsewhere since my last reply, as { changes. dropped }, and forget them."
	| taken dropped |
	taken := changes asArray.
	dropped := droppedChanges.
	changes := OrderedCollection new.
	droppedChanges := 0.
	^ { taken. dropped }
]

{ #category : #lifecycle }
McpWorkspace >> end [
	"End the channel: the session detaches, and retires as soon as no evaluation runs; closed from now on."
	closed := true.
	inbox isFull ifFalse: [ inbox nextPut: self class endMark ]
]

{ #category : #lifecycle }
McpWorkspace >> cancelTask [
	"Cancel the front process (the capability the spawn issued): its run's ensure: closes the evaluator actor, an evaluation it runs with it (ADR-017 E.2)."
	closed := true.
	cancellation cancel
]

{ #category : #printing }
McpWorkspace >> printOn: aStream [
	aStream nextPutAll: 'an McpWorkspace('; nextPutAll: name; nextPutAll: ' session '; print: number; nextPut: $)
]
