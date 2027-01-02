"One tools/call in flight at the MCP endpoint (ADR-035 C.2, E.4, J.5, J.9; slice WS-MC1a), from its request until its reply — the endpoint counts these as its calls in flight, and a moment with none is a quiet point. I keep what the reply needs: the request's id and scope (the legacy session or the exchange that scopes its id, nil for the stdio stream: a notifications/cancelled cancels its own client's call, never another's that used the same id), the exchange the transport routes the reply and progress to, the era and revision it speaks (#modern or #legacy), the tool's row and arguments, the workspace it names, its progress token, when it started, its deadline (evaluate's timeoutSeconds), the ids of the requests it sent to a workspace's session and their replies, the transcript's cursor when it started, for run_tests the tests done as last seen (slice WS-MC2), whose growth extends the deadline up to the cap of the whole run (capMillis:), and why it is being cancelled (#client — the client's cancel: no reply is sent — or #timeout — the reply is a tool error naming the limit).

Since slice WS-MV3 (ADR-035 K.4; the administrator's decision D140) also: the client's capabilities as this request declared them (a modern request's _meta, a legacy session's initialize) — whether it can be asked by elicitation and answered with a task —, the multi round-trip retry's requestState and inputResponses (never read from the tool's arguments), the stream's seq before a read registers (readBase, the registration's base), the approval a retry or an answer brought (approved: the McpApproval whose dialog the user answered with yes), and the approval task whose result my answer becomes instead of a response (task)."
Class {
	#name : #McpCall,
	#superclass : #IdentityObject,
	#instVars : [ 'id', 'scope', 'exchange', 'era', 'version', 'row', 'arguments', 'workspace', 'progressToken', 'started', 'deadline', 'limitSeconds', 'lastProgress', 'progress', 'requestIds', 'replies', 'cancelling', 'cancelHanded', 'transcriptCursor', 'kind', 'awaitsEnd', 'sent', 'limitMillis', 'testsDone', 'capMillis', 'capDeadline', 'filesChanged', 'capabilities', 'requestState', 'inputResponses', 'readBase', 'approved', 'task', 'clientName', 'hasWritten', 'unregistered' ],
	#category : 'Mcp-Server'
}

{ #category : #'instance creation' }
McpCall class >> id: anId scope: aScope exchange: anExchange era: anEra version: aVersion row: aRow arguments: someArguments progressToken: aTokenOrNil [
	^ self basicNew setId: anId scope: aScope exchange: anExchange era: anEra version: aVersion row: aRow arguments: someArguments progressToken: aTokenOrNil
]

{ #category : #initialization }
McpCall >> setId: anId scope: aScope exchange: anExchange era: anEra version: aVersion row: aRow arguments: someArguments progressToken: aTokenOrNil [
	id := anId.
	scope := aScope.
	exchange := anExchange.
	era := anEra.
	version := aVersion.
	row := aRow.
	arguments := someArguments.
	progressToken := aTokenOrNil.
	started := SystemClock monotonicMillis.
	lastProgress := started.
	progress := -1.
	requestIds := OrderedCollection new.
	replies := Dictionary new.
	cancelHanded := false.
	hasWritten := false
]

{ #category : #accessing }
McpCall >> filesChanged [
	"The comparison of the sources root before this call, when the files no longer match the image's last snapshot and its writes (slice WS-RJ1; ADR-035 J.7), else nil: the reply carries it."
	^ filesChanged
]

{ #category : #accessing }
McpCall >> filesChanged: aDictionaryOrNil [
	filesChanged := aDictionaryOrNil
]

{ #category : #accessing }
McpCall >> id [
	^ id
]

{ #category : #accessing }
McpCall >> scope [
	^ scope
]

{ #category : #accessing }
McpCall >> exchange [
	^ exchange
]

{ #category : #accessing }
McpCall >> era [
	^ era
]

{ #category : #accessing }
McpCall >> version [
	^ version
]

{ #category : #accessing }
McpCall >> row [
	^ row
]

{ #category : #accessing }
McpCall >> toolName [
	^ row at: 1
]

{ #category : #accessing }
McpCall >> arguments [
	^ arguments
]

{ #category : #accessing }
McpCall >> argument: aKey [
	"The argument aKey, or nil."
	^ arguments at: aKey ifAbsent: [ nil ]
]

{ #category : #accessing }
McpCall >> workspace [
	"The McpWorkspace the call names, or nil."
	^ workspace
]

{ #category : #accessing }
McpCall >> workspace: anMcpWorkspaceOrNil [
	workspace := anMcpWorkspaceOrNil
]

{ #category : #accessing }
McpCall >> kind [
	"What the call does in its workspace's session: #evaluate, #choose (answer_evaluation), #inspect, #release, #view, #tests (run_tests); nil otherwise."
	^ kind
]

{ #category : #accessing }
McpCall >> kind: aSymbol [
	kind := aSymbol
]

{ #category : #testing }
McpCall >> isEvaluation [
	"Whether an evaluation of the workspace runs for the call: a new one, or one that waited at its error and goes on as the call says (D243)."
	^ kind == #evaluate or: [ kind == #choose ]
]

{ #category : #testing }
McpCall >> writes [
	"Whether the call changes code or files: no tool that only reads, and none that a workspace's session carries out."
	^ ((row at: 4) includes: #readOnly) not and: [ (row at: 3) ~~ #workspace ]
]

{ #category : #accessing }
McpCall >> hasWritten [
	"Whether a work that changes code is done for the call: a cancel ends it nowhere any more, and it is told as completed (McpEndpoint >> noteCompleted:structured:)."
	^ hasWritten
]

{ #category : #accessing }
McpCall >> hasWritten: aBoolean [
	hasWritten := aBoolean
]

{ #category : #accessing }
McpCall >> targetWordsIn: aDictionary [
	"What the call wrote, for a sentence: the class with its selector or protocol, or the package, that it names, or the files that its result aDictionary has, those among them that came in as a number alone (McpEndpoint >> shortenAdoption:)."
	| words |
	words := #('class' 'selector' 'protocol' 'name' 'package') select: [ :each | (self argument: each) isKindOf: String ].
	words isEmpty ifTrue: [
		^ ((aDictionary at: 'files' ifAbsent: [ #() ]) size + (aDictionary at: 'filesMore' ifAbsent: [ 0 ]) + (aDictionary at: 'adopted' ifAbsent: [ 0 ])) printString, ' files' ].
	^ words inject: '' into: [ :all :each | all isEmpty ifTrue: [ self argument: each ] ifFalse: [ all, ' ', (self argument: each) ] ]
]

{ #category : #accessing }
McpCall >> progressToken [
	^ progressToken
]

{ #category : #accessing }
McpCall >> started [
	^ started
]

{ #category : #accessing }
McpCall >> elapsedMillis [
	^ SystemClock monotonicMillis - started
]

{ #category : #deadlines }
McpCall >> limitSeconds [
	^ limitSeconds
]

{ #category : #deadlines }
McpCall >> limitSeconds: anInteger millis: someMillis [
	"A limit of anInteger seconds — someMillis on the monotonic clock — from the moment the call reaches its workspace's session (markSent); past it the endpoint cancels the evaluation (E.4)."
	limitSeconds := anInteger.
	limitMillis := someMillis
]

{ #category : #deadlines }
McpCall >> markSent [
	"The call's requests went to its workspace's session now: its deadline and its progress count from here."
	sent := SystemClock monotonicMillis.
	lastProgress := sent.
	capMillis isNil ifFalse: [ capDeadline := sent + capMillis ].
	limitMillis isNil ifFalse: [ deadline := self capped: sent + limitMillis ]
]

{ #category : #deadlines }
McpCall >> sentMillis [
	"How long ago the call reached its session, or 0 before."
	sent isNil ifTrue: [ ^ 0 ].
	^ SystemClock monotonicMillis - sent
]

{ #category : #deadlines }
McpCall >> extendDeadline [
	"A test of a run_tests call ended (ADR-035 E.4, J.6; slice WS-MC2): the call's deadline is its limit from now again — never past its cap, the bound of the whole run —, so that a run of many tests is bounded per test and as a whole."
	limitMillis isNil ifFalse: [ deadline := self capped: SystemClock monotonicMillis + limitMillis ]
]

{ #category : #deadlines }
McpCall >> capMillis: someMillis [
	"The bound of the whole call from the moment it reaches its session, which no extendDeadline passes (run_tests: E.4's bounds, below the client's windows); set before markSent."
	capMillis := someMillis
]

{ #category : #deadlines }
McpCall >> capped: aMillis [
	"aMillis, or the cap's deadline when that comes first."
	capDeadline isNil ifTrue: [ ^ aMillis ].
	^ aMillis min: capDeadline
]

{ #category : #deadlines }
McpCall >> deadline [
	"The monotonic time past which the endpoint cancels the call, or nil."
	^ deadline
]

{ #category : #deadlines }
McpCall >> capDeadline [
	"The monotonic time of the cap, or nil."
	^ capDeadline
]

{ #category : #deadlines }
McpCall >> isPastCap [
	"Whether the call's cap has passed."
	^ capDeadline notNil and: [ SystemClock monotonicMillis >= capDeadline ]
]

{ #category : #deadlines }
McpCall >> isPastDeadline [
	^ deadline notNil and: [ SystemClock monotonicMillis >= deadline ]
]

{ #category : #progress }
McpCall >> reportsProgress [
	"Whether progress notifications are sent for the call now: it asked for progress, has reached its session, and its client has not cancelled it, after which nothing more is sent for it (ADR-035 E.4). A call past its limit reports until it is answered."
	^ progressToken notNil and: [ sent notNil and: [ cancelling ~~ #client ] ]
]

{ #category : #progress }
McpCall >> isProgressDue: anIntervalMillis [
	"Whether a progress notification is due: the call reports progress (reportsProgress) and anIntervalMillis passed since the last."
	^ self reportsProgress and: [ SystemClock monotonicMillis - lastProgress >= anIntervalMillis ]
]

{ #category : #progress }
McpCall >> progressDueAt: anIntervalMillis [
	"When, on the monotonic clock, a progress notification falls due (isProgressDue:), or nil when the call reports none (reportsProgress): what the endpoint waits until when nothing else comes (McpEndpoint >> nextDeadline; slice WS-K89)."
	self reportsProgress ifFalse: [ ^ nil ].
	^ lastProgress + anIntervalMillis
]

{ #category : #progress }
McpCall >> noteProgress: anInteger [
	"A progress notification is sent now, that anInteger is reached. Answers its progress: anInteger, or one more than the last notification's where that is more, since every progress has to be above the one before (MCP: 'The progress value MUST increase with each notification'), also where a late round brings two within one second."
	lastProgress := SystemClock monotonicMillis.
	^ progress := progress + 1 max: anInteger
]

{ #category : #progress }
McpCall >> testsDone [
	"The tests done of a run_tests call as last seen, or nil before the first."
	^ testsDone
]

{ #category : #progress }
McpCall >> testsDone: anInteger [
	testsDone := anInteger
]

{ #category : #requests }
McpCall >> addRequestId: anInteger [
	requestIds add: anInteger
]

{ #category : #requests }
McpCall >> requestIds [
	^ requestIds
]

{ #category : #requests }
McpCall >> includesRequestId: anInteger [
	^ requestIds includes: anInteger
]

{ #category : #requests }
McpCall >> reply: aReply forRequest: anInteger [
	replies at: anInteger put: aReply
]

{ #category : #requests }
McpCall >> isComplete [
	"Whether every request sent has its reply."
	^ requestIds notEmpty and: [ requestIds allSatisfy: [ :each | replies includesKey: each ] ]
]

{ #category : #requests }
McpCall >> replies [
	"The replies in the order of the requests."
	^ (requestIds collect: [ :each | replies at: each ]) asArray
]

{ #category : #cancelling }
McpCall >> cancelling [
	"nil, #client or #timeout."
	^ cancelling
]

{ #category : #cancelling }
McpCall >> cancel: aReason [
	"Mark the call cancelled for aReason (#client or #timeout); the first reason stays."
	cancelling isNil ifTrue: [ cancelling := aReason ]
]

{ #category : #cancelling }
McpCall >> awaitEnd [
	"The evaluation has begun to wait at an error (D243), and the call is being cancelled: its client is not told of the wait, which the cancel ends, and the evaluation's end is my reply (McpEndpoint >> takeEvent:from:)."
	awaitsEnd := true
]

{ #category : #cancelling }
McpCall >> awaitsEnd [
	^ awaitsEnd == true
]

{ #category : #cancelling }
McpCall >> isCancelHanded [
	^ cancelHanded
]

{ #category : #cancelling }
McpCall >> cancelHanded [
	cancelHanded := true
]

{ #category : #transcript }
McpCall >> transcriptCursor [
	^ transcriptCursor
]

{ #category : #transcript }
McpCall >> transcriptCursor: anInteger [
	transcriptCursor := anInteger
]

{ #category : #approval }
McpCall >> capabilities [
	"The client's capabilities as this request declared them (a Dictionary, empty when none)."
	^ capabilities ifNil: [ Dictionary new ]
]

{ #category : #approval }
McpCall >> capabilities: aDictionaryOrNil [
	capabilities := (aDictionaryOrNil isKindOf: Dictionary) ifTrue: [ aDictionaryOrNil ] ifFalse: [ nil ]
]

{ #category : #approval }
McpCall >> declaresElicitation [
	"Whether the client can be asked in form mode: elicitation declared, empty or with form (the elicitation page: an empty object means form mode)."
	| elicitation |
	elicitation := self capabilities at: 'elicitation' ifAbsent: [ nil ].
	(elicitation isKindOf: Dictionary) ifFalse: [ ^ false ].
	^ elicitation isEmpty or: [ elicitation includesKey: 'form' ]
]

{ #category : #approval }
McpCall >> declaresTasks [
	"Whether this request carries the tasks extension (io.modelcontextprotocol/tasks under extensions): only then may it be answered with a task."
	| extensions |
	extensions := self capabilities at: 'extensions' ifAbsent: [ nil ].
	(extensions isKindOf: Dictionary) ifFalse: [ ^ false ].
	^ extensions includesKey: 'io.modelcontextprotocol/tasks'
]

{ #category : #approval }
McpCall >> clientName [
	"The name the request's clientInfo gives (a modern request's _meta), or nil: who made a task (McpTask >> owner)."
	^ clientName
]

{ #category : #approval }
McpCall >> clientName: aStringOrNil [
	clientName := (aStringOrNil isKindOf: String) ifTrue: [ aStringOrNil ] ifFalse: [ nil ]
]

{ #category : #approval }
McpCall >> requestState [
	"The requestState a multi round-trip retry echoes, or nil."
	^ requestState
]

{ #category : #approval }
McpCall >> requestState: aStringOrNil inputResponses: aDictionaryOrNil [
	requestState := aStringOrNil.
	inputResponses := aDictionaryOrNil
]

{ #category : #approval }
McpCall >> inputResponses [
	"The InputResponses a retry carries, or nil."
	^ inputResponses
]

{ #category : #approval }
McpCall >> approved [
	"The McpApproval the user answered yes for this call, or nil."
	^ approved
]

{ #category : #approval }
McpCall >> approved: anMcpApprovalOrNil [
	approved := anMcpApprovalOrNil
]

{ #category : #approval }
McpCall >> task [
	"The approval task whose result this call's answer becomes, or nil."
	^ task
]

{ #category : #approval }
McpCall >> task: anMcpTaskOrNil [
	task := anMcpTaskOrNil
]

{ #category : #registry }
McpCall >> readBase [
	"The stream's seq taken before a read, the base of the registrations it makes, or nil."
	^ readBase
]

{ #category : #registry }
McpCall >> readBase: aSeqOrNil [
	readBase := aSeqOrNil
]

{ #category : #printing }
McpCall >> printOn: aStream [
	aStream nextPutAll: 'an McpCall('; nextPutAll: self toolName; space; print: id; nextPut: $)
]

{ #category : #accessing }
McpCall >> unregistered [
	"Why what I read or wrote could not be registered for my workspace, or nil (McpEndpoint >> registerFor:)."
	^ unregistered
]

{ #category : #accessing }
McpCall >> unregistered: aString [
	unregistered := aString
]
