"One MCP workspace as the endpoint keeps it (ADR-035 C.4, the administrator's decision D119 question 10; slice WS-MC1a): a durable tool session (D42's two processes) whose connection is an in-image channel (McpChannel), opened and closed by handle. I am the endpoint's side of it, process-owned: the handle (w and 16 hex digits of operating-system entropy: a name, not a capability), the name, the session's number, the queues — the inbox the endpoint puts the tool protocol's requests on, the outbox it takes the replies from, the request queue it hands the session SessionRequests through (the cancel of its evaluation) — and the control cell (cell 1 the state, 2 the front process's pid, 3 the pid of the running evaluation, which the evaluator records, 4 the handle, the evaluator's origin, and since slice WS-MC2 a test run's progress, which the evaluator writes while it runs one — 5 the tests done, 6 the tests selected, 7 the running test's name, 8 to 11 the tests passed, failed, erred and skipped so far, the partial counts of a run its cap or a cancel ends; since slice WS-LIM 12 the tests a run has left still running, as JSON text; the endpoint clears them before it sends a run (clearTestProgress); ADR-035 E.4; since slice WS-K31 the evaluator writes the tests done after the name — at a test's end the next test's — and the endpoint reads them before it; and 13 the text of an error that came up in a cancelled evaluation before it had ended, which the front process adds to its answer; slice WS-LIM), and what the endpoint keeps of the front process's Task: its observation and its cancellation capability, which any later process of the endpoint may use (as ServerConnection keeps them).

The front process is spawned as a Task (serveNumber:handle:name:inbox:outbox:requests:control:sourcesWriter:cancelGrace:): named 'session <number> mcp <name>' (ToolSession class >> processNameFor:role:name:), it records its pid, builds the channel and a ToolSession made a workspace (beWorkspace:named:) and durable (serveAs:token:queue:control:, which spawns the evaluator actor 'session <number> evaluations'), with no grace period: once the channel ends, the session retires as soon as no evaluation runs. Only values, shared references and the sources writer's reference cross into it.

The calls. One call at a time is in the session (current): the evaluator answers one request at a time anyway, so a second evaluate waits for the first (E.4), and a call still queued is cancelled by dropping it. A call is sent as one request or several (the inspect tool reads four operations, release has one for each handle), each with an id of the endpoint's, and is answered when all their replies are back; a cancel is for all of them (cancelRequestsOf:; slice WS-LIM).

An evaluation that waits at its error (D243) has answered its call, so no call of mine is in the session, and I am busy all the same: its turn's pid stands in the control cell. I keep what the session told of the wait last (noteWaiting:, waitingNow), for image_info and for an agent that has lost the reply, and how the last wait ended that no call was open for (noteEnd:, endOf:). lastUsed is the monotonic time of the last call naming me, from which the idle close counts.

The dependency registry (ADR-035 K.2, K.4; the administrator's decision D140; slice WS-MV3). I am a dependent of the image's code: my dependent (CodeDependent workspace: my handle — the owner word of my tool requests, ToolSession >> writer —) is told through my notice queue, which holds CodeDependent noticeLimit undelivered notices and counts what it misses by a gap mark. The endpoint registers what my reads read and what watch names, drains the queue at every slice (takeNotices:) into my pending notices — at most CodeDependent noticeLimit, the rest counted (noticesMore) and told as one notice that more of what I took into account changed —, and a reply to a call naming me heads them: that delivers them (deliver:), K.4 item 1. They replace C.4's changes made elsewhere, which named every change of anyone else (toolset 1): a notice names a change of what I registered, and a gap of the endpoint's feed comes as a gap notice. The client is the Claude Code session that opened me (open_workspace's client, the workflow skill's ${CLAUDE_SESSION_ID}): a name the model passes, no credential — it chooses which workspaces the hook's notices tool counts, nothing else. My watch task (watch_changes) and my approval task (a write answered as a task awaiting the user, during which my other writes are refused awaitingApproval) are at most one each.

The writer (the administrator's decision D144; slice WS-MV7): my client — the Claude Code session that opened me, a UUID, bound over stdio to the session the plugin's prompt hook names — decides which writer my changes are; the notices and the base stay mine. Since slice WS-MV8 (the administrator's decision D146) the endpoint's one writer name for all of one's Claude Code sessions decides it instead where it was given one (McpEndpoint >> writerClientOf:), my client still naming my session for the hook's count and the channel's binding.

My queues are quick ones, for one producer and one consumer: inbox and requests are put into by the endpoint's process, to which I belong, and read by the front process, whose ToolSession and McpChannel alone have them; outbox goes the other way; and the notices are put by SystemChangeNotifier, whose CodeRegistry has the reference, one turn at a time, and taken by the endpoint."
Class {
	#name : #McpWorkspace,
	#superclass : #IdentityObject,
	#instVars : [ 'handle', 'name', 'number', 'inbox', 'outbox', 'requests', 'control', 'observation', 'cancellation', 'lastUsed', 'queue', 'current', 'closed', 'opened', 'client', 'dependent', 'noticeQueue', 'notices', 'noticesMore', 'watchTask', 'approvalTask', 'lowSpaceTold', 'lastRequestId', 'stillRunning', 'waiting', 'waitingUntil', 'waitNumber', 'ended', 'othersMore', 'diskTold', 'diskShown' ],
	#category : 'Mcp-Server'
}

{ #category : #constants }
McpWorkspace class >> endMark [
	"What the endpoint puts on the inbox to end the channel: an Integer, which is no request text (a Symbol would be one: Symbol is a String)."
	^ 0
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
	"The name a workspace keeps: the caller's, its characters outside A to Z in either case, digits, space, '-', '_' and '.' replaced by '_', cut at nameLimit — or the number when none is given (ADR-035 C.4: the name the caller gave or a number). It becomes part of a process name, so it carries nothing else."
	| text |
	(aStringOrNil isNil or: [ aStringOrNil trimmed isEmpty ]) ifTrue: [ ^ anInteger printString ].
	text := aStringOrNil trimmed collect: [ :each |
		((each codePoint < 128 and: [ each isAlphaNumeric ]) or: [ ' -_.' includes: each ]) ifTrue: [ each ] ifFalse: [ $_ ] ].
	^ text size > self nameLimit ifTrue: [ text copyFrom: 1 to: self nameLimit ] ifFalse: [ text ]
]

{ #category : #'instance creation' }
McpWorkspace class >> open: aNumber named: aName sourcesWriter: aWriterOrNil cancelGrace: millisecondsOrNil [
	"Open a workspace: its queues and control cell, its handle, and the Task of its front process (serveNumber:...), spawned by the calling process — the endpoint's. millisecondsOrNil is what the session gives a cancelled turn to end (ToolSession >> cancelGraceMillis:; slice WS-LIM), nil for its default."
	^ self basicNew setNumber: aNumber name: aName; spawnWith: aWriterOrNil cancelGrace: millisecondsOrNil
]

{ #category : #serving }
McpWorkspace class >> serveNumber: aNumber handle: aHandle name: aName inbox: anInbox outbox: anOutbox requests: aRequestQueue control: aControl sourcesWriter: aWriterOrNil cancelGrace: millisecondsOrNil [
	"The body of a workspace's front process (ADR-035 C.4): name the process, record its pid in the control cell, and run a ToolSession over the channel as an MCP workspace's durable session until it retires."
	| session |
	Processor activeProcess name: (ToolSession processNameFor: aNumber role: #mcp name: aName).
	aControl at: 1 put: #session.
	aControl at: 2 put: ConnectionTask activeProcessPid.
	session := ToolSession on: (McpChannel inbox: anInbox outbox: anOutbox).
	session beWorkspace: aHandle named: aName.
	session sourcesWriter: aWriterOrNil.
	session graceMillis: 0.
	session cancelGraceMillis: millisecondsOrNil.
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
	closed := false.
	opened := SystemClock monotonicMillis.
	lastUsed := opened.
	noticeQueue := SharedQueue new: CodeDependent noticeLimit producers: #one consumers: #one.
	dependent := CodeDependent workspace: handle notifying: noticeQueue reference.
	notices := OrderedCollection new.
	noticesMore := 0.
	othersMore := 0.
	diskTold := 0.
	diskShown := 0.
	lastRequestId := 0
]

{ #category : #initialization }
McpWorkspace >> spawnWith: aWriterOrNil cancelGrace: millisecondsOrNil [
	"Make the queues and the control cell, and spawn the front process's Task, keeping its observation and cancellation capability."
	| task inboxReference outboxReference requestsReference controlReference sessionNumber sessionHandle sessionName |
	inbox := SharedQueue new: 64 producers: #one consumers: #one.
	outbox := SharedQueue new: 256 producers: #one consumers: #one.
	requests := SharedQueue new: 16 producers: #one consumers: #one.
	control := SharedStorage size: 13 initial: nil.
	control at: 1 put: #request.
	control at: 4 put: handle.
	inboxReference := inbox reference.
	outboxReference := outbox reference.
	requestsReference := requests reference.
	controlReference := control.
	sessionNumber := number.
	sessionHandle := handle.
	sessionName := name.
	"Watched before the front process holds a reference (slice WS-K89): whatever it puts is signalled."
	self watchQueues.
	task := Task execute: [
		McpWorkspace
			serveNumber: sessionNumber
			handle: sessionHandle
			name: sessionName
			inbox: inboxReference
			outbox: outboxReference
			requests: requestsReference
			control: controlReference
			sourcesWriter: aWriterOrNil
			cancelGrace: millisecondsOrNil ].
	observation := task observation.
	cancellation := task cancellation.
	"Slice WS-K89: the front process's settlement — retired, cancelled, failed — signals the endpoint. The answer, true when it has settled already, is not needed: the endpoint's next round looks at hasEnded after this, so a settlement before the registration is seen there."
	observation watchSettlement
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
McpWorkspace >> testsStillRunning [
	"The tests the running or the last run cancelled and left, still running then (control cell 12, written by the evaluator as it leaves them; slice WS-LIM), an Array of Dictionaries { test, pid, process }, empty for none."
	^ (control at: 12) ifNil: [ #() ] ifNotNil: [ :text | Json parse: text ]
]

{ #category : #'test runs' }
McpWorkspace >> clearTestProgress [
	"Before a test run is sent: the progress cells of an earlier run cleared (5 to 12), so that what the endpoint reads is this run's."
	5 to: 12 do: [ :index | control at: index put: nil ]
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
McpWorkspace >> send: aRequestText id: anInteger [
	"Put one request of the tool protocol, whose id is anInteger, on the inbox; the ids of my requests ascend."
	lastRequestId := anInteger.
	inbox nextPut: aRequestText
]

{ #category : #requests }
McpWorkspace >> cancelEvaluationIn: aPidOrNil [
	"Hand the session the cancel of what runs in the process aPidOrNil, or of whatever it has for nil, an evaluation that waits at its error too, as the listener hands a tab's session one (SessionRequest #cancelEvaluation): the session cancels every request sent so far that is not answered (ToolSession >> cancelRequestsFrom:through:in:; slice WS-LIM), since a call may be several. Answers whether it was handed (false while the queue is full)."
	requests isFull ifTrue: [ ^ false ].
	requests nextPut: (SessionRequest cancelEvaluation: aPidOrNil through: lastRequestId).
	^ true
]

{ #category : #requests }
McpWorkspace >> cancelRequestsOf: aCall [
	"Hand the session the cancel of aCall, the one it has: of all its requests, whether their turns run, wait or have not been read yet (cancelEvaluationIn:). An evaluation that waited at its error before aCall stays unless aCall has made it go on (D243). Answers whether it was handed."
	requests isFull ifTrue: [ ^ false ].
	requests nextPut: (SessionRequest cancelEvaluation: nil from: aCall requestIds first through: aCall requestIds last).
	^ true
]

{ #category : #waiting }
McpWorkspace >> noteWaiting: aDictionaryOrNil [
	"What the session told of an evaluation of mine that waits at its error, or nil when none does."
	waiting := aDictionaryOrNil.
	waitingUntil := nil.
	aDictionaryOrNil isNil ifTrue: [ ^ self ].
	waitingUntil := SystemClock monotonicMillis + ((aDictionaryOrNil at: 'secondsLeft') * 1000).
	self noteWaitNumber: (aDictionaryOrNil at: 'number')
]

{ #category : #waiting }
McpWorkspace >> noteWaitNumber: anInteger [
	"The number of the wait that the session told last. Kept when a reply says that nothing waits any more: the evaluation may still be on its way out, and its end is that wait's (noteEnd:)."
	waitNumber := anInteger
]

{ #category : #waiting }
McpWorkspace >> waitingNow [
	"What was told of the evaluation that waits, with the seconds that are left now, or nil when none waits for an answer: also while an answer runs, and once the time is up, though the evaluation may not have ended yet."
	| told left |
	waiting isNil ifTrue: [ ^ nil ].
	(current notNil and: [ current kind == #choose ]) ifTrue: [ ^ nil ].
	left := waitingUntil - SystemClock monotonicMillis.
	left <= 0 ifTrue: [ ^ nil ].
	told := waiting copy.
	told at: 'secondsLeft' put: (left + 999) // 1000.
	^ told
]

{ #category : #waiting }
McpWorkspace >> noteEnd: aDictionary [
	"An evaluation of mine ended while no call was open for it, aDictionary with its result or its error: the one that waited last, by its time or a cancel."
	| error |
	waitNumber isNil ifTrue: [ ^ self ].
	error := aDictionary at: 'error' ifAbsent: [ nil ].
	ended := Dictionary new
		at: 'number' put: waitNumber;
		at: 'tag' put: ((error isKindOf: Dictionary) ifTrue: [ error at: 'tag' ifAbsent: [ nil ] ] ifFalse: [ nil ]);
		at: 'text' put: ((error isKindOf: Dictionary) ifTrue: [ error at: 'text' ifAbsent: [ nil ] ] ifFalse: [ nil ]);
		yourself.
	waitNumber := nil.
	self noteWaiting: nil
]

{ #category : #waiting }
McpWorkspace >> endOf: aNumber [
	"How the evaluation ended that waited under aNumber, { number, tag, text }, if it is the last that ended with no call open for it, else nil."
	^ (ended notNil and: [ (ended at: 'number') = aNumber ]) ifTrue: [ ended ] ifFalse: [ nil ]
]

{ #category : #requests }
McpWorkspace >> noteStillRunning: anObject [
	"The stillRunning of an error the session answered with: the turn it gave up (ToolSession >> giveUp:; slice WS-LIM)."
	stillRunning := anObject
]

{ #category : #requests }
McpWorkspace >> hasGivenUp: aPid [
	"Whether the session said of the process aPid that it was asked to stop and still ran (noteStillRunning:) — in a reply's text, so its shape is looked at."
	^ stillRunning isArray and: [ stillRunning anySatisfy: [ :each | (each isKindOf: Dictionary) and: [ (each at: 'pid' ifAbsent: [ nil ]) = aPid ] ] ]
]



{ #category : #notices }
McpWorkspace >> dependent [
	"My dependent in the dependency registry (CodeAspect >> addDependent:base:implicit:)."
	^ dependent
]

{ #category : #notices }
McpWorkspace >> ownerWord [
	"My owner word: 'workspace ' and my handle, as the change journal's writer names my tool requests."
	^ dependent owner
]

{ #category : #notices }
McpWorkspace >> client [
	"The Claude Code session that opened me (open_workspace's client), or nil — since slice WS-MV7 (the administrator's decision D144) the writer my changes are: every workspace of one session is one writer, which overwrites its own code unasked, and without a client I am a writer of my own (McpEndpoint >> writerNameOf:, boundClientOf:)."
	^ client
]

{ #category : #notices }
McpWorkspace >> client: aStringOrNil [
	client := aStringOrNil
]

{ #category : #notices }
McpWorkspace >> takeNotices: aBlock [
	"Drain my notice queue: each item — a triple { aspect kind. change. aspect }, an Integer gap mark, { #dropped. n. nil } — turned into a notice by aBlock (nil to drop it) and kept for my next reply, at most CodeDependent noticeLimit kept, the rest counted. Answers whether anything was taken."
	| var any |
	any := false.
	[ noticeQueue isEmpty ] whileFalse: [ | notice |
		notice := aBlock value: noticeQueue next.
		any := true.
		notice isNil ifFalse: [ self addNotice: notice ] ].
	^ any
]

{ #category : #notices }
McpWorkspace >> addNotice: aNotice [
	"Keep aNotice for my next reply; beyond CodeDependent noticeLimit counted instead — but a low-space notice, of which I hold one at most (McpEndpoint >> tellLowSpace:to: replaces it), which is kept whatever I hold, so that its state is told and it is never counted as a change of code (slice WS-LS4; RV-LS's note 1)."
	((#('lowSpace' 'disk') includes: (aNotice at: 'kind' ifAbsent: [ nil ])) not and: [ notices size >= CodeDependent noticeLimit ])
		ifTrue: [
			noticesMore := noticesMore + 1.
			(self isOfTheDisk: aNotice) ifFalse: [ othersMore := othersMore + 1 ] ]
		ifFalse: [ notices addLast: aNotice ]
]

{ #category : #notices }
McpWorkspace >> isOfTheDisk: aNotice [
	"Whether aNotice tells of files that differ from the image, which is as it was."
	^ (aNotice at: 'kind' ifAbsent: [ nil ]) = 'disk' or: [ (aNotice at: 'onDisk' ifAbsent: [ false ]) == true ]
]

{ #category : #notices }
McpWorkspace >> diskTold [
	"The number of the latest event on disk (SourcesWriter >> filesOnDisk) that a delivered notice of many files at once told me of."
	^ diskTold
]

{ #category : #notices }
McpWorkspace >> showDisk: aNoticeOrNil through: anInteger [
	"Keep aNoticeOrNil, a notice of many files that changed at once as they are now, in place of the one that wasn't delivered yet: it tells of the events on disk up to anInteger. With nil there is nothing to tell."
	self dropNotices: [ :each | (each at: 'kind' ifAbsent: [ nil ]) = 'disk' ].
	aNoticeOrNil isNil ifTrue: [ ^ self ].
	diskShown := anInteger.
	self addNotice: aNoticeOrNil
]

{ #category : #notices }
McpWorkspace >> hasDiskNotice [
	^ notices anySatisfy: [ :each | (each at: 'kind' ifAbsent: [ nil ]) = 'disk' ]
]

{ #category : #notices }
McpWorkspace >> dropNotices: aBlock [
	"Forget the undelivered notices for which aBlock answers true: something newer tells it, or it is no longer so."
	notices := notices reject: aBlock
]

{ #category : #notices }
McpWorkspace >> takeMore [
	"How many notices I counted and didn't keep, none from now on: another notice tells of them."
	| more |
	more := noticesMore.
	noticesMore := 0.
	othersMore := 0.
	^ more
]

{ #category : #notices }
McpWorkspace >> keepNotices: someNotices [
	"someNotices are my undelivered ones now (McpEndpoint >> gatherTakenIn:)."
	notices := someNotices asOrderedCollection
]

{ #category : #notices }
McpWorkspace >> pendingNotices [
	"The undelivered notices, oldest first."
	^ notices asArray
]

{ #category : #notices }
McpWorkspace >> noticesMore [
	"How many notices beyond the kept ones were counted, not kept."
	^ noticesMore
]

{ #category : #notices }
McpWorkspace >> hasPendingNotices [
	^ notices notEmpty or: [ noticesMore > 0 ]
]

{ #category : #notices }
McpWorkspace >> deliver: anInteger [
	"The first anInteger pending notices were delivered: forgotten; once every kept one is, the count of the others too (their notice was among them). A low-space notice delivered is the state I was told last (slice WS-LS4)."
	anInteger timesRepeat: [ | notice |
		notice := notices removeFirst.
		(notice at: 'kind' ifAbsent: [ nil ]) = 'lowSpace' ifTrue: [ lowSpaceTold := notice at: 'state' ].
		(notice at: 'kind' ifAbsent: [ nil ]) = 'disk' ifTrue: [ diskTold := diskShown ] ].
	notices isEmpty ifTrue: [
		noticesMore := 0.
		othersMore := 0 ]
]

{ #category : #notices }
McpWorkspace >> hasGatingNotices [
	"Whether a notice the gate holds a call for is pending: any but a low-space one (ADR-032 E.11.10; slice WS-LS4), which never holds a call."
	noticesMore > 0 ifTrue: [ ^ true ].
	^ notices anySatisfy: [ :each | (each at: 'kind' ifAbsent: [ nil ]) ~= 'lowSpace' ]
]

{ #category : #notices }
McpWorkspace >> hasGatingNoticesBesideTheDisk [
	"hasGatingNotices without those of files that differ from the image: adopt_changes takes these in and shows them itself, so they don't hold it."
	othersMore > 0 ifTrue: [ ^ true ].
	^ notices anySatisfy: [ :each | (each at: 'kind' ifAbsent: [ nil ]) ~= 'lowSpace' and: [ (self isOfTheDisk: each) not ] ]
]

{ #category : #notices }
McpWorkspace >> hasUntoldNotices [
	"Whether the gate would have something to look at: a notice that I keep, or one in my queue that nobody has read yet."
	^ noticeQueue looksEmpty not or: [ self hasGatingNotices ]
]

{ #category : #notices }
McpWorkspace >> lowSpaceTold [
	"The low-space state I was last delivered (ADR-032 E.11.10; slice WS-LS4): normal until a notice of another reached me."
	^ lowSpaceTold ifNil: [ 'normal' ]
]

{ #category : #notices }
McpWorkspace >> dropLowSpaceNotice [
	"Forget my undelivered low-space notice, if any: a newer state replaces it (McpEndpoint >> tellLowSpace:to:)."
	self dropNotices: [ :each | (each at: 'kind' ifAbsent: [ nil ]) = 'lowSpace' ]
]

{ #category : #tasks }
McpWorkspace >> watchTask [
	"My open watch task, or nil."
	^ watchTask
]

{ #category : #tasks }
McpWorkspace >> watchTask: anMcpTaskOrNil [
	watchTask := anMcpTaskOrNil
]

{ #category : #tasks }
McpWorkspace >> approvalTask [
	"My approval task still waiting for the user, or nil."
	^ approvalTask
]

{ #category : #tasks }
McpWorkspace >> approvalTask: anMcpTaskOrNil [
	approvalTask := anMcpTaskOrNil
]

{ #category : #watching }
McpWorkspace >> watchQueues [
	"Register the active process — the endpoint's, which opens me — as the watcher of what my session and the registry put for it (slice WS-K89; SharedReference >> watchAt:): a reply or push on the outbox, a notice, the running evaluation's pid (control cell 3, by which I am busy or idle), a test run's tests done (5), and the room a full request queue gets back (a cancel that waits for it); spawnWith: watches the front process's settlement too (Future >> watchSettlement). Every one signals the endpoint, which waits without polling."
	outbox watchPuts.
	noticeQueue watchPuts.
	requests watchTakes.
	#(3 5) do: [ :index | control watchAt: index ]
]

{ #category : #watching }
McpWorkspace >> unwatchQueues [
	"Withdraw watchQueues, once the endpoint forgot me (closed and my front process ended or cancelled); the settlement's registration ends with the settlement."
	outbox unwatchPuts.
	noticeQueue unwatchPuts.
	requests unwatchTakes.
	#(3 5) do: [ :index | control unwatchAt: index ]
]

{ #category : #watching }
McpWorkspace >> hasInput [
	"Whether something my session or the registry put waits for the endpoint — a reply or push, a notice, the front process's end —, looked at without allocating (the endpoint's backstop, McpEndpoint >> probe:; slice WS-K89)."
	outbox looksEmpty ifFalse: [ ^ true ].
	(closed not and: [ noticeQueue looksEmpty not ]) ifTrue: [ ^ true ].
	^ self hasEnded
]

{ #category : #watching }
McpWorkspace >> requestsAreTaken [
	"Whether my session has taken every request I handed it. It carries them out one after another, so the last it took may not be carried out yet."
	^ requests isEmpty
]

{ #category : #watching }
McpWorkspace >> requestsHaveRoom [
	"Whether the request queue takes another request (a cancel handed to the session)."
	^ requests isFull not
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
