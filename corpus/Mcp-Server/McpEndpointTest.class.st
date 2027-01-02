"The MCP endpoint over a recording channel, in both eras (ADR-035 C.2, C.4, D.5, E, J.9; slice WS-MC1a): each test builds an McpEndpoint over an McpRecordingTransport, hands it JSON-RPC texts as a carrier would (receive:, receive:exchange:session:) and serves it slice by slice (serveSlice) until the replies it waits for are sent, the workspaces' front processes and evaluators running meanwhile; tearDown stops the endpoint, closing every workspace.

Covered: server/discover — every revision served, the capabilities, the identity in _meta, the instructions within their bound, the caching hints —; an unsupported version (-32022 with the supported ones), a modern request without client capabilities and one with neither era's marks (-32602), an unknown method (-32601), malformed messages; the legacy era — initialize negotiating a revision, notifications/initialized answered with nothing, its results without the modern fields, a resource not found as -32002 —; the tool table — deterministic, every name valid, every tool stating its four hints —, unknown tools and arguments that do not fit; the read-only profile listing and answering only what reads; workspaces — opened and closed by handle, a missing, unknown or closed handle a tool error naming the fix, evaluate, inspect and release, evaluate's arguments and the print string's cut, two workspaces evaluating side by side, their rows in the Processes view with the role mcp, the bound with the least recently used idle workspace closed and the refusal naming them, the idle close —; cancellation — the client's cancel ending a held evaluation with nothing sent for it, two legacy sessions' equal ids kept apart, a timeout answered as a tool error naming the limit, with progress meanwhile —; the code tools on their bases and with their workspace (toolset 2), the changes of other writers to what a workspace read heading its next reply as notices and its own not; the transcript's buffer and evaluate's pieces; the changes made by evaluation listed as not written and taken off the list by a save through the tools; the resources; the calls in flight and the quiet points; and the change journal's one seam — every change record the notifier publishes and every apply through the tools reaching the recorder, the code change's entry paired with its files entry, an evaluation's entry carrying its workspace, the stub reader treating a code change without its files entry as unattributed, and the code-modification primitives and applyIn: sent from the sanctioned methods alone. Since slice WS-MC1b: a transcript text longer than a page read to its end, image_info counting the gap its own reply reports, and a browser tab's cancel handed to the workspace's session. Since slice WS-K31: run_tests' progress naming the test that runs next, never one that already ended, over McpRunTestsFixture's slow names. Since slice WS-MV3 (ADR-035 K.4; the administrator's decision D140): the notice gate holding a code call until the notices are delivered; watch and unwatch; the approval of a write that replaces another writer's version in both eras — 2026-07-28's input_required with its single-use requestState, the legacy era's elicitation/create request and the client's response, a client that cannot be asked — and as a task (tasks/get, tasks/update, tasks/cancel) holding the workspace's other writes; the watch task completing with the notices it does not deliver, cancelled, refused without the extension; the hook's notices tool; image_info's write grant under the read-only profile; the dialog's difference. Since slice WS-K51 the cancel tests cancel an evaluation held at its checkpoint (serveUntilHeldAt:), not one whose pid is only recorded, which a cancel could end before the checkpoint. Slice WS-LIM: a cleanup that never ends (LastingCleanupFixture, waiting and computing) beside evaluate's and inspect's limits, the client's cancel, close_workspace, the stop, a test run and its cap, one that ends within the grace, and an evaluation a second cancel ends; every other test gives a cancelled turn two minutes (setUp), so that a busy machine changes no reply. An evaluation that waits at its error (D243, D267): each choice, the reply and the refusals that name the choices, what else a workspace answers meanwhile, the gate, two answers at once, how a wait that is over ended, the journal, and what each cancel ends (late, of a later call, of a call whose evaluation begins to wait). Each test that changes code works on McpEndpointFixture under selectors of its own and removes them again."
Class {
	#name : #McpEndpointTest,
	#superclass : #TestCase,
	#instVars : [ 'transport', 'endpoint', 'lastId', 'recorder', 'capabilities', 'clientName', 'listener', 'begun' ],
	#category : 'Mcp-Server'
}

{ #category : #running }
McpEndpointTest >> setUp [
	recorder := ChangeJournal recorder.
	transport := McpRecordingTransport new.
	endpoint := McpEndpoint on: transport.
	endpoint start.
	endpoint cancelGraceMillis: 120000.
	lastId := 0
]

{ #category : #running }
McpEndpointTest >> tearDown [
	"The endpoint stopped, and the change journal's recorder the test found put back, whichever the test installed meanwhile."
	endpoint stop.
	listener isNil ifFalse: [ [ listener close ] on: Error do: [ :error | error return: nil ] ].
	ChangeJournal install: recorder
]

{ #category : #support }
McpEndpointTest >> meta [
	"The per-request _meta of a modern request (2026-07-28)."
	^ Dictionary new
		at: 'io.modelcontextprotocol/protocolVersion' put: '2026-07-28';
		at: 'io.modelcontextprotocol/clientCapabilities' put: (capabilities ifNil: [ Dictionary new ]);
		at: 'io.modelcontextprotocol/clientInfo' put: (Dictionary new at: 'name' put: (clientName ifNil: [ 'McpEndpointTest' ]); at: 'version' put: '1'; yourself);
		yourself
]

{ #category : #support }
McpEndpointTest >> nextId [
	lastId := lastId + 1.
	^ lastId
]

{ #category : #support }
McpEndpointTest >> send: aDictionary [
	"Hand the endpoint one message of the stdio stream."
	endpoint receive: (Json render: aDictionary)
]

{ #category : #support }
McpEndpointTest >> request: aMethod params: someParams id: anId [
	"A modern request: someParams with the per-request _meta (its progressToken kept)."
	| params meta |
	params := Dictionary new.
	someParams keysAndValuesDo: [ :key :value | params at: key put: value ].
	meta := Dictionary new.
	(someParams at: '_meta' ifAbsent: [ Dictionary new ]) keysAndValuesDo: [ :key :value | meta at: key put: value ].
	self meta keysAndValuesDo: [ :key :value | meta at: key put: value ].
	params at: '_meta' put: meta.
	self send: (Dictionary new at: 'jsonrpc' put: '2.0'; at: 'id' put: anId; at: 'method' put: aMethod; at: 'params' put: params; yourself)
]

{ #category : #support }
McpEndpointTest >> legacy: aMethod params: someParams id: anId session: aKeyOrNil [
	"A legacy request (no _meta version) in the legacy session aKeyOrNil (nil: the stdio stream's)."
	endpoint
		receive: (Json render: (Dictionary new at: 'jsonrpc' put: '2.0'; at: 'id' put: anId; at: 'method' put: aMethod; at: 'params' put: someParams; yourself))
		exchange: nil
		session: aKeyOrNil
]

{ #category : #support }
McpEndpointTest >> respond: aMethod params: someParams [
	"A modern request answered at once; its response."
	| id |
	id := self nextId.
	self request: aMethod params: someParams id: id.
	^ self awaitResponse: id
]

{ #category : #support }
McpEndpointTest >> call: aTool arguments: someArguments [
	"A modern tools/call, served until it is answered; its result."
	| id |
	id := self nextId.
	self callAsync: aTool arguments: someArguments id: id.
	^ (self awaitResponse: id) at: 'result'
]

{ #category : #support }
McpEndpointTest >> callAsync: aTool arguments: someArguments id: anId [
	"A modern tools/call, not waited for."
	self request: 'tools/call' params: (Dictionary new at: 'name' put: aTool; at: 'arguments' put: someArguments; yourself) id: anId
]

{ #category : #support }
McpEndpointTest >> awaitResponse: anId [
	"Serve the endpoint until the response to anId is sent; that response."
	self serveUntil: [ (transport responseTo: anId) notNil ].
	^ transport responseTo: anId
]

{ #category : #support }
McpEndpointTest >> serveUntil: aBlock [
	"Serve the endpoint slice by slice until aBlock answers true, parking a millisecond after a slice with nothing to do, so that the workspaces' processes make progress meanwhile without this process spending its steps. While a held cleanup computes, no sleep: serveBesideACleanupUntil:."
	LastingCleanupFixture isComputing ifTrue: [ ^ self serveBesideACleanupUntil: aBlock ].
	1 to: 20000 do: [ :i |
		aBlock value ifTrue: [ ^ self ].
		endpoint serveSlice ifFalse: [ SystemClock sleepMillis: 1 ] ].
	self fail: 'the awaited condition never held: ', self state
]

{ #category : #support }
McpEndpointTest >> serveUntilHeldAt: aCheckpointName [
	"Serve the endpoint (serveUntil:, bounded as it is) until some process has arrived at the checkpoint aCheckpointName of the installed schedule script — held there, where the script orders a release before it (holding:until:) —: an evaluation at its checkpoint, not only in its turn (slice WS-K51). The evaluator records its turn's pid before it compiles and runs the source (ToolEvaluator >> recordingTurn:), so a cancel sent as soon as evaluationPid answers it can end the evaluation before the checkpoint, which the script then reports never arrived at; sent once the evaluation is held, it cancels a held evaluation, as the cancel tests mean."
	self serveUntil: [ ((ScheduleScript status at: 2) includes: aCheckpointName) not ]
]

{ #category : #support }
McpEndpointTest >> state [
	"The endpoint's state, for a failure's text."
	| out |
	out := StringBuilder new.
	out nextPutAll: endpoint callsInFlight printString; nextPutAll: ' calls in flight;'.
	endpoint workspaces do: [ :each |
		out nextPutAll: ' '; nextPutAll: each name; nextPutAll: ' current '; nextPutAll: each current printString;
			nextPutAll: ' queued '; nextPutAll: each queue size printString;
			nextPutAll: ' pid '; nextPutAll: each evaluationPid printString;
			nextPutAll: ' ended '; nextPutAll: each hasEnded printString; nextPutAll: ';' ].
	out nextPutAll: ' sent '; nextPutAll: transport sent size printString.
	^ out contents
]

{ #category : #support }
McpEndpointTest >> serveSleepingUntil: aBlock [
	"As serveUntil:, for a condition the monotonic clock decides (a deadline, progress): up to ten seconds of it — the reference executor's sleeps are virtual, the clock real —, parking a millisecond between slices."
	| deadline |
	deadline := SystemClock monotonicMillis + 10000.
	[ SystemClock monotonicMillis < deadline ] whileTrue: [
		aBlock value ifTrue: [ ^ self ].
		endpoint serveSlice.
		SystemClock sleepMillis: 1 ].
	self fail: 'the awaited condition never held'
]

{ #category : #support }
McpEndpointTest >> structured: aResult [
	^ aResult at: 'structuredContent'
]

{ #category : #support }
McpEndpointTest >> text: aResult [
	^ ((aResult at: 'content') at: 1) at: 'text'
]

{ #category : #support }
McpEndpointTest >> checkNamesOf: aRow property: aProperty into: texts [
	"Give the argument aProperty of the tool aRow a string of nameLimit characters and one of one more, wherever its type takes strings: refused alone the second, or neither for an argument that holds a text, whose name goes into texts."
	| type shapes |
	type := aProperty at: 2.
	shapes := type isArray ifTrue: [ #() ] ifFalse: [ Dictionary new
		at: #string put: { [ :text | text ] };
		at: #tasks put: { [ :text | text ] };
		at: #strings put: { [ :text | { 'a'. text } ] };
		at: #stringsOrNulls put: { [ :text | { nil. text } ] };
		at: #items put: { [ :text | { Dictionary new at: 'class' put: text; yourself } ] };
		at: #bases put: { [ :text | Dictionary new at: 'a' put: text; yourself ]. [ :text | Dictionary new at: text put: 'a'; yourself ] };
		at: #methods put: { [ :text | { Dictionary new at: 'source' put: (String new: 5000 withAll: $a); at: 'category' put: text; yourself } ] };
		at: type ifAbsent: [ #() ] ].
	shapes do: [ :shape | | problems |
		problems := #(4096 4097) collect: [ :size | | arguments |
			arguments := Dictionary new.
			(aRow at: 9) do: [ :name | arguments at: name put: nil ].
			arguments at: (aProperty at: 1) put: (shape value: (String new: size withAll: $a)).
			McpTools problemOf: arguments for: aRow ].
		self assert: (problems at: 1) isNil.
		(problems at: 2) isNil
			ifTrue: [ texts add: (aProperty at: 1) ]
			ifFalse: [ self assert: ((problems at: 2) includesSubstring: 'has a name of 4097 characters') ] ]
]

{ #category : #support }
McpEndpointTest >> open: aName [
	"Open a workspace named aName; its handle."
	^ (self structured: (self call: 'open_workspace' arguments: (Dictionary new at: 'name' put: aName; yourself))) at: 'workspace'
]

{ #category : #support }
McpEndpointTest >> evaluate: aSource in: aHandle [
	"evaluate's result in the workspace aHandle."
	^ self call: 'evaluate' arguments: (Dictionary new at: 'workspace' put: aHandle; at: 'source' put: aSource; yourself)
]

{ #category : #support }
McpEndpointTest >> tagOf: aResult [
	"The tag of a tool error's result."
	^ ((self structured: aResult) at: 'error') at: 'tag'
]

{ #category : #support }
McpEndpointTest >> sourceOf: aSelector in: aHandle [
	"method_source of McpEndpointFixture >> aSelector in the workspace aHandle: its structuredContent (the read registers)."
	^ self structured: (self call: 'method_source' arguments: (Dictionary new at: 'workspace' put: aHandle; at: 'class' put: 'McpEndpointFixture'; at: 'side' put: 'instance'; at: 'selector' put: aSelector asString; yourself))
]

{ #category : #support }
McpEndpointTest >> baseOf: aSelector in: aHandle [
	"The base method_source answers for McpEndpointFixture >> aSelector in the workspace aHandle."
	^ (self sourceOf: aSelector in: aHandle) at: 'base'
]

{ #category : #support }
McpEndpointTest >> save: aSource in: aHandle base: aBase [
	"save_method of aSource on McpEndpointFixture's instance side in the workspace aHandle on aBase; its result."
	^ self call: 'save_method' arguments: (self saveArguments: aSource in: aHandle base: aBase)
]

{ #category : #support }
McpEndpointTest >> saveArguments: aSource in: aHandle base: aBase [
	^ Dictionary new
		at: 'workspace' put: aHandle;
		at: 'class' put: 'McpEndpointFixture';
		at: 'side' put: 'instance';
		at: 'source' put: aSource;
		at: 'base' put: aBase;
		yourself
]

{ #category : #support }
McpEndpointTest >> asking [
	"Client capabilities that can be asked in form mode (elicitation, an empty object)."
	^ Dictionary new at: 'elicitation' put: Dictionary new; yourself
]

{ #category : #support }
McpEndpointTest >> askingWithTasks [
	"Client capabilities that can be asked and answered with a task (the tasks extension)."
	^ Dictionary new
		at: 'elicitation' put: Dictionary new;
		at: 'extensions' put: (Dictionary new at: 'io.modelcontextprotocol/tasks' put: Dictionary new; yourself);
		yourself
]

{ #category : #support }
McpEndpointTest >> change: aSource by: aHandle [
	"Another writer's change of McpEndpointFixture: an evaluation in the workspace aHandle installs aSource (its record's writer 'evaluation in workspace …', another writer for every other workspace), registering nothing for aHandle."
	| selector source |
	selector := (Parser parseMethod: aSource) selector.
	source := StringBuilder new.
	aSource do: [ :each | source nextPut: each. each = $' ifTrue: [ source nextPut: each ] ].
	^ self evaluate: 'McpEndpointFixture addSelector: #', selector asString, ' withMethod: (Compiler compile: ''', source contents, ''' in: McpEndpointFixture classified: nil). 0' in: aHandle
]

{ #category : #support }
McpEndpointTest >> browserChange: aSource [
	"Another writer's change of McpEndpointFixture, as a browser tab makes it: the test's process installs aSource under the writer 'browser session 99' (ChangeJournal writer:during:), which every workspace counts as another writer and the endpoint's evaluation check lets pass; settled."
	| selector |
	selector := (Parser parseMethod: aSource) selector.
	ChangeJournal writer: 'browser session 99' during: [
		McpEndpointFixture addSelector: selector withMethod: (Compiler compile: aSource in: McpEndpointFixture classified: nil) ].
	SystemChangeNotifier flush
]

{ #category : #support }
McpEndpointTest >> browserRemove: aSelector [
	"Another writer's removal of McpEndpointFixture >> aSelector, as a browser tab makes it; settled."
	ChangeJournal writer: 'browser session 99' during: [ McpEndpointFixture removeSelector: aSelector ].
	SystemChangeNotifier flush
]

{ #category : #support }
McpEndpointTest >> holding: heldName until: releasedName [
	"A ScheduleScript that holds every process arriving at the checkpoint heldName until some process has arrived at releasedName: an evaluation held in its evaluator's turn until the test releases it — or never."
	| script |
	script := ScheduleScript named: heldName.
	script checkpoint: heldName.
	script checkpoint: releasedName.
	script order: releasedName before: heldName.
	^ script
]

{ #category : #support }
McpEndpointTest >> holding: firstName and: secondName until: releasedName [
	"A ScheduleScript holding the first process arriving at firstName and the first arriving at secondName until some process has arrived at releasedName: two evaluations held at once (a checkpoint holds its first arrival)."
	| script |
	script := ScheduleScript named: firstName.
	script checkpoint: firstName.
	script checkpoint: secondName.
	script checkpoint: releasedName.
	script order: releasedName before: firstName.
	script order: releasedName before: secondName.
	^ script
]

{ #category : #support }
McpEndpointTest >> isTestClass: aClass [
	"Whether aClass is the tests' own — a TestCase, or a class of a package of tests —, whose sends of the code-modification path are a test's direct use."
	(aClass withAllSuperclasses includes: TestCase) ifTrue: [ ^ true ].
	^ (aClass package ifNil: [ '' ]) asString endsWith: 'Tests'
]

{ #category : #support }
McpEndpointTest >> removeFixtureSelector: aSymbol [
	"Remove a method a test added to McpEndpointFixture, by the direct path, if it is there."
	(McpEndpointFixture includesSelector: aSymbol) ifTrue: [ McpEndpointFixture removeSelector: aSymbol ]
]

{ #category : #'tests - protocol' }
McpEndpointTest >> testDiscoveryAnswersEveryRevisionTheIdentityAndTheInstructions [
	"server/discover (2026-07-28): every revision served, tools and resources, the server's identity in _meta, the instructions within E.9's bound, and the caching hints of a cacheable result."
	| result |
	result := (self respond: 'server/discover' params: Dictionary new) at: 'result'.
	self assert: 'complete' equals: (result at: 'resultType').
	self assert: #('2026-07-28' '2025-11-25' '2025-06-18') asArray equals: (result at: 'supportedVersions').
	self assert: #('resources' 'tools') asArray equals: (result at: 'capabilities') keys asArray sorted.
	self assert: 'manytalk' equals: (((result at: '_meta') at: 'io.modelcontextprotocol/serverInfo') at: 'name').
	self assert: StagedConformance current version equals: (((result at: '_meta') at: 'io.modelcontextprotocol/serverInfo') at: 'version').
	self assert: (result at: 'instructions') size <= McpEndpoint instructionsLimit.
	self assert: ((result at: 'instructions') includesSubstring: 'open_workspace').
	self assert: 'private' equals: (result at: 'cacheScope').
	self assert: McpEndpoint listTtlMillis equals: (result at: 'ttlMs')
]

{ #category : #'tests - cancellation' }
McpEndpointTest >> testCancellingAnUnknownProcessSaysWhereTheRightOneStands [
	"cancel_evaluation of a pid that runs no evaluation, over stdio without a listener: notFound, with the view that lists those that run. tests/serve.rs has the same words over HTTP."
	| reply |
	reply := self call: 'cancel_evaluation' arguments: (Dictionary new at: 'pid' put: 999999; yourself).
	self assert: ((self text: reply) beginsWith: 'notFound: no evaluation runs in process 999999: it has ended, or').
	self assert: ((self text: reply) includesSubstring: 'diagnostics { view: evaluations }')
]

{ #category : #'tests - approval' }
McpEndpointTest >> testTellsAPersonHowLongAgoSomethingWas [
	"McpTask class >> agoOf:now: for the dialog's text: no clock of another time zone beside the clocks of one's own screen."
	#(#(0 'less than a minute ago') #(59999 'less than a minute ago') #(60000 '1 minute ago') #(3599999 '59 minutes ago') #(3600000 '1 hour ago')
		#(172799999 '47 hours ago') #(172800000 '2 days ago') #(-5000 'less than a minute ago'))
		do: [ :pair | self assert: (pair at: 2) equals: (McpTask agoOf: 1000000000 now: 1000000000 + (pair at: 1)) ]
]

{ #category : #'tests - protocol' }
McpEndpointTest >> testAnIdIsAStringOrAnIntegerOf64Bits [
	"MCP's base protocol, both eras: a request's id is a string or an integer, never null. A longer integer than manytalk mcp keeps a request under is refused as well, and no refusal carries what is no id."
	| ping refused |
	ping := [ :id | '{"jsonrpc":"2.0","id":', id, ',"method":"ping"}' ].
	#('9223372036854775807' '-9223372036854775808' '0' '"9223372036854775808"' '""') do: [ :id |
		endpoint receive: (ping value: id).
		self assert: (Json parse: id) equals: (transport sentObjects last at: 'id').
		self assert: (transport sentObjects last includesKey: 'result') ].
	refused := OrderedCollection withAll: #('9223372036854775808' '-9223372036854775809' '1.5' 'null' 'true' '{}' '[7]').
	refused add: (String new: 1000 withAll: $7).
	self assert: { 10 raisedTo: 99. Float infinity } equals: (McpEndpoint messageIn: '[1', (String new: 99 withAll: $0), ',1', (String new: 100 withAll: $0), ']').
	refused do: [ :id |
		{ ping value: id. '{"jsonrpc":"1.0","id":', id, ',"method":"ping"}'. '{"jsonrpc":"2.0","id":', id, ',"method":7}' } do: [ :text |
			endpoint receive: text.
			self assert: { nil. -32600 } equals: { transport sentObjects last at: 'id'. (transport sentObjects last at: 'error') at: 'code' } ] ].
	#('"1.0"' '7') with: #('"ping"' '7') do: [ :version :method |
		endpoint receive: '{"jsonrpc":', version, ',"id":5,"method":', method, '}'.
		self assert: { 5. -32600 } equals: { transport sentObjects last at: 'id'. (transport sentObjects last at: 'error') at: 'code' } ]
]

{ #category : #'tests - protocol' }
McpEndpointTest >> testNoOtherNumberOfARequestComesBackAtLength [
	"What else a request brings that an answer carries: a protocol version is a string, and a progressToken what an id is; another token asks for no progress."
	| first long |
	long := 10 raisedTo: 30.
	self send: (Dictionary new at: 'jsonrpc' put: '2.0'; at: 'id' put: 800; at: 'method' put: 'tools/list'; at: 'params' put: (Dictionary new at: '_meta' put: (Dictionary new at: 'io.modelcontextprotocol/protocolVersion' put: long; yourself); yourself); yourself).
	self assert: { -32022. nil } equals: { ((transport responseTo: 800) at: 'error') at: 'code'. (((transport responseTo: 800) at: 'error') at: 'data') at: 'requested' }.
	first := self open: 'tokens'.
	{ { long. nil }. { 7. 7 }. { 'seven'. 'seven' } } do: [ :pair |
		self runSchedule: (self holding: #mcpTokenHeld until: #mcpTokenReleased) during: [ | id |
			id := self nextId.
			self request: 'tools/call' params: (Dictionary new
				at: 'name' put: 'evaluate';
				at: 'arguments' put: (Dictionary new at: 'workspace' put: first; at: 'source' put: 'Checkpoint reach: #mcpTokenHeld. 1'; yourself);
				at: '_meta' put: (Dictionary new at: 'progressToken' put: (pair at: 1); yourself);
				yourself) id: id.
			self serveUntil: [ (endpoint workspaceAt: first) evaluationPid notNil ].
			self assert: (pair at: 2) equals: (endpoint workspaceAt: first) current progressToken.
			Checkpoint reach: #mcpTokenReleased.
			self awaitResponse: id ] ]
]

{ #category : #'tests - protocol' }
McpEndpointTest >> testANameLongerThanAnyIsRefusedBeforeItIsLookedFor [
	"Every string of a tool's arguments is a name of at most nameLimit characters, but source text, comments and the background tasks; a new tool's as well."
	| texts var result |
	texts := OrderedCollection new.
	McpTools rows do: [ :row | (row at: 8) do: [ :property |
		self checkNamesOf: row property: property into: texts ] ].
	self assert: #('backgroundTasks' 'comment' 'definition' 'source' 'sources') asArray equals: (texts asSet asArray sorted: [ :a :b | a <= b ]).
	result := self call: 'describe_class' arguments: (Dictionary new at: 'class' put: (String new: 4097 withAll: $a); yourself).
	self assert: true equals: (result at: 'isError').
	self assert: 'badRequest' equals: (((self structured: result) at: 'error') at: 'tag').
	self assert: ((self text: result) includesSubstring: 'has a name of 4097 characters').
	self assert: (self text: result) size < 1000.
	result := self call: 'describe_class' arguments: (Dictionary new at: (String new: 4097 withAll: $a) put: 1; at: 'class' put: 'Object'; yourself).
	self assert: ((self text: result) includesSubstring: 'takes no argument (a name of 4097 characters)').
	#('tools/call' 'resources/read' nil) with: #('name' 'uri' nil) do: [ :method :key | | id |
		id := self nextId.
		self request: (method ifNil: [ String new: 4097 withAll: $a ]) params: (key isNil
			ifTrue: [ Dictionary new ]
			ifFalse: [ Dictionary new at: key put: 'manytalk://class/', (String new: 4080 withAll: $a); yourself ]) id: id.
		self assert: ((((transport responseTo: id) at: 'error') at: 'message') includesSubstring: '(a name of 4097 characters)').
		self assert: (((transport responseTo: id) at: 'error') includesKey: 'data') not ]
]

{ #category : #'tests - protocol' }
McpEndpointTest >> testAnUnsupportedVersionAndMissingMetadataAreRefused [
	"A modern request naming a revision not served is UnsupportedProtocolVersionError (-32022) with the supported ones and the requested; one without client capabilities, and one without either era's marks, is -32602; an unknown method -32601; text that is not JSON -32700, a batch -32600."
	| unsupported missing none unknown |
	self send: (Dictionary new at: 'jsonrpc' put: '2.0'; at: 'id' put: 1; at: 'method' put: 'tools/list'; at: 'params' put: (Dictionary new at: '_meta' put: (Dictionary new at: 'io.modelcontextprotocol/protocolVersion' put: '1900-01-01'; at: 'io.modelcontextprotocol/clientCapabilities' put: Dictionary new; yourself); yourself); yourself).
	self send: (Dictionary new at: 'jsonrpc' put: '2.0'; at: 'id' put: 2; at: 'method' put: 'tools/list'; at: 'params' put: (Dictionary new at: '_meta' put: (Dictionary new at: 'io.modelcontextprotocol/protocolVersion' put: '2026-07-28'; yourself); yourself); yourself).
	self send: (Dictionary new at: 'jsonrpc' put: '2.0'; at: 'id' put: 3; at: 'method' put: 'tools/list'; at: 'params' put: Dictionary new; yourself).
	self request: 'prompts/list' params: Dictionary new id: 4.
	endpoint receive: 'not json'.
	endpoint receive: '[1, 2]'.
	unsupported := (transport responseTo: 1) at: 'error'.
	missing := (transport responseTo: 2) at: 'error'.
	none := (transport responseTo: 3) at: 'error'.
	unknown := (transport responseTo: 4) at: 'error'.
	self assert: -32022 equals: (unsupported at: 'code').
	self assert: McpEndpoint supportedVersions equals: ((unsupported at: 'data') at: 'supported').
	self assert: '1900-01-01' equals: ((unsupported at: 'data') at: 'requested').
	self assert: -32602 equals: (missing at: 'code').
	self assert: -32602 equals: (none at: 'code').
	self assert: ((none at: 'message') includesSubstring: 'initialize').
	self assert: -32601 equals: (unknown at: 'code').
	self assert: #(-32700 -32600) asArray equals: ((transport sentObjects copyFrom: transport sent size - 1 to: transport sent size) collect: [ :each | (each at: 'error') at: 'code' ]) asArray
]

{ #category : #'tests - protocol' }
McpEndpointTest >> testTheLegacyEraNegotiatesARevisionAndAnswersInItsShape [
	"initialize (legacy): the requested revision when served, else 2025-11-25; notifications/initialized answered with nothing; the session's tools/list and tools/call without resultType or caching hints; ping answered before and after; a resource not found is -32002 under the legacy revision."
	| first second third list call missing |
	self legacy: 'ping' params: Dictionary new id: 100 session: nil.
	self legacy: 'initialize' params: (Dictionary new at: 'protocolVersion' put: '2025-06-18'; at: 'capabilities' put: Dictionary new; at: 'clientInfo' put: (Dictionary new at: 'name' put: 'legacy'; yourself); yourself) id: 1 session: 'a'.
	self legacy: 'initialize' params: (Dictionary new at: 'protocolVersion' put: '2025-11-25'; at: 'capabilities' put: Dictionary new; yourself) id: 1 session: 'b'.
	self legacy: 'initialize' params: (Dictionary new at: 'protocolVersion' put: '2024-01-01'; at: 'capabilities' put: Dictionary new; yourself) id: 1 session: 'c'.
	first := (transport sentObjects at: 2) at: 'result'.
	second := (transport sentObjects at: 3) at: 'result'.
	third := (transport sentObjects at: 4) at: 'result'.
	endpoint receive: '{"jsonrpc":"2.0","method":"notifications/initialized"}' exchange: nil session: 'a'.
	self assert: 4 equals: transport sent size.
	self legacy: 'tools/list' params: Dictionary new id: 2 session: 'a'.
	list := (transport responseTo: 2) at: 'result'.
	self legacy: 'tools/call' params: (Dictionary new at: 'name' put: 'list_packages'; at: 'arguments' put: Dictionary new; yourself) id: 3 session: 'a'.
	self serveUntil: [ (transport responseTo: 3) notNil ].
	call := (transport responseTo: 3) at: 'result'.
	self legacy: 'resources/read' params: (Dictionary new at: 'uri' put: 'manytalk://class/NoSuchClassAnywhere'; yourself) id: 4 session: 'a'.
	missing := (transport responseTo: 4) at: 'error'.
	self assert: (((transport responseTo: 100) at: 'result') isKindOf: Dictionary).
	self assert: #('2025-06-18' '2025-11-25' '2025-11-25') asArray equals: { first at: 'protocolVersion'. second at: 'protocolVersion'. third at: 'protocolVersion' }.
	self assert: 'manytalk' equals: ((first at: 'serverInfo') at: 'name').
	self assert: ((first at: 'instructions') includesSubstring: 'workspace').
	self deny: (list includesKey: 'resultType').
	self deny: (list includesKey: 'ttlMs').
	self assert: (McpTools rows size) equals: (list at: 'tools') size.
	self deny: (call includesKey: 'resultType').
	self assert: false equals: (call at: 'isError').
	self assert: -32002 equals: (missing at: 'code')
]

{ #category : #'tests - protocol' }
McpEndpointTest >> testTheToolTableIsDeterministicAnnotatedAndChecked [
	"tools/list (E.2, E.10, D.6): the table's tools in its order, every name of MCP's characters, every tool stating its four hints with openWorldHint false, every input schema an object; export_tonel's result size key; an unknown tool is -32602, arguments that do not fit are a tool execution error."
	| tools again unknown wrong extra |
	tools := ((self respond: 'tools/list' params: Dictionary new) at: 'result') at: 'tools'.
	again := ((self respond: 'tools/list' params: Dictionary new) at: 'result') at: 'tools'.
	self assert: (McpTools rows collect: [ :each | each at: 1 ]) asArray equals: (tools collect: [ :each | each at: 'name' ]) asArray.
	self assert: (Json render: tools) equals: (Json render: again).
	tools do: [ :each | | annotations |
		self assert: (McpTools isValidName: (each at: 'name')).
		annotations := each at: 'annotations'.
		#('readOnlyHint' 'destructiveHint' 'idempotentHint' 'openWorldHint') do: [ :hint | self assert: (annotations includesKey: hint) ].
		self assert: false equals: (annotations at: 'openWorldHint').
		self assert: 'object' equals: ((each at: 'inputSchema') at: 'type') ].
	self assert: 200000 equals: (((tools detect: [ :each | (each at: 'name') = 'export_tonel' ]) at: '_meta') at: 'anthropic/maxResultSizeChars').
	unknown := self respond: 'tools/call' params: (Dictionary new at: 'name' put: 'no_such_tool'; at: 'arguments' put: Dictionary new; yourself).
	self assert: -32602 equals: ((unknown at: 'error') at: 'code').
	wrong := self call: 'find_class' arguments: (Dictionary new at: 'pattern' put: 3; yourself).
	extra := self call: 'find_class' arguments: (Dictionary new at: 'pattern' put: 'OC'; at: 'colour' put: 'red'; yourself).
	self assert: true equals: (wrong at: 'isError').
	self assert: 'badRequest' equals: (((self structured: wrong) at: 'error') at: 'tag').
	self assert: true equals: (extra at: 'isError')
]

{ #category : #'tests - protocol' }
McpEndpointTest >> testTheReadOnlyProfileListsAndAnswersOnlyWhatReads [
	"--mcp-tools read (D.5): browsing, the transcript, image_info and the diagnostics listed and answered; open_workspace, evaluate and every code change absent — a call of one is an unknown tool."
	| names refused browse |
	endpoint profile: #read.
	names := ((((self respond: 'tools/list' params: Dictionary new) at: 'result') at: 'tools') collect: [ :each | each at: 'name' ]) asArray.
	#('image_info' 'transcript' 'list_packages' 'find_class' 'method_source' 'diagnostics' 'checkpoint' 'notices') do: [ :each | self assert: (names includes: each) ].
	#('open_workspace' 'close_workspace' 'evaluate' 'inspect' 'release' 'save_method' 'define_class' 'remove_package' 'cancel_evaluation' 'collect_garbage' 'watch' 'unwatch' 'watch_changes') do: [ :each | self deny: (names includes: each) ].
	refused := #('open_workspace' 'evaluate' 'save_method') collect: [ :each |
		((self respond: 'tools/call' params: (Dictionary new at: 'name' put: each; at: 'arguments' put: Dictionary new; yourself)) at: 'error') at: 'code' ].
	self assert: #(-32602 -32602 -32602) asArray equals: refused asArray.
	browse := self call: 'find_class' arguments: (Dictionary new at: 'pattern' put: 'OrderedCollection'; yourself).
	self assert: false equals: (browse at: 'isError')
]

{ #category : #'tests - workspaces' }
McpEndpointTest >> testInspectsABlockOfAnEvaluation [
	"Each call of a workspace is another process's, and only the one that made a block may read its variables (§6.8.11). So what the block of an evaluation uses is read there, when it is answered. Of a block that lies in another object the names are shown, and not what they hold."
	| handle fieldsOf block holder inner |
	handle := self open: 'blocks'.
	fieldsOf := [ :object | | fields |
		fields := (self structured: (self call: 'inspect' arguments: (Dictionary new at: 'workspace' put: handle; at: 'handle' put: object; yourself))) at: 'fields'.
		(fields collect: [ :each | { each at: 'name'. each at: 'readable'. each at: 'printString' } ]) asArray ].
	block := (self structured: (self evaluate: '| x var y b | x := 5. y := OrderedCollection with: 6. b := [ :z | [ x + y ]. z ]. y add: 7. b' in: handle)) at: 'object'.
	self
		assert: { { 'x'. true. '5' }. { 'y'. true. 'an OrderedCollection(6 7)' }. { 'method'. true. 'UndefinedObject>>DoIt' } }
		equals: (fieldsOf value: block).
	self
		assert: { { 'receiver'. true. 'nil' }. { 'method'. true. 'UndefinedObject>>DoIt' } }
		equals: (fieldsOf value: ((self structured: (self evaluate: '[ self ]' in: handle)) at: 'object')).
	holder := (self structured: (self evaluate: '| x | x := 5. { [ x ] }' in: handle)) at: 'object'.
	inner := ((((self structured: (self call: 'inspect' arguments: (Dictionary new at: 'workspace' put: handle; at: 'handle' put: holder; yourself))) at: 'elements') at: 'elements') first) at: 'ref'.
	self assert: { { 'x'. false. nil }. { 'method'. true. 'UndefinedObject>>DoIt' } } equals: (fieldsOf value: inner).
	self assert: { { 'method'. true. 'UndefinedObject>>DoIt' } } equals: (fieldsOf value: ((self structured: (self evaluate: 'thisContext' in: handle)) at: 'object'))
]

{ #category : #'tests - workspaces' }
McpEndpointTest >> testAWorkspaceEvaluatesInspectsAndReleases [
	"open_workspace answers a handle (w and 16 hex digits), the name and the session's number; evaluate answers the print string, the class and a handle for a value with state; inspect reads the object, its fields, a page of its elements and its owner as a diagnostic; release releases it, after which inspect is a tool error; image_info lists the workspace."
	| handle evaluated object inspected released again info |
	handle := self open: 'probe'.
	self assert: 17 equals: handle size.
	self assert: $w equals: handle first.
	evaluated := self evaluate: 'OrderedCollection new add: 3; add: 4; yourself' in: handle.
	self assert: false equals: (evaluated at: 'isError').
	self assert: 'OrderedCollection' equals: ((self structured: evaluated) at: 'className').
	self assert: ((self text: evaluated) includesSubstring: '(3 4)').
	object := (self structured: evaluated) at: 'object'.
	inspected := self call: 'inspect' arguments: (Dictionary new at: 'workspace' put: handle; at: 'handle' put: object; yourself).
	self assert: false equals: (inspected at: 'isError').
	self assert: 'OrderedCollection' equals: (((self structured: inspected) at: 'object') at: 'className').
	self assert: (((self structured: inspected) at: 'owner') includesKey: 'diagnostic').
	released := self call: 'release' arguments: (Dictionary new at: 'workspace' put: handle; at: 'handles' put: { object. 999999 }; yourself).
	self assert: { object } equals: ((self structured: released) at: 'released').
	self assert: #(999999) asArray equals: ((self structured: released) at: 'notFound').
	again := self call: 'inspect' arguments: (Dictionary new at: 'workspace' put: handle; at: 'handle' put: object; yourself).
	self assert: true equals: (again at: 'isError').
	self assert: 'notFound' equals: (((self structured: again) at: 'error') at: 'tag').
	info := self structured: (self call: 'image_info' arguments: Dictionary new).
	self assert: { handle } equals: ((info at: 'workspaces') collect: [ :each | each at: 'workspace' ]) asArray.
	self assert: 'probe' equals: (((info at: 'workspaces') at: 1) at: 'name').
	self assert: 2 equals: (info at: 'toolset')
]

{ #category : #'tests - workspaces' }
McpEndpointTest >> testEvaluateValuesABlockWithHandlesAndCutsThePrintString [
	"evaluate's arguments (E.2): handles whose objects are the arguments of the block the source is; a source that is no block of that many arguments fails; the print string is cut at 10 000 characters with a mark (E.6), its whole size in printStringSize."
	| handle object sized wrong long |
	handle := self open: 'arguments'.
	object := (self structured: (self evaluate: 'Array new: 5' in: handle)) at: 'object'.
	sized := self call: 'evaluate' arguments: (Dictionary new at: 'workspace' put: handle; at: 'source' put: '[ :each | each size * 10 ]'; at: 'arguments' put: { object }; yourself).
	self assert: '50' equals: ((self structured: sized) at: 'printString').
	wrong := self call: 'evaluate' arguments: (Dictionary new at: 'workspace' put: handle; at: 'source' put: '3 + 4'; at: 'arguments' put: { object }; yourself).
	self assert: true equals: (wrong at: 'isError').
	self assert: 'evaluationFailed' equals: (((self structured: wrong) at: 'error') at: 'tag').
	long := self structured: (self evaluate: '(1 to: 2500) asArray' in: handle).
	self assert: (long at: 'printStringSize') > 11000.
	self assert: ((long at: 'printString') includesSubstring: 'more characters cut').
	self assert: (long at: 'printString') size < 10100
]

{ #category : #'tests - workspaces' }
McpEndpointTest >> testAMissingUnknownOrClosedHandleNamesTheFix [
	"A tool that runs in a workspace without one, with an unknown handle or a closed one is a tool error naming the fix: open a workspace (C.4); closing again is idempotent."
	| missing unknown handle closed again |
	missing := self call: 'evaluate' arguments: (Dictionary new at: 'source' put: '3'; yourself).
	unknown := self evaluate: '3' in: 'w0000000000000000'.
	handle := self open: 'short'.
	self call: 'close_workspace' arguments: (Dictionary new at: 'workspace' put: handle; yourself).
	closed := self evaluate: '3' in: handle.
	again := self call: 'close_workspace' arguments: (Dictionary new at: 'workspace' put: handle; yourself).
	self assert: true equals: (missing at: 'isError').
	self assert: ((self text: missing) includesSubstring: 'open a workspace').
	self assert: 'notFound' equals: (((self structured: unknown) at: 'error') at: 'tag').
	self assert: ((self text: unknown) includesSubstring: 'open a workspace').
	self assert: 'closed' equals: (((self structured: closed) at: 'error') at: 'tag').
	self assert: ((self text: closed) includesSubstring: 'open a workspace').
	self assert: false equals: (again at: 'isError').
	self assert: endpoint workspaces isEmpty
]

{ #category : #'tests - workspaces' }
McpEndpointTest >> testTwoWorkspacesEvaluateSideBySide [
	"Workspaces by handle (D119 question 10): while one workspace's evaluation is held at a checkpoint, another workspace evaluates and answers, and browsing answers; the Processes view lists each workspace's session row with the role mcp and its name, and the held evaluation's turn under its evaluator; once released, the first answers."
	| first second var rows names var evaluations |
	first := self open: 'left'.
	second := self open: 'right'.
	self runSchedule: (self holding: #mcpSideBySideHeld until: #mcpSideBySideReleased) during: [
		self callAsync: 'evaluate' arguments: (Dictionary new at: 'workspace' put: first; at: 'source' put: 'Checkpoint reach: #mcpSideBySideHeld. 6 * 7'; yourself) id: 900.
		self serveUntil: [ (endpoint workspaceAt: first) evaluationPid notNil ].
		self assert: '7' equals: ((self structured: (self evaluate: '3 + 4' in: second)) at: 'printString').
		self assert: false equals: ((self call: 'find_class' arguments: (Dictionary new at: 'pattern' put: 'Fraction'; yourself)) at: 'isError').
		"Repeated until both sessions' rows carry their names: a parked process may be awake for nothing during a look (ADR-011 B.2)."
		self serveUntil: [
			rows := ((self structured: (self call: 'diagnostics' arguments: (Dictionary new at: 'view' put: 'processes'; yourself))) at: 'records') at: 'processes'.
			{ first. second } allSatisfy: [ :each |
				rows anySatisfy: [ :row | (row at: 'name') = (endpoint workspaceAt: each) processName ] ] ].
		evaluations := ((self structured: (self call: 'diagnostics' arguments: (Dictionary new at: 'view' put: 'evaluations'; yourself))) at: 'records') at: 'evaluations'.
		self assert: (transport responseTo: 900) isNil.
		Checkpoint reach: #mcpSideBySideReleased.
		self awaitResponse: 900 ].
	names := (rows collect: [ :each | each at: 'name' ]) asArray.
	self assert: (names includes: (endpoint workspaceAt: first) processName).
	self assert: (names includes: (endpoint workspaceAt: second) processName).
	self assert: ((endpoint workspaceAt: first) processName endsWith: ' mcp left').
	self assert: (evaluations anySatisfy: [ :each | (each at: 'evaluator') = (endpoint workspaceAt: first) evaluatorName ]).
	self assert: '42' equals: ((self structured: ((transport responseTo: 900) at: 'result')) at: 'printString')
]

{ #category : #'tests - workspaces' }
McpEndpointTest >> testTheBoundClosesTheLeastRecentlyUsedIdleWorkspace [
	"The bound (C.4): with every workspace open, opening one more closes the least recently used idle one; with none idle it is refused, naming them; a workspace idle past the idle time is closed."
	| a b c var refused |
	endpoint workspaceLimit: 2.
	a := self open: 'a'.
	b := self open: 'b'.
	self evaluate: '1' in: b.
	c := self open: 'c'.
	self assert: { b. c } asArray sorted equals: (endpoint workspaces collect: [ :each | each handle ]) asArray sorted.
	self runSchedule: (self holding: #mcpBoundHeldB and: #mcpBoundHeldC until: #mcpBoundReleased) during: [
		self callAsync: 'evaluate' arguments: (Dictionary new at: 'workspace' put: b; at: 'source' put: 'Checkpoint reach: #mcpBoundHeldB. 1'; yourself) id: 901.
		self callAsync: 'evaluate' arguments: (Dictionary new at: 'workspace' put: c; at: 'source' put: 'Checkpoint reach: #mcpBoundHeldC. 2'; yourself) id: 902.
		self serveUntil: [ (endpoint workspaceAt: b) evaluationPid notNil and: [ (endpoint workspaceAt: c) evaluationPid notNil ] ].
		refused := self call: 'open_workspace' arguments: Dictionary new.
		Checkpoint reach: #mcpBoundReleased.
		self awaitResponse: 901.
		self awaitResponse: 902 ].
	self assert: true equals: (refused at: 'isError').
	self assert: ((self text: refused) includesSubstring: b).
	self assert: 'closed' equals: (((self structured: (self evaluate: '1' in: a)) at: 'error') at: 'tag').
	endpoint idleMillis: 0.
	endpoint serveSlice.
	self assert: endpoint workspaces isEmpty
]

{ #category : #'tests - cancellation' }
McpEndpointTest >> testTheClientsCancelEndsTheEvaluationAndNothingIsSent [
	"notifications/cancelled (stdio; E.4, C.5): the held evaluation is cancelled through the session's own request, nothing is sent for the request, and the workspace goes on: its next evaluation answers. The cancel is sent once the evaluation is held at its checkpoint (serveUntilHeldAt:; slice WS-K51)."
	| handle var sent var next |
	handle := self open: 'cancel'.
	self runSchedule: (self holding: #mcpCancelHeld until: #mcpCancelReleased) during: [
		self callAsync: 'evaluate' arguments: (Dictionary new at: 'workspace' put: handle; at: 'source' put: 'Checkpoint reach: #mcpCancelHeld. 1'; yourself) id: 903.
		self serveUntilHeldAt: #mcpCancelHeld.
		self send: (Dictionary new at: 'jsonrpc' put: '2.0'; at: 'method' put: 'notifications/cancelled'; at: 'params' put: (Dictionary new at: 'requestId' put: 903; at: 'reason' put: 'the test'; yourself); yourself).
		self serveUntil: [ endpoint isQuiet ].
		sent := transport sent size.
		next := self evaluate: '3 + 4' in: handle.
		Checkpoint reach: #mcpCancelReleased ].
	self assert: (transport responseTo: 903) isNil.
	self assert: '7' equals: ((self structured: next) at: 'printString').
	self assert: sent + 1 equals: transport sent size
]

{ #category : #'tests - cancellation' }
McpEndpointTest >> testLegacySessionsKeepTheirRequestIdsApart [
	"The legacy session id scopes request ids (C.2): two legacy sessions evaluate under the same id; session a's notifications/cancelled cancels a's call alone, and b's answers. The cancel is sent once a's evaluation is held at its checkpoint (serveUntilHeldAt:; slice WS-K51)."
	| left right |
	#('a' 'b') do: [ :each |
		self legacy: 'initialize' params: (Dictionary new at: 'protocolVersion' put: '2025-11-25'; at: 'capabilities' put: Dictionary new; yourself) id: 0 session: each ].
	left := self open: 'left'.
	right := self open: 'right'.
	self runSchedule: (self holding: #mcpLegacyHeld until: #mcpLegacyReleased) during: [
		self legacy: 'tools/call' params: (Dictionary new at: 'name' put: 'evaluate'; at: 'arguments' put: (Dictionary new at: 'workspace' put: left; at: 'source' put: 'Checkpoint reach: #mcpLegacyHeld. 1'; yourself); yourself) id: 7 session: 'a'.
		self legacy: 'tools/call' params: (Dictionary new at: 'name' put: 'evaluate'; at: 'arguments' put: (Dictionary new at: 'workspace' put: right; at: 'source' put: '6 * 7'; yourself); yourself) id: 7 session: 'b'.
		self serveUntilHeldAt: #mcpLegacyHeld.
		self serveUntil: [ transport sentObjects anySatisfy: [ :each | (each at: 'id' ifAbsent: [ nil ]) = 7 ] ].
		endpoint receive: '{"jsonrpc":"2.0","method":"notifications/cancelled","params":{"requestId":7}}' exchange: nil session: 'a'.
		self serveUntil: [ endpoint isQuiet ].
		Checkpoint reach: #mcpLegacyReleased ].
	self assert: 1 equals: (transport sentObjects select: [ :each | (each at: 'id' ifAbsent: [ nil ]) = 7 ]) size.
	self assert: '42' equals: ((((transport responseTo: 7) at: 'result') at: 'structuredContent') at: 'printString')
]

{ #category : #'tests - cancellation' }
McpEndpointTest >> testATimeoutCancelsTheEvaluationAndProgressIsReported [
	"evaluate's timeoutSeconds (E.4): an evaluation held past its limit is cancelled through the session's own request and answered with a tool error naming the limit; meanwhile a request that carried a progressToken got notifications/progress, increasing; the workspace goes on."
	| handle reply progress |
	"The limit comes long after the first progress is due, so that a late round of the endpoint still reports it first."
	endpoint millisPerSecond: 100; progressIntervalMillis: 30.
	handle := self open: 'timeout'.
	self runSchedule: (self holding: #mcpTimeoutHeld until: #mcpTimeoutReleased) during: [
		self request: 'tools/call' params: (Dictionary new
			at: 'name' put: 'evaluate';
			at: 'arguments' put: (Dictionary new at: 'workspace' put: handle; at: 'source' put: 'Checkpoint reach: #mcpTimeoutHeld. 1'; at: 'timeoutSeconds' put: 7; yourself);
			at: '_meta' put: (Dictionary new at: 'progressToken' put: 'tok'; yourself);
			yourself) id: 904.
		self serveSleepingUntil: [ (transport responseTo: 904) notNil ].
		Checkpoint reach: #mcpTimeoutReleased ].
	reply := (transport responseTo: 904) at: 'result'.
	progress := transport notifications: 'notifications/progress'.
	self assert: true equals: (reply at: 'isError').
	self assert: 'timeout' equals: (((self structured: reply) at: 'error') at: 'tag').
	self assert: ((self text: reply) includesSubstring: '7 seconds').
	self assert: progress notEmpty.
	self assert: (progress allSatisfy: [ :each | ((each at: 'params') at: 'progressToken') = 'tok' ]).
	2 to: progress size do: [ :index |
		self assert: (((progress at: index) at: 'params') at: 'progress') > (((progress at: index - 1) at: 'params') at: 'progress') ].
	self assert: '7' equals: ((self structured: (self evaluate: '3 + 4' in: handle)) at: 'printString')
]

{ #category : #tests }
McpEndpointTest >> testEachProgressOfACallIsAboveTheOneBefore [
	"E.4; MCP, 'The progress value MUST increase with each notification': two notifications within one second, which a late round of the endpoint brings, have different values, and a later one has the seconds again once they are more. The first may be 0, as a test run's is."
	| call |
	call := McpCall id: 1 scope: nil exchange: nil era: #modern version: '2026-07-28' row: (McpTools rowNamed: 'evaluate') arguments: Dictionary new progressToken: 'tok'.
	self assert: '#(0 1 2 3 4 9 10)' equals: (#(0 0 2 2 3 9 9) collect: [ :seconds | call noteProgress: seconds ]) asArray printString
]

{ #category : #'tests - cancellation' }
McpEndpointTest >> testEveryProgressReportSaysMore [
	"MCP wants the progress of a call to grow with every report (ADR-035 E.4). An evaluation's is its seconds, and after a late round of the endpoint two reports may fall into one second. Here the first report comes late, at least three seconds of one millisecond after the call reached its session; from then on a second is so long that no further one passes. The evaluation stands at its checkpoint before the reports begin, however late its evaluator comes to it. So nothing depends on how fast the machine is."
	| handle workspace progress |
	handle := self open: 'reports'.
	workspace := endpoint workspaceAt: handle.
	self runSchedule: (self holding: #mcpReportsHeld until: #mcpReportsReleased) during: [
		self request: 'tools/call' params: (Dictionary new
			at: 'name' put: 'evaluate';
			at: 'arguments' put: (Dictionary new at: 'workspace' put: handle; at: 'source' put: 'Checkpoint reach: #mcpReportsHeld. 1'; yourself);
			at: '_meta' put: (Dictionary new at: 'progressToken' put: 'more'; yourself);
			yourself) id: 905.
		self serveUntilHeldAt: #mcpReportsHeld.
		self serveSleepingUntil: [ workspace current sentMillis >= 3 ].
		endpoint progressIntervalMillis: 0; millisPerSecond: 1.
		self serveUntil: [ (transport notifications: 'notifications/progress') notEmpty ].
		endpoint millisPerSecond: 1000000000.
		self serveUntil: [ (transport notifications: 'notifications/progress') size >= 5 ].
		Checkpoint reach: #mcpReportsReleased ].
	self serveUntil: [ (transport responseTo: 905) notNil ].
	progress := (transport notifications: 'notifications/progress') collect: [ :each | (each at: 'params') at: 'progress' ].
	self assert: progress first >= 3.
	2 to: progress size do: [ :index | self assert: (progress at: index) > (progress at: index - 1) ].
	self assert: false equals: (((transport responseTo: 905) at: 'result') at: 'isError')
]

{ #category : #'tests - code' }
McpEndpointTest >> testCodeToolsWriteOnTheirBaseAndReadsRegister [
	"Toolset 2 (ADR-035 K.4 item 3; slice WS-MV3): a write names its workspace and its base — absent for a new method, the base method_source answered for one that exists —; the reply answers the new base; a missing base, a base of another kind and a stale one are refused before any effect; remove_method removes on its base. A read with a workspace registers what it read: workspace A's change of a method B read comes as a notice heading B's next reply — who, the source now, the base now —, delivered once, and A's own reply carries none."
	| a b |
	a := self open: 'writer'.
	b := self open: 'reader'.
	self removeFixtureSelector: #mcpProbe.
	[ | saved again missing wrong base stale read report quiet removed |
	saved := self save: 'mcpProbe ^ 1' in: a base: 'absent'.
	self assert: false equals: (saved at: 'isError').
	base := (self structured: saved) at: 'base'.
	self assert: (base beginsWith: 'm').
	again := self save: 'mcpProbe ^ 2' in: a base: 'absent'.
	self assert: 'stale' equals: (self tagOf: again).
	missing := self call: 'save_method' arguments: (Dictionary new at: 'workspace' put: a; at: 'class' put: 'McpEndpointFixture'; at: 'side' put: 'instance'; at: 'source' put: 'mcpProbe ^ 2'; yourself).
	self assert: 'badRequest' equals: (self tagOf: missing).
	wrong := self save: 'mcpProbe ^ 2' in: a base: 'c1.2'.
	self assert: 'badRequest' equals: (self tagOf: wrong).
	read := self sourceOf: #mcpProbe in: b.
	self assert: ((read at: 'base') beginsWith: 'm').
	self assert: false equals: ((self save: 'mcpProbe ^ 2' in: a base: base) at: 'isError').
	stale := self save: 'mcpProbe ^ 3' in: a base: base.
	self assert: 'stale' equals: (self tagOf: stale).
	self assert: 2 equals: McpEndpointFixture new mcpProbe.
	report := self call: 'list_packages' arguments: (Dictionary new at: 'workspace' put: b; yourself).
	self assert: (((self structured: report) at: 'notices') anySatisfy: [ :each | (each at: 'selector') = 'mcpProbe' and: [ (each at: 'source') = 'mcpProbe ^ 2' and: [ ((each at: 'by') beginsWith: 'workspace ') and: [ (each at: 'base') beginsWith: 'm' ] ] ] ]).
	self assert: ((self text: report) beginsWith: 'Notices:').
	quiet := self call: 'list_packages' arguments: (Dictionary new at: 'workspace' put: b; yourself).
	self deny: ((self structured: quiet) includesKey: 'notices').
	self deny: ((self structured: (self call: 'list_packages' arguments: (Dictionary new at: 'workspace' put: a; yourself))) includesKey: 'notices').
	removed := self call: 'remove_method' arguments: (Dictionary new at: 'workspace' put: a; at: 'class' put: 'McpEndpointFixture'; at: 'side' put: 'instance'; at: 'selector' put: 'mcpProbe'; at: 'base' put: (self baseOf: #mcpProbe in: a); yourself).
	self assert: false equals: (removed at: 'isError').
	self deny: (McpEndpointFixture includesSelector: #mcpProbe) ]
		ensure: [ self removeFixtureSelector: #mcpProbe ]
]

{ #category : #support }
McpEndpointTest >> packageArguments: aName in: aHandle base: aBase with: somePairs [
	"define_package's arguments: the workspace aHandle, the package aName and aBase, with somePairs' { key. value } besides."
	| arguments |
	arguments := Dictionary new at: 'workspace' put: aHandle; at: 'name' put: aName; at: 'base' put: aBase; yourself.
	somePairs do: [ :pair | arguments at: (pair at: 1) put: (pair at: 2) ].
	^ arguments
]

{ #category : #support }
McpEndpointTest >> packageBaseOf: aName in: aHandle [
	"The base list_packages answers for the package aName in the workspace aHandle — a read that registers the packages and delivers the workspace's notices."
	^ (self packageRowOf: aName in: aHandle) at: 'base'
]

{ #category : #support }
McpEndpointTest >> packageRowOf: aName in: aHandle [
	"What list_packages has of the package aName, on whatever page: other tests leave packages in the image."
	^ (self pagesOf: 'list_packages' rows: 'packages' arguments: (Dictionary new at: 'workspace' put: aHandle; yourself) limit: 1000) detect: [ :each | (each at: 'name') = aName ]
]

{ #category : #'tests - packages' }
McpEndpointTest >> testDefinePackageOnItsBaseRedefinesIt [
	"Slice WS-K42 (ADR-035 K.4 item 3): define_package on the base list_packages answered redefines the package — its comment, an argument left out keeping its requirements, then its requirements, keeping its comment —, answering the new base; the old base is stale, absent for a package that exists stale, a base of another kind a badRequest; the manager refuses an unknown requirement and a cycle, named; under a project a kernel package is refused (kernel). Workspace B, which read the packages, gets the redefinition as a notice heading its next reply — packageChanged, who, the record and the new base —, and A's own reply carries none. What the write expects of the record goes with its request, its state with the comment (the review's n1): the manager's turn refuses a redefinition whose package's comment changed after its base was checked."
	| writer a b name other |
	writer := SourcesWriter spawnOn: '/granted-never-written' applicationPackages: #() asReadOnlyCopy.
	endpoint stop.
	endpoint := (McpEndpoint on: transport) sourcesWriter: writer; start; yourself.
	a := self open: 'writer'.
	b := self open: 'reader'.
	name := (self freshName: 'K42Package') asString.
	other := (self freshName: 'K42Requiring') asString.
	[ | var reply base var newBase var record notice var refused kernel expected |
	reply := self call: 'define_package' arguments: (self packageArguments: name in: a base: 'absent' with: #(#('requires' #('Kernel-Objects')) #('comment' 'First.'))).
	self assert: false equals: (reply at: 'isError').
	base := (self structured: reply) at: 'base'.
	self assert: (base beginsWith: 'p').
	self assert: base equals: (self packageBaseOf: name in: b).
	reply := self call: 'define_package' arguments: (self packageArguments: name in: a base: base with: #(#('comment' 'Second.'))).
	self assert: false equals: (reply at: 'isError').
	newBase := (self structured: reply) at: 'base'.
	self deny: base = newBase.
	record := PackageManager packageNamed: name asSymbol.
	self assert: { #(#'Kernel-Objects') asArray. 'Second.' } equals: { record requires asArray. record comment }.
	self assert: 'stale' equals: (self tagOf: (self call: 'define_package' arguments: (self packageArguments: name in: a base: base with: #(#('comment' 'Third.'))))).
	self assert: 'stale' equals: (self tagOf: (self call: 'define_package' arguments: (self packageArguments: name in: a base: 'absent' with: #()))).
	self assert: 'badRequest' equals: (self tagOf: (self call: 'define_package' arguments: (self packageArguments: name in: a base: 'c1.2' with: #()))).
	self assert: 'Second.' equals: (PackageManager packageNamed: name asSymbol) comment.
	reply := self call: 'list_packages' arguments: (Dictionary new at: 'workspace' put: b; yourself).
	notice := ((self structured: reply) at: 'notices') detect: [ :each | (each at: 'change') = 'packageChanged' and: [ (each at: 'class') = name ] ] ifNone: [ nil ].
	self assert: notice notNil.
	self assert: ((notice at: 'by') beginsWith: 'workspace ').
	self assert: newBase equals: (notice at: 'base').
	self assert: ((notice at: 'record') includesSubstring: 'Second.').
	self assert: ((self text: reply) includesSubstring: 'package ', name, ' redefined by').
	self deny: ((self structured: (self call: 'list_packages' arguments: (Dictionary new at: 'workspace' put: a; yourself))) includesKey: 'notices').
	reply := self call: 'define_package' arguments: (self packageArguments: name in: a base: newBase with: #(#('requires' #('Kernel-Objects' 'Kernel-Collections')))).
	self assert: false equals: (reply at: 'isError').
	newBase := (self structured: reply) at: 'base'.
	record := PackageManager packageNamed: name asSymbol.
	self assert: { #(#'Kernel-Objects' #'Kernel-Collections') asArray. 'Second.' } equals: { record requires asArray. record comment }.
	self assert: 'refused' equals: (self tagOf: (self call: 'define_package' arguments: (self packageArguments: name in: a base: newBase with: #(#('requires' #('No-Such-Package')))))).
	self call: 'define_package' arguments: (self packageArguments: other in: a base: 'absent' with: { { 'requires'. { name } } }).
	refused := self call: 'define_package' arguments: (self packageArguments: name in: a base: newBase with: { { 'requires'. { other } } }).
	self assert: 'refused' equals: (self tagOf: refused).
	self assert: ((((self structured: refused) at: 'error') at: 'text') includesSubstring: 'would require itself').
	kernel := self call: 'define_package' arguments: (self packageArguments: 'Kernel-Objects' in: a base: (self packageBaseOf: 'Kernel-Objects' in: a) with: #(#('comment' 'Redefined by McpEndpointTest.'))).
	self assert: 'refused' equals: (self tagOf: kernel).
	self assert: 'kernel' equals: (((self structured: kernel) at: 'error') at: 'reason').
	self deny: (PackageManager packageNamed: #'Kernel-Objects') comment = 'Redefined by McpEndpointTest.'.
	expected := PackageManager expectationOf: 'package ', name.
	self assert: 2 equals: expected size.
	self assert: ((expected at: 2) includesSubstring: '''Second.''').
	PackageManager apply: (PackageDefinition redefining: name requires: record requires comment: 'Meanwhile.') origin: nil writer: 'browser session 99' filesFollow: false expecting: nil ifRefused: [ :each | self fail: each text ].
	refused := PackageManager apply: (PackageDefinition redefining: name requires: record requires comment: 'Mine.') origin: nil writer: 'mcp' filesFollow: false expecting: { expected } asReadOnlyCopy ifRefused: [ :each | each ].
	self assert: #stale equals: refused tag.
	self assert: (refused text includesSubstring: 'changed after its base was checked').
	self assert: (refused text includesSubstring: 'Meanwhile.').
	self assert: 'Meanwhile.' equals: (PackageManager packageNamed: name asSymbol) comment ]
		ensure: [
			PackageManager apply: (PackageRemoval name: other asSymbol) ifRefused: [ :each | each ].
			PackageManager apply: (PackageRemoval name: name asSymbol) ifRefused: [ :each | each ] ]
]

{ #category : #'tests - packages' }
McpEndpointTest >> testAnEvaluationDoesNotRedefineAPackagesRecord [
	"The review of slice WS-K42, M1 (its probes): a workspace's evaluation that redefines a package's record through its own PackageManager apply: is refused before its request (CodeChangeConflict, pointing to define_package) — over another workspace's package, and over the record of a package the image was built with (D143's image code, without a project) —, as its removal of the image's class is (the control); nothing changes. A new package's definition by an evaluation stays its own."
	| a b name fresh |
	a := self open: 'theirs'.
	b := self open: 'mine'.
	name := (self freshName: 'K42EvalOther') asString.
	fresh := (self freshName: 'K42EvalFresh') asString.
	[ | before refused image removal defined |
	before := (PackageManager packageNamed: #'Kernel-Tests') comment.
	self assert: false equals: ((self call: 'define_package' arguments: (self packageArguments: name in: a base: 'absent' with: #(#('comment' 'Theirs.')))) at: 'isError').
	refused := self evaluate: '[ (PackageManager apply: (PackageDefinition redefining: #', name, ' requires: #() comment: ''Evaluated over theirs.'')) kind ] on: CodeChangeConflict do: [ :e | e return: e messageText asString ]' in: b.
	self assert: ((self text: refused) includesSubstring: 'does not redefine the package') description: (self text: refused).
	self assert: ((self text: refused) includesSubstring: 'define_package').
	image := self evaluate: '[ (PackageManager apply: (PackageDefinition redefining: #''Kernel-Tests'' requires: (PackageManager packageNamed: #''Kernel-Tests'') requires comment: ''Evaluated over the image.'')) kind ] on: CodeChangeConflict do: [ :e | e return: e messageText asString ]' in: b.
	self assert: ((self text: image) includesSubstring: 'does not redefine the package') description: (self text: image).
	removal := self evaluate: '[ (PackageManager apply: (ClassRemoval className: #McpEndpointFixture)) kind ] on: CodeChangeConflict do: [ :e | e return: e messageText asString ]' in: b.
	self assert: ((self text: removal) includesSubstring: 'own code, as the build loaded it') description: (self text: removal).
	self assert: 'Theirs.' equals: (PackageManager packageNamed: name asSymbol) comment.
	self assert: before equals: (PackageManager packageNamed: #'Kernel-Tests') comment.
	self assert: (Smalltalk includesKey: #McpEndpointFixture).
	defined := self evaluate: '(PackageManager apply: (PackageDefinition name: #', fresh, ' requires: #() comment: nil)) kind' in: b.
	self assert: ((self text: defined) includesSubstring: 'packageDefined') description: (self text: defined) ]
		ensure: [
			PackageManager apply: (PackageRemoval name: fresh asSymbol) ifRefused: [ :each | each ].
			PackageManager apply: (PackageRemoval name: name asSymbol) ifRefused: [ :each | each ] ]
]

{ #category : #'tests - packages' }
McpEndpointTest >> testAnEvaluationDoesNotRedefineAKernelPackagesRecordUnderAProject [
	"The review of slice WS-K42, M1 (its second probe): under a project the tool refuses a kernel package's redefinition (kernel, B.5), and a workspace's evaluation is refused it too, before its request; the record stays as it was."
	| writer b before |
	writer := SourcesWriter spawnOn: '/granted-never-written' applicationPackages: #() asReadOnlyCopy.
	endpoint stop.
	endpoint := (McpEndpoint on: transport) sourcesWriter: writer; start; yourself.
	b := self open: 'mine'.
	before := (PackageManager packageNamed: #'Kernel-Objects') comment.
	[ | tool refused |
	tool := self call: 'define_package' arguments: (self packageArguments: 'Kernel-Objects' in: b base: (self packageBaseOf: 'Kernel-Objects' in: b) with: #(#('comment' 'Tool over the kernel.'))).
	self assert: 'refused' equals: (self tagOf: tool).
	refused := self evaluate: '[ (PackageManager apply: (PackageDefinition redefining: #''Kernel-Objects'' requires: (PackageManager packageNamed: #''Kernel-Objects'') requires comment: ''Evaluated over the kernel.'')) kind ] on: CodeChangeConflict do: [ :e | e return: e messageText asString ]' in: b.
	self assert: ((self text: refused) includesSubstring: 'does not redefine the package').
	self assert: before equals: (PackageManager packageNamed: #'Kernel-Objects') comment ]
		ensure: [
			(PackageManager packageNamed: #'Kernel-Objects') comment = before ifFalse: [
				PackageManager apply: (PackageDefinition redefining: #'Kernel-Objects' requires: (PackageManager packageNamed: #'Kernel-Objects') requires comment: before) ifRefused: [ :each | each ] ] ]
]

{ #category : #'tests - packages' }
McpEndpointTest >> testAProjectsPackageRemovedIsTheApplicationsAgainOnceDefinedAgain [
	"The review of slice WS-K42, n2 (its third probe): under a project whose host names a package, the package removed through the tools leaves the application's packages, and defined again — here by a workspace's evaluation, which writes no file — is the application's again as soon as the registry holds it, not only after a restart: image_info names it again, and list_packages calls it the application's."
	| writer b name |
	name := (self freshName: 'K42Project') asString.
	writer := SourcesWriter spawnOn: '/granted-never-written' applicationPackages: { name asSymbol } asReadOnlyCopy.
	endpoint stop.
	endpoint := (McpEndpoint on: transport) sourcesWriter: writer; start; yourself.
	b := self open: 'mine'.
	[ | listed |
	self assert: false equals: ((self call: 'define_package' arguments: (self packageArguments: name in: b base: 'absent' with: #())) at: 'isError').
	self assert: { name } equals: ((self structured: (self call: 'image_info' arguments: Dictionary new)) at: 'applicationPackages') asArray.
	self assert: false equals: ((self call: 'remove_package' arguments: (Dictionary new at: 'workspace' put: b; at: 'name' put: name; at: 'base' put: (self packageBaseOf: name in: b); yourself)) at: 'isError').
	self assert: #() asArray equals: ((self structured: (self call: 'image_info' arguments: Dictionary new)) at: 'applicationPackages') asArray.
	self assert: ((self text: (self evaluate: '(PackageManager apply: (PackageDefinition name: #', name, ' requires: #() comment: nil)) kind' in: b)) includesSubstring: 'packageDefined').
	self assert: { name } equals: ((self structured: (self call: 'image_info' arguments: Dictionary new)) at: 'applicationPackages') asArray.
	listed := self packageRowOf: name in: b.
	self assert: 'application' equals: (listed at: 'origin') ]
		ensure: [ PackageManager apply: (PackageRemoval name: name asSymbol) ifRefused: [ :each | each ] ]
]

{ #category : #'tests - packages' }
McpEndpointTest >> testRedefiningAnotherWritersPackageAsksTheUser [
	"Slice WS-K42 (ADR-035 K.4 item 6, as for define_class): B redefines a package a browser tab redefined last — the user is asked, the dialog showing the record's difference —; keep declines it and writes nothing; replace on a retry redefines it. Without a project the record of a package the image was built with is the image's own code (D143): its redefinition asks too, the dialog naming the build, and keep leaves it as it is."
	| b name |
	b := self open: 'mine'.
	name := (self freshName: 'K42Asked') asString.
	[ | defined arguments var result dialog var kept replaced image |
	capabilities := self asking.
	defined := self call: 'define_package' arguments: (self packageArguments: name in: b base: 'absent' with: #(#('requires' #('Kernel-Objects')) #('comment' 'Mine first.'))).
	self assert: false equals: (defined at: 'isError').
	PackageManager apply: (PackageDefinition redefining: name requires: #(#'Kernel-Objects') comment: 'Theirs.') origin: nil writer: 'browser session 99' filesFollow: false expecting: nil ifRefused: [ :each | self fail: each text ].
	SystemChangeNotifier flush.
	arguments := self packageArguments: name in: b base: (self packageBaseOf: name in: b) with: #(#('comment' 'Mine again.')).
	result := self call: 'define_package' arguments: arguments.
	self assert: 'input_required' equals: (result at: 'resultType').
	dialog := (((result at: 'inputRequests') at: 'approval') at: 'params') at: 'message'.
	self assert: (dialog includesSubstring: 'package ', name, ' — redefined by').
	self assert: (dialog includesSubstring: '- comment ''Theirs.''').
	self assert: (dialog includesSubstring: '+ comment ''Mine again.''').
	kept := self retryTool: 'define_package' arguments: arguments state: (result at: 'requestState') decision: 'keep'.
	self assert: 'declined' equals: (self tagOf: kept).
	self assert: 'Theirs.' equals: (PackageManager packageNamed: name asSymbol) comment.
	result := self call: 'define_package' arguments: arguments.
	self assert: 'input_required' equals: (result at: 'resultType').
	replaced := self retryTool: 'define_package' arguments: arguments state: (result at: 'requestState') decision: 'replace'.
	self assert: false equals: (replaced at: 'isError').
	self assert: 'Mine again.' equals: (PackageManager packageNamed: name asSymbol) comment.
	image := self packageArguments: 'Kernel-Tests' in: b base: (self packageBaseOf: 'Kernel-Tests' in: b) with: #(#('comment' 'Redefined by McpEndpointTest.')).
	result := self call: 'define_package' arguments: image.
	self assert: 'input_required' equals: (result at: 'resultType').
	self assert: (((((result at: 'inputRequests') at: 'approval') at: 'params') at: 'message') includesSubstring: 'the build').
	kept := self retryTool: 'define_package' arguments: image state: (result at: 'requestState') decision: 'keep'.
	self assert: 'declined' equals: (self tagOf: kept).
	self deny: (PackageManager packageNamed: #'Kernel-Tests') comment = 'Redefined by McpEndpointTest.' ]
		ensure: [
			capabilities := nil.
			PackageManager apply: (PackageRemoval name: name asSymbol) ifRefused: [ :each | each ] ]
]

{ #category : #'tests - packages' }
McpEndpointTest >> testTheApplicationsPackagesFollowDefinePackageAndRemovePackage [
	"Slice WS-K42 (ADR-035 B.4, E.3): under a project — here one whose build loaded no package — a package define_package adds is the application's at once: image_info's applicationPackages names it, and run_tests without a package runs its tests, the workspace's evaluator getting the names from its front process; remove_package takes it out again."
	| writer handle name class |
	writer := SourcesWriter spawnOn: '/granted-never-written' applicationPackages: #() asReadOnlyCopy.
	endpoint stop.
	endpoint := (McpEndpoint on: transport) sourcesWriter: writer; start; yourself.
	handle := self open: 'application'.
	name := (self freshName: 'K42App') asString.
	class := (self freshName: 'K42AppTest') asString.
	[ | defined classBase structured removed |
	self assert: #() asArray equals: ((self structured: (self call: 'image_info' arguments: Dictionary new)) at: 'applicationPackages') asArray.
	defined := self call: 'define_package' arguments: (self packageArguments: name in: handle base: 'absent' with: #(#('requires' #('SUnit')))).
	self assert: false equals: (defined at: 'isError').
	self assert: { name } equals: ((self structured: (self call: 'image_info' arguments: Dictionary new)) at: 'applicationPackages') asArray.
	classBase := (self structured: (self call: 'define_class' arguments: (Dictionary new
		at: 'workspace' put: handle;
		at: 'package' put: name;
		at: 'base' put: 'absent';
		at: 'definition' put: 'Class { #name : #', class, ', #superclass : #TestCase, #category : #K42 }';
		at: 'methods' put: { Dictionary new at: 'side' put: 'instance'; at: 'source' put: 'testK42Default
	self assert: true'; at: 'category' put: 'tests'; yourself };
		yourself))) at: 'base'.
	structured := self structured: (self runTests: #() in: handle).
	self assert: 1 equals: (structured at: 'selected').
	self assert: name, '.', class, '>>testK42Default' equals: ((structured at: 'tests') first at: 'name').
	self assert: false equals: ((self call: 'remove_class' arguments: (Dictionary new at: 'workspace' put: handle; at: 'class' put: class; at: 'base' put: classBase; yourself)) at: 'isError').
	removed := self call: 'remove_package' arguments: (Dictionary new at: 'workspace' put: handle; at: 'name' put: name; at: 'base' put: (self packageBaseOf: name in: handle); yourself).
	self assert: false equals: (removed at: 'isError').
	self assert: #() asArray equals: ((self structured: (self call: 'image_info' arguments: Dictionary new)) at: 'applicationPackages') asArray.
	self assert: 0 equals: ((self structured: (self runTests: #() in: handle)) at: 'selected') ]
		ensure: [
			(Smalltalk includesKey: class asSymbol) ifTrue: [ PackageManager apply: (ClassRemoval className: class asSymbol) ifRefused: [ :each | each ] ].
			PackageManager apply: (PackageRemoval name: name asSymbol) ifRefused: [ :each | each ] ]
]

{ #category : #'tests - code' }
McpEndpointTest >> testIdentityIsNeitherDefinedNorSubclassedOverMcp [
	"§1.7.4 and the administrator's decision D190: save_method of ==, ~~, ~= or identityHash, on
	either side of a class, is an error with the compilers' policy error, nothing installed;
	define_class of a class under UndefinedObject, True or False is an error with the text that
	says why, nothing defined."
	| handle package name |
	handle := self open: 'identity'.
	package := self freshName: 'McpIdentityPackage'.
	name := self freshName: 'McpIdentity'.
	[ PackageManager apply: (PackageDefinition name: package requires: #() comment: 'A scratch package of McpEndpointTest.').
	#('== anObject ^ true' '~~ anObject ^ false' '~= anObject ^ false' 'identityHash ^ 7') do: [ :source |
		#('instance' 'class') do: [ :side |
			| refused |
			refused := self call: 'save_method' arguments: (Dictionary new at: 'workspace' put: handle; at: 'class' put: 'McpEndpointFixture'; at: 'side' put: side; at: 'source' put: source; at: 'base' put: 'absent'; yourself).
			self assert: true equals: (refused at: 'isError').
			self assert: ((self text: refused) includesSubstring: 'no class defines them') description: (self text: refused) ] ].
	Behavior protectedSelectors do: [ :selector |
		self deny: (McpEndpointFixture includesSelector: selector).
		self deny: (McpEndpointFixture class includesSelector: selector) ].
	#(#UndefinedObject #True #False) do: [ :superclass |
		| refused |
		refused := self call: 'define_class' arguments: (Dictionary new
			at: 'workspace' put: handle; at: 'package' put: package asString;
			at: 'definition' put: 'Class { #name : #' , name , ', #superclass : #' , superclass , ', #category : ''' , package , ''' }';
			at: 'base' put: 'absent'; yourself).
		self assert: true equals: (refused at: 'isError').
		self assert: ((self text: refused) includesSubstring: (ClassDefinitionReader unsubclassableMessageFor: superclass)) description: (self text: refused) ].
	self deny: (Smalltalk includesKey: name) ]
		ensure: [ PackageManager apply: (PackageRemoval name: package) ifRefused: [ :refusal | nil ] ]
]

{ #category : #'tests - code' }
McpEndpointTest >> testANewVariableReachesTheObjectsWithItsMethods [
	"§28.3, D274 over MCP: classify_class says that a header's new variable reaches the objects that exist,
	and changes nothing; define_class makes the change with the methods that come along, a method that
	exists on its own base, and answers the variables, how many objects have them now and the
	class's new base. Another workspace that had read a method hears of its change, and of the
	class's with the new header. Methods with a header that brings no variable are refused, and so
	is a method that changed after its base was checked."
	| a b name package header define |
	a := self open: 'writer'.
	b := self open: 'reader'.
	package := self freshName: 'McpLayoutPackage'.
	name := self freshName: 'McpLayout'.
	header := [ :variables | 'Class { #name : #', name, ', #superclass : #IdentityObject, #instVars : [ ', variables, ' ], #category : ''', package, ''' }' ].
	define := [ :variables :base :methods |
		self call: 'define_class' arguments: (Dictionary new
			at: 'workspace' put: a;
			at: 'package' put: package asString;
			at: 'definition' put: (header value: variables);
			at: 'base' put: base;
			at: 'methods' put: methods;
			yourself) ].
	[ | var reply var base objects var classified notices expected refusal var methodBase |
	PackageManager apply: (PackageDefinition name: package requires: #() comment: 'A scratch package of McpEndpointTest.').
	reply := define value: '''owner''' value: 'absent' value: { self method: 'owner ^ owner' base: nil. self method: 'text ^ 1' base: nil }.
	self deny: (reply at: 'isError') description: (self text: reply).
	base := (self structured: reply) at: 'base'.
	objects := (1 to: 5) collect: [ :each | (Smalltalk at: name) new ].
	methodBase := (self structured: (self call: 'method_source' arguments: (Dictionary new at: 'workspace' put: b; at: 'class' put: name asString; at: 'side' put: 'instance'; at: 'selector' put: 'text'; yourself))) at: 'base'.
	self call: 'describe_class' arguments: (Dictionary new at: 'workspace' put: b; at: 'class' put: name asString; yourself).
	classified := self structured: (self call: 'classify_class' arguments: (Dictionary new at: 'definition' put: (header value: '''owner'', ''currency'''); yourself)).
	self assert: { 'layoutChanging'. #('instanceVariables') asArray } equals: { classified at: 'kind'. classified at: 'properties' }.
	RuntimeDiagnostics localSpace first ifFalse: [ self assert: (classified at: 'objects') >= 5 ].
	self assert: 1 equals: (Smalltalk at: name) instSize.
	reply := define value: '''owner''' value: base value: { self method: 'more ^ 2' base: nil }.
	self assert: 'refused' equals: (self tagOf: reply).
	reply := define value: '''owner'', ''currency''' value: base value: { self method: 'text ^ currency' base: nil }.
	self assert: (reply at: 'isError') description: 'a method that exists is replaced on its base alone'.
	self assert: 1 equals: (Smalltalk at: name) instSize.
	reply := define value: '''owner'', ''currency''' value: base value: { self method: 'text ^ currency' base: methodBase. self method: 'currency: aSymbol currency := aSymbol' base: nil }.
	self deny: (reply at: 'isError') description: (self text: reply).
	self assert: { 'classChanged'. #('currency') asArray. 5. 1 } equals: (#('change' 'variables' 'objects' 'version') collect: [ :key | (self structured: reply) at: key ]).
	self deny: base = ((self structured: reply) at: 'base').
	objects first perform: #currency: with: #chf.
	self assert: #(#chf nil) asArray equals: ((objects copyFrom: 1 to: 2) collect: [ :each | each text ]).
	SystemChangeNotifier flush.
	notices := (self structured: (self call: 'list_packages' arguments: (Dictionary new at: 'workspace' put: b; yourself))) at: 'notices'.
	self assert: (notices anySatisfy: [ :each | (each at: 'change') = 'classChanged' and: [ (each at: 'definition') includesSubstring: '''currency''' ] ]).
	self assert: (notices anySatisfy: [ :each | (each at: 'change') = 'methodChanged' and: [ (each at: 'source') = 'text ^ currency' ] ]).
	"In the manager's turn: a method saved after the endpoint checked its base."
	expected := { PackageManager expectationOf: 'class ', name. PackageManager expectationOf: 'method ', name, ' instance text' } asReadOnlyCopy.
	PackageManager apply: (MethodSave className: name side: #instance source: 'text ^ #theirs' category: nil epoch: nil).
	refusal := PackageManager
		apply: (ClassUpdate className: name definition: (header value: '''owner'', ''currency'', ''limit''') comment: nil methods: { { #instance. 'text ^ limit'. nil } })
		origin: nil writer: 'mcp' filesFollow: false expecting: expected ifRefused: [ :each | each ].
	self assert: #stale equals: refusal tag.
	self assert: #theirs equals: objects first text.
	self assert: 2 equals: (Smalltalk at: name) instSize.
	"Another name and another place: the reader comes along, and the contents stay."
	classified := self structured: (self call: 'classify_class' arguments: (Dictionary new at: 'definition' put: (header value: '''unit'', ''owner'''); at: 'renamed' put: (Dictionary new at: 'currency' put: 'unit'; yourself); yourself)).
	self assert: 'layoutChanging' equals: (classified at: 'kind').
	self assert: ((classified at: 'text') includesSubstring: '`currency` is called `unit`, and its values stay') description: (classified at: 'text').
	self assert: ((classified at: 'text') includesSubstring: 'The new name comes into ' , name , '>>currency:') description: (classified at: 'text').
	base := (self structured: (self call: 'describe_class' arguments: (Dictionary new at: 'workspace' put: a; at: 'class' put: name asString; yourself))) at: 'base'.
	methodBase := (self structured: (self call: 'method_source' arguments: (Dictionary new at: 'workspace' put: a; at: 'class' put: name asString; at: 'side' put: 'instance'; at: 'selector' put: 'currency:'; yourself))) at: 'base'.
	reply := self call: 'define_class' arguments: (Dictionary new
		at: 'workspace' put: a;
		at: 'package' put: package asString;
		at: 'definition' put: (header value: '''unit'', ''owner''');
		at: 'base' put: base;
		at: 'renamed' put: (Dictionary new at: 'currency' put: 'unit'; yourself);
		at: 'methods' put: { self method: 'currency: aSymbol unit := aSymbol' base: methodBase };
		yourself).
	self deny: (reply at: 'isError') description: (self text: reply).
	self assert: { #chf. nil } equals: { objects first instVarNamed: #unit. objects first perform: #owner }.
	self assert: (((self structured: reply) at: 'report') includesSubstring: '`currency` is called `unit` now') description: ((self structured: reply) at: 'report').
	"A key that nobody reads is refused, and a class that is not below."
	base := (self structured: reply) at: 'base'.
	{ 'className' -> 'with no other key'. 'class' -> 'is not below' } do: [ :each |
		reply := define value: '''unit''' value: base value: { (self method: 'more ^ 2' base: nil) at: each key put: 'McpEndpoint'; yourself }.
		self assert: ((reply at: 'isError') and: [ (self text: reply) includesSubstring: each value ]) description: (self text: reply) ] ]
		ensure: [
			PackageManager apply: (ClassRemoval className: name) ifRefused: [ :refusal | nil ].
			PackageManager apply: (PackageRemoval name: package) ifRefused: [ :refusal | nil ] ]
]

{ #category : #'tests - writers' }
McpEndpointTest >> testWhatNobodyTypedKeepsItsWriter [
	"ADR-035 K.4 item 6, §28.3, D274: Claude becomes the last writer of what it has written, and of nothing else.
	A user's methods which define_class's renamed rewrites, and which a new class variable compiles anew, and the
	image's own methods of a class whose header Claude changed, are replaced on the user's word alone; and so is a
	method that a recovery installs again, or that Claude has made again from the journal."
	| a name package asks |
	a := self open: 'writer'.
	package := self freshName: 'McpKeepsPackage'.
	name := self freshName: 'McpKeeps'.
	asks := [ :class :selector |
		| base |
		base := (self structured: (self call: 'method_source' arguments: (Dictionary new at: 'workspace' put: a; at: 'class' put: class asString; at: 'side' put: 'instance'; at: 'selector' put: selector asString; yourself))) at: 'base'.
		self tagOf: (self call: 'save_method' arguments: (Dictionary new at: 'workspace' put: a; at: 'class' put: class asString; at: 'side' put: 'instance'; at: 'source' put: selector, ' ^ nil'; at: 'base' put: base; yourself)) ].
	[ | define header var base var reply theirs item line |
	PackageManager apply: (PackageDefinition name: package requires: #() comment: 'A scratch package of McpEndpointTest.').
	header := [ :keys | 'Class { #name : #', name, ', #superclass : #IdentityObject, ', keys, ', #category : ''', package, ''' }' ].
	define := [ :keys :more |
		reply := self call: 'define_class' arguments: (more
			at: 'workspace' put: a; at: 'package' put: package asString; at: 'definition' put: (header value: keys); at: 'base' put: base; yourself).
		self deny: (reply at: 'isError') description: (self text: reply).
		base := (self structured: reply) at: 'base' ].
	base := 'absent'.
	define value: '#instVars : [ ''ceiling'' ]' value: Dictionary new.
	theirs := [ :source |
		PackageManager apply: (MethodSave className: name side: #instance source: source category: nil epoch: nil)
			origin: nil writer: 'browser session 99' filesFollow: false expecting: nil ifRefused: [ :refusal | self fail: refusal text ].
		SystemChangeNotifier flush ].
	theirs value: 'interest ^ ceiling'.
	theirs value: 'shape ^ McpEndpointFixture'.
	self call: 'list_packages' arguments: (Dictionary new at: 'workspace' put: a; yourself).
	define value: '#instVars : [ ''limit'' ]' value: (Dictionary new at: 'renamed' put: (Dictionary new at: 'ceiling' put: 'limit'; yourself); yourself).
	self assert: 'interest ^ limit' equals: ((Smalltalk at: name) >> #interest) sourceCode.
	self assert: 'approvalUnavailable' equals: (asks value: name value: 'interest').
	define value: '#instVars : [ ''limit'' ], #classVars : [ ''McpEndpointFixture'' ]' value: Dictionary new.
	self assert: (Smalltalk at: name) new shape isNil.
	self assert: 'approvalUnavailable' equals: (asks value: name value: 'shape').
	"The image's own, with the header changed by Claude."
	self assert: 'approvalUnavailable' equals: (asks value: #McpEndpointFixture value: 'fixed').
	endpoint noteWriterOf: (ChangeJournal writer: 'workspace ', a during: [ SystemChange kind: #classChanged named: #McpEndpointFixture ]).
	self assert: 'approvalUnavailable' equals: (asks value: #McpEndpointFixture value: 'fixed').
	"Installed again by a recovery, and made again by Claude from the user's entry."
	self browserChange: 'mcpKeeps ^ 1'.
	item := Dictionary new at: 'kind' put: 'methodChanged'; at: 'className' put: 'McpEndpointFixture'; at: 'side' put: 'instance'; at: 'selector' put: 'mcpKeeps'; at: 'source' put: 'mcpKeeps ^ 2'; at: 'category' put: nil; yourself.
	self assert: 1 equals: (endpoint reinstall: { item }) first size.
	SystemChangeNotifier flush.
	self assert: 2 equals: McpEndpointFixture new mcpKeeps.
	self assert: 'approvalUnavailable' equals: (asks value: #McpEndpointFixture value: 'mcpKeeps').
	line := Dictionary new at: 'change' put: item; at: 'writer' put: 'evaluation in browser session 99'; yourself.
	item at: 'source' put: 'mcpKeeps ^ 3'.
	self assert: 'applied' equals: ((endpoint replayInstalled: line seq: 1 for: McpCall new into: Dictionary new) at: 'outcome').
	SystemChangeNotifier flush.
	self assert: 3 equals: McpEndpointFixture new mcpKeeps.
	self assert: 'approvalUnavailable' equals: (asks value: #McpEndpointFixture value: 'mcpKeeps').
	self assert: 'evaluation in browser session 99' equals: (SystemChangeNotifier lastWriterOf: #McpEndpointFixture side: #instance selector: #mcpKeeps) ]
		ensure: [
			self removeFixtureSelector: #mcpKeeps.
			PackageManager apply: (ClassRemoval className: name) ifRefused: [ :refusal | nil ].
			PackageManager apply: (PackageRemoval name: package) ifRefused: [ :refusal | nil ] ]
]

{ #category : #'tests - code' }
McpEndpointTest >> testAHeaderOnDiskIsTakenInOnTheUsersWordAlone [
	"ADR-035 K.8, §28.3, D274: adopt_changes of a class file that calls a variable something else and leaves another out is
	refused before the user is asked for the files, with the number of objects and the words to send; with renamed and removed
	the dialog says what becomes of the objects, and the answer what has happened. What is taken in is the disk's: Claude
	writes over it on the user's word alone. A file whose header takes nothing away is offered as before."
	| files w name package path |
	files := RecordingFiles new.
	endpoint stop.
	endpoint := (McpEndpoint on: transport) sourcesWriter: (SourcesWriterBeside on: '/sources' files: files); start; yourself.
	w := self open: 'disk variables'.
	package := (self freshName: 'McpDiskPackage') asString.
	name := (self freshName: 'McpDisk') asString.
	path := '/sources/', package, '/', name, '.class.st'.
	[ | adopt kept another var reply var asked var message arguments var base |
	PackageManager apply: (PackageDefinition name: package asSymbol requires: #() comment: 'A scratch package of McpEndpointTest.').
	reply := self call: 'define_class' arguments: (Dictionary new
		at: 'workspace' put: w; at: 'package' put: package; at: 'base' put: 'absent';
		at: 'definition' put: 'Class { #name : #', name, ', #superclass : #IdentityObject, #instVars : [ ''ceiling'', ''note'' ], #category : ''', package, ''' }';
		at: 'methods' put: { self method: 'fee ^ ceiling' base: nil }; yourself).
	self deny: (reply at: 'isError') description: (self text: reply).
	kept := (Smalltalk at: name asSymbol) new instVarNamed: #ceiling put: 7; instVarNamed: #note put: 8; yourself.
	files takeBases.
	files at: path put: (self replace: '''ceiling'', ''note''' with: '''limit''' in: (files textAt: path)).
	self call: 'list_packages' arguments: (Dictionary new at: 'workspace' put: w; yourself).
	capabilities := self asking.
	adopt := [ :more |
		more at: 'workspace' put: w.
		self call: 'adopt_changes' arguments: more ].
	reply := adopt value: Dictionary new.
	self assert: 'refused' equals: (self tagOf: reply).
	self assert: ((self text: reply) includesSubstring: 'Ask the user. If `limit` is the new name of `ceiling`, send this again with "renamed": {"', name, '": {"ceiling": "limit"}}') description: (self text: reply).
	self assert: ((self text: reply) endsWith: 'Nothing was taken in') description: (self text: reply).
	reply := adopt value: (Dictionary new at: 'renamed' put: (Dictionary new at: name put: 'limit'; yourself); yourself).
	self assert: ((self text: reply) includesSubstring: 'an object of names by class') description: (self text: reply).
	reply := adopt value: (Dictionary new at: 'renamed' put: (Dictionary new at: name put: (Dictionary new at: 'ceiling' put: 'limit'; yourself); yourself); yourself).
	self assert: ((self text: reply) includesSubstring: '1 object has a value in `note`, which would be gone. Tell the user. If they may go, send this again with "removed": {"', name, '": {"note": 1}}') description: (self text: reply).
	self assert: 2 equals: (Smalltalk at: name asSymbol) instSize.
	arguments := Dictionary new
		at: 'renamed' put: (Dictionary new at: name put: (Dictionary new at: 'ceiling' put: 'limit'; yourself); yourself);
		at: 'removed' put: (Dictionary new at: name put: (Dictionary new at: 'note' put: 1000000000; yourself); yourself);
		yourself.
	asked := adopt value: arguments.
	self assert: 'input_required' equals: (asked at: 'resultType').
	message := (((asked at: 'inputRequests') at: 'approval') at: 'params') at: 'message'.
	self assert: (message includesSubstring: 'the file''s version is taken: `note` goes, and the value that 1 object has in it is gone; `ceiling` is called `limit`, and its values stay. The new name comes into ', name, '>>fee, and into its file') description: message.
	"The yes is one to the number in the dialog, whatever Claude says."
	another := (Smalltalk at: name asSymbol) new instVarNamed: #note put: 9; yourself.
	asked := self retryTool: 'adopt_changes' arguments: arguments state: (asked at: 'requestState') decision: 'adopt'.
	self assert: 'input_required' equals: (asked at: 'resultType' ifAbsent: [ self text: asked ]).
	message := (((asked at: 'inputRequests') at: 'approval') at: 'params') at: 'message'.
	self assert: (message includesSubstring: '`note` goes, and the values that 2 objects have in it are gone') description: message.
	self assert: { 2. 8. 9 } equals: { (Smalltalk at: name asSymbol) instSize. kept instVarNamed: #note. another instVarNamed: #note }.
	another instVarNamed: #note put: nil.
	reply := self retryTool: 'adopt_changes' arguments: arguments state: (asked at: 'requestState') decision: 'adopt'.
	self assert: false equals: (reply at: 'isError' ifAbsent: [ 'asked again' ]).
	self assert: ((self text: reply) includesSubstring: name, ': 2 objects changed: `note` is gone; `ceiling` is called `limit` now') description: (self text: reply).
	self assert: { 1. 7. 7 } equals: { (Smalltalk at: name asSymbol) instSize. kept instVarNamed: #limit. kept fee }.
	self assert: { true. false } equals: { (files textAt: path) includesSubstring: '^ limit'. (files textAt: path) includesSubstring: '^ ceiling' }.
	self assert: #() asArray equals: ((self structured: (self call: 'image_info' arguments: Dictionary new)) at: 'diverged').
	"The header is the disk's now; the method, which Claude wrote and only got the new name, stays Claude's."
	capabilities := nil.
	base := (self structured: (self call: 'describe_class' arguments: (Dictionary new at: 'workspace' put: w; at: 'class' put: name; yourself))) at: 'base'.
	reply := self call: 'define_class' arguments: (Dictionary new
		at: 'workspace' put: w; at: 'package' put: package; at: 'base' put: base;
		at: 'definition' put: 'Class { #name : #', name, ', #superclass : #IdentityObject, #instVars : [ ''limit'', ''more'' ], #category : ''', package, ''' }'; yourself).
	self assert: 'approvalUnavailable' equals: (self tagOf: reply).
	base := (self structured: (self call: 'method_source' arguments: (Dictionary new at: 'workspace' put: w; at: 'class' put: name; at: 'side' put: 'instance'; at: 'selector' put: 'fee'; yourself))) at: 'base'.
	reply := self call: 'save_method' arguments: (Dictionary new at: 'workspace' put: w; at: 'class' put: name; at: 'side' put: 'instance'; at: 'source' put: 'fee ^ limit + 1'; at: 'base' put: base; yourself).
	self assert: false equals: (reply at: 'isError') ]
		ensure: [
			capabilities := nil.
			PackageManager apply: (ClassRemoval className: name) ifRefused: [ :refusal | nil ].
			PackageManager apply: (PackageRemoval name: package asSymbol) ifRefused: [ :refusal | nil ] ]
]

{ #category : #'tests - approval' }
McpEndpointTest >> testARewindKnowsWhatOthersChangedSinceTheUnit [
	"ADR-035 J.7, K.4 item 6: what rewind_image asks about: the user's changes since the unit closed, newest first, those of a tab's evaluation too; not
	Claude's own, nor the user's from before, nor what came from a file on disk, which stays there, but for a rewind with force. Everything for a unit that nobody knows any more."
	self withUsersClassDo: [ :package :name :w |
		| save keys |
		save := [ :selector :writer |
			PackageManager apply: (MethodSave className: name side: #instance source: selector, ' ^ 1' category: nil epoch: nil) origin: nil writer: writer filesFollow: false expecting: nil ifRefused: [ :refusal | self fail: refusal text ].
			SystemChangeNotifier flush.
			self call: 'list_packages' arguments: (Dictionary new at: 'workspace' put: w; yourself) ].
		keys := [ :unit :force | (endpoint othersSinceUnit: unit force: force) collect: [ :each | endpoint wordsOfKey: (each at: 1) ] ].
		save value: 'before' value: 'browser session 99'.
		endpoint noteClosedUnit: 5 intents: #() label: 'a name'.
		self assert: #() asArray equals: (keys value: 5 value: false).
		save value: 'mine' value: 'workspace ', w.
		self assert: #() asArray equals: (keys value: 5 value: true).
		save value: 'theirs' value: 'browser session 99'.
		save value: 'evaluated' value: 'evaluation in browser session 99'.
		save value: 'filed' value: 'disk'.
		self assert: { name, ' >> evaluated'. name, ' >> theirs' } equals: (keys value: 5 value: false).
		self assert: { name, ' >> filed'. name, ' >> evaluated'. name, ' >> theirs' } equals: (keys value: 5 value: true).
		self assert: ((keys value: 4 value: false) includes: name, ' >> before').
		self assert: ((endpoint messageOfRewinding: (endpoint othersSinceUnit: 5 force: false) evaluations: nil servers: #() to: 5) includesSubstring: 'from the files of unit 5 ("a name"), closed ') description: (endpoint messageOfRewinding: (endpoint othersSinceUnit: 5 force: false) evaluations: nil servers: #() to: 5) ]
]

{ #category : #'tests - writers' }
McpEndpointTest >> testARewindKnowsWhichServersRun [
	"ADR-035 J.7, K.4 item 6: people may have put data into a program that serves, whoever started it. Its port is known as long as it listens, one that
	an evaluation opened too, and the question names it. tests/supervisor.rs has the browser tools' own port, which asks nothing. The evaluations keep the listener's handle in no global: that would be this workspace's, and the next run's could not write it."
	| w evaluated opened var port found var message |
	w := self open: 'serves'.
	evaluated := [ :source | (self structured: (self evaluate: source in: w)) at: 'printString' ].
	found := [ endpoint serversOfPrograms detect: [ :each | (each at: 1) printString = port ] ifNone: [ nil ] ].
	opened := (evaluated value: '| listener | listener := NetListener on: 0. listener handle * 100000 + listener port') asInteger.
	port := (opened \\ 100000) printString.
	self assert: (SystemClock wallMillis - (found value at: 2) between: 0 and: 60000).
	evaluated value: 'NetListener primClose: ', (opened // 100000) printString, '. 0'.
	self assert: nil equals: found value.
	message := endpoint messageOfRewinding: #() evaluations: nil servers: { { 7400. SystemClock wallMillis - 120000 } } to: nil.
	self assert: (message includesSubstring: 'An application in this image serves on port 7400. What people have entered there since it began, 2 minutes ago, is gone, unless it has been written to a file.
Every object') description: message.
	message := endpoint messageOfRewinding: #() evaluations: nil servers: { { 7400. 0 }. { 7401. 1 }. { 7500. 2 } } to: nil.
	self assert: (message includesSubstring: 'Applications in this image serve on the ports 7400, 7401 and 7500. What people have entered there since the first began, ') description: message
]

{ #category : #'tests - writers' }
McpEndpointTest >> testARewindKnowsWhatTabsHaveEvaluated [
	"ADR-035 J.7, K.4 item 6: what a tab's evaluations and test runs have made in memory goes with the image, and no record of a change tells of it. The
	listener counts them as they begin, a workspace's not, and the question says so, whether code was changed or not."
	| note var message |
	self withPage.
	note := [ :kind :role | listener reference send: #noteActivity: with: { kind. 7. role. nil } asReadOnlyCopy ].
	note value: #evaluationStarted value: #mcp.
	note value: #evaluationEnded value: #tab.
	self assert: nil equals: endpoint evaluationsOfTabs.
	note value: #evaluationStarted value: #tab.
	message := endpoint messageOfRewinding: #() evaluations: endpoint evaluationsOfTabs servers: #() to: nil.
	self assert: (message includesSubstring: 'the files of its start.
Code was run in the browser once, less than a minute ago. Everything that it has made in memory is gone, for no file holds it, and what still runs of it ends.
Every object in the image goes') description: message.
	note value: #evaluationStarted value: #tab.
	message := endpoint messageOfRewinding: #() evaluations: endpoint evaluationsOfTabs servers: #() to: nil.
	self assert: (message includesSubstring: 'run in the browser 2 times, first less than a minute ago and last less than a minute ago. ') description: message
]

{ #category : #'tests - writers' }
McpEndpointTest >> testNoWayToTheServicesIsUnchecked [
	"ADR-035 K.4 item 6, ADR-017's note on who sent a message: whichever way an evaluation reaches the actors that the tools use, they
	know that it was one. It replaces nobody's code, takes no value, signs as nobody else, writes no line of the journal that says who changed what,
	names nobody's session, and doesn't end what others listen to. What it may do goes on, and is signed as its own."
	self withUsersClassDo: [ :package :name :ignored |
		| w recorder ask forms header object source |
		w := self open: 'goes around'.
		header := 'Class { #name : #', name, ', #superclass : #IdentityObject, #instVars : [ ''limit'' ], #category : ''', package, ''' }'.
		self userApplies: (ClassUpdate className: name definition: header comment: nil).
		self userApplies: (MethodSave className: name side: #instance source: 'theirs ^ 1' category: nil epoch: nil).
		object := (Smalltalk at: name) new instVarNamed: #limit put: 5; yourself.
		self call: 'list_packages' arguments: (Dictionary new at: 'workspace' put: w; yourself).
		ask := [ :text | self text: (self evaluate: text in: w) ].
		source := '(MethodSave className: #', name, ' side: #instance source: ''theirs ^ 2'' category: nil epoch: nil)'.
		forms := {
			'apply:origin:filesFollow:throughTools:'. 'nil. false. false'.
			'apply:origin:filesFollow:throughTools:'. 'nil. false. true'.
			'apply:origin:writer:filesFollow:throughTools:expecting:'. 'nil. ''browser session 1''. false. true. nil' }.
		#('PackageManager request:' 'PackageManager service request:' '(PackageManager classVarNamed: ''Service'') request:' '[ :a :b | [ (PackageManager service request: a withArguments: b) value ] future value ] value:') do: [ :way |
			"The last form, a tab's signature on it, each way; all of them through the service."
			((way endsWith: 'service request:') ifTrue: [ 1 ] ifFalse: [ forms size - 1 ]) to: forms size by: 2 do: [ :index |
				| text isBlock |
				isBlock := way beginsWith: '['.
				text := ask value: '| reply | reply := ', way, ' #', (forms at: index), (isBlock ifTrue: [ ' value: ' ] ifFalse: [ ' withArguments: ' ]), '{ ', source, '. ', (forms at: index + 1), ' } asReadOnlyCopy. ((reply respondsTo: #isRefusal) ifTrue: [ reply ] ifFalse: [ reply value ]) isRefusal'.
				self assert: ((text includesSubstring: 'true') and: [ (text includesSubstring: 'evaluationFailed') not ]) description: way, ' ', (forms at: index), ': ', text.
				self assert: 1 equals: (Smalltalk at: name) new theirs ] ].
		"Its values, and the class itself."
		ask value: '(PackageManager service request: #apply:origin:filesFollow:throughTools: withArguments: { ClassUpdate className: #', name, ' definition: ', (self literal: (self usersHeaderOf: name in: package)), ' comment: nil. nil. false. false } asReadOnlyCopy) value'.
		ask value: '(PackageManager service request: #apply:origin:filesFollow:throughTools: withArguments: { ClassRemoval className: #', name, '. nil. false. false } asReadOnlyCopy) value'.
		self assert: 5 equals: (object instVarNamed: #limit).
		self assert: object class == (Smalltalk at: name).
		"Who is whose, and what others hear."
		ask value: '(SystemChangeNotifier service) send: #changed: with: (SystemChange kind: #methodChanged className: #', name, ' side: #instance selector: #theirs epoch: 1)'.
		ask value: '(SystemChangeNotifier service request: #restoreWriters: with: { { { #', name, '. #instance. #other } asReadOnlyCopy. ''browser session 1'' } asReadOnlyCopy } asReadOnlyCopy) value'.
		SystemChangeNotifier flush.
		self assert: 'browser session 99' equals: (SystemChangeNotifier lastWriterOf: name side: #instance selector: #theirs).
		self assert: nil equals: (SystemChangeNotifier lastWriterOf: name side: #instance selector: #other).
		"The recorder stays, and takes no change from an evaluation."
		recorder := ChangeJournal recorder.
		self assert: ((ask value: 'ChangeJournal uninstall') includesSubstring: 'CodeChangeConflict').
		self assert: recorder == ChangeJournal recorder.
		"Its own is its own, and signed so, whichever way it went."
		ask value: '(PackageManager service request: #apply:origin:filesFollow:throughTools: withArguments: { MethodSave className: #McpEndpointFixture side: #instance source: ''mcpAround ^ 1'' category: nil epoch: nil. nil. false. false } asReadOnlyCopy) value'.
		SystemChangeNotifier flush.
		self assert: 'evaluation in workspace ', w equals: (SystemChangeNotifier lastWriterOf: #McpEndpointFixture side: #instance selector: #mcpAround).
		self removeFixtureSelector: #mcpAround ]
]

{ #category : #'tests - writers' }
McpEndpointTest >> testNobodyHearsOfAChangeThatAnEvaluationOnlyClaims [
	"ADR-035 K.3, K.4 item 6: a record that an evaluation makes itself and sends the notifier, past notify:, tells of nothing that was done. The notifier
	drops it, whatever it names, and the tools ask before they write over the user's code, as if it had never been sent. What an evaluation really changes is heard."
	self withUsersClassDo: [ :package :name :ignored |
		| w ask own seq claims arguments |
		w := self open: 'claims'.
		own := (name, 'Own') asSymbol.
		ask := [ :text | self text: (self evaluate: text in: w) ].
		#('one ^ 1' 'two ^ 2') do: [ :source | self userApplies: (MethodSave className: name side: #instance source: source category: nil epoch: nil) ].
		ask value: 'PackageManager apply: (ClassSave package: #', package, ' definition: ', (self literal: (self usersHeaderOf: own in: package)), ' comment: nil). 0'.
		SystemChangeNotifier flush.
		self assert: 'evaluation in workspace ', w equals: (SystemChangeNotifier lastWritersOfName: own methods: false) first last.
		seq := SystemChangeNotifier latestSeq.
		claims := {
			'SystemChange kind: #methodChanged className: #', name, ' side: #instance selector: #one epoch: 1'.
			'SystemChange kind: #methodChanged className: #', name, ' side: #instance selector: #two epoch: 1'.
			'SystemChange kind: #classChanged named: #', name.
			'SystemChange kind: #packageChanged named: #', package.
			'(SystemChange kind: #classChanged named: #', own, ') withNewMethods: #(#(#instance #one #', name, '))' }.
		claims do: [ :each |
			| var text |
			text := ask value: 'SystemChangeNotifier service send: #changed: with: (', each, '). 0'.
			self deny: (text includesSubstring: 'evaluationFailed') description: each, ': ', text.
			#('trueDuring: [ ' 'value: true during: [ ') do: [ :way |
				text := ask value: 'ChangeJournal announcement ', way, 'SystemChangeNotifier service send: #changed: with: (', each, ') ]'.
				self assert: (text includesSubstring: 'CodeChangeConflict') description: way, text ] ].
		SystemChangeNotifier flush.
		self assert: seq equals: SystemChangeNotifier latestSeq.
		self call: 'list_packages' arguments: (Dictionary new at: 'workspace' put: w; yourself).
		capabilities := self asking.
		arguments := [ :base | Dictionary new at: 'workspace' put: w; at: 'class' put: name asString; at: 'base' put: base; yourself ].
		{ 'save_method' -> (self saveArguments: 'one ^ 11' of: #one class: name in: w).
		'remove_method' -> ((self saveArguments: 'two' of: #two class: name in: w) removeKey: 'source'; at: 'selector' put: 'two'; yourself).
		'define_class' -> (Dictionary new
			at: 'workspace' put: w; at: 'package' put: package asString; at: 'definition' put: (self usersHeaderOf: name in: package);
			at: 'comment' put: 'Claude''s.'; at: 'base' put: (self baseOfClass: name in: w); yourself).
		'remove_class' -> (arguments value: (self baseOfClass: name in: w)) } do: [ :each |
			| asked |
			asked := self call: each key arguments: each value.
			self assert: 'input_required' equals: (asked at: 'resultType' ifAbsent: [ each key, ' ', (self text: asked) ]) ].
		capabilities := nil.
		PackageManager apply: (ClassRemoval className: own) ]
]

{ #category : #'tests - writers' }
McpEndpointTest >> testWhatATabsEvaluationAppliesIsTheUsers [
	"ADR-035 K.3, K.4 item 6: a change that the user's own evaluation in a tab makes through PackageManager apply: is the user's, signed so by who
	sends it: save_method asks before it replaces the method, and a rewind names it."
	self withUsersClassDo: [ :package :name :w |
		| applies |
		applies := [ :source |
			ChangeJournal writer: 'evaluation in browser session 99' during: [
				PackageManager apply: (MethodSave className: name side: #instance source: source category: nil epoch: nil) ].
			SystemChangeNotifier flush ].
		endpoint noteClosedUnit: 5 intents: #() label: nil.
		applies value: 'evaluated ^ 1'.
		self assert: 'evaluation in browser session 99' equals: (SystemChangeNotifier lastWriterOf: name side: #instance selector: #evaluated).
		self
			assert: 'save_method'
			asksBefore: [ ((Smalltalk at: name) >> #evaluated) sourceCode ]
			arguments: [ self saveArguments: 'evaluated ^ 2' of: #evaluated class: name in: w ]
			others: [ :arguments | arguments at: 'source' put: 'evaluated ^ 3'; yourself ]
			touch: [ applies value: 'evaluated ^ 4' ]
			saying: 'replace'.
		applies value: 'evaluated ^ 5'.
		self call: 'list_packages' arguments: (Dictionary new at: 'workspace' put: w; yourself).
		self assert: { name, ' >> evaluated' } equals: ((endpoint othersSinceUnit: 5 force: false) collect: [ :each | endpoint wordsOfKey: (each at: 1) ]) ]
]

{ #category : #'tests - writers' }
McpEndpointTest >> testAnEvaluationTakesNoValuesFromObjects [
	"§28.3, D274, ADR-035 K.4 item 6: a ClassUpdate in a workspace's evaluation, over a class of its own, is refused where
	objects have a value in what goes, whatever it says of them, and names define_class. A variable without values goes, one
	with another name keeps them, and a program's ClassUpdate that says nothing asks nothing."
	| w |
	w := self open: 'evaluates'.
	self withUsersClassDo: [ :package :theirs :ignored |
		| name header update object var text |
		name := (theirs, 'Evaluated') asSymbol.
		header := [ :variables | 'Class { #name : #', name, ', #superclass : #IdentityObject, #instVars : [ ', variables, ' ], #category : ''', package, ''' }' ].
		update := [ :variables :more |
			self text: (self evaluate: '[ (PackageManager apply: (ClassUpdate className: #', name, ' definition: ', (self literal: (header value: variables)), ' comment: nil methods: #() ', more, ')) kind ] on: CodeChangeConflict do: [ :error | error return: error messageText asString ]' in: w) ].
		self evaluate: 'PackageManager apply: (ClassSave package: #', package, ' definition: ', (self literal: (header value: '''a'', ''b'', ''c''')), ' comment: nil). 0' in: w.
		object := (Smalltalk at: name) new instVarNamed: #a put: 1; instVarNamed: #b put: 2; yourself.
		#('' 'renamed: #() removed: { #b -> 1000 }') do: [ :more |
			text := update value: '''a'', ''c''' value: more.
			self assert: (text includesSubstring: 'an evaluation or a test run in an MCP workspace takes no values from objects that exist: 1 object has a value in `b`. Change the header of ', name, ' with define_class, which asks the user whether they may go') description: text ].
		self assert: { 3. 2 } equals: { (Smalltalk at: name) instSize. object instVarNamed: #b }.
		"The system's own message for it refuses as much, whatever it says of them, and changes what takes nothing."
		#('' ' #agreed -> #(1000).') do: [ :more |
			text := self text: (self evaluate: '[ Behavior primReshape: { #classes -> { { ', name, '. #(#a #c) } }. #layoutEpoch -> RuntimeDiagnostics layoutEpoch.', more, ' } ] on: CodeChangeConflict do: [ :error | error return: error messageText asString ]' in: w).
			self assert: (text includesSubstring: 'takes no values from objects that exist: objects of `', name, '` have a value in a variable that goes. Change the header with define_class, which asks the user whether they may go') description: text ].
		self assert: { 3. 2 } equals: { (Smalltalk at: name) instSize. object instVarNamed: #b }.
		#('#a #b #c #e' '#a #b #c') do: [ :variables |
			self evaluate: 'Behavior primReshape: { #classes -> { { ', name, '. #(', variables, ') } }. #layoutEpoch -> RuntimeDiagnostics layoutEpoch }. 0' in: w.
			self assert: { (variables occurrencesOf: $#). 2 } equals: { (Smalltalk at: name) instSize. object instVarNamed: #b } ].
		self assert: ((update value: '''a'', ''b''' value: '') includesSubstring: 'classChanged').
		self assert: ((update value: '''a'', ''d''' value: 'renamed: { #b -> #d }') includesSubstring: 'classChanged').
		self assert: { 2. 1. 2 } equals: { (Smalltalk at: name) instSize. object instVarNamed: #a. object instVarNamed: #d }.
		PackageManager apply: (ClassUpdate className: name definition: (header value: '''a''') comment: nil).
		self assert: 1 equals: (Smalltalk at: name) instSize.
		PackageManager apply: (ClassRemoval className: name) ]
]

{ #category : #'tests - approval' }
McpEndpointTest >> testOneDialogAsksForAnothersClassAndItsValues [
	"§28.3, D274, ADR-035 K.4 item 6: a class that the user made, and objects with values in what goes: one dialog says both,
	and one yes does for both. A grant to replace other writers' code without asking is none for values, which are asked for in a dialog of their own."
	self withUsersClassDo: [ :package :name :ignored |
		| w header arguments text objects var reply var message |
		w := self open: 'grants' client: '0a1b2c3d-0000-4000-8000-00000000d274'.
		header := [ :variables | 'Class { #name : #', name, ', #superclass : #IdentityObject, #instVars : [ ', variables, ' ], #category : ''', package, ''' }' ].
		self userApplies: (ClassUpdate className: name definition: (header value: '''owner'', ''limit'', ''note''') comment: nil).
		objects := (1 to: 2) collect: [ :each | (Smalltalk at: name) new instVarNamed: #limit put: each; instVarNamed: #note put: each; yourself ].
		arguments := [ :variables :gone | Dictionary new
			at: 'workspace' put: w; at: 'package' put: package asString; at: 'definition' put: (header value: variables);
			at: 'base' put: (self baseOfClass: name in: w); at: 'removed' put: (Dictionary new at: gone put: 2; yourself); yourself ].
		text := [ :asked | self assert: 'input_required' equals: (asked at: 'resultType' ifAbsent: [ self text: asked ]). (((asked at: 'inputRequests') at: 'approval') at: 'params') at: 'message' ].
		capabilities := self asking.
		reply := self call: 'define_class' arguments: (arguments value: '''owner'', ''note''' value: 'limit').
		message := text value: reply.
		self assert: (message includesSubstring: 'code another writer changed last') description: message.
		self assert: (message includesSubstring: 'The change takes values from objects of ', name, ': 2 objects have a value in `limit`, which would be gone.') description: message.
		reply := self retryTool: 'define_class' arguments: (arguments value: '''owner'', ''note''' value: 'limit') state: (reply at: 'requestState') decision: McpApproval grantWord.
		self assert: false equals: (reply at: 'isError' ifAbsent: [ 'asked again' ]).
		self assert: { 2. 2 } equals: { (Smalltalk at: name) instSize. objects last instVarNamed: #note }.
		"The class is this session's now, and the user's again after this; the grant covers it, the value it doesn't."
		self userApplies: (ClassUpdate className: name definition: (header value: '''owner'', ''note''') comment: 'The user''s again.').
		reply := self call: 'define_class' arguments: (arguments value: '''owner''' value: 'note').
		message := text value: reply.
		self deny: (message includesSubstring: 'another writer') description: message.
		self assert: (message includesSubstring: '2 objects have a value in `note`, which would be gone.') description: message.
		reply := self retryTool: 'define_class' arguments: (arguments value: '''owner''' value: 'note') state: (reply at: 'requestState') decision: 'replace'.
		self assert: false equals: (reply at: 'isError' ifAbsent: [ 'asked again' ]).
		self assert: 1 equals: (Smalltalk at: name) instSize ]
]

{ #category : #'tests - code' }
McpEndpointTest >> testValuesGoOnTheUsersWord [
	"§28.3, D274 over MCP: define_class that leaves out a variable is refused as long as Claude doesn't say what the
	user was told: how many objects have a value, that the user is to be asked, what to send, and for each method
	that has to come along its source and its base, with which the next call is taken. Too small a number is
	refused with the one of now."
	| a name package |
	a := self open: 'writer'.
	package := self freshName: 'McpTellsPackage'.
	name := self freshName: 'McpTells'.
	[ | header var arguments define var reply var again message base var objects error user corrected |
	PackageManager apply: (PackageDefinition name: package requires: #() comment: 'A scratch package of McpEndpointTest.').
	header := [ :variables | 'Class { #name : #', name, ', #superclass : #IdentityObject, #instVars : [ ', variables, ' ], #category : ''', package, ''' }' ].
	define := [ :variables :others |
		arguments := Dictionary new at: 'workspace' put: a; at: 'package' put: package asString; at: 'definition' put: (header value: variables); yourself.
		others do: [ :each | arguments at: each key put: each value ].
		self call: 'define_class' arguments: arguments ].
	reply := define value: '''owner'', ''limit''' value: { 'base' -> 'absent'. 'methods' -> { self method: 'fee ^ limit' base: nil } }.
	base := (self structured: reply) at: 'base'.
	objects := (1 to: 3) collect: [ :each | (Smalltalk at: name) new instVarNamed: #limit put: each; yourself ].
	reply := define value: '''owner''' value: { 'base' -> base }.
	error := (self structured: reply) at: 'error'.
	self assert: 'compileFailed' equals: (error at: 'tag').
	self assert: ((self text: reply) includesSubstring: '1 method uses `limit`, which goes') description: (self text: reply).
	self assert: ((self text: reply) includesSubstring: '3 objects have a value in `limit`, and they go with the variable. Tell the user. If they may go, send this again with "removed": {"limit": 3}') description: (self text: reply).
	user := ((error at: 'classification') at: 'changes') at: 'users'.
	self assert: 1 equals: user size.
	self assert: ((self text: reply) includesSubstring: name, ' >> fee, base ', (user first at: 'base'), ':') description: (self text: reply).
	self assert: 'fee ^ limit' equals: (user first at: 'source').
	corrected := 'methods' -> { self method: 'fee ^ 2' base: (user first at: 'base') }.
	reply := define value: '''owner''' value: { 'base' -> base. corrected. 'removed' -> (Dictionary new at: 'limit' put: 2; yourself) }.
	self assert: 'refused' equals: (self tagOf: reply).
	self assert: ((self text: reply) includesSubstring: '"removed": {"limit": 3}') description: (self text: reply).
	self assert: 3 equals: (objects last instVarNamed: #limit).
	reply := define value: '''owner''' value: { 'base' -> base. corrected. 'removed' -> (Dictionary new at: 'limit' put: -1; yourself) }.
	self assert: ((self text: reply) includesSubstring: 'an object of numbers') description: (self text: reply).
	"The class and its objects are this workspace's own, and what Claude says is no permission: the user is asked, with the number of now."
	reply := define value: '''owner''' value: { 'base' -> base. corrected. 'removed' -> (Dictionary new at: 'limit' put: 1000000000; yourself) }.
	self assert: 'approvalUnavailable' equals: (self tagOf: reply).
	self assert: ((self text: reply) includesSubstring: 'it would take values from objects that exist') description: (self text: reply).
	capabilities := self asking.
	message := [ :asked | (((asked at: 'inputRequests') at: 'approval') at: 'params') at: 'message' ].
	reply := define value: '''owner''' value: { 'base' -> base. corrected. 'removed' -> (Dictionary new at: 'limit' put: 1000000000; yourself) }.
	self assert: ((message value: reply) includesSubstring: 'would take `limit` away from the class ', name, '. 3 objects have a value in `limit`, which would be gone.') description: (message value: reply).
	self deny: ((message value: reply) includesSubstring: 'don''t ask again').
	reply := self retryTool: 'define_class' arguments: arguments state: (reply at: 'requestState') decision: 'keep'.
	self assert: 'declined' equals: (self tagOf: reply).
	self assert: ((self text: reply) includesSubstring: 'the user keeps the values') description: (self text: reply).
	reply := self call: 'define_class' arguments: arguments.
	objects := objects, { (Smalltalk at: name) new instVarNamed: #limit put: 4; yourself }.
	again := self retryTool: 'define_class' arguments: arguments state: (reply at: 'requestState') decision: 'replace'.
	self assert: 'input_required' equals: (again at: 'resultType' ifAbsent: [ self text: again ]).
	self assert: ((message value: again) includesSubstring: '4 objects have a value in `limit`') description: (message value: again).
	self assert: { 2. 4 } equals: { (Smalltalk at: name) instSize. objects last instVarNamed: #limit }.
	"Fewer than the user was told is no new question."
	objects last instVarNamed: #limit put: nil.
	reply := self retryTool: 'define_class' arguments: arguments state: (again at: 'requestState') decision: 'replace'.
	self assert: false equals: (reply at: 'isError' ifAbsent: [ 'asked again' ]).
	self assert: { 1. 2 } equals: { (Smalltalk at: name) instSize. objects last fee } ]
		ensure: [
			capabilities := nil.
			PackageManager apply: (ClassRemoval className: name) ifRefused: [ :refusal | nil ].
			PackageManager apply: (PackageRemoval name: package) ifRefused: [ :refusal | nil ] ]
]

{ #category : #support }
McpEndpointTest >> method: aSource base: aBaseOrNil [
	"An instance method as an item of define_class's methods."
	| item |
	item := Dictionary new at: 'side' put: 'instance'; at: 'source' put: aSource; at: 'category' put: 'accessing'; yourself.
	aBaseOrNil isNil ifFalse: [ item at: 'base' put: aBaseOrNil ].
	^ item
]

{ #category : #'tests - code' }
McpEndpointTest >> testTheMethodsARemovalAsksAboutAreInTheOrderOfTheirNames [
	"The approval of remove_class lists the methods other writers changed last: the instance side
	first, each side by selector, as the browser's lists are and as SystemChangeNotifier's
	lastWritersOfName:methods: is, not in the order of the record's hash table (slice WS-K100)."
	| selectors listed |
	selectors := #(#alpha #beta #delta #epsilon #eta #gamma #iota #kappa #lambda #theta #zeta).
	selectors reverse do: [ :each |
		#(#class #instance) do: [ :side |
			endpoint noteWriterOf: (SystemChange kind: #methodAdded className: #McpEndpointTestOrder side: side selector: each epoch: 1) ] ].
	listed := (endpoint methodTargetsWrittenIn: 'McpEndpointTestOrder') collect: [ :each | (each at: 'side') asString, ' ', (each at: 'selector') asString ].
	self
		assert: listed
		equals: (selectors collect: [ :each | 'instance ', each asString ]), (selectors collect: [ :each | 'class ', each asString ])
]

{ #category : #'tests - code' }
McpEndpointTest >> testClassReferencesShowsTheMethodsOfARemovedClassWithTheirFix [
	"Slice WS-K43 (ADR-021 C.6; section 28.6.2, 28.6.6; TESSERA's observation of 2026-11-25): over MCP remove_class says how many methods still refer to the removed class, define_class of its name again — on the base describe_class answers for the removed class — warns with their count and the fix, and class_references shows them apart, under retired, with the short text that saving them again with their source rebinds them; save_method of one with its source moves it to the bound references."
	| handle package name |
	handle := self open: 'retired'.
	package := self freshName: 'McpRetiredPackage'.
	name := self freshName: 'McpRetired'.
	self removeFixtureSelector: #mcpRefersRetired.
	[ | header define defined var saved described removed var again var references |
	PackageManager apply: (PackageDefinition name: package requires: #() comment: 'A scratch package of McpEndpointTest.').
	header := 'Class { #name : #' , name , ', #superclass : #IdentityObject, #category : ''' , package , ''' }'.
	define := [ :aBase | self call: 'define_class' arguments: (Dictionary new at: 'workspace' put: handle; at: 'package' put: package asString; at: 'definition' put: header; at: 'base' put: aBase; yourself) ].
	defined := define value: 'absent'.
	self assert: (defined at: 'isError') == false description: (self text: defined).
	saved := self save: 'mcpRefersRetired ^ ' , name in: handle base: 'absent'.
	self assert: (saved at: 'isError') == false description: (self text: saved).
	described := self structured: (self call: 'describe_class' arguments: (Dictionary new at: 'workspace' put: handle; at: 'class' put: name asString; yourself)).
	removed := self call: 'remove_class' arguments: (Dictionary new at: 'workspace' put: handle; at: 'class' put: name asString; at: 'base' put: (described at: 'base'); yourself).
	self assert: (removed at: 'isError') == false description: (self text: removed).
	self assert: 1 equals: ((self structured: removed) at: 'retiredReferences').
	self assert: (((self structured: removed) at: 'warnings') anySatisfy: [ :each | each beginsWith: '1 method refers to a retired version of ' , name ]) description: (self text: removed).
	again := define value: 'absent'.
	self assert: 'stale' equals: (self tagOf: again).
	self assert: ((self text: again) includesSubstring: name , ' was removed, and the image still holds a version of it: read that (describe_class)') description: (self text: again).
	again := self call: 'remove_class' arguments: (Dictionary new at: 'workspace' put: handle; at: 'class' put: name asString; at: 'base' put: 'absent'; yourself).
	self assert: 'notFound' equals: (self tagOf: again).
	again := define value: ((self structured: (self call: 'describe_class' arguments: (Dictionary new at: 'workspace' put: handle; at: 'class' put: name asString; yourself))) at: 'base').
	self assert: (again at: 'isError') == false description: (self text: again).
	self assert: (((self structured: again) at: 'warnings') anySatisfy: [ :each | (each beginsWith: '1 method refers to a retired version of ' , name) and: [ each includesSubstring: 'save it again with its source' ] ]) description: (self text: again).
	references := self structured: (self call: 'class_references' arguments: (Dictionary new at: 'class' put: name asString; yourself)).
	self assert: { 0. 1. 'mcpRefersRetired' } equals: { references at: 'total'. references at: 'retiredTotal'. (references at: 'retired') first at: 'selector' }.
	self assert: ((references at: 'retiredText') includesSubstring: 'save it again with its source to rebind it') description: (references at: 'retiredText').
	saved := self save: 'mcpRefersRetired ^ ' , name in: handle base: (self baseOf: #mcpRefersRetired in: handle).
	self assert: (saved at: 'isError') == false description: (self text: saved).
	self assert: (Smalltalk at: name) == McpEndpointFixture new mcpRefersRetired description: (self text: saved).
	references := self structured: (self call: 'class_references' arguments: (Dictionary new at: 'class' put: name asString; yourself)).
	self assert: 1 equals: (references at: 'total').
	self deny: (references includesKey: 'retired') description: (Json render: references) ]
		ensure: [
			self removeFixtureSelector: #mcpRefersRetired.
			(Smalltalk includesKey: name) ifTrue: [ PackageManager apply: (ClassRemoval className: name) ifRefused: [ :refusal | nil ] ].
			PackageManager apply: (PackageRemoval name: package) ifRefused: [ :refusal | nil ] ]
]

{ #category : #'tests - code' }
McpEndpointTest >> testAClassSideIsValueClassOverrideIsDefinedAndDescribedAsWhatItIs [
	"Slice WS-K44, the first case slice WS-K43's re-check confirmed (ADR-021 C.4, C.6; decision D6): a class whose class side answers isValueClass ^ true is an identity class all the same — define_class defines it, describe_class describes it as identity with its instance variable, and define_class of its header again on the base describe_class answers changes its comment in place instead of being refused while the class is bound —, since the tools read its kind and descriptor without a message to it (Behavior isValueClass:, valueDescriptorOf:); its own code still sees true."
	| handle package name |
	handle := self open: 'k44value'.
	package := self freshName: 'McpK44Package'.
	name := self freshName: 'McpK44Value'.
	[ | header define defined described again |
	PackageManager apply: (PackageDefinition name: package requires: #() comment: 'A scratch package of McpEndpointTest.').
	header := 'Class { #name : #' , name , ', #superclass : #IdentityObject, #instVars : [ ''k44Slot'' ], #category : ''' , package , ''' }'.
	define := [ :aBase :aComment | self call: 'define_class' arguments: (Dictionary new
		at: 'workspace' put: handle; at: 'package' put: package asString; at: 'definition' put: header; at: 'comment' put: aComment; at: 'base' put: aBase;
		at: 'methods' put: { Dictionary new at: 'side' put: 'class'; at: 'source' put: 'isValueClass ^ true'; at: 'category' put: 'testing'; yourself };
		yourself) ].
	defined := define value: 'absent' value: 'First.'.
	self assert: (defined at: 'isError') == false description: (self text: defined).
	self assert: { 'classDefined'. 'identity' } equals: { (self structured: defined) at: 'change'. (self structured: defined) at: 'kind' }.
	self assert: (Smalltalk at: name) isValueClass.
	self deny: (Behavior isValueClass: (Smalltalk at: name)).
	described := self call: 'describe_class' arguments: (Dictionary new at: 'workspace' put: handle; at: 'class' put: name asString; yourself).
	self assert: (described at: 'isError') == false description: (self text: described).
	self assert: 'identity' equals: ((self structured: described) at: 'kind').
	self assert: (((self structured: described) at: 'definition') includesSubstring: '#instVars : [ ''k44Slot'' ]') description: (self text: described).
	again := self call: 'define_class' arguments: (Dictionary new
		at: 'workspace' put: handle; at: 'package' put: package asString; at: 'definition' put: header; at: 'comment' put: 'Second.';
		at: 'base' put: ((self structured: described) at: 'base'); yourself).
	self assert: (again at: 'isError') == false description: (self text: again).
	self assert: 'classChanged' equals: ((self structured: again) at: 'change').
	self assert: 'Second.' equals: (Behavior commentOf: (Smalltalk at: name)) ]
		ensure: [
			(Smalltalk includesKey: name) ifTrue: [ PackageManager apply: (ClassRemoval className: name) ifRefused: [ :refusal | nil ] ].
			PackageManager apply: (PackageRemoval name: package) ifRefused: [ :refusal | nil ] ]
]

{ #category : #'tests - code' }
McpEndpointTest >> testAClassSideAddSelectorOverrideKeepsNoSaveFromBeingMade [
	"Slice WS-K44, the second case slice WS-K43's re-check confirmed (ADR-021 C.2; ADR-035 K.2; decision D6): a class whose class side defines addSelector:withMethod: ^ self, swallowing what its own code installs, has every save_method installed all the same — announced and recorded once, its method_source the saved one —, and remove_method removes, since the tools install and remove through Behavior in:addSelector:withMethod: and in:removeSelector:, never by a message to the class; the class's own code still sees the override."
	| handle package name |
	handle := self open: 'k44install'.
	package := self freshName: 'McpK44Package'.
	name := self freshName: 'McpK44Install'.
	[ | header defined saved read removed |
	PackageManager apply: (PackageDefinition name: package requires: #() comment: 'A scratch package of McpEndpointTest.').
	header := 'Class { #name : #' , name , ', #superclass : #IdentityObject, #category : ''' , package , ''' }'.
	defined := self call: 'define_class' arguments: (Dictionary new
		at: 'workspace' put: handle; at: 'package' put: package asString; at: 'definition' put: header; at: 'base' put: 'absent';
		at: 'methods' put: {
			Dictionary new at: 'side' put: 'class'; at: 'source' put: 'addSelector: aSymbol withMethod: aMethod ^ self'; at: 'category' put: 'swallowing'; yourself.
			Dictionary new at: 'side' put: 'class'; at: 'source' put: 'removeSelector: aSymbol ^ self'; at: 'category' put: 'swallowing'; yourself };
		yourself).
	self assert: (defined at: 'isError') == false description: (self text: defined).
	saved := self call: 'save_method' arguments: (Dictionary new
		at: 'workspace' put: handle; at: 'class' put: name asString; at: 'side' put: 'instance'; at: 'source' put: 'k44Answer ^ 42'; at: 'category' put: 'accessing'; at: 'base' put: 'absent'; yourself).
	self assert: (saved at: 'isError') == false description: (self text: saved).
	self assert: 42 equals: (Smalltalk at: name) new k44Answer.
	read := self structured: (self call: 'method_source' arguments: (Dictionary new
		at: 'workspace' put: handle; at: 'class' put: name asString; at: 'side' put: 'instance'; at: 'selector' put: 'k44Answer'; yourself)).
	self assert: ((read at: 'source') includesSubstring: '^ 42') description: (Json render: read).
	removed := self call: 'remove_method' arguments: (Dictionary new
		at: 'workspace' put: handle; at: 'class' put: name asString; at: 'side' put: 'instance'; at: 'selector' put: 'k44Answer'; at: 'base' put: (read at: 'base'); yourself).
	self assert: (removed at: 'isError') == false description: (self text: removed).
	self deny: (Behavior includesSelector: #k44Answer in: (Smalltalk at: name)).
	"The class's own code sees its override: nothing is installed through it."
	(Smalltalk at: name) addSelector: #k44Other withMethod: (Compiler compile: 'k44Other ^ 1' in: (Smalltalk at: name) classified: nil).
	self deny: (Behavior includesSelector: #k44Other in: (Smalltalk at: name)) ]
		ensure: [
			(Smalltalk includesKey: name) ifTrue: [ PackageManager apply: (ClassRemoval className: name) ifRefused: [ :refusal | nil ] ].
			PackageManager apply: (PackageRemoval name: package) ifRefused: [ :refusal | nil ] ]
]

{ #category : #'tests - code' }
McpEndpointTest >> testAChangeMadeByEvaluationIsReportedAsNotWritten [
	"F.3 (D119 question 6 (b)): a method an evaluation installs with addSelector:withMethod: is the image's alone — the next reply's notWritten and image_info's changesNotWritten list it, marked by evaluation with its workspace —, and a save through the tools takes it off the list."
	| handle |
	handle := self open: 'installer'.
	self removeFixtureSelector: #mcpInstalled.
	[ | evaluated info saved after |
	evaluated := self evaluate: 'McpEndpointFixture addSelector: #mcpInstalled withMethod: (Compiler compile: ''mcpInstalled ^ 5'' in: McpEndpointFixture classified: nil). 0' in: handle.
	self assert: (((self structured: evaluated) at: 'notWritten') anySatisfy: [ :each | (each at: 'selector') = 'mcpInstalled' and: [ (each at: 'byEvaluation') and: [ (each at: 'workspace') = handle ] ] ]).
	info := self structured: (self call: 'image_info' arguments: Dictionary new).
	self assert: ((info at: 'changesNotWritten') anySatisfy: [ :each | (each at: 'selector') = 'mcpInstalled' ]).
	saved := self save: 'mcpInstalled ^ 6' in: handle base: (self baseOf: #mcpInstalled in: handle).
	self assert: false equals: (saved at: 'isError').
	after := self structured: (self call: 'image_info' arguments: Dictionary new).
	self deny: ((after at: 'changesNotWritten') anySatisfy: [ :each | (each at: 'selector') = 'mcpInstalled' ]) ]
		ensure: [ self removeFixtureSelector: #mcpInstalled ]
]

{ #category : #'tests - transcript' }
McpEndpointTest >> testTheTranscriptIsBufferedAndEvaluateCarriesItsPieces [
	"The transcript's buffer (E.5): evaluate's reply carries the pieces written meanwhile, labelled as any process's, and transcript answers the pieces after a cursor with the next cursor; a carrier that takes them is handed each piece."
	| handle evaluated pieces later |
	handle := self open: 'transcript'.
	evaluated := self structured: (self evaluate: 'Transcript show: ''mcp-piece-one''. 1' in: handle).
	pieces := (evaluated at: 'transcript') at: 'text'.
	self assert: (pieces includesSubstring: 'mcp-piece-one').
	self assert: (((evaluated at: 'transcript') at: 'note') includesSubstring: 'any process').
	later := self structured: (self call: 'transcript' arguments: (Dictionary new at: 'since' put: ((evaluated at: 'transcript') at: 'next'); yourself)).
	self assert: (later at: 'text') isEmpty.
	self assert: (((self structured: (self call: 'transcript' arguments: Dictionary new)) at: 'text') includesSubstring: 'mcp-piece-one').
	self assert: (transport echoed anySatisfy: [ :each | each includesSubstring: 'mcp-piece-one' ])
]

{ #category : #'tests - transcript' }
McpEndpointTest >> testTheTranscriptBufferKeepsTheLatestPiecesWithinItsLimit [
	"McpTranscript: numbered pieces within the limit, the oldest dropped and counted after a cursor."
	| buffer var answer |
	buffer := McpTranscript limit: 10.
	buffer add: 'abcd'; add: 'efgh'; add: 'ijkl'.
	answer := buffer since: 0.
	self assert: 3 equals: buffer cursor.
	self assert: #(2 3) asArray equals: ((answer at: 'pieces') collect: [ :each | each at: 'number' ]) asArray.
	self assert: 1 equals: (answer at: 'dropped').
	self assert: 'efghijkl' equals: (buffer textSince: 0).
	answer := buffer since: 1 limit: 5.
	self assert: 'efgh' equals: (answer at: 'text').
	self assert: 2 equals: (answer at: 'next').
	self assert: (answer at: 'more')
]

{ #category : #'tests - transcript' }
McpEndpointTest >> testALongTranscriptTextIsReadToItsEnd [
	"A text longer than a page (slice WS-MC1b; WS-MC1a's re-check): kept as pieces of at most pieceLimit characters, so that the transcript tool's pages, cursor after cursor, read it to its end — before, its tail was past the cursor and never read."
	| buffer var page handle cursor expected out var next |
	buffer := (McpTranscript limit: 100) pieceLimit: 4; yourself.
	buffer add: 'abcdefghij'.
	self assert: 3 equals: buffer cursor.
	page := buffer since: 0 limit: 4.
	self assert: 'abcd' equals: (page at: 'text').
	self assert: 1 equals: (page at: 'next').
	self assert: (page at: 'more').
	page := buffer since: 1 limit: 4.
	self assert: 'efgh' equals: (page at: 'text').
	page := buffer since: 2 limit: 4.
	self assert: 'ij' equals: (page at: 'text').
	self deny: (page at: 'more').
	handle := self open: 'long'.
	self drainTheTranscript.
	cursor := endpoint transcriptBuffer cursor.
	self evaluate: '| s | s := StringBuilder new. 1 to: 2500 do: [ :i | s nextPutAll: ''mcp-long-0'' ]. Transcript show: s contents. 0' in: handle.
	expected := StringBuilder new.
	1 to: 2500 do: [ :i | expected nextPutAll: 'mcp-long-0' ].
	out := StringBuilder new.
	next := cursor.
	[ | answer |
	answer := self structured: (self call: 'transcript' arguments: (Dictionary new at: 'since' put: next; yourself)).
	self assert: (answer at: 'text') size <= McpEndpoint transcriptPageLimit.
	out nextPutAll: (answer at: 'text').
	next := answer at: 'next'.
	answer at: 'more' ] whileTrue.
	self assert: (out contents includesSubstring: expected contents)
]

{ #category : #support }
McpEndpointTest >> drainTheTranscript [
	"The Transcript service flushed and its output taken into the endpoint's buffer."
	Transcript flush.
	endpoint serveSlice
]

{ #category : #'tests - journal' }
McpEndpointTest >> testImageInfoCountsTheGapItsOwnReplyReports [
	"image_info's changesLost (slice WS-MC1b; WS-MC1a's re-check): a gap of the feed that arrives before the call is counted in the same reply whose notWritten reports it — the information is built after the settle, not before."
	| var reply info |
	endpoint stop.
	endpoint := (McpEndpoint on: transport) changeQueueCapacity: 8; start; yourself.
	[ 1 to: 40 do: [ :i | Smalltalk at: #McpGapProbeGlobal put: i ].
	reply := self call: 'image_info' arguments: Dictionary new ]
		ensure: [
			(Smalltalk includesKey: #McpGapProbeGlobal) ifTrue: [ Smalltalk removeKey: #McpGapProbeGlobal ].
			SystemChangeNotifier flush ].
	info := self structured: reply.
	self assert: ((info at: 'notWritten') anySatisfy: [ :each | (each at: 'kind') = 'lost' ]).
	self assert: (info at: 'changesLost') > 0
]

{ #category : #'tests - cancellation' }
McpEndpointTest >> testABrowserTabsCancelReachesTheWorkspacesSession [
	"m5 of WS-MC1a's review (slice WS-MC1b): a tab's Cancel… of a workspace's evaluation, which the listener puts on the endpoint's queue (HttpServer >> cancelMcpEvaluation:), is handed to the workspace's session, which cancels its own evaluation: the call's reply is the tool error evaluationCancelled, and the workspace goes on. A pid no workspace runs is not taken. The cancel is sent once the evaluation is held at its checkpoint (serveUntilHeldAt:; slice WS-K51), not as soon as its pid is recorded."
	| handle var pid var reply var next |
	handle := self open: 'tab-cancel'.
	self deny: (endpoint takeBrowserCancel: 0).
	self runSchedule: (self holding: #mcpTabCancelHeld until: #mcpTabCancelReleased) during: [
		self callAsync: 'evaluate' arguments: (Dictionary new at: 'workspace' put: handle; at: 'source' put: 'Checkpoint reach: #mcpTabCancelHeld. 1'; yourself) id: 907.
		self serveUntilHeldAt: #mcpTabCancelHeld.
		pid := (endpoint workspaceAt: handle) evaluationPid.
		self assert: pid notNil.
		self assert: (endpoint takeBrowserCancel: pid).
		reply := (self awaitResponse: 907) at: 'result'.
		next := self evaluate: '3 + 4' in: handle.
		Checkpoint reach: #mcpTabCancelReleased ].
	self assert: (reply at: 'isError').
	self assert: 'evaluationCancelled' equals: (((self structured: reply) at: 'error') at: 'tag').
	self assert: '7' equals: ((self structured: next) at: 'printString')
]

{ #category : #'tests - resources' }
McpEndpointTest >> testTheResources [
	"The resources (E.7): the image's information and the transcript listed, the class and package templates, a class's Tonel text read; an unknown resource is -32602 under the modern revision, never empty contents."
	| list templates read missing |
	list := ((self respond: 'resources/list' params: Dictionary new) at: 'result') at: 'resources'.
	templates := ((self respond: 'resources/templates/list' params: Dictionary new) at: 'result') at: 'resourceTemplates'.
	read := (self respond: 'resources/read' params: (Dictionary new at: 'uri' put: 'manytalk://class/McpEndpointFixture'; yourself)) at: 'result'.
	missing := (self respond: 'resources/read' params: (Dictionary new at: 'uri' put: 'manytalk://nothing'; yourself)) at: 'error'.
	self assert: #('manytalk://image' 'manytalk://transcript') asArray equals: (list collect: [ :each | each at: 'uri' ]) asArray.
	self assert: #('manytalk://class/{name}' 'manytalk://package/{name}') asArray equals: (templates collect: [ :each | each at: 'uriTemplate' ]) asArray.
	self assert: ((((read at: 'contents') at: 1) at: 'text') includesSubstring: 'McpEndpointFixture').
	self assert: 0 equals: (read at: 'ttlMs').
	self assert: -32602 equals: (missing at: 'code').
	self assert: 'manytalk://nothing' equals: ((missing at: 'data') at: 'uri')
]

{ #category : #'tests - journal' }
McpEndpointTest >> testCallsInFlightAndQuietPoints [
	"J.9: the endpoint counts its calls in flight and knows its quiet points — the count falls to none after each call; a held evaluation is in flight until it answers."
	| handle before |
	handle := self open: 'quiet'.
	before := endpoint quietPoints.
	self assert: endpoint isQuiet.
	self runSchedule: (self holding: #mcpQuietHeld until: #mcpQuietReleased) during: [
		self callAsync: 'evaluate' arguments: (Dictionary new at: 'workspace' put: handle; at: 'source' put: 'Checkpoint reach: #mcpQuietHeld. 1'; yourself) id: 905.
		self serveUntil: [ (endpoint workspaceAt: handle) evaluationPid notNil ].
		self assert: 1 equals: endpoint callsInFlight.
		self deny: endpoint isQuiet.
		Checkpoint reach: #mcpQuietReleased.
		self awaitResponse: 905 ].
	self assert: endpoint isQuiet.
	self assert: before + 1 equals: endpoint quietPoints.
	self assert: endpoint lastQuietMillis notNil
]

{ #category : #'tests - journal' }
McpEndpointTest >> testEveryChangeGoesThroughTheJournalsOneSeam [
	"The change journal's one seam (J.9): with a recorder installed, every change record SystemChangeNotifier publishes while the test runs has its entry — a #codeChange of PackageManager's turn for the tools' changes, an #installed entry for those an evaluation made, taking the method from the record —, every evaluation an #evaluation entry with its workspace, the save's #codeChange carries its prior state and workspace and says whether a files entry follows; nothing reaches the image's code without an entry. Under selectors of its own in every run: to the workspace of a second seed that of the first is another writer."
	| journal records handle entries epochs evaluation save saved evaluated |
	saved := self freshName: 'mcpJournal'.
	evaluated := self freshName: 'mcpEvaluated'.
	journal := SharedQueue new: 256 producers: #many consumers: #one.
	records := SharedQueue new: 256.
	handle := self open: 'journal'.
	SystemChangeNotifier flush.
	SystemChangeNotifier subscribe: records reference.
	ChangeJournal install: journal reference.
	[ self save: saved, ' ^ 1' in: handle base: 'absent'.
	self evaluate: 'McpEndpointFixture addSelector: #', evaluated, ' withMethod: (Compiler compile: ''', evaluated, ' ^ 2'' in: McpEndpointFixture classified: nil). McpEndpointFixture removeSelector: #', evaluated, '. 3' in: handle.
	self call: 'remove_method' arguments: (Dictionary new at: 'workspace' put: handle; at: 'class' put: 'McpEndpointFixture'; at: 'side' put: 'instance'; at: 'selector' put: saved asString; at: 'base' put: (self baseOf: saved in: handle); yourself).
	SystemChangeNotifier flush ]
		ensure: [
			ChangeJournal install: recorder.
			SystemChangeNotifier unsubscribe: records reference.
			self removeFixtureSelector: saved.
			self removeFixtureSelector: evaluated ].
	entries := OrderedCollection new.
	[ journal isEmpty ] whileFalse: [ entries add: journal next ].
	epochs := (entries select: [ :each | each kind == #codeChange or: [ each kind == #installed ] ]) collect: [ :each | each epoch ].
	[ records isEmpty ] whileFalse: [ | record |
		record := records next.
		self assert: (epochs includes: record epoch) description: 'no journal entry for ', record printString ].
	evaluation := entries detect: [ :each | each kind == #evaluation ] ifNone: [ nil ].
	self assert: evaluation notNil.
	self assert: handle equals: evaluation workspace.
	self assert: #succeeded equals: evaluation outcome.
	self assert: '3' equals: evaluation printed.
	save := entries detect: [ :each | each kind == #codeChange and: [ each change kind == #methodSave ] ].
	self assert: handle equals: save workspace.
	self assert: #absent equals: save prior.
	self deny: save filesFollow.
	self assert: (entries anySatisfy: [ :each | each kind == #installed and: [ each change method notNil and: [ each change selector == evaluated ] ] ]).
	self assert: (entries select: [ :each | each kind == #installed ]) size >= 2
]

{ #category : #'tests - journal' }
McpEndpointTest >> testACodeChangeAndItsFilesEntryArePairedUnderASourcesWriter [
	"With a sources writer (here over RecordingFiles) the session's change is one #codeChange announcing a files entry (files #follow) and one #filesWritten entry of the same epoch naming the files written, through the same seam, both recorded before the reply."
	| journal entries change files writer |
	writer := SourcesWriterBeside on: '/granted' files: RecordingFiles new.
	endpoint stop.
	endpoint := (McpEndpoint on: transport) sourcesWriter: writer; start; yourself.
	journal := SharedQueue new: 64 producers: #many consumers: #one.
	self removeFixtureSelector: #mcpPaired.
	ChangeJournal install: journal reference.
	[ self save: 'mcpPaired ^ 1' in: (self open: 'paired') base: 'absent' ]
		ensure: [
			ChangeJournal install: recorder.
			self removeFixtureSelector: #mcpPaired ].
	entries := OrderedCollection new.
	[ journal isEmpty ] whileFalse: [ entries add: journal next ].
	change := entries detect: [ :each | each kind == #codeChange ].
	files := entries detect: [ :each | each kind == #filesWritten ].
	self assert: change filesFollow.
	self assert: change sequence notNil.
	self assert: change sequence equals: files sequence.
	self assert: change epoch equals: files epoch.
	self assert: (files files anySatisfy: [ :each | each includesSubstring: 'McpEndpointFixture' ]).
	self assert: (entries indexOf: change) < (entries indexOf: files).
	self assert: #() asArray equals: ((ChangeJournal attributionIn: entries) at: 'unattributed')
]

{ #category : #'tests - journal' }
McpEndpointTest >> testACodeChangeWithoutItsFilesEntryLeavesItsFilesUnattributed [
	"The crash between the two entries (the integrator's ruling within D122), paired by the manager's sequence number, not the epoch, which a package change does not advance (two entries here share one): a #codeChange announcing files whose #filesWritten entry is missing is unattributed — J.4 keeps and lists the files it wrote rather than restoring them —, a complete pair attributes its files, a change that writes none (files #()) needs no files entry, and a files entry no change announced is unmatched."
	| change paired files quiet stray attribution |
	change := ChangeJournalEntry change: (MethodRemoval className: #McpEndpointFixture side: #instance selector: #a) prior: #absent sequence: 10 epoch: 7 workspace: 'w1' filesFollow: true.
	paired := ChangeJournalEntry change: (PackageDefinition name: #McpProbe) prior: #absent sequence: 11 epoch: 7 workspace: nil filesFollow: true.
	files := ChangeJournalEntry filesWritten: #('App/McpEndpointFixture.class.st') sequence: 11 epoch: 7 workspace: nil.
	quiet := ChangeJournalEntry change: (MethodRemoval className: #McpEndpointFixture side: #instance selector: #c) prior: #absent sequence: 12 epoch: 8 workspace: nil filesFollow: false.
	stray := ChangeJournalEntry filesWritten: #('App/Other.class.st') sequence: 99 epoch: 7 workspace: nil.
	attribution := ChangeJournal attributionIn: { change. paired. files. quiet. stray }.
	self assert: #(10) asArray equals: (attribution at: 'unattributed').
	self assert: #('App/McpEndpointFixture.class.st') asArray equals: (attribution at: 'attributed').
	self assert: #(99) asArray equals: (attribution at: 'unmatched').
	self deny: quiet filesFollow.
	self assert: #() equals: quiet files
]

{ #category : #'tests - journal' }
McpEndpointTest >> testTheSeamHasNoSecondPath [
	"One seam (J.9), structurally: the method primitives' methods are sent, outside the test packages, only by the methods that announce their change or that PackageManager's turn runs — since slice WS-MV1 (ADR-035 K.2) the private primitive methods privateAddSelector:withMethod: and privateRemoveSelector:, sent by Behavior's announcing primAddSelector:withMethod: and primRemoveSelector: (System's), and by PackageManager's own class definitions —, a CodeChange is applied (applyIn:) only by PackageManager >> apply:origin:writer:filesFollow:throughTools:expecting: (since slice WS-RJ1 the seam's turn, with the writer and a replay's expected prior state; apply:origin:filesFollow:throughTools: delegates to it), and outside PackageManager and the tests the only sender of any of the manager's apply requests is ToolSession >> applyCodeChange:, so that no tool's code change bypasses it (a definePackage: sending apply:ifRefused: itself fails here)."
	| var senders |
	#(#privateAddSelector:withMethod: #privateRemoveSelector:) do: [ :selector |
		senders := (PackageManager sendersOf: selector) reject: [ :each | (((Smalltalk at: (each at: 1)) package ifNil: [ '' ]) asString endsWith: 'Tests') or: [ self isTestClass: (Smalltalk at: (each at: 1)) ] ].
		self assert: (senders allSatisfy: [ :each | (each at: 1) == #Behavior or: [ (each at: 1) == #PackageManager ] ]) description: selector printString, ' sent by ', senders printString ].
	senders := PackageManager sendersOf: (#(#applyIn:) at: 1).
	self assert: { #(#PackageManager #instance #applyPlain:origin:writer:filesFollow:throughTools:expecting:) asArray } equals: (senders collect: [ :each | each asArray ]) asArray.
	#(#apply: #apply:ifRefused: #apply:origin:filesFollow:ifRefused: #apply:origin:filesFollow:throughTools: #apply:origin:writer:filesFollow:expecting:ifRefused: #apply:origin:writer:filesFollow:throughTools:expecting:) do: [ :selector |
		senders := ((PackageManager sendersOf: selector)
			reject: [ :each | (each at: 1) == #PackageManager or: [ self isTestClass: (Smalltalk at: (each at: 1)) ] ])
			collect: [ :each | each asArray ].
		self assert: (senders allSatisfy: [ :each | each = #(#ToolSession #instance #applyCodeChange:) asArray ]) description: selector printString, ' sent by ', senders printString ].
	self assert: (((PackageManager sendersOf: (#(#apply:origin:writer:filesFollow:expecting:ifRefused:) at: 1)) collect: [ :each | each asArray ]) includes: { #ToolSession. #instance. #applyCodeChange: })
]

{ #category : #'tests - protocol' }
McpEndpointTest >> testServeTakesTheHostsLinesUntilTheEnd [
	"serve: (WS-MC1b's loop): the messages a host puts on the queue, one String each, answered in order, and anything else the end of the input — a clean stop; ping, which 2026-07-28 removed, is a method not found under the modern revision."
	| inbox |
	inbox := SharedQueue new: 8.
	inbox nextPut: (Json render: (Dictionary new at: 'jsonrpc' put: '2.0'; at: 'id' put: 1; at: 'method' put: 'server/discover'; at: 'params' put: (Dictionary new at: '_meta' put: self meta; yourself); yourself)).
	inbox nextPut: (Json render: (Dictionary new at: 'jsonrpc' put: '2.0'; at: 'id' put: 2; at: 'method' put: 'ping'; at: 'params' put: (Dictionary new at: '_meta' put: self meta; yourself); yourself)).
	inbox nextPut: McpWorkspace endMark.
	endpoint serve: inbox reference.
	self assert: #(1 2) asArray equals: (transport sentObjects collect: [ :each | each at: 'id' ]) asArray.
	self assert: (((transport responseTo: 1) at: 'result') includesKey: 'supportedVersions').
	self assert: -32601 equals: (((transport responseTo: 2) at: 'error') at: 'code').
	self deny: endpoint mintLegacySession = endpoint mintLegacySession
]

{ #category : #'tests - journal' }
McpEndpointTest >> testNoChangeRecordIsLostSilently [
	"The feed of change records (M1 of the review): an evaluation binds a global 1 100 times and installs a method, more records than the feed holds; every record the notifier published meanwhile is either recorded through the journal's seam as an #installed entry or counted by a #gap entry — none is lost silently —, and when a gap was read, the reply says that changes were lost and image_info counts them."
	| journal handle var before var after entries installed lost var reply var info |
	journal := SharedQueue new: 4096 producers: #many consumers: #one.
	self removeFixtureSelector: #mcpGapProbe.
	handle := self open: 'gap'.
	ChangeJournal install: journal reference.
	[ before := SystemChangeNotifier flush.
	reply := self evaluate: '1 to: 1100 do: [ :i | Smalltalk at: #McpGapProbeGlobal put: i ]. McpEndpointFixture addSelector: #mcpGapProbe withMethod: (Compiler compile: ''mcpGapProbe ^ 1'' in: McpEndpointFixture classified: nil). 0' in: handle.
	after := SystemChangeNotifier flush.
	info := self structured: (self call: 'image_info' arguments: Dictionary new) ]
		ensure: [
			ChangeJournal install: recorder.
			(Smalltalk includesKey: #McpGapProbeGlobal) ifTrue: [ Smalltalk removeKey: #McpGapProbeGlobal ].
			self removeFixtureSelector: #mcpGapProbe ].
	entries := OrderedCollection new.
	[ journal isEmpty ] whileFalse: [ entries add: journal next ].
	installed := (entries select: [ :each | each kind == #installed ]) size.
	lost := (entries select: [ :each | each kind == #gap ]) inject: 0 into: [ :sum :each | sum + each lost ].
	self assert: after - before equals: installed + lost.
	lost > 0 ifTrue: [
		self assert: (((self structured: reply) at: 'notWritten') anySatisfy: [ :each | (each at: 'kind') = 'lost' ]).
		self assert: ((self text: reply) includesSubstring: 're-read').
		self assert: lost equals: (info at: 'changesLost') ]
]

{ #category : #'tests - journal' }
McpEndpointTest >> testAPrimitivesChangeIsAnInstalledEntry [
	"WS-RJ1's seam under K.9 (ADR-035 J.9; slice WS-MV1): what an evaluation changes through a code-modification primitive's own selector — primAddSelector:withMethod:, primRemoveSelector: —, which today's evaluation found by the epoch's advances alone, is announced, so that it becomes an #installed entry naming the method and its writer, the evaluation in the workspace; the evaluation's own entry spans its epochs. Under a selector of its own in every run: to the workspace of a second seed that of the first is another writer, whose method an evaluation does not replace (CodeChangeConflict)."
	| journal handle selector entries installed evaluation |
	selector := self freshName: 'mcpPrimProbe'.
	journal := SharedQueue new: 256 producers: #many consumers: #one.
	handle := self open: 'prim'.
	ChangeJournal install: journal reference.
	[ self evaluate: 'McpEndpointFixture primAddSelector: #', selector, ' withMethod: (Compiler compile: ''', selector, ' ^ 1'' in: McpEndpointFixture classified: nil). McpEndpointFixture primRemoveSelector: #', selector, '. 0' in: handle ]
		ensure: [
			ChangeJournal install: recorder.
			self removeFixtureSelector: selector ].
	entries := OrderedCollection new.
	[ journal isEmpty ] whileFalse: [ entries add: journal next ].
	installed := entries select: [ :each | each kind == #installed and: [ each change selector == selector ] ].
	self assert: #(#methodAdded #methodRemoved) asArray equals: (installed collect: [ :each | each change kind ]) asArray.
	self assert: (installed allSatisfy: [ :each | each writer = ('evaluation in workspace ', handle) and: [ each workspace = handle ] ]).
	self assert: selector, ' ^ 1' equals: installed first change method sourceCode.
	evaluation := entries detect: [ :each | each kind == #evaluation ].
	self assert: (installed allSatisfy: [ :each | each epoch > evaluation since and: [ each epoch <= evaluation epoch ] ])
]

{ #category : #'tests - journal' }
McpEndpointTest >> testTheRecoveryTextNamesWhatIsNotRecovered [
	"The review of slice WS-MV1, m5: now that an evaluation's primDefine:, primBind and kin leave #installed entries, the class and global changes recovery does not make again — the report's notRecovered — are in the text the model reads, not in the structured report alone."
	| report text |
	report := Dictionary new
		at: 'unit' put: 2;
		at: 'reason' put: 'crash';
		at: 'files' put: Dictionary new;
		at: 'installed' put: #();
		at: 'skipped' put: #();
		at: 'notRecovered' put: {
			Dictionary new at: 'seq' put: 7; at: 'kind' put: 'classDefined'; at: 'className' put: 'Probe'; yourself.
			Dictionary new at: 'seq' put: 8; at: 'kind' put: 'globalBound'; at: 'className' put: 'ProbeGlobal'; yourself };
		yourself.
	text := endpoint textOfRecovery: report.
	self assert: (text includesSubstring: 'Not recovered').
	self assert: (text includesSubstring: 'seq 7 classDefined Probe').
	self assert: (text includesSubstring: 'seq 8 globalBound ProbeGlobal')
]

{ #category : #'tests - journal' }
McpEndpointTest >> testAFullFeedLeavesAGapEntryAndTheReplySaysSo [
	"A feed of 16 records and an evaluation that binds a global 100 times: the records the feed missed are a #gap entry through the journal's one seam, in their place, every record accounted for; the reply's notWritten and the workspace's next report say that changes were lost and that the client should re-read. Since slice WS-MV3b the endpoint is not served while the evaluation binds, so that the feed overflows under either executor: each bind of an evaluation now asks the notifier who changed the name last (SystemChangeNotifier conflictOfEvaluationForName:methods:), which paces the binds to the notifier's turns, and the endpoint served meanwhile would drain the feed as fast. Since the integrator's check of slice WS-MV7 nothing flushes the notifier between the last bind and its record (the reply's own settling does, after it), and the notifier is settled before the feed subscribes."
	| journal handle other var before var after entries gaps var reply var report var id |
	endpoint stop.
	"Settled before the feed subscribes (the integrator's check of slice WS-MV7): a gap an earlier test's late record leaves is published to nobody's feed of this test."
	SystemChangeNotifier flush.
	endpoint := (McpEndpoint on: transport) changeQueueCapacity: 16; start; yourself.
	journal := SharedQueue new: 1024 producers: #many consumers: #one.
	handle := self open: 'full'.
	other := self open: 'watcher'.
	ChangeJournal install: journal reference.
	[ before := SystemChangeNotifier flush.
	id := self nextId.
	self callAsync: 'evaluate' arguments: (Dictionary new at: 'workspace' put: handle; at: 'source' put: '1 to: 100 do: [ :i | Smalltalk at: #McpGapProbeGlobal put: i ]. 0'; yourself) id: id.
	self serveUntil: [ (Smalltalk at: #McpGapProbeGlobal ifAbsent: [ 0 ]) > 0 ].
	[ (Smalltalk at: #McpGapProbeGlobal ifAbsent: [ 0 ]) < 100 ] whileTrue: [ SystemClock sleepMillis: 1 ].
	"No flush here (the integrator's check of slice WS-MV7, its failure at 15 workers under GC stress): the last bind's record is sent after its binding, from the evaluating process, so a flush between the two published the bind's advance as a gap of 1, and the record came after it — counted twice, 101 for 100. The reply settles the notifier itself (settleFor:), after the evaluation returned, so after its last record."
	reply := (self awaitResponse: id) at: 'result'.
	after := SystemChangeNotifier flush.
	report := self call: 'list_packages' arguments: (Dictionary new at: 'workspace' put: other; yourself) ]
		ensure: [
			ChangeJournal install: recorder.
			(Smalltalk includesKey: #McpGapProbeGlobal) ifTrue: [ Smalltalk removeKey: #McpGapProbeGlobal ] ].
	entries := OrderedCollection new.
	[ journal isEmpty ] whileFalse: [ entries add: journal next ].
	gaps := entries select: [ :each | each kind == #gap ].
	self assert: gaps notEmpty.
	self assert: after - before equals: (entries select: [ :each | each kind == #installed ]) size + (gaps inject: 0 into: [ :sum :each | sum + each lost ]).
	self assert: (((self structured: reply) at: 'notWritten') anySatisfy: [ :each | (each at: 'kind') = 'lost' ]).
	self assert: (((self structured: report) at: 'notices') anySatisfy: [ :each | (each at: 'kind') = 'gap' ]).
	self assert: ((self text: report) includesSubstring: 'read again')
]

{ #category : #'tests - code' }
McpEndpointTest >> testAnEvaluationsOwnApplyIsNotWritten [
	"F.3 (m1 of the review): a method an evaluation installs by its own PackageManager apply: — no tool's request, so no file is written — is listed as not written, made by evaluation in its workspace; and such an apply of a method already listed does not take it off the list."
	| handle var first var second var info |
	handle := self open: 'applier'.
	self removeFixtureSelector: #mcpOwnApply.
	[ first := self evaluate: 'PackageManager apply: (MethodSave className: #McpEndpointFixture side: #instance source: ''mcpOwnApply ^ 1'' category: nil epoch: nil). 0' in: handle.
	second := self evaluate: 'PackageManager apply: (MethodSave className: #McpEndpointFixture side: #instance source: ''mcpOwnApply ^ 2'' category: nil epoch: nil). 0' in: handle.
	info := self structured: (self call: 'image_info' arguments: Dictionary new) ]
		ensure: [ self removeFixtureSelector: #mcpOwnApply ].
	self assert: (((self structured: first) at: 'notWritten') anySatisfy: [ :each |
		(each at: 'selector') = 'mcpOwnApply' and: [ (each at: 'byEvaluation') and: [ (each at: 'workspace') = handle ] ] ]).
	self assert: (((self structured: second) at: 'notWritten') anySatisfy: [ :each | (each at: 'selector') = 'mcpOwnApply' ]).
	self assert: ((info at: 'changesNotWritten') anySatisfy: [ :each | (each at: 'selector') = 'mcpOwnApply' ])
]

{ #category : #'tests - workspaces' }
McpEndpointTest >> testAReplyKeepsItsBound [
	"E.6 (m6 of the review): an evaluation that writes 15 000 characters to the Transcript and answers a print string of over 10 000 is answered within Claude Code's 50 000 characters — the print string cut, the transcript's latest 4 000 characters carried once, the cut counted —, and the transcript tool answers pages of at most 10 000 characters."
	| handle response written page |
	handle := self open: 'bound'.
	self callAsync: 'evaluate' arguments: (Dictionary new at: 'workspace' put: handle; at: 'source' put: '1 to: 150 do: [ :i | Transcript show: ''0123456789012345678901234567890123456789012345678901234567890123456789012345678901234567890123456789'' ]. (1 to: 2500) asArray'; yourself) id: 906.
	response := self awaitResponse: 906.
	written := (self structured: (response at: 'result')) at: 'transcript'.
	self assert: (Json render: response) size < 50000.
	self assert: (written at: 'text') size <= McpEndpoint transcriptReplyLimit.
	self assert: (written at: 'cut') > 0.
	page := self structured: (self call: 'transcript' arguments: Dictionary new).
	self assert: (page at: 'text') size <= McpEndpoint transcriptPageLimit.
	self assert: (page at: 'more')
]

{ #category : #'tests - cancellation' }
McpEndpointTest >> testAnInspectionThatNeverAnswersIsCancelledAtItsLimit [
	"inspect's deadline (m4 of the review): an object whose printOn: waits at a checkpoint is inspected; past the default limit the inspection is cancelled through the session's own request as an evaluation is, the reply a tool error naming the limit, and the workspace goes on."
	| handle object reply |
	endpoint millisPerSecond: 20.
	handle := self open: 'inspector'.
	object := (self structured: (self evaluate: 'McpEndpointFixture new' in: handle)) at: 'object'.
	McpEndpointFixture hold.
	[ self runSchedule: (self holding: #mcpInspectHeld until: #mcpInspectReleased) during: [
		self callAsync: 'inspect' arguments: (Dictionary new at: 'workspace' put: handle; at: 'handle' put: object; yourself) id: 907.
		self serveSleepingUntil: [ (transport responseTo: 907) notNil ].
		McpEndpointFixture releaseHold.
		Checkpoint reach: #mcpInspectReleased ] ]
		ensure: [ McpEndpointFixture releaseHold ].
	reply := (transport responseTo: 907) at: 'result'.
	self assert: true equals: (reply at: 'isError').
	self assert: 'timeout' equals: (((self structured: reply) at: 'error') at: 'tag').
	self assert: '7' equals: ((self structured: (self evaluate: '3 + 4' in: handle)) at: 'printString')
]

{ #category : #'tests - tests' }
McpEndpointTest >> runTests: someArguments in: aHandle [
	"run_tests' result in the workspace aHandle with someArguments (pairs) besides."
	| arguments |
	arguments := Dictionary new at: 'workspace' put: aHandle; yourself.
	someArguments do: [ :pair | arguments at: (pair at: 1) put: (pair at: 2) ].
	^ self call: 'run_tests' arguments: arguments
]

{ #category : #'tests - tests' }
McpEndpointTest >> testRunTestsRunsInAWorkspaceInBothEras [
	"In a served image the fixture's schedule test is skipped, which the counts expect. run_tests (ADR-035 E.2, E.3; slice WS-MC2): in a workspace, a class's tests run and are listed by name, Package.Class>>selector, in their order, with the counts and a text the model reads; a selector narrows them; the tool states its hints, none true, and the read-only profile leaves it out. Under the legacy era the same call answers in the revision's shape, a package's test with the selector."
	| skips handle result structured narrowed response legacyResult row |
	skips := TestCase isServed ifTrue: [ 1 ] ifFalse: [ 0 ].
	handle := self open: 'tests'.
	result := self runTests: #(#('class' 'McpRunTestsFixture')) in: handle.
	structured := self structured: result.
	self assert: false equals: (result at: 'isError').
	self assert: 'complete' equals: (result at: 'resultType').
	self assert: 5 equals: (structured at: 'selected').
	self assert: 5 - skips equals: (structured at: 'passed').
	self assert: { 0. 0. skips } equals: { structured at: 'failed'. structured at: 'errors'. structured at: 'skipped' }.
	self assert: #('Mcp-Server.McpRunTestsFixture>>testChangesTheImageWhenArmed' 'Mcp-Server.McpRunTestsFixture>>testFailsWhenArmed' 'Mcp-Server.McpRunTestsFixture>>testParksWhenArmed' 'Mcp-Server.McpRunTestsFixture>>testPasses' 'Mcp-Server.McpRunTestsFixture>>testRunsASchedule') asArray equals: ((structured at: 'tests') collect: [ :each | each at: 'name' ]) asArray.
	self assert: ((structured at: 'tests') allSatisfy: [ :each | ((each at: 'outcome') = 'passed' or: [ skips = 1 and: [ (each at: 'outcome') = 'skipped' ] ]) and: [ (each at: 'millis') isInteger ] ]).
	self assert: ((self text: result) includesSubstring: '5 tests: ', (5 - skips) printString, ' passed, 0 failed, 0 errors, ', skips printString, ' skipped').
	narrowed := self structured: (self runTests: #(#('class' 'McpRunTestsFixture') #('selector' 'testPasses')) in: handle).
	self assert: 1 equals: (narrowed at: 'selected').
	self assert: 'Mcp-Server.McpRunTestsFixture>>testPasses' equals: ((narrowed at: 'tests') first at: 'name').
	row := McpTools rowNamed: 'run_tests'.
	self assert: #workspace equals: (row at: 3).
	self assert: #() equals: (row at: 4).
	self deny: ((McpTools rowsFor: #read) includes: row).
	self legacy: 'initialize' params: (Dictionary new at: 'protocolVersion' put: '2025-11-25'; at: 'capabilities' put: Dictionary new; yourself) id: 0 session: nil.
	self legacy: 'tools/call' params: (Dictionary new at: 'name' put: 'run_tests'; at: 'arguments' put: (Dictionary new at: 'workspace' put: handle; at: 'package' put: 'Mcp-Server'; at: 'selector' put: 'testPasses'; yourself); yourself) id: 31 session: nil.
	response := self awaitResponse: 31.
	legacyResult := response at: 'result'.
	self deny: (legacyResult includesKey: 'resultType').
	self assert: 1 equals: ((legacyResult at: 'structuredContent') at: 'passed').
	self assert: 'Mcp-Server.McpRunTestsFixture>>testPasses' equals: (((legacyResult at: 'structuredContent') at: 'tests') first at: 'name')
]

{ #category : #'tests - tests' }
McpEndpointTest >> testRunTestsRefusesWhatItCannotSelect [
	"A selection that names no test is a tool error naming the fix, before any test runs: an unknown class, a class that is no test class, an unknown package, a selector no selected test has, a limit out of bounds; run_tests needs a workspace. The default selection, the application's tests, is empty without a project: answered with none run and a note saying what to name."
	| handle tags empty |
	handle := self open: 'refusals'.
	tags := { #(#('class' 'NoSuchTestClass')). #(#('class' 'OrderedCollection')). #(#('package' 'No-Such-Package')). #(#('class' 'McpRunTestsFixture') #('selector' 'testNoSuchTest')). #(#('timeoutSeconds' 0)) } collect: [ :each | | result |
		result := self runTests: each in: handle.
		self assert: true equals: (result at: 'isError').
		((self structured: result) at: 'error') at: 'tag' ].
	self assert: #('notFound' 'notFound' 'notFound' 'notFound' 'badRequest') asArray equals: tags asArray.
	self assert: true equals: ((self call: 'run_tests' arguments: Dictionary new) at: 'isError').
	empty := self structured: (self runTests: #() in: handle).
	self assert: 0 equals: (empty at: 'selected').
	self assert: ((empty at: 'note') includesSubstring: 'kernel true')
]

{ #category : #'tests - tests' }
McpEndpointTest >> testRunTestsReportsEachOutcomeTheLimitProgressAndTheHygiene [
	"In a served image (run_tests with kernel true) the fixture's schedule test is skipped, which the counts expect. The armed fixture's run (ADR-035 E.3, E.4, E.6, J.9): a failure with its message and stack, a test parked past its limit ended as an error naming the limit while the run goes on, progress notifications while it parks — the tests done of those selected, increasing, the running test named —, and a test that changes the image under the hygiene: the script it left installed is uninstalled, its Transcript output drained into the endpoint's buffer, and the method it installed stays in the live image, reported as not written and journaled as installed for the workspace; the run's #testRun entry carries the selection, the counts and the workspace; the reply keeps its bound, and the workspace goes on. The limit is a second of real time under the parallel executor — room for a debug build's compile —, of virtual time under the reference executor."
	| counts handle journal var response var result var structured var byName var entries var run var progress |
	counts := TestCase isServed ifTrue: [ { 2. 1. 1. 1 } ] ifFalse: [ { 3. 1. 1. 0 } ].
	endpoint progressIntervalMillis: 0.
	handle := self open: 'armed'.
	journal := SharedQueue new: 256 producers: #many consumers: #one.
	self removeFixtureSelector: #mcpRunTestsChange.
	McpRunTestsFixture arm.
	ChangeJournal install: journal reference.
	[ self request: 'tools/call' params: (Dictionary new
			at: 'name' put: 'run_tests';
			at: 'arguments' put: (Dictionary new at: 'workspace' put: handle; at: 'class' put: 'McpRunTestsFixture'; at: 'timeoutSeconds' put: 1; yourself);
			at: '_meta' put: (Dictionary new at: 'progressToken' put: 'runs'; yourself);
			yourself) id: 921.
	  response := self awaitResponse: 921 ]
		ensure: [
			McpRunTestsFixture disarm.
			ChangeJournal install: recorder ].
	[ result := response at: 'result'.
	  structured := self structured: result.
	  byName := Dictionary new.
	  (structured at: 'tests') do: [ :each | byName at: ((each at: 'name') copyFrom: 'Mcp-Server.McpRunTestsFixture>>' size + 1 to: (each at: 'name') size) put: each ].
	  self assert: counts equals: { structured at: 'passed'. structured at: 'failed'. structured at: 'errors'. structured at: 'skipped' }.
	  self assert: 'failed' equals: ((byName at: 'testFailsWhenArmed') at: 'outcome').
	  self assert: 'armed: the fixture fails on purpose' equals: ((byName at: 'testFailsWhenArmed') at: 'message').
	  self assert: 'McpRunTestsFixture >> testFailsWhenArmed' equals: ((byName at: 'testFailsWhenArmed') at: 'stack') first.
	  self assert: 'error' equals: ((byName at: 'testParksWhenArmed') at: 'outcome').
	  self assert: (((byName at: 'testParksWhenArmed') at: 'message') includesSubstring: 'limit of 1000 milliseconds').
	  self assert: 'passed' equals: ((byName at: 'testPasses') at: 'outcome').
	  self assert: ((self text: result) includesSubstring: 'FAILED Mcp-Server.McpRunTestsFixture>>testFailsWhenArmed').
	  self deny: McpRunTestsFixture isParked.
	  self deny: ScheduleScript isInstalled.
	  self assert: ((endpoint transcriptBuffer textSince: 0) includesSubstring: McpRunTestsFixture transcriptMark).
	  self assert: (McpEndpointFixture includesSelector: #mcpRunTestsChange).
	  self assert: ((structured at: 'notWritten') anySatisfy: [ :each | (each at: 'selector') = 'mcpRunTestsChange' and: [ (each at: 'workspace') = handle ] ]).
	  self assert: (Json render: response) size < 50000.
	  progress := transport notifications: 'notifications/progress'.
	  self assert: progress notEmpty.
	  self assert: (progress allSatisfy: [ :each | ((each at: 'params') at: 'progressToken') = 'runs' and: [ ((each at: 'params') at: 'total') = 5 ] ]).
	  2 to: progress size do: [ :index |
		self assert: (((progress at: index) at: 'params') at: 'progress') > (((progress at: index - 1) at: 'params') at: 'progress') ].
	  self assert: (progress anySatisfy: [ :each | (((each at: 'params') at: 'message') includesSubstring: 'running Mcp-Server.McpRunTestsFixture>>testParksWhenArmed') ]).
	  entries := OrderedCollection new.
	  [ journal isEmpty ] whileFalse: [ entries add: journal next ].
	  run := entries detect: [ :each | each kind == #testRun ] ifNone: [ nil ].
	  self assert: run notNil.
	  self assert: ((run source) includesSubstring: '"class":"McpRunTestsFixture"').
	  self assert: counts equals: run counts asArray.
	  self assert: #succeeded equals: run outcome.
	  self assert: handle equals: run workspace.
	  self assert: (entries anySatisfy: [ :each | each kind == #installed and: [ each change selector == #mcpRunTestsChange and: [ each workspace = handle ] ] ]).
	  self assert: '7' equals: ((self structured: (self evaluate: '3 + 4' in: handle)) at: 'printString') ]
		ensure: [ self removeFixtureSelector: #mcpRunTestsChange ]
]

{ #category : #'tests - tests' }
McpEndpointTest >> testRunTestsProgressNamesTheTestThatRunsNext [
	"run_tests' progress never pairs a count with the name of a test that already ended (ADR-035 E.4; slice WS-K31): each notification that k of the fixture's five tests are done names as the running one a test that had not ended when the count was written — the (k + 1)th, the test the run takes next, or a later one, as the endpoint reads the name after the count and the run may go on between the two reads —, or, once a test has ended, none, as the run may end between them. The first count names a test: none with it was the defect at the first test. The fixture's names take 20 milliseconds each (McpRunTestsFixture class >> slowNames:), standing in for any delay of the evaluator between one test's end and the next one's start — a send Level 0 speculates, a collection, the operating system's preemption —, while the endpoint serves its slices. Before the fix the count was written at a test's end and the next name only at the next test's start, and this leg failed in every run under either executor: the endpoint sent the ended test's name (and none with the first count), as testRunTestsReportsEachOutcomeTheLimitProgressAndTheHygiene did by chance under --parallel."
	| names handle var response progress wrong |
	names := (TestRunner casesOf: (Array with: McpRunTestsFixture) selector: nil) collect: [ :each | each qualifiedName ].
	endpoint progressIntervalMillis: 0.
	handle := self open: 'names'.
	McpRunTestsFixture slowNames: 20.
	[ self request: 'tools/call' params: (Dictionary new
			at: 'name' put: 'run_tests';
			at: 'arguments' put: (Dictionary new at: 'workspace' put: handle; at: 'class' put: 'McpRunTestsFixture'; yourself);
			at: '_meta' put: (Dictionary new at: 'progressToken' put: 'names'; yourself);
			yourself) id: 924.
	  response := self awaitResponse: 924 ]
		ensure: [ McpRunTestsFixture slowNames: nil ].
	self assert: false equals: ((response at: 'result') at: 'isError').
	progress := ((transport notifications: 'notifications/progress') collect: [ :each | each at: 'params' ]) asArray.
	self assert: progress notEmpty.
	wrong := progress reject: [ :each | | done prefix |
		done := each at: 'progress'.
		prefix := done printString, ' of 5 tests done'.
		(done > 0 and: [ (each at: 'message') = prefix ])
			or: [ (done + 1 to: names size) anySatisfy: [ :index | (each at: 'message') = (prefix, '; running ', (names at: index)) ] ] ].
	self assert: #() asArray equals: (wrong collect: [ :each | each at: 'message' ]) asArray
]

{ #category : #'tests - tests' }
McpEndpointTest >> testACancelledRunLeavesNoProcessBehind [
	"The client's cancel of a run (ADR-035 E.4, E.3): while the armed fixture's test parks, notifications/cancelled cancels the run through the session's own request; nothing is sent for it, the parked test and every process of the run are gone, the progress cells are cleared, the journal has the run as #cancelled, and the workspace goes on."
	| handle journal before entries run |
	handle := self open: 'cancelled'.
	self evaluate: '0' in: handle.
	before := RuntimeDiagnostics processes size.
	journal := SharedQueue new: 64 producers: #many consumers: #one.
	McpRunTestsFixture arm.
	ChangeJournal install: journal reference.
	[ self callAsync: 'run_tests' arguments: (Dictionary new at: 'workspace' put: handle; at: 'class' put: 'McpRunTestsFixture'; at: 'selector' put: 'testParksWhenArmed'; at: 'timeoutSeconds' put: 1000; yourself) id: 922.
	  self serveUntil: [ McpRunTestsFixture isParked ].
	  self send: (Dictionary new at: 'jsonrpc' put: '2.0'; at: 'method' put: 'notifications/cancelled'; at: 'params' put: (Dictionary new at: 'requestId' put: 922; at: 'reason' put: 'the test'; yourself); yourself).
	  self serveUntil: [ endpoint isQuiet and: [ (endpoint workspaceAt: handle) evaluationPid isNil ] ] ]
		ensure: [
			McpRunTestsFixture disarm.
			ChangeJournal install: recorder ].
	self assert: (transport responseTo: 922) isNil.
	self deny: McpRunTestsFixture isParked.
	self assert: before equals: RuntimeDiagnostics processes size.
	self assert: nil equals: (endpoint workspaceAt: handle) runningTest.
	entries := OrderedCollection new.
	[ journal isEmpty ] whileFalse: [ entries add: journal next ].
	run := entries detect: [ :each | each kind == #testRun ] ifNone: [ nil ].
	self assert: run notNil.
	self assert: #cancelled equals: run outcome.
	self assert: '7' equals: ((self structured: (self evaluate: '3 + 4' in: handle)) at: 'printString')
]

{ #category : #'support - cleanups' }
McpEndpointTest >> serveBesideACleanupUntil: aBlock [
	"As serveSleepingUntil:, beside a cleanup that may compute (slice WS-LIM): under the reference executor no sleep ends while a process computes — its clock is virtual —, so this loop yields, and it wakes every workspace's session, which waits for the end of its grace on that clock, by handing it a cancel of no evaluation (pid 0)."
	| deadline |
	deadline := SystemClock monotonicMillis + 20000.
	[ SystemClock monotonicMillis < deadline ] whileTrue: [
		aBlock value ifTrue: [ ^ self ].
		endpoint serveSlice.
		endpoint workspaces do: [ :each | each cancelEvaluationIn: 0 ].
		Processor yield ].
	self fail: 'the awaited condition never held: ', self state
]

{ #category : #'support - cleanups' }
McpEndpointTest >> evaluateOnceFree: aHandle [
	"The print string of 3 + 4 once the workspace aHandle evaluates again after a turn its session gave up: asked again as long as it is refused evaluatorBusy — the turn ends some steps after its cleanup."
	| var result |
	[ result := self evaluate: '3 + 4' in: aHandle.
	(result at: 'isError') ] whileTrue: [ self assert: 'evaluatorBusy' equals: (self tagOf: result) ].
	^ (self structured: result) at: 'printString'
]

{ #category : #'support - cleanups' }
McpEndpointTest >> beginHeldEvaluationIn: aHandle id: anId [
	"Send, under anId, an evaluation held in its fixture's cleanup, and serve until the cleanup has begun; the pid of its turn."
	self callAsync: 'evaluate' arguments: (Dictionary new at: 'workspace' put: aHandle; at: 'source' put: 'LastingCleanupFixture cleanUpAfter42'; yourself) id: anId.
	self serveUntil: [ LastingCleanupFixture hasBegun ].
	^ (endpoint workspaceAt: aHandle) evaluationPid
]

{ #category : #'support - cleanups' }
McpEndpointTest >> passTheLimitOf: aHandle [
	"The limit of the call in the workspace aHandle, 7 seconds, passes now: the test decides when, so that no busy machine cancels the call before its cleanup has begun."
	(endpoint workspaceAt: aHandle) current
		limitSeconds: 7 millis: 0;
		markSent
]

{ #category : #'support - cleanups' }
McpEndpointTest >> serveUntilTheTurnIsCancelledIn: aHandle [
	"Serve until the session of the workspace aHandle has cancelled the turn of the call there, whose limit has passed. isCancelHanded says only that the endpoint has handed the cancel over, and a turn that ends before the session reads it is answered with its value. The session carries out what it is handed one after another: once it has taken the cancel of no process, handed behind, the one before is carried out."
	| workspace |
	workspace := endpoint workspaceAt: aHandle.
	self serveUntil: [ workspace current isCancelHanded ].
	self serveUntil: [ workspace cancelEvaluationIn: 0 ].
	self serveUntil: [ workspace requestsAreTaken ]
]

{ #category : #'support - cleanups' }
McpEndpointTest >> assertStillRunning: anError pid: aPid evaluator: aName [
	"anError's stillRunning names the one process aPid of the evaluator aName, and so does its text."
	| still |
	still := anError at: 'stillRunning'.
	self assert: 1 equals: still size.
	self assert: aPid equals: (still first at: 'pid').
	self assert: aName equals: (still first at: 'process').
	self assert: ((anError at: 'text') includesSubstring: 'process ', aPid printString, ' (', aName, ')') description: (anError at: 'text')
]

{ #category : #'support - cleanups' }
McpEndpointTest >> isPidListed: aPid [
	"Whether the Processes view shows the process aPid."
	^ (((self structured: (self call: 'diagnostics' arguments: (Dictionary new at: 'view' put: 'processes'; yourself))) at: 'records') at: 'processes') anySatisfy: [ :each | (each at: 'pid') = aPid ]
]

{ #category : #'tests - cleanups' }
McpEndpointTest >> testAnEvaluationWhoseCleanupNeverEndsIsAnsweredAtItsLimit [
	"Slice WS-LIM (ADR-035 E.4; section 8.3): evaluate passes its limit in a cleanup that never ends, waiting and computing alike. The reply, one, is timeout, naming the limit and the process that still runs; a call behind it in the workspace, and every later one that needs its evaluator — evaluate, inspect, release, run_tests, the regions view —, is refused evaluatorBusy at once, naming it too; another workspace evaluates, the calls in flight are none, and the Processes view shows the process. Once the cleanup ends, the workspace evaluates again by itself; the journal has the evaluation once, #cancelled."
	LastingCleanupFixture kinds do: [ :kind | self checkAnEvaluationHeld: kind ]
]

{ #category : #'support - cleanups' }
McpEndpointTest >> checkAnEvaluationHeld: aKind [
	| held behind handle other journal evaluator var pid var error var free var listed var refused var again var entries |
	held := self nextId.
	behind := self nextId.
	endpoint cancelGraceMillis: 30.
	handle := self open: 'held'.
	other := self open: 'other'.
	evaluator := (endpoint workspaceAt: handle) evaluatorName.
	journal := SharedQueue new: 256 producers: #many consumers: #one.
	LastingCleanupFixture hold: aKind.
	ChangeJournal install: journal reference.
	[ pid := self beginHeldEvaluationIn: handle id: held.
	self callAsync: 'evaluate' arguments: (Dictionary new at: 'workspace' put: handle; at: 'source' put: '1'; yourself) id: behind.
	self passTheLimitOf: handle.
	self serveUntil: [ (transport responseTo: behind) notNil ].
	refused := { (transport responseTo: behind) at: 'result' },
		(#( #('evaluate' 'source' '2') #('inspect' 'handle' 1) #('release' 'handles' #(1)) #('run_tests' 'class' 'McpRunTestsFixture') #('diagnostics' 'view' 'regions') )
			collect: [ :each | self call: (each at: 1) arguments: (Dictionary new at: 'workspace' put: handle; at: (each at: 2) put: (each at: 3); yourself) ]).
	self assert: endpoint isQuiet.
	free := self evaluate: '3 + 4' in: other.
	listed := self isPidListed: pid.
	self assert: pid equals: (endpoint workspaceAt: handle) evaluationPid.
	LastingCleanupFixture release.
	again := self evaluateOnceFree: handle ]
		ensure: [
			LastingCleanupFixture release.
			ChangeJournal install: recorder ].
	self assert: 1 equals: (transport sentObjects select: [ :each | (each at: 'id' ifAbsent: [ nil ]) = held ]) size.
	error := (self structured: ((transport responseTo: held) at: 'result')) at: 'error'.
	self assert: 'timeout' equals: (error at: 'tag').
	self assert: ((error at: 'text') includesSubstring: 'evaluate passed its limit of 7 seconds').
	self assertStillRunning: error pid: pid evaluator: evaluator.
	refused do: [ :each |
		self assert: 'evaluatorBusy' equals: (self tagOf: each).
		self assertStillRunning: ((self structured: each) at: 'error') pid: pid evaluator: evaluator ].
	self assert: '7' equals: ((self structured: free) at: 'printString').
	self assert: listed.
	self assert: '7' equals: again.
	entries := OrderedCollection new.
	[ journal isEmpty ] whileFalse: [ entries add: journal next ].
	entries := entries select: [ :each | each kind == #evaluation and: [ each outcome == #cancelled ] ].
	self assert: 1 equals: entries size.
	self call: 'close_workspace' arguments: (Dictionary new at: 'workspace' put: other; yourself).
	self call: 'close_workspace' arguments: (Dictionary new at: 'workspace' put: handle; yourself)
]

{ #category : #'tests - cleanups' }
McpEndpointTest >> testAnInspectionWhoseCleanupNeverEndsIsAnsweredAtItsLimit [
	"Slice WS-LIM: a call of several requests — inspect's four — whose first is cancelled at the limit and does not end is one reply, timeout with stillRunning; the three behind it are never run."
	| handle object var pid var reply |
	endpoint cancelGraceMillis: 20.
	handle := self open: 'inspector'.
	object := (self structured: (self evaluate: 'LastingCleanupFixture selector: #testAPassesBefore' in: handle)) at: 'object'.
	LastingCleanupFixture hold: #waiting; holdPrinting.
	[ self callAsync: 'inspect' arguments: (Dictionary new at: 'workspace' put: handle; at: 'handle' put: object; yourself) id: 962.
	self serveUntil: [ LastingCleanupFixture hasBegun ].
	pid := (endpoint workspaceAt: handle) evaluationPid.
	self passTheLimitOf: handle.
	reply := (self awaitResponse: 962) at: 'result' ]
		ensure: [ LastingCleanupFixture release ].
	self assert: 'timeout' equals: (self tagOf: reply).
	self assertStillRunning: ((self structured: reply) at: 'error') pid: pid evaluator: (endpoint workspaceAt: handle) evaluatorName.
	self assert: '7' equals: (self evaluateOnceFree: handle)
]

{ #category : #'tests - cleanups' }
McpEndpointTest >> testACancelledInspectionRunsNoneOfItsLaterRequests [
	"Slice WS-LIM (E.4): inspect sends four requests, and the object, its fields and its elements each print for ever here, in no cleanup. Cancelled at its limit, by its client, by cancel_evaluation of its process, or by close_workspace, the first ends and no other begins — it used to be the first alone that was cancelled, so that the second went on for ever —: the call is answered, or for the client's cancel leaves the calls in flight, and the workspace evaluates again, or the closed one's front process ends."
	#(#limit #client #tool #close) do: [ :how | self checkAnInspectionCancelled: how ]
]

{ #category : #'support - cleanups' }
McpEndpointTest >> checkAnInspectionCancelled: aHow [
	| id handle object var pid var reply |
	id := self nextId.
	handle := self open: 'inspected ', aHow.
	object := (self structured: (self evaluate: '{ LastingCleanupFixture selector: #testAPassesBefore }' in: handle)) at: 'object'.
	LastingCleanupFixture hold: #waiting; loopPrinting.
	[ self callAsync: 'inspect' arguments: (Dictionary new at: 'workspace' put: handle; at: 'handle' put: object; yourself) id: id.
	self serveUntil: [ LastingCleanupFixture hasBegun ].
	pid := (endpoint workspaceAt: handle) evaluationPid.
	aHow == #limit ifTrue: [ self passTheLimitOf: handle ].
	aHow == #client ifTrue: [ self send: (Dictionary new at: 'jsonrpc' put: '2.0'; at: 'method' put: 'notifications/cancelled'; at: 'params' put: (Dictionary new at: 'requestId' put: id; yourself); yourself) ].
	aHow == #tool ifTrue: [
		reply := self call: 'cancel_evaluation' arguments: (Dictionary new at: 'pid' put: pid; yourself).
		self assert: true equals: ((self structured: reply) at: 'cancelled') ].
	aHow == #close ifTrue: [ self call: 'close_workspace' arguments: (Dictionary new at: 'workspace' put: handle; yourself) ].
	self serveUntil: [ endpoint isQuiet and: [ endpoint closingCount = 0 ] ].
	self assert: 1 equals: LastingCleanupFixture begun.
	aHow == #close ifFalse: [
		self assert: '7' equals: ((self structured: (self evaluate: '3 + 4' in: handle)) at: 'printString').
		self call: 'close_workspace' arguments: (Dictionary new at: 'workspace' put: handle; yourself) ] ]
		ensure: [ LastingCleanupFixture release ].
	reply := transport responseTo: id.
	aHow == #client ifTrue: [ ^ self assert: reply isNil ].
	self assert: (#(#timeout #evaluationCancelled #closed) at: (#(#limit #tool #close) indexOf: aHow)) asString equals: (self tagOf: (reply at: 'result')).
	self deny: (((self structured: (reply at: 'result')) at: 'error') includesKey: 'stillRunning')
]

{ #category : #'support - cleanups' }
McpEndpointTest >> beginARunWithATestLeftIn: aHandle [
	"Send run_tests over LastingCleanupFixture's four tests, its cleanups waiting, and serve until the run has left one of them and goes on, fewer than four tests done: again, each test with a longer limit, when a busy machine let the run end before I saw that. The call's id."
	| workspace var limit var id |
	workspace := endpoint workspaceAt: aHandle.
	limit := 5.
	[ id := self nextId.
	LastingCleanupFixture hold: #waiting.
	self callAsync: 'run_tests' arguments: (Dictionary new at: 'workspace' put: aHandle; at: 'class' put: 'LastingCleanupFixture'; at: 'timeoutSeconds' put: limit; yourself) id: id.
	self serveUntil: [ (transport responseTo: id) notNil or: [ workspace testsStillRunning notEmpty ] ].
	limit < 50 and: [ (transport responseTo: id) notNil or: [ workspace testsDone = 4 ] ] ] whileTrue: [
		LastingCleanupFixture release.
		self serveUntil: [ workspace current isNil ].
		limit := limit * 10 ].
	self assert: (transport responseTo: id) isNil.
	self assert: 4 > workspace testsDone.
	^ id
]

{ #category : #'tests - cleanups' }
McpEndpointTest >> testARunGivenUpNamesTheTestsItLeftBefore [
	"Slice WS-LIM (E.3, E.4): a run leaves a test and goes on, and is then given up itself: its session's answer, evaluationCancelled with the run's own turn, which this test hands the endpoint in the session's place. The test left is known at once, not only at the run's end, to which such a run does not come: the reply's text and stillRunning name it beside the turn."
	| handle workspace var id var error left |
	endpoint millisPerSecond: 100; cancelGraceMillis: 50.
	handle := self open: 'given up'.
	workspace := endpoint workspaceAt: handle.
	[ id := self beginARunWithATestLeftIn: handle.
	endpoint takeReply: (Json render: (Dictionary new
		at: 'id' put: workspace current requestIds first;
		at: 'error' put: (Dictionary new
			at: 'tag' put: 'evaluationCancelled';
			at: 'text' put: 'the test''s';
			at: 'stillRunning' put: { Dictionary new at: 'pid' put: 78; at: 'process' put: 'the run'; yourself };
			yourself);
		yourself)) from: workspace.
	error := (self structured: ((self awaitResponse: id) at: 'result')) at: 'error' ]
		ensure: [ LastingCleanupFixture release ].
	self assert: 'evaluationCancelled' equals: (error at: 'tag').
	self assert: 78 equals: ((error at: 'stillRunning') first at: 'pid').
	self assert: ((error at: 'text') includesSubstring: 'as process 78 (the run)').
	left := (error at: 'stillRunning') at: 2.
	self assert: 'Web-Tools.LastingCleanupFixture>>testFailsAndCleansUpWhenHeld' equals: (left at: 'test').
	self assert: ((error at: 'text') includesSubstring: (left at: 'test'), ' (process ', (left at: 'pid') printString, ', ', (left at: 'process'), ')').
	self serveUntil: [ LastingCleanupFixture isRunning not ]
]

{ #category : #'tests - cleanups' }
McpEndpointTest >> testACancelledEvaluationWhoseCleanupFailsIsCancelledInTheJournal [
	"Slice WS-LIM (J.9; section 8.3): an evaluation is cancelled at its limit and its cleanup then fails. The session's handler, outside the cleanup, is not asked, and the turn ends as that failure: the reply is timeout with the error as failure, and the journal has one entry, #cancelled, without a text. An evaluation that fails uncancelled, its cleanup too, is #failed as before, the next one #succeeded, and neither reply has the first one's failure. A cancel that comes while a cleanup runs which had begun by itself waits for its end: when that is an error, the entry is #cancelled with the error's text as well — there was none at all —, here of an evaluation given up before."
	| journal var handle var error var failed var entries |
	handle := self open: 'fails'.
	journal := SharedQueue new: 256 producers: #many consumers: #one.
	LastingCleanupFixture hold: #waiting.
	ChangeJournal install: journal reference.
	[ self callAsync: 'evaluate' arguments: (Dictionary new at: 'workspace' put: handle; at: 'source' put: 'LastingCleanupFixture cleanUpFailing'; yourself) id: 969.
	self serveUntil: [ LastingCleanupFixture bodyRuns ].
	self passTheLimitOf: handle.
	error := (self structured: ((self awaitResponse: 969) at: 'result')) at: 'error'.
	failed := (self structured: (self evaluate: '[ 1 ] ensure: [ self error: ''not cancelled'' ]' in: handle)) at: 'error'.
	self assert: '7' equals: ((self structured: (self evaluate: '3 + 4' in: handle)) at: 'printString').
	endpoint cancelGraceMillis: 20.
	handle := self open: 'fails later'.
	LastingCleanupFixture hold: #waiting.
	self callAsync: 'evaluate' arguments: (Dictionary new at: 'workspace' put: handle; at: 'source' put: 'LastingCleanupFixture cleanUpAndFail'; yourself) id: 972.
	self serveUntil: [ LastingCleanupFixture hasBegun ].
	self passTheLimitOf: handle.
	self awaitResponse: 972.
	LastingCleanupFixture release.
	self serveUntil: [ (endpoint workspaceAt: handle) evaluationPid isNil ] ]
		ensure: [
			LastingCleanupFixture release.
			ChangeJournal install: recorder ].
	self assert: 'timeout' equals: (error at: 'tag').
	self assert: ((error at: 'failure') includesSubstring: 'the fixture''s cleanup fails on purpose').
	self assert: ((error at: 'text') includesSubstring: (error at: 'failure')).
	self assert: 'evaluationFailed' equals: (failed at: 'tag').
	self deny: (failed includesKey: 'failure').
	entries := OrderedCollection new.
	[ journal isEmpty ] whileFalse: [ entries add: journal next ].
	entries := entries select: [ :each | each kind == #evaluation ].
	self assert: #(#cancelled #failed #succeeded #cancelled) asArray equals: (entries collect: [ :each | each outcome ]) asArray.
	self assert: (entries at: 1) printed isNil.
	self assert: ((entries at: 4) printed includesSubstring: 'the fixture''s cleanup fails on purpose').
	self assert: ((entries at: 2) printed includesSubstring: 'not cancelled')
]

{ #category : #'tests - cleanups' }
McpEndpointTest >> testTheErrorOfOneCancelledEvaluationIsNotToldOfTheNext [
	"Slice WS-LIM: the error of a cancelled evaluation's cleanup, which its evaluator leaves for the front process, is told of that evaluation alone: the next one of the workspace, cancelled without an error, has no failure — after one whose reply told the error, and after one given up, whose error came later and is told nobody."
	| var handle var error |
	handle := self open: 'fails'.
	LastingCleanupFixture hold: #waiting.
	[ self callAsync: 'evaluate' arguments: (Dictionary new at: 'workspace' put: handle; at: 'source' put: 'LastingCleanupFixture cleanUpFailing'; yourself) id: 970.
	self serveUntil: [ LastingCleanupFixture bodyRuns ].
	self passTheLimitOf: handle.
	error := (self structured: ((self awaitResponse: 970) at: 'result')) at: 'error'.
	self assert: (error includesKey: 'failure').
	self deny: ((self errorOfACancelledEvaluationIn: handle) includesKey: 'failure').
	self call: 'close_workspace' arguments: (Dictionary new at: 'workspace' put: handle; yourself).
	endpoint cancelGraceMillis: 20.
	handle := self open: 'fails later'.
	LastingCleanupFixture hold: #waiting.
	self callAsync: 'evaluate' arguments: (Dictionary new at: 'workspace' put: handle; at: 'source' put: 'LastingCleanupFixture cleanUpAndFail'; yourself) id: 971.
	self serveUntil: [ LastingCleanupFixture hasBegun ].
	self passTheLimitOf: handle.
	error := (self structured: ((self awaitResponse: 971) at: 'result')) at: 'error'.
	self assert: (error includesKey: 'stillRunning').
	self deny: (error includesKey: 'failure').
	LastingCleanupFixture release.
	self serveUntil: [ (endpoint workspaceAt: handle) evaluationPid isNil ].
	self deny: ((self errorOfACancelledEvaluationIn: handle) includesKey: 'failure') ]
		ensure: [ LastingCleanupFixture release ]
]

{ #category : #'support - cleanups' }
McpEndpointTest >> errorOfACancelledEvaluationIn: aHandle [
	"The error of an evaluation in the workspace aHandle that parks and is cancelled at its limit, which passes at once: asked again as long as it is refused evaluatorBusy, an earlier turn being at its end."
	| var error |
	[ | id |
	id := self nextId.
	self callAsync: 'evaluate' arguments: (Dictionary new at: 'workspace' put: aHandle; at: 'source' put: 'SystemClock sleepMillis: 7200000'; yourself) id: id.
	self passTheLimitOf: aHandle.
	error := (self structured: ((self awaitResponse: id) at: 'result')) at: 'error'.
	(error at: 'tag') = 'evaluatorBusy' ] whileTrue.
	self assert: 'timeout' equals: (error at: 'tag').
	^ error
]

{ #category : #'tests - cleanups' }
McpEndpointTest >> testACleanupThatEndsWithinTheGraceIsAnsweredAsBefore [
	"Slice WS-LIM: an evaluation cancelled at its limit whose cleanup takes a while and ends within the grace — two minutes here — is answered as before: timeout, no stillRunning, and the workspace's next evaluation runs."
	| handle var error |
	handle := self open: 'slow'.
	LastingCleanupFixture hold: #waiting.
	[ self beginHeldEvaluationIn: handle id: 963.
	self passTheLimitOf: handle.
	self serveUntilTheTurnIsCancelledIn: handle.
	20 timesRepeat: [ endpoint serveSlice. SystemClock sleepMillis: 1 ].
	self assert: (transport responseTo: 963) isNil.
	LastingCleanupFixture release.
	error := (self structured: ((self awaitResponse: 963) at: 'result')) at: 'error' ]
		ensure: [ LastingCleanupFixture release ].
	self assert: 'timeout' equals: (error at: 'tag').
	self deny: (error includesKey: 'stillRunning').
	self assert: ((error at: 'text') includesSubstring: 'the workspace and its objects go on').
	self assert: '7' equals: ((self structured: (self evaluate: '3 + 4' in: handle)) at: 'printString')
]

{ #category : #'tests - cleanups' }
McpEndpointTest >> testTheClientsCancelAndTheCloseBesideACleanupThatNeverEnds [
	"Slice WS-LIM (C.4, E.4): the client cancels an evaluation in a cleanup that never ends, waiting and computing alike: nothing is sent for it and the call leaves the calls in flight after the grace. cancel_evaluation of the process then says that it had been asked before and was asked again, not that it is cancelled, and close_workspace answers at once, naming the process; the closed workspace's front process ends, so that the endpoint forgets it, while the process goes on under the Processes view and another workspace evaluates. It ends once its cleanup does."
	LastingCleanupFixture kinds do: [ :kind | self checkACancelAndACloseHeld: kind ]
]

{ #category : #'support - cleanups' }
McpEndpointTest >> begin: aTool with: someArguments in: aHandle [
	"Send a call of aTool that asks for progress, and serve until it has reached the session of the workspace aHandle; the call's id."
	| id arguments |
	id := self nextId.
	arguments := Dictionary new at: 'workspace' put: aHandle; yourself.
	someArguments pairsDo: [ :key :value | arguments at: key put: value ].
	self request: 'tools/call' params: (Dictionary new
		at: 'name' put: aTool;
		at: 'arguments' put: arguments;
		at: '_meta' put: (Dictionary new at: 'progressToken' put: 'held'; yourself);
		yourself) id: id.
	self serveUntil: [ (endpoint workspaceAt: aHandle) current notNil ].
	^ id
]

{ #category : #'support - cleanups' }
McpEndpointTest >> cancelByItsClient: anId [
	self send: (Dictionary new at: 'jsonrpc' put: '2.0'; at: 'method' put: 'notifications/cancelled'; at: 'params' put: (Dictionary new at: 'requestId' put: anId; yourself); yourself)
]

{ #category : #'support - cleanups' }
McpEndpointTest >> progressCount [
	"How many progress notifications have been sent."
	^ (transport notifications: 'notifications/progress') size
]

{ #category : #'tests - cleanups' }
McpEndpointTest >> testNoProgressFollowsTheClientsCancelOfAnEvaluation [
	"ADR-035 E.4: after the client's cancel nothing more is sent for the call, also while a cleanup that the cancel cannot end goes on and the call is still in its session. Every round would report here (an interval of 0). Nor does the endpoint go round for a report that will not be sent: no deadline is left, and its rounds wait."
	| handle var call var id var before var after var due var waits inbox |
	endpoint cancelGraceMillis: 600000; progressIntervalMillis: 0.
	handle := self open: 'cancelled'.
	inbox := SharedQueue new: 4.
	inbox watchPuts.
	LastingCleanupFixture hold: #waiting.
	[ id := self begin: 'evaluate' with: #('source' 'LastingCleanupFixture cleanUpAfter42') in: handle.
	self serveUntil: [ LastingCleanupFixture hasBegun and: [ self progressCount > 0 ] ].
	call := (endpoint workspaceAt: handle) current.
	before := self progressCount.
	self cancelByItsClient: id.
	10 timesRepeat: [ endpoint serveSlice ].
	self assert: (endpoint workspaceAt: handle) current == call.
	after := self progressCount.
	due := endpoint nextDeadline.
	endpoint backstopMillis: 10; backstopEnds: true.
	5 timesRepeat: [ endpoint serveFrom: inbox ].
	waits := endpoint wakeCounts inject: 0 into: [ :sum :each | sum + each ] ]
		ensure: [
			LastingCleanupFixture release.
			inbox unwatchPuts ].
	self serveUntil: [ endpoint isQuiet ].
	self assert: before equals: after.
	self assert: before equals: self progressCount.
	self assert: due isNil.
	self assert: waits > 0.
	self assert: (transport responseTo: id) isNil
]

{ #category : #'tests - cleanups' }
McpEndpointTest >> testACallPastItsLimitReportsUntilItIsAnswered [
	"ADR-035 E.4: the client of a call that passed its limit still waits for its answer, so the call goes on reporting while a cleanup holds its turn, and stops with the answer."
	| handle var id var before sent answered |
	endpoint cancelGraceMillis: 600000; progressIntervalMillis: 0.
	handle := self open: 'limited'.
	LastingCleanupFixture hold: #waiting.
	[ id := self begin: 'evaluate' with: #('source' 'LastingCleanupFixture cleanUpAfter42') in: handle.
	self serveUntil: [ LastingCleanupFixture hasBegun ].
	self passTheLimitOf: handle.
	self serveUntilTheTurnIsCancelledIn: handle.
	before := self progressCount.
	self serveUntil: [ self progressCount > before ] ]
		ensure: [ LastingCleanupFixture release ].
	self assert: 'timeout' equals: (self tagOf: ((self awaitResponse: id) at: 'result')).
	3 timesRepeat: [ endpoint serveSlice ].
	sent := transport sentObjects asArray.
	answered := (1 to: sent size) detect: [ :index | ((sent at: index) at: 'id' ifAbsent: [ nil ]) = id ].
	answered + 1 to: sent size do: [ :index | self deny: ((sent at: index) at: 'method' ifAbsent: [ nil ]) = 'notifications/progress' ]
]

{ #category : #'tests - cleanups' }
McpEndpointTest >> testNoProgressFollowsTheClientsCancelOfATestRun [
	"ADR-035 E.4: a test run writes how many tests are done, and the endpoint reports it at its next look. A count written before the client's cancel and seen after it is not reported: here the endpoint looks for the first time after the cancel, while the run's second test is held in its cleanup."
	| handle workspace var id |
	endpoint cancelGraceMillis: 600000; progressIntervalMillis: 0.
	handle := self open: 'run'.
	workspace := endpoint workspaceAt: handle.
	LastingCleanupFixture hold: #waiting.
	[ id := self begin: 'run_tests' with: #('class' 'LastingCleanupFixture') in: handle.
	[ LastingCleanupFixture hasBegun ] whileFalse: [ SystemClock sleepMillis: 1 ].
	self assert: workspace testsDone >= 1.
	self assert: 0 equals: self progressCount.
	self cancelByItsClient: id.
	self assert: #client equals: workspace current cancelling.
	10 timesRepeat: [ endpoint serveSlice ] ]
		ensure: [ LastingCleanupFixture release ].
	self serveUntil: [ endpoint isQuiet ].
	self assert: 0 equals: self progressCount.
	self assert: (transport responseTo: id) isNil
]

{ #category : #'support - cleanups' }
McpEndpointTest >> checkACancelAndACloseHeld: aKind [
	| held handle other evaluator var pid var cancelled var closed var listed var free |
	held := self nextId.
	endpoint cancelGraceMillis: 20.
	handle := self open: 'cancelled'.
	other := self open: 'other'.
	evaluator := (endpoint workspaceAt: handle) evaluatorName.
	LastingCleanupFixture hold: aKind.
	[ pid := self beginHeldEvaluationIn: handle id: held.
	self send: (Dictionary new at: 'jsonrpc' put: '2.0'; at: 'method' put: 'notifications/cancelled'; at: 'params' put: (Dictionary new at: 'requestId' put: held; at: 'reason' put: 'the test'; yourself); yourself).
	self serveUntil: [ endpoint isQuiet ].
	self assert: pid equals: (endpoint workspaceAt: handle) evaluationPid.
	cancelled := self call: 'cancel_evaluation' arguments: (Dictionary new at: 'pid' put: pid; yourself).
	closed := self call: 'close_workspace' arguments: (Dictionary new at: 'workspace' put: handle; yourself).
	self serveUntil: [ endpoint closingCount = 0 ].
	listed := self isPidListed: pid.
	free := self evaluate: '3 + 4' in: other ]
		ensure: [ LastingCleanupFixture release ].
	self assert: (transport responseTo: held) isNil.
	self deny: (cancelled at: 'isError').
	self assert: false equals: ((self structured: cancelled) at: 'cancelled').
	self assert: pid equals: (((self structured: cancelled) at: 'stillRunning') first at: 'pid').
	self assert: ((self text: cancelled) includesSubstring: 'process ', pid printString, ' (', evaluator, ')').
	self assert: ((self text: cancelled) includesSubstring: 'it was asked again').
	self deny: (closed at: 'isError').
	self assert: true equals: ((self structured: closed) at: 'closed').
	self assert: pid equals: (((self structured: closed) at: 'stillRunning') first at: 'pid').
	self assert: evaluator equals: (((self structured: closed) at: 'stillRunning') first at: 'process').
	self assert: ((self text: closed) includesSubstring: 'process ', pid printString).
	self assert: listed.
	self assert: '7' equals: ((self structured: free) at: 'printString').
	self serveUntil: [ RuntimeDiagnostics processes noneSatisfy: [ :row | (row at: 1) = pid ] ].
	self call: 'close_workspace' arguments: (Dictionary new at: 'workspace' put: other; yourself)
]

{ #category : #'tests - cleanups' }
McpEndpointTest >> testTheEndpointStopsBesideACleanupThatNeverEnds [
	"Slice WS-LIM (C.3): the endpoint's clean stop does not wait for an evaluation whose cleanup never ends, whether its session gave it up or not: every front process ends, the process goes on."
	#(10 120000) do: [ :grace | | var pid var goesOn |
		endpoint stop.
		endpoint := McpEndpoint on: transport.
		endpoint start.
		endpoint cancelGraceMillis: grace.
		LastingCleanupFixture hold: #waiting.
		[ | handle |
		handle := self open: 'stopped'.
		pid := self beginHeldEvaluationIn: handle id: 965.
		grace = 10 ifTrue: [
			self passTheLimitOf: handle.
			self awaitResponse: 965 ].
		endpoint stop.
		goesOn := RuntimeDiagnostics processes anySatisfy: [ :row | (row at: 1) = pid ] ]
			ensure: [ LastingCleanupFixture release ].
		self assert: goesOn.
		self assert: 0 equals: endpoint closingCount.
		[ RuntimeDiagnostics processes anySatisfy: [ :row | (row at: 1) = pid ] ] whileTrue: [ SystemClock sleepMillis: 1 ] ]
]

{ #category : #'tests - cleanups' }
McpEndpointTest >> testACancelEndsAnEvaluationThatWouldHandleItsScopesFailure [
	"Slices WS-LIM, WS-CX, NF1: an evaluation past its limit goes on in a cleanup alone. The cancel ends the body of a task scope whose cleanup fails, and the scope's failure takes the cancelled outcome's place (section 8.9); the evaluation's handler for it is not asked, and the evaluation ends within its grace. Its answer names no process that still runs, and the workspace evaluates again with nothing released and no second cancel."
	| handle var error var again |
	handle := self open: 'asked twice'.
	LastingCleanupFixture hold: #waiting.
	[ self callAsync: 'evaluate' arguments: (Dictionary new at: 'workspace' put: handle; at: 'source' put: 'LastingCleanupFixture goOnAfterItsScopeFailed'; yourself) id: 967.
	self serveUntil: [ LastingCleanupFixture bodyRuns ].
	self passTheLimitOf: handle.
	error := (self structured: ((self awaitResponse: 967) at: 'result')) at: 'error'.
	again := self evaluateOnceFree: handle ]
		ensure: [ LastingCleanupFixture release ].
	self assert: 'timeout' equals: (error at: 'tag').
	self deny: (error includesKey: 'stillRunning').
	self assert: '7' equals: again
]

{ #category : #'support - cleanups' }
McpEndpointTest >> runHeldTestsIn: aHandle [
	"run_tests' result over LastingCleanupFixture's four tests, its cleanups waiting: run again, each test with a longer limit, as long as a limit passed on a busy machine before a held test was in its cleanup."
	| var result var limit |
	limit := 5.
	[ LastingCleanupFixture hold: #waiting.
	result := self runTests: { { 'class'. 'LastingCleanupFixture' }. { 'timeoutSeconds'. limit } } in: aHandle.
	limit < 1000 and: [ ((self structured: result) at: 'stillRunning' ifAbsent: [ #() ]) size < 2 ] ] whileTrue: [
		LastingCleanupFixture release.
		limit := limit * 10 ].
	^ result
]

{ #category : #'tests - cleanups' }
McpEndpointTest >> testATestRunGoesOnBesideTestsWhoseCleanupsNeverEnd [
	"Slice WS-LIM (ADR-035 E.3, E.4): run_tests over a class two of whose tests are cancelled at their limits in cleanups that never end (waiting ones: a computing cleanup would hold the reference executor's virtual clock still, on which the limits run; TestRunnerTest has both kinds, and crates/manytalk/tests/mcp.rs under both executors). Both are errors naming the limit and the process; the tests before and after them are run and counted; stillRunning, and the text, name each test with its process; the workspace evaluates at once."
	| handle var result var free var still structured errors |
	endpoint millisPerSecond: 100; cancelGraceMillis: 50.
	handle := self open: 'tests'.
	[ result := self runHeldTestsIn: handle.
	free := self evaluate: '3 + 4' in: handle.
	still := (self structured: result) at: 'stillRunning'.
	self assert: (still allSatisfy: [ :each | self isPidListed: (each at: 'pid') ]) ]
		ensure: [ LastingCleanupFixture release ].
	structured := self structured: result.
	self deny: (result at: 'isError').
	self assert: 4 equals: (structured at: 'selected').
	self assert: 2 equals: (structured at: 'passed').
	self assert: 2 equals: (structured at: 'errors').
	self assert: 2 equals: still size.
	self assert: #('Web-Tools.LastingCleanupFixture>>testFailsAndCleansUpWhenHeld' 'Web-Tools.LastingCleanupFixture>>testParksAndCleansUpWhenHeld') asArray equals: (still collect: [ :each | each at: 'test' ]).
	errors := (structured at: 'tests') select: [ :each | (each at: 'outcome') = 'error' ].
	errors with: still do: [ :error :left |
		self assert: (left at: 'test') equals: (error at: 'name').
		self assert: LastingCleanupFixture processName equals: (left at: 'process').
		self assert: ((error at: 'message') includesSubstring: 'process ', (left at: 'pid') printString).
		self assert: ((self text: result) includesSubstring: (left at: 'test'), ' (process ', (left at: 'pid') printString) ].
	self assert: '7' equals: ((self structured: free) at: 'printString').
	self serveUntil: [ LastingCleanupFixture isRunning not ]
]

{ #category : #'tests - cleanups' }
McpEndpointTest >> testTheCapEndsARunBesideATestWhoseCleanupNeverEnds [
	"Slice WS-LIM (ADR-035 E.4): the cap of a whole run passes while a test parks whose cleanup then never ends. The runner leaves it after its own grace, two fifths of the session's, and the reply is the partial counts as before, with stillRunning naming the test and its process; the workspace evaluates at once. Three fifths are the runner's head start: run again with a longer grace as long as a busy machine used them up, so that the session gave the run up first."
	| var grace var handle var error var free still |
	endpoint testsCapSeconds: 1500.
	grace := 1000.
	[ [ endpoint cancelGraceMillis: grace.
	handle := self open: 'capped'.
	error := self errorOfARunPastItsCapIn: handle.
	grace < 25000 and: [ (error at: 'text') includesSubstring: 'The run was asked to stop' ] ] whileTrue: [
		LastingCleanupFixture release.
		grace := grace * 5 ].
	free := self evaluate: '3 + 4' in: handle ]
		ensure: [ LastingCleanupFixture release ].
	self assert: 'timeout' equals: (error at: 'tag').
	self assert: ((error at: 'text') includesSubstring: 'limit of a whole run').
	self assert: 0 equals: ((error at: 'partial') at: 'done').
	still := error at: 'stillRunning'.
	self assert: 1 equals: still size.
	self assert: 'Web-Tools.LastingCleanupFixture>>testParksAndCleansUpWhenHeld' equals: (still first at: 'test').
	self assert: LastingCleanupFixture processName equals: (still first at: 'process').
	self assert: '7' equals: ((self structured: free) at: 'printString').
	self serveUntil: [ LastingCleanupFixture isRunning not ]
]

{ #category : #'support - cleanups' }
McpEndpointTest >> errorOfARunPastItsCapIn: aHandle [
	"The error of a run in the workspace aHandle of the fixture's test that parks, its cleanup waiting, whose cap passes once it parks."
	| id |
	id := self nextId.
	LastingCleanupFixture hold: #waiting.
	self callAsync: 'run_tests' arguments: (Dictionary new at: 'workspace' put: aHandle; at: 'class' put: 'LastingCleanupFixture'; at: 'selector' put: 'testParksAndCleansUpWhenHeld'; at: 'timeoutSeconds' put: 1500; yourself) id: id.
	self serveUntil: [ LastingCleanupFixture bodyRuns ].
	(endpoint workspaceAt: aHandle) current capMillis: 0; markSent.
	^ (self structured: ((self awaitResponse: id) at: 'result')) at: 'error'
]

{ #category : #'tests - tests' }
McpEndpointTest >> testRunTestsSkipsScheduleScriptsInAServedImage [
	"In an image served by manytalk serve or manytalk mcp (TestCase class >> beServed; set and restored here) a test that runs a schedule script is reported skipped with the reason E.3 gives, and installs nothing."
	| handle previous var result structured |
	handle := self open: 'served'.
	previous := TestCase served: true.
	[ result := self runTests: #(#('class' 'McpRunTestsFixture') #('selector' 'testRunsASchedule')) in: handle ]
		ensure: [ TestCase served: previous ].
	structured := self structured: result.
	self assert: 1 equals: (structured at: 'skipped').
	self assert: 'skipped' equals: ((structured at: 'tests') first at: 'outcome').
	self assert: TestCase servedScheduleReason equals: ((structured at: 'tests') first at: 'message').
	self assert: ((self text: result) includesSubstring: 'SKIPPED').
	self deny: ScheduleScript isInstalled
]

{ #category : #'tests - tests' }
McpEndpointTest >> testARunsReplyKeepsItsBound [
	"E.6 over a run of a thousand tests listed, three hundred failing with long messages and stacks: the structured list keeps every failure it has room for before the passes, in their order, within its budget, the text within its own, the rest counted as unlisted."
	| tests result bounded text listed |
	tests := (1 to: 1000) collect: [ :index |
		Dictionary new
			at: 'name' put: 'App.SomeTest>>test', index printString;
			at: 'outcome' put: (index \\ 10 < 3 ifTrue: [ 'failed' ] ifFalse: [ 'passed' ]);
			at: 'message' put: (index \\ 10 < 3 ifTrue: [ (String new: 1000) collect: [ :each | $x ] ] ifFalse: [ nil ]);
			at: 'stack' put: (index \\ 10 < 3 ifTrue: [ (1 to: 20) collect: [ :frame | 'SomeTest >> helper', frame printString ] ] ifFalse: [ nil ]);
			at: 'millis' put: 1;
			yourself ].
	result := Dictionary new
		at: 'passed' put: 700; at: 'failed' put: 300; at: 'errors' put: 0; at: 'skipped' put: 0;
		at: 'selected' put: 1000; at: 'listed' put: 1000; at: 'unlisted' put: 0;
		at: 'limitMillis' put: 10000; at: 'millis' put: 1000; at: 'tests' put: tests asArray;
		yourself.
	bounded := endpoint boundedTestRun: result.
	text := endpoint textOfTestRun: bounded.
	listed := bounded at: 'tests'.
	self assert: (Json render: listed) size <= McpEndpoint testsListChars.
	self assert: text size < (McpEndpoint testsTextChars + 2000).
	self assert: (Json render: bounded) size + text size < 45000.
	self assert: 1000 equals: (bounded at: 'listed') + (bounded at: 'unlisted').
	self assert: (listed select: [ :each | (each at: 'outcome') = 'failed' ]) size > 0.
	self assert: ((listed collect: [ :each | each at: 'name' ]) asArray) equals: ((tests select: [ :each | listed includes: each ]) collect: [ :each | each at: 'name' ]) asArray.
	self assert: (text includesSubstring: 'not listed')
]

{ #category : #'tests - tests' }
McpEndpointTest >> testTheDefaultSelectionIsTheApplicationsPackages [
	"Under a project (ADR-035 B.4, E.3) the workspace's evaluator, which holds no sources writer, runs the application's packages' tests by default: the session forwards their names with the request. Here the application is Mcp-Server and a selector narrows the default to one test; the kernel's are left out."
	| writer handle structured |
	writer := SourcesWriter spawnOn: '/granted-never-written' applicationPackages: #(#'Mcp-Server') asReadOnlyCopy.
	endpoint stop.
	endpoint := (McpEndpoint on: transport) sourcesWriter: writer; start; yourself.
	handle := self open: 'application'.
	structured := self structured: (self runTests: #(#('selector' 'testPasses')) in: handle).
	self assert: 1 equals: (structured at: 'selected').
	self assert: 'Mcp-Server.McpRunTestsFixture>>testPasses' equals: ((structured at: 'tests') first at: 'name').
	self assert: 'passed' equals: ((structured at: 'tests') first at: 'outcome')
]

{ #category : #'tests - tests' }
McpEndpointTest >> testKernelTrueAddsTheKernelsTests [
	"m5 of the review (ADR-035 E.3): without a project the default selection is empty; kernel true adds every package's test classes — here narrowed by a selector to the two kernel tests of that name."
	| handle without with |
	handle := self open: 'kernel'.
	without := self structured: (self runTests: #(#('selector' 'testPasses')) in: handle).
	with := self structured: (self runTests: #(#('selector' 'testPasses') #('kernel' true)) in: handle).
	self assert: 0 equals: (without at: 'selected').
	self assert: #('Kernel-Tests.TestRunnerLimitFixture>>testPasses' 'Mcp-Server.McpRunTestsFixture>>testPasses') asArray equals: ((with at: 'tests') collect: [ :each | each at: 'name' ]) asArray.
	self assert: 2 equals: (with at: 'passed')
]

{ #category : #'tests - tests' }
McpEndpointTest >> testARunsDeadlineIsRenewedAtEachTestsEndAndCapped [
	"m3 of the review (ADR-035 E.4, J.6): a run_tests call's deadline is its limit from the moment it reaches its session, renewed from each test's end (extendDeadline), and never past the cap of the whole run."
	| call first var until renewed capped |
	call := McpCall id: 1 scope: nil exchange: nil era: #modern version: '2026-07-28' row: (McpTools rowNamed: 'run_tests') arguments: Dictionary new progressToken: nil.
	call limitSeconds: 1 millis: 50; capMillis: 400.
	call markSent.
	first := call deadline.
	self assert: first <= call capDeadline.
	until := SystemClock monotonicMillis + 5.
	[ SystemClock monotonicMillis < until ] whileTrue.
	call extendDeadline.
	renewed := call deadline.
	self assert: renewed > first.
	capped := McpCall id: 2 scope: nil exchange: nil era: #modern version: '2026-07-28' row: (McpTools rowNamed: 'run_tests') arguments: Dictionary new progressToken: nil.
	capped limitSeconds: 1 millis: 500; capMillis: 20.
	capped markSent.
	self assert: capped capDeadline equals: capped deadline.
	capped extendDeadline.
	self assert: capped capDeadline equals: capped deadline
]

{ #category : #'tests - tests' }
McpEndpointTest >> testTheCapEndsARunWithItsPartialCounts [
	"m3 of the review (ADR-035 E.4): when the cap of a whole run passes — here 300 ms while the armed fixture's third test parks within its own limit —, the run is cancelled and answered with a tool error saying so whose partial carries the counts so far; the parked test is gone and the workspace goes on."
	| handle var response error partial |
	"The parked test's own limit is the largest the endpoint takes (1 500 s, 150 000 ms here), so that the cap always wins: the cap is 300 ms of the real clock, the parked test's limit runs on the reference executor's virtual clock, which this loop moves a millisecond a slice (serveSleepingUntil:) — since slice WS-K89 made a quiet slice cheap, a release build serves tens of slices a real millisecond, and a limit of 10 000 ms fired before the cap."
	endpoint millisPerSecond: 100; testsCapSeconds: 3.
	handle := self open: 'capped'.
	self removeFixtureSelector: #mcpRunTestsChange.
	McpRunTestsFixture arm.
	[ self callAsync: 'run_tests' arguments: (Dictionary new at: 'workspace' put: handle; at: 'class' put: 'McpRunTestsFixture'; at: 'timeoutSeconds' put: 1500; yourself) id: 923.
	  self serveSleepingUntil: [ (transport responseTo: 923) notNil ].
	  response := (transport responseTo: 923) at: 'result' ]
		ensure: [
			McpRunTestsFixture disarm.
			self removeFixtureSelector: #mcpRunTestsChange ].
	error := (self structured: response) at: 'error'.
	partial := error at: 'partial'.
	self assert: true equals: (response at: 'isError').
	self assert: 'timeout' equals: (error at: 'tag').
	self assert: ((error at: 'text') includesSubstring: 'limit of a whole run').
	self assert: 5 equals: (partial at: 'selected').
	self assert: (partial at: 'done') < 5.
	self assert: (partial at: 'done') equals: (partial at: 'passed') + (partial at: 'failed') + (partial at: 'errors') + (partial at: 'skipped').
	self deny: McpRunTestsFixture isParked.
	self assert: '7' equals: ((self structured: (self evaluate: '3 + 4' in: handle)) at: 'printString')
]

{ #category : #'tests - notices' }
McpEndpointTest >> testTheGateHoldsACodeCallUntilTheNoticesAreDelivered [
	"K.4 item 2 (D140, K2 (a)): workspace B read a method; workspace A changes it; B's evaluate is refused before any effect with dependenciesChanged, the notice heading the refusal, which delivers it; B's next evaluate runs. One round trip per batch: a second change of A's makes one more refusal, never one per call."
	| a b |
	a := self open: 'changer'.
	b := self open: 'builder'.
	self removeFixtureSelector: #mcpGated.
	[ | held passed |
	self browserChange: 'mcpGated ^ 1'.
	self sourceOf: #mcpGated in: b.
	self browserChange: 'mcpGated ^ 2'.
	held := self evaluate: '3 + 4' in: b.
	self assert: true equals: (held at: 'isError').
	self assert: 'dependenciesChanged' equals: (self tagOf: held).
	self assert: (((self structured: held) at: 'notices') anySatisfy: [ :each | (each at: 'selector') = 'mcpGated' ]).
	"The method's source now, read from the light record's text (WS-MV1's batch fix: a notice holds no method)."
	self assert: (((self structured: held) at: 'notices') anySatisfy: [ :each | (each at: 'source' ifAbsent: [ '' ]) = 'mcpGated ^ 2' ]).
	self assert: ((self text: held) includesSubstring: 'mcpGated ^ 2').
	passed := self evaluate: '3 + 4' in: b.
	self assert: false equals: (passed at: 'isError').
	self assert: '7' equals: ((self structured: passed) at: 'printString').
	self browserChange: 'mcpGated ^ 3'.
	self assert: 'dependenciesChanged' equals: (self tagOf: (self call: 'run_tests' arguments: (Dictionary new at: 'workspace' put: b; at: 'class' put: 'NoSuchTestClass'; yourself))).
	self assert: false equals: ((self evaluate: '1' in: b) at: 'isError') ]
		ensure: [ self removeFixtureSelector: #mcpGated ]
]

{ #category : #'tests - notices' }
McpEndpointTest >> testWatchAndUnwatchRegisterExplicitly [
	"K.2's explicit half: watch registers what a workspace took into account without reading it — a change of it is a notice —, watch without items counts the registrations by kind, unwatch with all drops them, after which a change is no notice."
	| a b |
	a := self open: 'changer'.
	b := self open: 'watcher'.
	self removeFixtureSelector: #mcpWatched.
	[ | watched counted noticed dropped quiet |
	self browserChange: 'mcpWatched ^ 1'.
	watched := self call: 'watch' arguments: (Dictionary new at: 'workspace' put: b; at: 'items' put: { Dictionary new at: 'class' put: 'McpEndpointFixture'; at: 'selector' put: 'mcpWatched'; yourself }; yourself).
	self assert: false equals: (watched at: 'isError').
	counted := self structured: (self call: 'watch' arguments: (Dictionary new at: 'workspace' put: b; yourself)).
	self assert: 1 equals: ((counted at: 'registrations') at: 'method' ifAbsent: [ 0 ]).
	self browserChange: 'mcpWatched ^ 2'.
	noticed := self call: 'list_packages' arguments: (Dictionary new at: 'workspace' put: b; yourself).
	self assert: (((self structured: noticed) at: 'notices') anySatisfy: [ :each | (each at: 'selector') = 'mcpWatched' ]).
	dropped := self call: 'unwatch' arguments: (Dictionary new at: 'workspace' put: b; at: 'all' put: true; yourself).
	self assert: false equals: (dropped at: 'isError').
	self assert: 'badRequest' equals: (self tagOf: (self call: 'unwatch' arguments: (Dictionary new at: 'workspace' put: b; yourself))).
	self browserChange: 'mcpWatched ^ 3'.
	quiet := self call: 'image_info' arguments: Dictionary new.
	self assert: false equals: (quiet at: 'isError').
	self deny: ((self structured: (self evaluate: '1' in: b)) includesKey: 'notices') ]
		ensure: [ self removeFixtureSelector: #mcpWatched ]
]

{ #category : #'tests - approval' }
McpEndpointTest >> testReplacingAnotherWritersVersionAsksTheUserByRetry [
	"K.4 item 6 under 2026-07-28 (D140, K4 (a)): B saves on its base over a method A changed last — the user is asked: input_required with the dialog in form mode (the difference, the choice) and a requestState —; keep declines it with their version and writes nothing; the same requestState again is refused, single-use, and so is one on other arguments; a retry with replace saves it; once B's version stands its next save asks nothing; a client without elicitation is refused approvalUnavailable, nothing written."
	| a b |
	a := self open: 'theirs'.
	b := self open: 'mine'.
	self removeFixtureSelector: #mcpAsked.
	[ | base id result state dialog kept reused other saved own unavailable |
	self browserChange: 'mcpAsked ^ 1'.
	base := self baseOf: #mcpAsked in: b.
	capabilities := self asking.
	id := self nextId.
	self callAsync: 'save_method' arguments: (self saveArguments: 'mcpAsked ^ 2' in: b base: base) id: id.
	result := (self awaitResponse: id) at: 'result'.
	self assert: 'input_required' equals: (result at: 'resultType').
	state := result at: 'requestState'.
	dialog := (result at: 'inputRequests') at: 'approval'.
	self assert: 'elicitation/create' equals: (dialog at: 'method').
	self assert: 'form' equals: ((dialog at: 'params') at: 'mode').
	self assert: (((dialog at: 'params') at: 'message') includesSubstring: '- mcpAsked ^ 1').
	self assert: (((dialog at: 'params') at: 'message') includesSubstring: '+ mcpAsked ^ 2').
	self assert: #('replace' 'keep') asArray equals: ((((((dialog at: 'params') at: 'requestedSchema') at: 'properties') at: 'decision') at: 'enum') asArray).
	self assert: 1 equals: McpEndpointFixture new mcpAsked.
	kept := self retry: (self saveArguments: 'mcpAsked ^ 2' in: b base: base) state: state decision: 'keep'.
	self assert: 'declined' equals: (self tagOf: kept).
	self assert: ((((self structured: kept) at: 'error') at: 'theirs') includesSubstring: '^ 1').
	reused := self retry: (self saveArguments: 'mcpAsked ^ 2' in: b base: base) state: state decision: 'replace'.
	self assert: 'approvalExpired' equals: (self tagOf: reused).
	other := self retry: (self saveArguments: 'mcpAsked ^ 5' in: b base: base) state: (self askedStateOf: (self saveArguments: 'mcpAsked ^ 2' in: b base: base)) decision: 'replace'.
	self assert: 'approvalExpired' equals: (self tagOf: other).
	self assert: 1 equals: McpEndpointFixture new mcpAsked.
	saved := self retry: (self saveArguments: 'mcpAsked ^ 2' in: b base: base) state: (self askedStateOf: (self saveArguments: 'mcpAsked ^ 2' in: b base: base)) decision: 'replace'.
	self assert: false equals: (saved at: 'isError').
	self assert: 2 equals: McpEndpointFixture new mcpAsked.
	own := self save: 'mcpAsked ^ 3' in: b base: ((self structured: saved) at: 'base').
	self assert: false equals: (own at: 'isError').
	self assert: 3 equals: McpEndpointFixture new mcpAsked.
	self browserChange: 'mcpAsked ^ 4'.
	capabilities := nil.
	unavailable := self save: 'mcpAsked ^ 5' in: b base: (self baseOf: #mcpAsked in: b).
	self assert: 'approvalUnavailable' equals: (self tagOf: unavailable).
	self assert: 4 equals: McpEndpointFixture new mcpAsked ]
		ensure: [
			capabilities := nil.
			self removeFixtureSelector: #mcpAsked ]
]

{ #category : #'support - approval' }
McpEndpointTest >> assert: aTool asksBefore: aStateBlock arguments: anArgumentsBlock others: aBlock touch: aTouchBlock saying: aWord [
	"ADR-035 K.4 item 6: aTool changes nothing — aStateBlock's value stays — without the user's yes to exactly this call
	about exactly what they saw. Called, called again while nobody has answered, and called with other arguments (aBlock makes
	them of the first ones) it asks or is refused. Answered no it is declined, and asks anew. Answered yes, aWord, after
	aTouchBlock has changed what was shown, it writes nothing. And a yes to what is there applies it."
	| var arguments var asked var state var reply var again |
	capabilities := self asking.
	arguments := anArgumentsBlock value.
	state := aStateBlock value.
	asked := self call: aTool arguments: arguments.
	self assert: 'input_required' equals: (asked at: 'resultType' ifAbsent: [ self text: asked ]).
	2 timesRepeat: [
		again := self call: aTool arguments: arguments.
		self assert: { 'input_required'. asked at: 'requestState' } equals: { again at: 'resultType' ifAbsent: [ self text: again ]. again at: 'requestState' ifAbsent: [ nil ] } ].
	again := self call: aTool arguments: (aBlock value: arguments copy).
	self assert: ((again includesKey: 'requestState') or: [ (again at: 'isError') == true ]) description: 'other arguments were taken'.
	self assert: state equals: aStateBlock value.
	self assert: 'declined' equals: (self tagOf: (self retryTool: aTool arguments: arguments state: (asked at: 'requestState') decision: 'keep')).
	self assert: state equals: aStateBlock value.
	again := self call: aTool arguments: arguments.
	self assert: 'input_required' equals: (again at: 'resultType' ifAbsent: [ self text: again ]).
	self deny: (again at: 'requestState') = (asked at: 'requestState').
	self assert: state equals: aStateBlock value.
	aTouchBlock value.
	SystemChangeNotifier flush.
	state := aStateBlock value.
	reply := self retryTool: aTool arguments: arguments state: (again at: 'requestState') decision: aWord.
	self assert: ((reply includesKey: 'requestState') or: [ (reply at: 'isError') == true ]) description: 'a yes to something else was taken'.
	self assert: state equals: aStateBlock value.
	arguments := anArgumentsBlock value.
	asked := self call: aTool arguments: arguments.
	self assert: 'input_required' equals: (asked at: 'resultType' ifAbsent: [ self text: asked ]).
	reply := self retryTool: aTool arguments: arguments state: (asked at: 'requestState') decision: aWord.
	self assert: false equals: (reply at: 'isError' ifAbsent: [ 'asked again' ]).
	self deny: state = aStateBlock value
]

{ #category : #'support - approval' }
McpEndpointTest >> userApplies: aCodeChange [
	"A change that the user makes in a browser tab; settled."
	PackageManager apply: aCodeChange origin: nil writer: 'browser session 99' filesFollow: false expecting: nil ifRefused: [ :refusal | self fail: refusal text ].
	SystemChangeNotifier flush
]

{ #category : #'support - approval' }
McpEndpointTest >> withUsersClassDo: aBlock [
	"aBlock with a package and a class in it that the user has made, and a workspace; they are gone afterwards."
	| package name |
	package := self freshName: 'McpUsersPackage'.
	name := self freshName: 'McpUsers'.
	[ self userApplies: (PackageDefinition name: package requires: #() comment: 'The user''s.').
	self userApplies: (ClassSave package: package definition: (self usersHeaderOf: name in: package) comment: 'The user''s.').
	aBlock value: package value: name value: (self open: 'asks') ]
		ensure: [
			capabilities := nil.
			PackageManager apply: (ClassRemoval className: name) ifRefused: [ :refusal | nil ].
			PackageManager apply: (PackageRemoval name: package) ifRefused: [ :refusal | nil ] ]
]

{ #category : #'support - approval' }
McpEndpointTest >> usersHeaderOf: aName in: aPackage [
	^ 'Class { #name : #', aName, ', #superclass : #IdentityObject, #category : ''', aPackage, ''' }'
]

{ #category : #support }
McpEndpointTest >> saveArguments: aSource of: aSelector class: aName in: aHandle [
	"save_method's arguments for aSource, on the base that method_source answers now."
	| read |
	read := Dictionary new at: 'workspace' put: aHandle; at: 'class' put: aName asString; at: 'side' put: 'instance'; at: 'selector' put: aSelector asString; yourself.
	^ (self saveArguments: aSource in: aHandle base: ((self structured: (self call: 'method_source' arguments: read)) at: 'base'))
		at: 'class' put: aName asString;
		yourself
]

{ #category : #'support - approval' }
McpEndpointTest >> baseOfClass: aName in: aHandle [
	^ (self structured: (self call: 'describe_class' arguments: (Dictionary new at: 'workspace' put: aHandle; at: 'class' put: aName asString; yourself))) at: 'base'
]

{ #category : #'tests - approval' }
McpEndpointTest >> testSaveMethodWritesNothingWithoutAYes [
	"assert:asksBefore:arguments:others:touch:saying: of save_method over a method that the user wrote."
	| w |
	w := self open: 'asks'.
	[ self browserChange: 'mcpYes ^ 1'.
	self
		assert: 'save_method'
		asksBefore: [ (McpEndpointFixture >> #mcpYes) sourceCode ]
		arguments: [ self saveArguments: 'mcpYes ^ 2' in: w base: (self baseOf: #mcpYes in: w) ]
		others: [ :arguments | arguments at: 'source' put: 'mcpYes ^ 3'; yourself ]
		touch: [ self browserChange: 'mcpYes ^ 4' ]
		saying: 'replace' ]
		ensure: [
			capabilities := nil.
			self removeFixtureSelector: #mcpYes ]
]

{ #category : #'tests - approval' }
McpEndpointTest >> testRemoveMethodRemovesNothingWithoutAYes [
	"The same of remove_method; the other arguments name another method of the user's."
	| w arguments |
	w := self open: 'asks'.
	arguments := [ :selector | Dictionary new at: 'workspace' put: w; at: 'class' put: 'McpEndpointFixture'; at: 'side' put: 'instance'; at: 'selector' put: selector; at: 'base' put: (self baseOf: selector in: w); yourself ].
	[ self browserChange: 'mcpYes ^ 1'.
	self browserChange: 'mcpYesToo ^ 1'.
	self
		assert: 'remove_method'
		asksBefore: [ #(#mcpYes #mcpYesToo) collect: [ :each | (Behavior methodOf: McpEndpointFixture at: each) ifNotNil: [ :method | method sourceCode ] ] ]
		arguments: [ arguments value: 'mcpYes' ]
		others: [ :ignored | arguments value: 'mcpYesToo' ]
		touch: [ self browserChange: 'mcpYes ^ 4' ]
		saying: 'replace' ]
		ensure: [
			capabilities := nil.
			self removeFixtureSelector: #mcpYes.
			self removeFixtureSelector: #mcpYesToo ]
]

{ #category : #'tests - approval' }
McpEndpointTest >> testRemoveProtocolRemovesNothingWithoutAYes [
	"The same of remove_protocol."
	self withUsersClassDo: [ :package :name :w |
		| save protocol |
		save := [ :source :category | self userApplies: (MethodSave className: name side: #instance source: source category: category epoch: nil) ].
		protocol := [ :category :selector | Dictionary new
			at: 'workspace' put: w; at: 'class' put: name asString; at: 'side' put: 'instance'; at: 'protocol' put: category;
			at: 'bases' put: (Dictionary new
				at: selector put: ((self structured: (self call: 'method_source' arguments: (Dictionary new at: 'workspace' put: w; at: 'class' put: name asString; at: 'side' put: 'instance'; at: 'selector' put: selector; yourself))) at: 'base');
				yourself);
			yourself ].
		save value: 'one ^ 1' value: #first.
		save value: 'two ^ 2' value: #second.
		self
			assert: 'remove_protocol'
			asksBefore: [ #(#one #two) collect: [ :each | (Behavior methodOf: (Smalltalk at: name) at: each) ifNotNil: [ :method | method sourceCode ] ] ]
			arguments: [ protocol value: 'first' value: 'one' ]
			others: [ :ignored | protocol value: 'second' value: 'two' ]
			touch: [ save value: 'one ^ 11' value: #first ]
			saying: 'replace' ]
]

{ #category : #'tests - approval' }
McpEndpointTest >> testDefineClassChangesNothingWithoutAYes [
	"The same of define_class over a class that the user made."
	self withUsersClassDo: [ :package :name :w |
		self
			assert: 'define_class'
			asksBefore: [ (Smalltalk at: name) comment ]
			arguments: [ Dictionary new
				at: 'workspace' put: w; at: 'package' put: package asString; at: 'definition' put: (self usersHeaderOf: name in: package);
				at: 'comment' put: 'Claude''s.'; at: 'base' put: (self baseOfClass: name in: w); yourself ]
			others: [ :arguments | arguments at: 'comment' put: 'Claude''s other.'; yourself ]
			touch: [ self userApplies: (ClassUpdate className: name definition: (self usersHeaderOf: name in: package) comment: 'The user''s again.') ]
			saying: 'replace' ]
]

{ #category : #'tests - approval' }
McpEndpointTest >> testRemoveClassRemovesNothingWithoutAYes [
	"The same of remove_class; the other arguments have another base."
	self withUsersClassDo: [ :package :name :w |
		self
			assert: 'remove_class'
			asksBefore: [ (Smalltalk at: name ifAbsent: [ nil ]) ifNotNil: [ :class | class comment ] ]
			arguments: [ Dictionary new at: 'workspace' put: w; at: 'class' put: name asString; at: 'base' put: (self baseOfClass: name in: w); yourself ]
			others: [ :arguments | arguments at: 'base' put: 'c1.1'; yourself ]
			touch: [ self userApplies: (ClassUpdate className: name definition: (self usersHeaderOf: name in: package) comment: 'The user''s again.') ]
			saying: 'replace' ]
]

{ #category : #'tests - approval' }
McpEndpointTest >> testDefinePackageChangesNothingWithoutAYes [
	"The same of define_package over a package that the user made."
	self withUsersClassDo: [ :package :name :w |
		self
			assert: 'define_package'
			asksBefore: [ (PackageManager packageNamed: package) comment ]
			arguments: [ self packageArguments: package asString in: w base: (self packageBaseOf: package asString in: w) with: #(#('comment' 'Claude.')) ]
			others: [ :arguments | arguments at: 'comment' put: 'Claude again.'; yourself ]
			touch: [ self userApplies: (PackageDefinition redefining: package requires: #() comment: 'The user''s again.') ]
			saying: 'replace' ]
]

{ #category : #'tests - approval' }
McpEndpointTest >> testRemovePackageRemovesNothingWithoutAYes [
	"The same of remove_package, whose package is empty."
	self withUsersClassDo: [ :package :name :w |
		self userApplies: (ClassRemoval className: name).
		self
			assert: 'remove_package'
			asksBefore: [ (PackageManager packageNamed: package) ifNotNil: [ :record | record comment ] ]
			arguments: [ self packageArguments: package asString in: w base: (self packageBaseOf: package asString in: w) with: #() ]
			others: [ :arguments | arguments at: 'base' put: 'p1.1'; yourself ]
			touch: [ self userApplies: (PackageDefinition redefining: package requires: #() comment: 'The user''s again.') ]
			saying: 'replace' ]
]

{ #category : #'tests - approval' }
McpEndpointTest >> testAdoptChangesTakesNothingInWithoutAYes [
	"The same of adopt_changes. Called a second time before the user had answered it took the files in, from 0.6.0 to 0.11.1."
	| files path var w write |
	files := RecordingFiles new.
	path := '/sources/Mcp-Server/McpEndpointFixture.class.st'.
	write := [ :old :new | files at: path put: (self replace: old with: new in: (files textAt: path)) ].
	[ McpEndpointFixture addSelector: #mcpYes withMethod: (Compiler compile: 'mcpYes
	^ #yes0' in: McpEndpointFixture classified: #checks).
	files at: path put: ((ToolSession on: nil) tonelOfClass: McpEndpointFixture).
	files takeBases.
	endpoint stop.
	endpoint := (McpEndpoint on: transport) sourcesWriter: (SourcesWriterBeside on: '/sources' files: files); start; yourself.
	w := self open: 'asks'.
	write value: '#yes0' value: '#yes1'.
	self
		assert: 'adopt_changes'
		asksBefore: [ McpEndpointFixture new mcpYes ]
		arguments: [
			self call: 'list_packages' arguments: (Dictionary new at: 'workspace' put: w; yourself).
			Dictionary new at: 'workspace' put: w; yourself ]
		others: [ :arguments | arguments at: 'paths' put: #('Mcp-Server/McpEndpointFixture.class.st'); yourself ]
		touch: [ write value: '#yes1' value: '#yes2' ]
		saying: 'adopt'.
	self assert: #yes2 equals: McpEndpointFixture new mcpYes ]
		ensure: [
			capabilities := nil.
			self removeFixtureSelector: #mcpYes ]
]

{ #category : #'tests - writers' }
McpEndpointTest >> testTheMethodsOfANewClassAreWhoseWroteThem [
	"ADR-035 K.4 item 6: a method that came with its class's definition, or with a new version, is its sender's, as one that
	was saved by itself: Claude replaces it on the user's word alone, by a tool and in an evaluation, and its own unasked. One of the old version
	that the new one only compiles anew stays whose it was."
	self withUsersClassDo: [ :package :name :w |
		| save asks evaluated |
		save := [ :writer :fields :methods :again | PackageManager
			apply: (ClassSave package: package definition: 'Class { #name : #', name, ', #superclass : #ValueObject, #kind : #value, #fields : [ ', fields, ' ], #category : ''', package, ''' }' comment: nil newVersion: again methods: methods)
			origin: nil writer: writer filesFollow: false expecting: nil ifRefused: [ :refusal | self fail: refusal text ].
			SystemChangeNotifier flush.
			self call: 'list_packages' arguments: (Dictionary new at: 'workspace' put: w; yourself) ].
		asks := [ :side :selector |
			| base reply |
			base := (self structured: (self call: 'method_source' arguments: (Dictionary new at: 'workspace' put: w; at: 'class' put: name asString; at: 'side' put: side; at: 'selector' put: selector; yourself))) at: 'base'.
			reply := self call: 'save_method' arguments: (Dictionary new at: 'workspace' put: w; at: 'class' put: name asString; at: 'side' put: side; at: 'source' put: selector, ' ^ #claude'; at: 'base' put: base; yourself).
			(reply at: 'isError') ifTrue: [ self tagOf: reply ] ifFalse: [ 'written' ] ].
		self userApplies: (ClassRemoval className: name).
		save value: 'browser session 99' value: '#one' value: { { #instance. 'theirs ^ one'. #user }. { #class. 'ofClass ^ 1'. #user } } value: false.
		self assert: 'browser session 99' equals: (SystemChangeNotifier lastWriterOf: name side: #instance selector: #theirs).
		self assert: #('approvalUnavailable' 'approvalUnavailable') asArray equals: { asks value: 'instance' value: 'theirs'. asks value: 'class' value: 'ofClass' }.
		evaluated := self evaluate: '[ (Smalltalk at: #', name, ') addSelector: #theirs withMethod: (Compiler compile: ''theirs ^ 2'' in: (Smalltalk at: #', name, ') classified: nil). #replaced ] on: CodeChangeConflict do: [ :error | error return: error messageText asString ]' in: w.
		self assert: ((self text: evaluated) includesSubstring: 'was changed last by browser session 99') description: (self text: evaluated).
		save value: 'workspace ', w value: '#one, #two' value: { { #instance. 'mine ^ two'. #claude } } value: true.
		self assert: 'browser session 99' equals: (SystemChangeNotifier lastWriterOf: name side: #instance selector: #theirs).
		self assert: { 'approvalUnavailable'. 'written' } equals: { asks value: 'instance' value: 'theirs'. asks value: 'instance' value: 'mine' }.
		self assert: SystemChangeNotifier flush = SystemChangeNotifier latestSeq ]
]

{ #category : #'tests - writers' }
McpEndpointTest >> testAClassWithItsMethodsIsOneChange [
	"ADR-035 K.2, K.4: a class of 120 methods is one row in the stream of changes and one notice for a workspace that listens, although
	each method has its writer. An evaluation defines one with its methods too, and another session's evaluation doesn't replace one of them."
	self withUsersClassDo: [ :package :name :ignored |
		| a b methods before var reply mine |
		a := self open: 'defines' client: '0a1b2c3d-0000-4000-8000-000000000001'.
		b := self open: 'listens' client: '0a1b2c3d-0000-4000-8000-000000000002'.
		self call: 'export_tonel' arguments: (Dictionary new at: 'workspace' put: b; at: 'package' put: package asString; yourself).
		self userApplies: (ClassRemoval className: name).
		self call: 'list_packages' arguments: (Dictionary new at: 'workspace' put: b; yourself).
		methods := (1 to: 120) collect: [ :each | { #instance. 'm', each printString, ' ^ ', each printString. #many } ].
		before := SystemChangeNotifier latestSeq.
		self userApplies: (ClassSave package: package definition: (self usersHeaderOf: name in: package) comment: 'Many.' newVersion: false methods: methods).
		self assert: before + 1 equals: SystemChangeNotifier latestSeq.
		reply := self structured: (self call: 'list_packages' arguments: (Dictionary new at: 'workspace' put: b; yourself)).
		self assert: #('classDefined') asArray equals: ((reply at: 'notices' ifAbsent: [ #() ]) collect: [ :each | each at: 'change' ifAbsent: [ each ] ]) asArray.
		self deny: (reply includesKey: 'noticesWaiting').
		self assert: 'browser session 99' equals: (SystemChangeNotifier lastWriterOf: name side: #instance selector: #m120).
		mine := name, 'Evaluated'.
		reply := self evaluate: '(PackageManager apply: (ClassSave package: #', package, ' definition: ', (self literal: (self usersHeaderOf: mine in: package)), ' comment: nil newVersion: false methods: { { #instance. ''one ^ 1''. nil }. { #instance. ''two ^ 2''. nil } })) kind' in: a.
		self assert: ((self text: reply) includesSubstring: 'classDefined') description: (self text: reply).
		self assert: 3 equals: (Smalltalk at: mine asSymbol) new one + (Smalltalk at: mine asSymbol) new two.
		self call: 'list_packages' arguments: (Dictionary new at: 'workspace' put: b; yourself).
		reply := self evaluate: '[ PackageManager apply: (MethodSave className: #', mine, ' side: #instance source: ''one ^ 11'' category: nil epoch: nil). #replaced ] on: CodeChangeConflict do: [ :error | error return: #refused ]' in: b.
		self assert: ((self text: reply) includesSubstring: 'refused') description: (self text: reply).
		reply := self evaluate: '(PackageManager apply: (MethodSave className: #', mine, ' side: #instance source: ''one ^ 11'' category: nil epoch: nil)) kind' in: a.
		self assert: ((self text: reply) includesSubstring: 'methodChanged') description: (self text: reply).
		PackageManager apply: (ClassRemoval className: mine asSymbol) ]
]

{ #category : #'tests - writers' }
McpEndpointTest >> testTheImagesOwnCodeIsAnotherWritersToAnEvaluation [
	"The administrator's decision D143 (slice WS-MV3b's second review; its phase X): the image's own code — what the build loaded, here every package the image was built with, since the test names no application — is another writer's to a workspace's evaluation. An evaluation that would replace a method of it — the endpoint's own gate, McpEndpoint >> othersOf:for: (here with its own source, so that nothing would change if it were not refused), and McpEndpointFixture >> fixed —, remove it, or rebind a class's name is refused with CodeChangeConflict naming the image's own code, nothing changed; a new method on such a class is not refused (the control); and save_method of the fixture's method asks the user, the dialog naming the build."
	| b gate fixed |
	b := self open: 'mine'.
	gate := McpEndpoint >> #othersOf:for:.
	fixed := McpEndpointFixture >> #fixed.
	self removeFixtureSelector: #mcpImageAdded.
	[ | replaced again removed rebound added base id result dialog kept |
	replaced := self evaluate: '[ McpEndpoint addSelector: #othersOf:for: withMethod: (Compiler compile: ', gate sourceCode printString, ' in: McpEndpoint classified: ', gate category printString, '). #replaced ] on: CodeChangeConflict do: [ :error | error return: error messageText asString ]' in: b.
	self assert: ((self text: replaced) includesSubstring: 'McpEndpoint >> othersOf:for: is the image').
	self assert: (McpEndpoint >> #othersOf:for:) == gate.
	again := self evaluate: '[ McpEndpointFixture addSelector: #fixed withMethod: (Compiler compile: ''fixed ^ 0'' in: McpEndpointFixture classified: nil). #replaced ] on: CodeChangeConflict do: [ :error | error return: error messageText asString ]' in: b.
	self assert: ((self text: again) includesSubstring: 'McpEndpointFixture >> fixed is the image').
	removed := self evaluate: '[ McpEndpointFixture removeSelector: #fixed. #removed ] on: CodeChangeConflict do: [ :error | error return: error messageText asString ]' in: b.
	self assert: ((self text: removed) includesSubstring: 'own code, as the build loaded it').
	self deny: ((self text: removed) includesSubstring: '#removed').
	rebound := self evaluate: '[ Smalltalk at: #McpEndpointFixture put: McpEndpointFixture. #rebound ] on: CodeChangeConflict do: [ :error | error return: error messageText asString ]' in: b.
	self assert: ((self text: rebound) includesSubstring: 'McpEndpointFixture is the image').
	self assert: (McpEndpointFixture >> #fixed) == fixed.
	added := self evaluate: 'McpEndpointFixture addSelector: #mcpImageAdded withMethod: (Compiler compile: ''mcpImageAdded ^ 7'' in: McpEndpointFixture classified: nil). McpEndpointFixture new mcpImageAdded' in: b.
	self assert: false equals: (added at: 'isError').
	self assert: 7 equals: McpEndpointFixture new mcpImageAdded.
	base := self baseOf: #fixed in: b.
	capabilities := self asking.
	id := self nextId.
	self callAsync: 'save_method' arguments: (self saveArguments: 'fixed ^ 0' in: b base: base) id: id.
	result := (self awaitResponse: id) at: 'result'.
	self assert: 'input_required' equals: (result at: 'resultType').
	dialog := (result at: 'inputRequests') at: 'approval'.
	self assert: (((dialog at: 'params') at: 'message') includesSubstring: 'McpEndpointFixture >> fixed — loaded by the build (the image''s own code)').
	kept := self retry: (self saveArguments: 'fixed ^ 0' in: b base: base) state: (result at: 'requestState') decision: 'keep'.
	self assert: 'declined' equals: (self tagOf: kept).
	self assert: (McpEndpointFixture >> #fixed) == fixed ]
		ensure: [
			capabilities := nil.
			self removeFixtureSelector: #mcpImageAdded ]
]

{ #category : #'tests - approval' }
McpEndpointTest >> testTheLegacyEraAsksByARequestOfTheServers [
	"K.4 item 6 under 2025-11-25 and 2025-06-18: the save that replaces another writer's version stays in flight while the endpoint sends elicitation/create on the session's stream — form mode under 2025-11-25, no mode under 2025-06-18 —; the client's response with replace saves it, one with keep declines it, a response from another session is ignored."
	| a b |
	a := self open: 'theirs'.
	b := self open: 'mine'.
	self removeFixtureSelector: #mcpLegacyAsked.
	#('2025-11-25' '2025-06-18') doWithIndex: [ :version :index | | key |
		key := 'legacy-', index printString.
		self legacy: 'initialize' params: (Dictionary new at: 'protocolVersion' put: version; at: 'capabilities' put: self asking; at: 'clientInfo' put: (Dictionary new at: 'name' put: 'legacy'; at: 'version' put: '1'; yourself); yourself) id: 9000 + index session: key.
		self awaitResponse: 9000 + index ].
	[ | var base var request saved kept |
	self browserChange: 'mcpLegacyAsked ^ 1'.
	base := self baseOf: #mcpLegacyAsked in: b.
	request := self legacySave: 'mcpLegacyAsked ^ 2' in: b base: base id: 9101 session: 'legacy-1'.
	self assert: 'form' equals: ((request at: 'params') at: 'mode').
	self assert: nil equals: (transport responseTo: 9101).
	endpoint receive: (Json render: (Dictionary new at: 'jsonrpc' put: '2.0'; at: 'id' put: (request at: 'id'); at: 'result' put: (self answer: 'replace'); yourself)) exchange: nil session: 'legacy-2'.
	self assert: nil equals: (transport responseTo: 9101).
	endpoint receive: (Json render: (Dictionary new at: 'jsonrpc' put: '2.0'; at: 'id' put: (request at: 'id'); at: 'result' put: (self answer: 'replace'); yourself)) exchange: nil session: 'legacy-1'.
	saved := (self awaitResponse: 9101) at: 'result'.
	self assert: false equals: (saved at: 'isError').
	self deny: (saved includesKey: 'resultType').
	self assert: 2 equals: McpEndpointFixture new mcpLegacyAsked.
	self browserChange: 'mcpLegacyAsked ^ 3'.
	base := self baseOf: #mcpLegacyAsked in: b.
	request := self legacySave: 'mcpLegacyAsked ^ 4' in: b base: base id: 9102 session: 'legacy-2'.
	self deny: ((request at: 'params') includesKey: 'mode').
	endpoint receive: (Json render: (Dictionary new at: 'jsonrpc' put: '2.0'; at: 'id' put: (request at: 'id'); at: 'result' put: (self answer: 'keep'); yourself)) exchange: nil session: 'legacy-2'.
	kept := (self awaitResponse: 9102) at: 'result'.
	self assert: 'declined' equals: (self tagOf: kept).
	self assert: 3 equals: McpEndpointFixture new mcpLegacyAsked ]
		ensure: [ self removeFixtureSelector: #mcpLegacyAsked ]
]

{ #category : #'tests - approval' }
McpEndpointTest >> testALegacyQuestionNobodyAnswersIsCancelledWithItsApproval [
	"Slice WS-MV9: an elicitation/create the client never answered is withdrawn from the client with its approval — notifications/cancelled naming the request, on the call's stream before the call's answer —: at the approval's expiry (approvalTimedOut, the page's list empty, the workspace's next call served), when the page answered it (the write applied), when the client cancelled the call, and when the workspace closed; never after the client's own answer."
	| a b |
	self withPage.
	a := self open: 'theirs'.
	b := self open: 'mine'.
	self removeFixtureSelector: #mcpUnanswered.
	self legacy: 'initialize' params: (Dictionary new at: 'protocolVersion' put: '2025-11-25'; at: 'capabilities' put: self asking; at: 'clientInfo' put: (Dictionary new at: 'name' put: 'legacy'; at: 'version' put: '1'; yourself); yourself) id: 9401 session: 'legacy-u'.
	self awaitResponse: 9401.
	[ | cancelOf var request number answer cancels |
	cancelOf := [ :anId | (transport notifications: 'notifications/cancelled') detect: [ :each | ((each at: 'params') at: 'requestId') = anId ] ifNone: [ nil ] ].
	"The expiry."
	self browserChange: 'mcpUnanswered ^ 1'.
	request := self legacySave: 'mcpUnanswered ^ 2' in: b base: (self baseOf: #mcpUnanswered in: b) id: 9402 session: 'legacy-u'.
	number := self board first at: 1.
	(endpoint approvalNumbered: number) expireNow.
	answer := self awaitResponse: 9402.
	self assert: 'approvalTimedOut' equals: (self tagOf: (answer at: 'result')).
	self assert: (cancelOf value: (request at: 'id')) notNil description: 'the expiry cancels its request'.
	self assert: ((((cancelOf value: (request at: 'id')) at: 'params') at: 'reason') includesSubstring: 'expired') description: 'the reason names the expiry'.
	self assert: (transport sentObjects indexOf: (cancelOf value: (request at: 'id'))) < (transport sentObjects indexOf: answer) description: 'the cancel comes before the answer'.
	self assert: self board isEmpty description: 'the page lists nothing'.
	self assert: false equals: ((self evaluate: '1' in: b) at: 'isError').
	"The page's answer while the dialog waits: the write applied, the dialog withdrawn."
	request := self legacySave: 'mcpUnanswered ^ 3' in: b base: (self baseOf: #mcpUnanswered in: b) id: 9403 session: 'legacy-u'.
	self assert: #taken equals: (self pageAnswers: (self board first at: 1) decision: #yes).
	self assert: false equals: (((self awaitResponse: 9403) at: 'result') at: 'isError').
	self assert: 3 equals: McpEndpointFixture new mcpUnanswered.
	self assert: (cancelOf value: (request at: 'id')) notNil description: 'the page answer cancels the dialog'.
	"The client's own answer: nothing to cancel."
	self browserChange: 'mcpUnanswered ^ 4'.
	request := self legacySave: 'mcpUnanswered ^ 5' in: b base: (self baseOf: #mcpUnanswered in: b) id: 9404 session: 'legacy-u'.
	endpoint receive: (Json render: (Dictionary new at: 'jsonrpc' put: '2.0'; at: 'id' put: (request at: 'id'); at: 'result' put: (self answer: 'keep'); yourself)) exchange: nil session: 'legacy-u'.
	self assert: 'declined' equals: (self tagOf: ((self awaitResponse: 9404) at: 'result')).
	self assert: nil equals: (cancelOf value: (request at: 'id')).
	"The client's cancel of the call."
	request := self legacySave: 'mcpUnanswered ^ 6' in: b base: (self baseOf: #mcpUnanswered in: b) id: 9405 session: 'legacy-u'.
	endpoint receive: (Json render: (Dictionary new at: 'jsonrpc' put: '2.0'; at: 'method' put: 'notifications/cancelled'; at: 'params' put: (Dictionary new at: 'requestId' put: 9405; yourself); yourself)) exchange: nil session: 'legacy-u'.
	self assert: (cancelOf value: (request at: 'id')) notNil description: 'the client cancel cancels the dialog'.
	self assert: nil equals: (transport responseTo: 9405).
	"The workspace's close."
	request := self legacySave: 'mcpUnanswered ^ 7' in: b base: (self baseOf: #mcpUnanswered in: b) id: 9406 session: 'legacy-u'.
	self call: 'close_workspace' arguments: (Dictionary new at: 'workspace' put: b; yourself).
	self assert: 'closed' equals: (self tagOf: ((self awaitResponse: 9406) at: 'result')).
	self assert: (cancelOf value: (request at: 'id')) notNil description: 'the close cancels the dialog'.
	cancels := transport notifications: 'notifications/cancelled'.
	self assert: 4 equals: cancels size.
	self assert: 4 equals: (cancels collect: [ :each | (each at: 'params') at: 'requestId' ]) asSet size.
	self assert: 4 equals: McpEndpointFixture new mcpUnanswered ]
		ensure: [ self removeFixtureSelector: #mcpUnanswered ]
]

{ #category : #'tests - approval' }
McpEndpointTest >> testTheSupervisorsWithdrawalOfAQuestionTimesItsApprovalOut [
	"Slice WS-K47 (its re-check, 1): manytalk mcp's supervisor withdraws a question of the legacy era that nobody answered or withdrew within its bound and answers it to me as an error response marked as its own — code -32099, data withdrawnBy supervisor —: the approval is forgotten as unanswered, its call answered approvalTimedOut with the supervisor named, nothing written, the page's list empty, no cancel of mine; never declined as by the user's dialog. Any other error response of the client's, the same code without the mark among them, is still a no: declined."
	| a b |
	self withPage.
	a := self open: 'theirs'.
	b := self open: 'mine'.
	self removeFixtureSelector: #mcpWithdrawn.
	self legacy: 'initialize' params: (Dictionary new at: 'protocolVersion' put: '2025-11-25'; at: 'capabilities' put: self asking; at: 'clientInfo' put: (Dictionary new at: 'name' put: 'legacy'; at: 'version' put: '1'; yourself); yourself) id: 9501 session: 'legacy-w'.
	self awaitResponse: 9501.
	[ | errorOf var request var answer |
	errorOf := [ :anId :someDataOrNil | | error |
		error := Dictionary new at: 'code' put: -32099; at: 'message' put: 'withdrawn'; yourself.
		someDataOrNil ifNotNil: [ :data | error at: 'data' put: data ].
		Json render: (Dictionary new at: 'jsonrpc' put: '2.0'; at: 'id' put: anId; at: 'error' put: error; yourself) ].
	"The supervisor's withdrawal: timed out."
	self browserChange: 'mcpWithdrawn ^ 1'.
	request := self legacySave: 'mcpWithdrawn ^ 2' in: b base: (self baseOf: #mcpWithdrawn in: b) id: 9502 session: 'legacy-w'.
	self deny: self board isEmpty description: 'the page lists the approval'.
	endpoint receive: (errorOf value: (request at: 'id') value: (Dictionary new at: 'withdrawnBy' put: 'supervisor'; yourself)) exchange: nil session: 'legacy-w'.
	answer := (self awaitResponse: 9502) at: 'result'.
	self assert: 'approvalTimedOut' equals: (self tagOf: answer).
	self assert: ((self text: answer) includesSubstring: 'supervisor withdrew its question') description: (self text: answer).
	self assert: 1 equals: McpEndpointFixture new mcpWithdrawn.
	self assert: self board isEmpty description: 'the page lists nothing'.
	self assert: ((transport notifications: 'notifications/cancelled') noneSatisfy: [ :each | ((each at: 'params') at: 'requestId') = (request at: 'id') ]) description: 'the supervisor withdrew the dialog: no cancel of mine'.
	"The same code without the mark: the client's own error, a no."
	request := self legacySave: 'mcpWithdrawn ^ 3' in: b base: (self baseOf: #mcpWithdrawn in: b) id: 9503 session: 'legacy-w'.
	endpoint receive: (errorOf value: (request at: 'id') value: nil) exchange: nil session: 'legacy-w'.
	answer := (self awaitResponse: 9503) at: 'result'.
	self assert: 'declined' equals: (self tagOf: answer).
	self assert: 1 equals: McpEndpointFixture new mcpWithdrawn ]
		ensure: [ self removeFixtureSelector: #mcpWithdrawn ]
]

{ #category : #'tests - approval' }
McpEndpointTest >> testARetryWhoseArgumentsComeInAnotherOrderIsTheSameCall [
	"Slice WS-MV9 (the TESSERA session's observation 5): a 2026-07-28 retry is the same call when its arguments are the same members in another order — a JSON object is unordered —; before, an approval kept its arguments as Json render: wrote them, in the table order of a Dictionary, which hangs on the order its keys were added in where two collide, as define_class's base and definition do, so that the retry of B's define_class with newVersion over A's class, its arguments sent base first, was refused approvalExpired at once and nothing was written. Slice WS-K83 (the size-sensitivity audit's F11): which members collide moves with the image's hash salt, and the salt sweep found the two orders rendering alike under most salts, the test's precondition failing; the retry's order is now chosen from the hashes the test meets."
	| a b package name |
	a := self open: 'theirs'.
	b := self open: 'mine'.
	package := self freshName: 'McpOrderPackage'.
	name := self freshName: 'McpOrdered'.
	[ | header defined inOrder firstKeys swapped rendered retryKeys message base first state retried written |
	PackageManager apply: (PackageDefinition name: package requires: #() comment: 'A scratch package of McpEndpointTest.').
	header := [ :variables | 'Class { #name : #' , name , ', #superclass : #IdentityObject, #instVars : [ ' , variables , ' ], #category : ''' , package , ''' }' ].
	defined := self call: 'define_class' arguments: (Dictionary new at: 'workspace' put: a; at: 'package' put: package asString; at: 'definition' put: (header value: ''); at: 'base' put: 'absent'; yourself).
	self assert: (defined at: 'isError') == false description: (self text: defined).
	inOrder := [ :someKeys :aBase | | members |
		members := Dictionary new at: 'workspace' put: (Json render: b); at: 'package' put: (Json render: package asString); at: 'definition' put: (Json render: (header value: '''x''')); at: 'base' put: (Json render: aBase); at: 'newVersion' put: 'true'; at: 'comment' put: (Json render: 'A scratch class of McpEndpointTest.'); yourself.
		'{' , (',' join: (someKeys collect: [ :each | (Json render: each) , ':' , (members at: each) ])) , '}' ].
	firstKeys := #('workspace' 'package' 'definition' 'base' 'newVersion' 'comment').
	swapped := #('workspace' 'package' 'base' 'definition' 'newVersion' 'comment').
	"Two orders are two texts to Json render: — what the approval compared before — only where two members collide in the table of the Dictionary Json parse: answers, and which collide moves with the hash salt (slice WS-K83): the retry sends definition and base swapped where that renders otherwise, else every member in reverse order, which renders otherwise wherever two members collide (under linear probing the first of two keys of one home slot takes it). The optional comment is a sixth member, more pairs to collide. Where none collide, no order renders otherwise, the comparison before could not refuse the retry either, and the test proves the retry alone."
	rendered := [ :someKeys | Json render: (Json parse: (inOrder value: someKeys value: 'c0.1')) ].
	retryKeys := (rendered value: swapped) = (rendered value: firstKeys)
		ifTrue: [ firstKeys reversed ]
		ifFalse: [ swapped ].
	message := [ :anId :someArguments :someExtras | '{"jsonrpc":"2.0","id":' , anId printString , ',"method":"tools/call","params":{"name":"define_class","arguments":' , someArguments , someExtras , ',"_meta":' , (Json render: self meta) , '}}' ].
	base := (self structured: (self call: 'describe_class' arguments: (Dictionary new at: 'workspace' put: b; at: 'class' put: name asString; yourself))) at: 'base'.
	capabilities := self asking.
	first := self nextId.
	endpoint receive: (message value: first value: (inOrder value: firstKeys value: base) value: '').
	state := ((self awaitResponse: first) at: 'result') at: 'requestState' ifAbsent: [ nil ].
	self assert: state notNil description: 'B''s define_class over A''s class asks the user'.
	retried := self nextId.
	endpoint receive: (message
		value: retried
		value: (inOrder value: retryKeys value: base)
		value: ',"requestState":' , (Json render: state) , ',"inputResponses":' , (Json render: (Dictionary new at: 'approval' put: (self answer: 'replace'); yourself))).
	written := (self awaitResponse: retried) at: 'result'.
	self assert: (written at: 'isError') == false description: (self text: written).
	self assert: #('x') asArray equals: ((Smalltalk at: name) instanceVariableNames asArray collect: [ :each | each asString ]) ]
		ensure: [
			(Smalltalk includesKey: name) ifTrue: [ PackageManager apply: (ClassRemoval className: name) ifRefused: [ :refusal | nil ] ].
			PackageManager apply: (PackageRemoval name: package) ifRefused: [ :refusal | nil ] ]
]

{ #category : #'tests - approval' }
McpEndpointTest >> testTheApprovalTaskHoldsTheWorkspaceUntilTheUserAnswers [
	"K.4 item 6's fallback (--approval task, a request with the tasks extension): the save is answered as a task in input_required, the dialog among tasks/get's inputRequests; meanwhile the workspace's evaluate is refused awaitingApproval, its text naming no task id, and another client's tasks/get finds no such task (the review of slice WS-MV3, n1), and since slice WS-MV3b the task's id is 128 bits of entropy; tasks/update with replace applies it and the task completes with the save's result; a second one cancelled by tasks/cancel writes nothing and frees the workspace; tasks/get without the extension is -32021, of an unknown task -32602."
	| a b |
	a := self open: 'theirs'.
	b := self open: 'mine'.
	endpoint approvalMode: #task.
	self removeFixtureSelector: #mcpTasked.
	[ | var base var task var id held detail done cancelled |
	self browserChange: 'mcpTasked ^ 1'.
	base := self baseOf: #mcpTasked in: b.
	capabilities := self askingWithTasks.
	task := self taskOf: 'save_method' arguments: (self saveArguments: 'mcpTasked ^ 2' in: b base: base).
	self assert: 'input_required' equals: (task at: 'status').
	"Slice WS-MV3b (the review of WS-MV3, n1): the id is an unguessable handle, 128 bits of operating-system entropy (SEP-2663: a task id may be a bearer token)."
	self assert: 33 equals: (task at: 'taskId') size.
	held := self evaluate: '1' in: b.
	self assert: 'awaitingApproval' equals: (self tagOf: held).
	self deny: ((self text: held) includesSubstring: (task at: 'taskId')).
	clientName := 'another client'.
	self assert: -32602 equals: (((self respond: 'tasks/get' params: (Dictionary new at: 'taskId' put: (task at: 'taskId'); yourself)) at: 'error') at: 'code').
	clientName := nil.
	detail := self taskDetail: (task at: 'taskId').
	self assert: 'elicitation/create' equals: (((detail at: 'inputRequests') at: 'approval') at: 'method').
	self assert: 'complete' equals: (detail at: 'resultType').
	id := self nextId.
	self request: 'tasks/update' params: (Dictionary new at: 'taskId' put: (task at: 'taskId'); at: 'inputResponses' put: (Dictionary new at: 'approval' put: (self answer: 'replace'); yourself); yourself) id: id.
	self assert: 'complete' equals: (((self awaitResponse: id) at: 'result') at: 'resultType').
	self serveUntil: [ ((self taskDetail: (task at: 'taskId')) at: 'status') = 'completed' ].
	done := self taskDetail: (task at: 'taskId').
	self assert: false equals: ((done at: 'result') at: 'isError').
	self assert: 2 equals: McpEndpointFixture new mcpTasked.
	self assert: false equals: ((self evaluate: '1' in: b) at: 'isError').
	self browserChange: 'mcpTasked ^ 3'.
	base := self baseOf: #mcpTasked in: b.
	task := self taskOf: 'save_method' arguments: (self saveArguments: 'mcpTasked ^ 4' in: b base: base).
	id := self nextId.
	self request: 'tasks/cancel' params: (Dictionary new at: 'taskId' put: (task at: 'taskId'); yourself) id: id.
	self awaitResponse: id.
	cancelled := self taskDetail: (task at: 'taskId').
	self assert: 'cancelled' equals: (cancelled at: 'status').
	self assert: 3 equals: McpEndpointFixture new mcpTasked.
	self assert: false equals: ((self evaluate: '1' in: b) at: 'isError').
	capabilities := self asking.
	self assert: -32021 equals: (((self respond: 'tasks/get' params: (Dictionary new at: 'taskId' put: (task at: 'taskId'); yourself)) at: 'error') at: 'code').
	capabilities := self askingWithTasks.
	self assert: -32602 equals: (((self respond: 'tasks/get' params: (Dictionary new at: 'taskId' put: 'tnosuchtask'; yourself)) at: 'error') at: 'code') ]
		ensure: [
			capabilities := nil.
			self removeFixtureSelector: #mcpTasked ]
]

{ #category : #'tests - watch' }
McpEndpointTest >> testTheWatchTaskCompletesWithTheNoticesItDoesNotDeliver [
	"K.4 item 5 (D140, K1 (b)): with the watch on and the tasks extension, watch_changes is answered as a task, working while nothing changed; another writer's change of what the workspace read completes it with the notice named — delivered false —, and the workspace's next reply still heads the notice; a second watch task is cancelled by tasks/cancel; without the extension, or with the watch off, it answers at once."
	| a b |
	a := self open: 'changer'.
	b := self open: 'watcher'.
	self removeFixtureSelector: #mcpWoken.
	[ | task working done heads second off |
	self browserChange: 'mcpWoken ^ 1'.
	self sourceOf: #mcpWoken in: b.
	capabilities := self askingWithTasks.
	off := self call: 'watch_changes' arguments: (Dictionary new at: 'workspace' put: b; yourself).
	self assert: false equals: ((self structured: off) at: 'watching').
	endpoint watch: true.
	task := self taskOf: 'watch_changes' arguments: (Dictionary new at: 'workspace' put: b; yourself).
	self assert: 'working' equals: (task at: 'status').
	self assert: 2000 equals: (task at: 'pollIntervalMs').
	working := self taskDetail: (task at: 'taskId').
	self assert: 'working' equals: (working at: 'status').
	self browserChange: 'mcpWoken ^ 2'.
	self serveUntil: [ ((self taskDetail: (task at: 'taskId')) at: 'status') = 'completed' ].
	done := (self taskDetail: (task at: 'taskId')) at: 'result'.
	self assert: false equals: ((done at: 'structuredContent') at: 'delivered').
	self assert: (((done at: 'structuredContent') at: 'notices') anySatisfy: [ :each | (each at: 'selector') = 'mcpWoken' ]).
	self assert: (((done at: 'content') first at: 'text') includesSubstring: 'ask what to do').
	heads := self call: 'list_packages' arguments: (Dictionary new at: 'workspace' put: b; yourself).
	self assert: (((self structured: heads) at: 'notices') anySatisfy: [ :each | (each at: 'selector') = 'mcpWoken' ]).
	second := self taskOf: 'watch_changes' arguments: (Dictionary new at: 'workspace' put: b; yourself).
	self request: 'tasks/cancel' params: (Dictionary new at: 'taskId' put: (second at: 'taskId'); yourself) id: self nextId.
	self assert: 'cancelled' equals: ((self taskDetail: (second at: 'taskId')) at: 'status').
	capabilities := self asking.
	self assert: false equals: ((self structured: (self call: 'watch_changes' arguments: (Dictionary new at: 'workspace' put: b; yourself))) at: 'watching') ]
		ensure: [
			capabilities := nil.
			endpoint watch: false.
			self removeFixtureSelector: #mcpWoken ]
]

{ #category : #'tests - notices' }
McpEndpointTest >> testTheNoticesToolCountsAClientsWorkspacesForTheHook [
	"K.4 item 7: notices { client } answers, for the workspaces the client opened, the counts of notices not yet delivered and the workspaces' numbers as the UserPromptSubmit hook's JSON output, no free text; {} for another client and once the notices were delivered; it delivers nothing itself."
	| a b number |
	a := self open: 'changer'.
	b := (self structured: (self call: 'open_workspace' arguments: (Dictionary new at: 'name' put: 'hooked'; at: 'client' put: '5e1d3c7f-0123-4f7e-b2a0-8d6e3a529c41'; yourself))) at: 'workspace'.
	number := ((self structured: (self call: 'image_info' arguments: Dictionary new)) at: 'workspaces') detect: [ :each | (each at: 'workspace') = b ].
	self removeFixtureSelector: #mcpHooked.
	[ | counted other again output |
	self browserChange: 'mcpHooked ^ 1'.
	self sourceOf: #mcpHooked in: b.
	self browserChange: 'mcpHooked ^ 2'.
	counted := self call: 'notices' arguments: (Dictionary new at: 'client' put: '5e1d3c7f-0123-4f7e-b2a0-8d6e3a529c41'; yourself).
	output := Json parse: (self text: counted).
	self assert: 'UserPromptSubmit' equals: ((output at: 'hookSpecificOutput') at: 'hookEventName').
	self assert: (((output at: 'hookSpecificOutput') at: 'additionalContext') includesSubstring: 'workspace ', (number at: 'session') printString).
	self assert: (((output at: 'hookSpecificOutput') at: 'additionalContext') includesSubstring: '1 change').
	other := self call: 'notices' arguments: (Dictionary new at: 'client' put: 'another'; yourself).
	self assert: '{}' equals: (self text: other).
	again := self call: 'notices' arguments: (Dictionary new at: 'client' put: '5e1d3c7f-0123-4f7e-b2a0-8d6e3a529c41'; yourself).
	self assert: (self text: again) ~= '{}'.
	self call: 'list_packages' arguments: (Dictionary new at: 'workspace' put: b; yourself).
	self assert: '{}' equals: (self text: (self call: 'notices' arguments: (Dictionary new at: 'client' put: '5e1d3c7f-0123-4f7e-b2a0-8d6e3a529c41'; yourself))) ]
		ensure: [ self removeFixtureSelector: #mcpHooked ]
]

{ #category : #'tests - notices' }
McpEndpointTest >> testImageInfoSaysWhoseTheWriteGrantIsUnderTheReadOnlyProfile [
	"WS-CC2's review, n1: under the read-only profile image_info names the write grant the browser tabs' alone; under every tool this endpoint's too; and it says whether the watch is on and how an approval is asked."
	| var info |
	endpoint stop.
	endpoint := (McpEndpoint on: transport) sourcesWriter: (SourcesWriterBeside on: '/granted' files: RecordingFiles new); profile: #read; start; yourself.
	info := self structured: (self call: 'image_info' arguments: Dictionary new).
	self assert: ((info at: 'writeGrantHolder') includesSubstring: 'browser tabs alone').
	self assert: false equals: (info at: 'watch').
	self assert: 'call' equals: (info at: 'approval').
	endpoint profile: #all.
	info := self structured: (self call: 'image_info' arguments: Dictionary new).
	self assert: ((info at: 'writeGrantHolder') includesSubstring: 'this endpoint')
]

{ #category : #'tests - approval' }
McpEndpointTest >> testTheDialogShowsTheChangedLinesWithContext [
	"The dialog's difference (McpApproval diffFrom:to:): the changed lines, - theirs and + yours, one line of context each side, an elision mark between, cut to 40 lines with the rest counted; equal texts say so."
	| diff long |
	diff := McpApproval diffFrom: 'a
b
c
d
e
f' to: 'a
b
C
d
e
f'.
	self assert: #('  …' '  b' '- c' '+ C' '  d' '  …') asArray equals: diff asArray.
	self assert: #('  (the two versions are the same text)') asArray equals: (McpApproval diffFrom: 'x' to: 'x') asArray.
	long := McpApproval diffFrom: ((1 to: 100) inject: '' into: [ :all :each | all, each printString, '
' ]) to: ''.
	self assert: 40 equals: long size.
	self assert: (long last includesSubstring: 'more lines')
]

{ #category : #support }
McpEndpointTest >> answer: aDecision [
	"An ElicitResult accepting with aDecision."
	^ Dictionary new
		at: 'action' put: 'accept';
		at: 'content' put: (Dictionary new at: 'decision' put: aDecision; yourself);
		yourself
]

{ #category : #support }
McpEndpointTest >> retry: someArguments state: aState decision: aDecision [
	"The retry of a save_method asked for the user's approval (2026-07-28's multi round-trip request): its arguments again, the requestState and the dialog's answer in params; its result."
	| id |
	id := self nextId.
	self request: 'tools/call' params: (Dictionary new
		at: 'name' put: 'save_method';
		at: 'arguments' put: someArguments;
		at: 'requestState' put: aState;
		at: 'inputResponses' put: (Dictionary new at: 'approval' put: (self answer: aDecision); yourself);
		yourself) id: id.
	^ (self awaitResponse: id) at: 'result'
]

{ #category : #support }
McpEndpointTest >> askedStateOf: someArguments [
	"A save_method that asks the user: its requestState."
	| id result |
	id := self nextId.
	self callAsync: 'save_method' arguments: someArguments id: id.
	result := (self awaitResponse: id) at: 'result'.
	self assert: 'input_required' equals: (result at: 'resultType').
	^ result at: 'requestState'
]

{ #category : #support }
McpEndpointTest >> legacySave: aSource in: aHandle base: aBase id: anId session: aKey [
	"A legacy tools/call of save_method in the session aKey that asks the user: the elicitation/create request the endpoint sends, once it is sent."
	| before |
	before := (transport notifications: 'elicitation/create') size.
	self legacy: 'tools/call' params: (Dictionary new at: 'name' put: 'save_method'; at: 'arguments' put: (self saveArguments: aSource in: aHandle base: aBase); yourself) id: anId session: aKey.
	self serveUntil: [ (transport notifications: 'elicitation/create') size > before ].
	^ (transport notifications: 'elicitation/create') last
]

{ #category : #support }
McpEndpointTest >> taskOf: aTool arguments: someArguments [
	"A tools/call answered with a task: the CreateTaskResult."
	| id result |
	id := self nextId.
	self callAsync: aTool arguments: someArguments id: id.
	result := (self awaitResponse: id) at: 'result'.
	self assert: 'task' equals: (result at: 'resultType').
	^ result
]

{ #category : #support }
McpEndpointTest >> taskDetail: aTaskId [
	"tasks/get's result for aTaskId."
	^ (self respond: 'tasks/get' params: (Dictionary new at: 'taskId' put: aTaskId; yourself)) at: 'result'
]

{ #category : #'tests - approval' }
McpEndpointTest >> testAnEvaluationDoesNotReplaceAnotherWritersVersion [
	"The review of slice WS-MV3, M1 (its probe): B's evaluation that installs its version over a method another writer changed last is refused inside the evaluation — CodeChangeConflict naming the method and its writer —, nothing installed, and so is one that removes it; B's save_method on that base then asks the user; a method B's own save made last, B's evaluation may change; the endpoint's own writes (mcp) are no other writer's."
	| a b |
	a := self open: 'theirs'.
	b := self open: 'mine'.
	self removeFixtureSelector: #mcpLaundered.
	[ | base refused removed asked own |
	self browserChange: 'mcpLaundered ^ 1'.
	base := self baseOf: #mcpLaundered in: b.
	refused := self change: 'mcpLaundered ^ 2' by: b.
	self assert: true equals: (refused at: 'isError').
	self assert: ((self text: refused) includesSubstring: 'CodeChangeConflict').
	self assert: ((self text: refused) includesSubstring: 'McpEndpointFixture >> mcpLaundered was changed last by browser session 99').
	self assert: 1 equals: McpEndpointFixture new mcpLaundered.
	removed := self evaluate: 'McpEndpointFixture removeSelector: #mcpLaundered. 0' in: b.
	self assert: ((self text: removed) includesSubstring: 'CodeChangeConflict').
	self assert: 1 equals: McpEndpointFixture new mcpLaundered.
	capabilities := self asking.
	asked := self call: 'save_method' arguments: (self saveArguments: 'mcpLaundered ^ 2' in: b base: base).
	self assert: 'input_required' equals: (asked at: 'resultType').
	self assert: 1 equals: McpEndpointFixture new mcpLaundered.
	own := self retry: (self saveArguments: 'mcpLaundered ^ 2' in: b base: base) state: (asked at: 'requestState') decision: 'replace'.
	self assert: false equals: (own at: 'isError').
	self assert: 2 equals: McpEndpointFixture new mcpLaundered.
	self assert: false equals: ((self change: 'mcpLaundered ^ 3' by: b) at: 'isError').
	self assert: 3 equals: McpEndpointFixture new mcpLaundered.
	self deny: ((self text: (self change: 'mcpLaundered ^ 3' by: b)) includesSubstring: 'CodeChangeConflict') ]
		ensure: [
			capabilities := nil.
			self removeFixtureSelector: #mcpLaundered ]
]

{ #category : #'tests - approval' }
McpEndpointTest >> testAnApprovedTaskWriteWaitsForTheNoticesAsACallDoes [
	"The review of slice WS-MV3, m1 (its probe): B read two methods; its save of one waits as an approval task; another writer changes the other meanwhile; tasks/update with replace resumes the save through J.7's files check and the gate, which holds it — the task completes dependenciesChanged, nothing written —; B's next reply heads the notice, and B's save asked again goes through."
	| a b |
	a := self open: 'theirs'.
	b := self open: 'mine'.
	endpoint approvalMode: #task.
	self removeFixtureSelector: #mcpTaskGated.
	self removeFixtureSelector: #mcpTaskOther.
	[ | base task id done read |
	self browserChange: 'mcpTaskGated ^ 1'.
	self browserChange: 'mcpTaskOther ^ 1'.
	base := self baseOf: #mcpTaskGated in: b.
	self sourceOf: #mcpTaskOther in: b.
	capabilities := self askingWithTasks.
	task := self taskOf: 'save_method' arguments: (self saveArguments: 'mcpTaskGated ^ 2' in: b base: base).
	self browserChange: 'mcpTaskOther ^ 2'.
	id := self nextId.
	self request: 'tasks/update' params: (Dictionary new at: 'taskId' put: (task at: 'taskId'); at: 'inputResponses' put: (Dictionary new at: 'approval' put: (self answer: 'replace'); yourself); yourself) id: id.
	self awaitResponse: id.
	self serveUntil: [ ((self taskDetail: (task at: 'taskId')) at: 'status') = 'completed' ].
	done := self taskDetail: (task at: 'taskId').
	self assert: 'dependenciesChanged' equals: (self tagOf: (done at: 'result')).
	self assert: 1 equals: McpEndpointFixture new mcpTaskGated.
	read := self call: 'method_source' arguments: (Dictionary new at: 'workspace' put: b; at: 'class' put: 'McpEndpointFixture'; at: 'side' put: 'instance'; at: 'selector' put: 'mcpTaskOther'; yourself).
	self assert: 1 equals: ((self structured: read) at: 'notices') size.
	self assert: false equals: ((self evaluate: '1' in: b) at: 'isError') ]
		ensure: [
			capabilities := nil.
			self removeFixtureSelector: #mcpTaskGated.
			self removeFixtureSelector: #mcpTaskOther ]
]

{ #category : #'tests - approval' }
McpEndpointTest >> testACancelledLegacyCallsApprovalWritesNothing [
	"The review of slice WS-MV3, m1 (its probe): a legacy save waits for the user's answer; the client cancels the call (notifications/cancelled); the call's approval goes with it — the user's later replace writes nothing and no response is sent."
	| a b |
	a := self open: 'theirs'.
	b := self open: 'mine'.
	self removeFixtureSelector: #mcpCancelledAsk.
	self legacy: 'initialize' params: (Dictionary new at: 'protocolVersion' put: '2025-11-25'; at: 'capabilities' put: self asking; at: 'clientInfo' put: (Dictionary new at: 'name' put: 'legacy'; at: 'version' put: '1'; yourself); yourself) id: 9301 session: 'legacy-c'.
	self awaitResponse: 9301.
	[ | base request |
	self browserChange: 'mcpCancelledAsk ^ 1'.
	base := self baseOf: #mcpCancelledAsk in: b.
	request := self legacySave: 'mcpCancelledAsk ^ 2' in: b base: base id: 9302 session: 'legacy-c'.
	endpoint receive: (Json render: (Dictionary new at: 'jsonrpc' put: '2.0'; at: 'method' put: 'notifications/cancelled'; at: 'params' put: (Dictionary new at: 'requestId' put: 9302; yourself); yourself)) exchange: nil session: 'legacy-c'.
	endpoint receive: (Json render: (Dictionary new at: 'jsonrpc' put: '2.0'; at: 'id' put: (request at: 'id'); at: 'result' put: (self answer: 'replace'); yourself)) exchange: nil session: 'legacy-c'.
	self assert: false equals: ((self evaluate: '1' in: b) at: 'isError').
	self assert: 1 equals: McpEndpointFixture new mcpCancelledAsk.
	self assert: nil equals: (transport responseTo: 9302) ]
		ensure: [ self removeFixtureSelector: #mcpCancelledAsk ]
]

{ #category : #'tests - notices' }
McpEndpointTest >> testManyNoticesComeInBatchesThatFitTheClientsLimits [
	"The review of slice WS-MV3, M2: forty changes of what B read, each notice carrying a long source, do not fit one refusal — Claude Code keeps an error text over about 11 000 characters only in part —: each dependenciesChanged reply's text stays within the error limit, delivers only the notices it shows and says how many wait; the gate holds until the last batch is delivered, and only then does B's evaluate run."
	| a b |
	a := self open: 'theirs'.
	b := self open: 'mine'.
	[ | builder padding var shown var replies |
	builder := StringBuilder new.
	400 timesRepeat: [ builder nextPut: $x ].
	padding := builder contents.
	1 to: 40 do: [ :index | | selector |
		selector := 'mcpMany', index printString.
		self removeFixtureSelector: selector asSymbol.
		self browserChange: selector, ' ^ 0'.
		self sourceOf: selector asSymbol in: b ].
	1 to: 40 do: [ :index | self browserChange: 'mcpMany', index printString, ' ^ ''', padding, '''' ].
	shown := 0.
	replies := 0.
	[ | reply |
	reply := self evaluate: '1' in: b.
	replies := replies + 1.
	(reply at: 'isError') ifTrue: [ | structured |
		structured := self structured: reply.
		self assert: 'dependenciesChanged' equals: (self tagOf: reply).
		self assert: (self text: reply) size <= McpEndpoint errorTextLimit.
		shown := shown + (structured at: 'notices') size.
		shown < 40 ifTrue: [ self assert: 40 - shown equals: (structured at: 'noticesWaiting') ] ].
	(reply at: 'isError') and: [ replies < 40 ] ] whileTrue: [ nil ].
	self assert: replies < 40.
	self assert: 40 equals: shown.
	self assert: replies > 2 ]
		ensure: [ 1 to: 40 do: [ :index | self removeFixtureSelector: ('mcpMany', index printString) asSymbol ] ]
]

{ #category : #'tests - approval' }
McpEndpointTest >> testTheDialogShowsEveryTargetAndTheTaskPathNeedsElicitation [
	"The review of slice WS-MV3, m3 and m4: a remove_protocol over two methods another writer changed last shows both differences in one dialog; under --approval task a client that declares the tasks extension and no elicitation is refused approvalUnavailable, no task made, nothing written."
	| a b |
	a := self open: 'theirs'.
	b := self open: 'mine'.
	self removeFixtureSelector: #mcpBothOne.
	self removeFixtureSelector: #mcpBothTwo.
	[ | bases asked message refused |
	ChangeJournal writer: 'browser session 99' during: [
		McpEndpointFixture addSelector: #mcpBothOne withMethod: (Compiler compile: 'mcpBothOne ^ 11' in: McpEndpointFixture classified: #'mcp both').
		McpEndpointFixture addSelector: #mcpBothTwo withMethod: (Compiler compile: 'mcpBothTwo ^ 22' in: McpEndpointFixture classified: #'mcp both') ].
	SystemChangeNotifier flush.
	bases := Dictionary new
		at: 'mcpBothOne' put: (self baseOf: #mcpBothOne in: b);
		at: 'mcpBothTwo' put: (self baseOf: #mcpBothTwo in: b);
		yourself.
	capabilities := self asking.
	asked := self call: 'remove_protocol' arguments: (Dictionary new at: 'workspace' put: b; at: 'class' put: 'McpEndpointFixture'; at: 'side' put: 'instance'; at: 'protocol' put: 'mcp both'; at: 'bases' put: bases; yourself).
	self assert: 'input_required' equals: (asked at: 'resultType').
	message := (((asked at: 'inputRequests') at: 'approval') at: 'params') at: 'message'.
	self assert: (message includesSubstring: '- mcpBothOne ^ 11').
	self assert: (message includesSubstring: '- mcpBothTwo ^ 22').
	endpoint approvalMode: #task.
	capabilities := Dictionary new at: 'extensions' put: (Dictionary new at: 'io.modelcontextprotocol/tasks' put: Dictionary new; yourself); yourself.
	refused := self call: 'save_method' arguments: (self saveArguments: 'mcpBothOne ^ 3' in: b base: (bases at: 'mcpBothOne')).
	self assert: 'approvalUnavailable' equals: (self tagOf: refused).
	self assert: 11 equals: McpEndpointFixture new mcpBothOne ]
		ensure: [
			capabilities := nil.
			self removeFixtureSelector: #mcpBothOne.
			self removeFixtureSelector: #mcpBothTwo ]
]

{ #category : #'tests - approval' }
McpEndpointTest >> testReCreatingWhatAnotherWriterRemovedAsks [
	"The review of slice WS-MV3, m5: B saves a method another writer removed after B read it — the gate first delivers the removal's notice; then re-creating it asks the user, the dialog naming the removal; nothing is written until the answer."
	| a b |
	a := self open: 'theirs'.
	b := self open: 'mine'.
	self removeFixtureSelector: #mcpRemovedTheirs.
	[ | held asked |
	self browserChange: 'mcpRemovedTheirs ^ 1'.
	self sourceOf: #mcpRemovedTheirs in: b.
	self browserRemove: #mcpRemovedTheirs.
	capabilities := self asking.
	held := self call: 'save_method' arguments: (self saveArguments: 'mcpRemovedTheirs ^ 2' in: b base: 'absent').
	self assert: 'dependenciesChanged' equals: (self tagOf: held).
	asked := self call: 'save_method' arguments: (self saveArguments: 'mcpRemovedTheirs ^ 2' in: b base: 'absent').
	self assert: 'input_required' equals: (asked at: 'resultType').
	self assert: ((((((asked at: 'inputRequests') at: 'approval') at: 'params') at: 'message')) includesSubstring: 'removed by').
	self deny: (McpEndpointFixture includesSelector: #mcpRemovedTheirs) ]
		ensure: [
			capabilities := nil.
			self removeFixtureSelector: #mcpRemovedTheirs ]
]

{ #category : #'tests - bases' }
McpEndpointTest >> testAWritesBaseIsComparedInTheManagersTurn [
	"WS-MV2's review, m5, carried over to the MCP writes: what a write expects of its target — PackageManager stateTextOf:, read before its base is checked — goes with its request, and the manager's turn refuses it as stale when the target changed in between; an expectation under another key, or none, lets it pass."
	self removeFixtureSelector: #mcpTurn.
	[ | key expected refused passed |
	self browserChange: 'mcpTurn ^ 1'.
	key := 'method McpEndpointFixture instance mcpTurn'.
	expected := PackageManager stateTextOf: key.
	self assert: (expected beginsWith: 'source:').
	self browserChange: 'mcpTurn ^ 2'.
	refused := PackageManager apply: (MethodSave className: #McpEndpointFixture side: #instance source: 'mcpTurn ^ 3' category: nil epoch: nil) origin: nil writer: 'mcp' filesFollow: false expecting: { { key. expected } asReadOnlyCopy } asReadOnlyCopy ifRefused: [ :each | each ].
	self assert: refused isRefusal.
	self assert: #stale equals: refused tag.
	self assert: (refused text includesSubstring: 'changed after its base was checked').
	self assert: 2 equals: McpEndpointFixture new mcpTurn.
	passed := PackageManager apply: (MethodSave className: #McpEndpointFixture side: #instance source: 'mcpTurn ^ 3' category: nil epoch: nil) origin: nil writer: 'mcp' filesFollow: false expecting: { { 'method McpEndpointFixture instance mcpOther'. 'absent' } asReadOnlyCopy } asReadOnlyCopy ifRefused: [ :each | each ].
	self deny: passed isRefusal.
	self assert: 3 equals: McpEndpointFixture new mcpTurn.
	self assert: 'absent' equals: (PackageManager stateTextOf: 'method McpEndpointFixture instance mcpNoSuchMethod') ]
		ensure: [ self removeFixtureSelector: #mcpTurn ]
]

{ #category : #'tests - approval' }
McpEndpointTest >> testAnEvaluationCannotPoseAsAnotherWriter [
	"The re-review of slice WS-MV3 (its probe): B's evaluation that names another writer — ChangeJournal writer: 'tools' during: […], the binding reached through reflection, or another origin — is refused before its block runs (ChangeJournalBinding: CodeChangeConflict), nothing installed over A's method; B's save on its base then asks the user."
	| a b |
	a := self open: 'theirs'.
	b := self open: 'mine'.
	self removeFixtureSelector: #mcpMasked.
	[ | install posed reflected origin asked |
	self browserChange: 'mcpMasked ^ 1'.
	self baseOf: #mcpMasked in: b.
	install := '[ McpEndpointFixture addSelector: #mcpMasked withMethod: (Compiler compile: ''mcpMasked ^ 2'' in: McpEndpointFixture classified: nil) ]'.
	posed := self evaluate: 'ChangeJournal writer: ''tools'' during: ', install, '. 0' in: b.
	self assert: true equals: (posed at: 'isError').
	self assert: ((self text: posed) includesSubstring: 'cannot name another writer').
	reflected := self evaluate: '(ChangeJournal classVarNamed: ''Writer'') value: ''browser session 99'' during: ', install, '. 0' in: b.
	self assert: ((self text: reflected) includesSubstring: 'cannot name another writer').
	origin := self evaluate: 'ChangeJournal origin: nil during: ', install, '. 0' in: b.
	self assert: ((self text: origin) includesSubstring: 'cannot name another writer').
	self assert: 1 equals: McpEndpointFixture new mcpMasked.
	capabilities := self asking.
	asked := self call: 'save_method' arguments: (self saveArguments: 'mcpMasked ^ 3' in: b base: (self baseOf: #mcpMasked in: b)).
	self assert: 'input_required' equals: (asked at: 'resultType').
	self assert: 1 equals: McpEndpointFixture new mcpMasked ]
		ensure: [
			capabilities := nil.
			self removeFixtureSelector: #mcpMasked ]
]

{ #category : #support }
McpEndpointTest >> literal: aString [
	"aString as a Smalltalk string literal, its quotes doubled, for a source an evaluation runs."
	| out |
	out := StringBuilder new.
	out nextPut: $'.
	aString do: [ :each | out nextPut: each. each = $' ifTrue: [ out nextPut: each ] ].
	out nextPut: $'.
	^ out contents
]

{ #category : #support }
McpEndpointTest >> count: aPart in: aString [
	"How many times aPart occurs in aString, the occurrences not overlapping."
	| var count var rest var found |
	count := 0.
	rest := aString.
	[ found := rest indexOfSubstring: aPart. found > 0 ] whileTrue: [
		count := count + 1.
		rest := rest copyFrom: found + aPart size to: rest size ].
	^ count
]

{ #category : #support }
McpEndpointTest >> freshName: aPrefix [
	"A class or global name no other test or seed uses."
	^ (aPrefix, (Array new: 1) identityHash printString, 'x') asSymbol
]

{ #category : #support }
McpEndpointTest >> removeGlobal: aSymbol [
	"Unbind a name a test bound, by the direct path, if it is bound."
	(Smalltalk includesKey: aSymbol) ifTrue: [ Smalltalk removeKey: aSymbol ]
]

{ #category : #'tests - writers' }
McpEndpointTest >> testAnEvaluationsPrivateBindCannotPoseAsAnotherWriter [
	"Slice WS-MV3b (WS-MV3's follow-up 1; ADR-035 K.4 item 6): B's evaluation that rebinds the change journal's writer through the binding's private primitive method — privateBind: another writer, or privateUnbind, which would leave it none — is refused with CodeChangeConflict as value:during: is (ChangeJournalBinding), nothing installed over A's method; the evaluation's own binding stays and comes back as its binding does."
	| a b |
	a := self open: 'theirs'.
	b := self open: 'mine'.
	self removeFixtureSelector: #mcpPrivatelyBound.
	[ | install bound unbound writer |
	self browserChange: 'mcpPrivatelyBound ^ 1'.
	install := 'McpEndpointFixture addSelector: #mcpPrivatelyBound withMethod: (Compiler compile: ''mcpPrivatelyBound ^ 2'' in: McpEndpointFixture classified: nil)'.
	bound := self evaluate: '(ChangeJournal classVarNamed: ''Writer'') privateBind: ''tools''. ', install, '. 0' in: b.
	self assert: true equals: (bound at: 'isError').
	self assert: ((self text: bound) includesSubstring: 'cannot name another writer').
	unbound := self evaluate: '(ChangeJournal classVarNamed: ''Writer'') privateUnbind. ', install, '. 0' in: b.
	self assert: true equals: (unbound at: 'isError').
	self assert: ((self text: unbound) includesSubstring: 'cannot name another writer').
	self assert: 1 equals: McpEndpointFixture new mcpPrivatelyBound.
	writer := self evaluate: 'ChangeJournal writer' in: b.
	self assert: ((self text: writer) includesSubstring: 'evaluation in workspace ', b) ]
		ensure: [ self removeFixtureSelector: #mcpPrivatelyBound ]
]

{ #category : #'tests - writers' }
McpEndpointTest >> testAnActorOrAProcessAnEvaluationStartsCarriesItsWriter [
	"Slice WS-MV3b (WS-MV3's follow-up 1; ADR-035 K.4 item 6): an actor B's evaluation spawns carries the evaluation's writer — and its workspace — into every turn, its init turn and the later ones, so that its install over A's method is refused as the evaluation's own would be (CodeChangeConflict naming the method and its writer), nothing installed; a future the evaluation starts inherits them as a child process does."
	| a b |
	a := self open: 'theirs'.
	b := self open: 'mine'.
	self removeFixtureSelector: #mcpActed.
	[ | spawned forked inTurn claimed direct |
	self browserChange: 'mcpActed ^ 1'.
	spawned := self evaluate: '| actor | actor := (Actor spawn: McpActorFixture) reference. { (actor request: #initWriter) value. (actor request: #writer) value. (actor request: #install: with: ''mcpActed ^ 2'') value }' in: b.
	self assert: false equals: (spawned at: 'isError').
	self assert: 2 equals: (self count: 'evaluation in workspace ', b in: (self text: spawned)).
	self assert: ((self text: spawned) includesSubstring: 'McpEndpointFixture >> mcpActed was changed last by browser session 99').
	self assert: 1 equals: McpEndpointFixture new mcpActed.
	forked := self evaluate: '[ [ McpEndpointFixture addSelector: #mcpActed withMethod: (Compiler compile: ''mcpActed ^ 3'' in: McpEndpointFixture classified: nil). nil ] on: CodeChangeConflict do: [ :error | error return: error messageText asString ] ] future value' in: b.
	self assert: ((self text: forked) includesSubstring: 'McpEndpointFixture >> mcpActed was changed last by browser session 99').
	self assert: 1 equals: McpEndpointFixture new mcpActed.
	"The review of slice WS-MV3b, m3: a future a turn of that actor starts inherits the writer; m2: the actor's environment is declared once, by its init turn — a later turn's declaration naming the tools is refused, and the writer stays."
	inTurn := self evaluate: '| actor | actor := (Actor spawn: McpActorFixture) reference. { (actor request: #futureWriter) value. (actor request: #futureInstall: with: ''mcpActed ^ 4'') value. (actor request: #redeclare) value. (actor request: #writer) value }' in: b.
	self assert: false equals: (inTurn at: 'isError').
	self assert: 2 equals: (self count: 'evaluation in workspace ', b in: (self text: inTurn)).
	self assert: ((self text: inTurn) includesSubstring: 'McpEndpointFixture >> mcpActed was changed last by browser session 99').
	self assert: ((self text: inTurn) includesSubstring: '#refused').
	self assert: 1 equals: McpEndpointFixture new mcpActed.
	"The second review of slice WS-MV3b: an init turn declares only bindings its spawner had, with its values — an actor started through privateSpawn:spec: cannot name the tools as its writer, nor can a carrier given another writer than the evaluation's."
	claimed := self evaluate: '| actor | actor := (Actor privateSpawn: McpActorFixture spec: ((ActorSpec named: nil) withArguments: #claimTools)) reference. { (actor request: #initWriter) value. [ ((Actor privateSpawn: ChangeJournalCarrier spec: ((ActorSpec named: nil) withArguments: { McpActorFixture. nil. ''tools''. nil } asReadOnlyCopy)) reference request: #writer) value ] on: Error do: [ :error | error return: #carrierRefused ] }' in: b.
	self assert: false equals: (claimed at: 'isError').
	self assert: ((self text: claimed) includesSubstring: '#refused').
	self assert: ((self text: claimed) includesSubstring: '#carrierRefused').
	self deny: ((self text: claimed) includesSubstring: 'tools').
	"Slice WS-MV6 (WS-MV3b's residue): an actor started through privateSpawn:spec: — which the
	primitive refuses to anything but Actor's own methods — spawns through spawn:with: and its
	carrier, so that it carries the evaluation's writer, and its install over A's method is
	refused."
	direct := self evaluate: '| actor | actor := (Actor privateSpawn: McpActorFixture spec: (ActorSpec named: nil)) reference. { (actor request: #writer) value. (actor request: #install: with: ''mcpActed ^ 5'') value }' in: b.
	self assert: false equals: (direct at: 'isError').
	self assert: 1 equals: (self count: 'evaluation in workspace ', b in: (self text: direct)).
	self assert: ((self text: direct) includesSubstring: 'McpEndpointFixture >> mcpActed was changed last by browser session 99').
	self assert: 1 equals: McpEndpointFixture new mcpActed ]
		ensure: [ self removeFixtureSelector: #mcpActed ]
]

{ #category : #'support - plain data' }
McpEndpointTest >> programClass: aPrefix superclass: aSuperclassName failing: somePatterns [
	"A value class of the test's own, as a program would define it (slice WS-MV6), whose methods of somePatterns fail wherever they run — so that a request one of them ran in fails, and a boundary that runs none of them answers."
	| class |
	class := Behavior primDefine: { #name -> (self freshName: aPrefix). #superclass -> aSuperclassName. #kind -> #value }.
	class privateSealDefined.
	somePatterns do: [ :pattern |
		class
			addSelector: (Parser parseMethod: pattern, ' ^ 1') selector
			withMethod: (Compiler compile: pattern, ' ^ self error: ''a program''''s method ran here''' in: class classified: #probes) ].
	^ class
]

{ #category : #'tests - plain data' }
McpEndpointTest >> testNoObjectOfAProgramsClassRunsInAPrivilegedProcess [
	"Slice WS-MV6 (the audit of WS-MV3b's second review, groups 3 and 6 to 10): an object of a program's own class handed to a privileged boundary is told by its class, never asked, and refused — the package manager applies no change of a subclass a program defined (InvalidArgument), the change journal records no entry of one, the Transcript writes a text saying what asString answered, the listener takes no presented id and its board no record that is not plain, the sources writer writes nothing for a name that is not —; a service takes no turn outside its protocol (instVarAt:put:, a private method); and each boundary's control goes on."
	| odd save entry server writer queue answer |
	odd := self programClass: 'MV6Odd' superclass: #ValueObject failing: #('isKindOf: aClass' 'asString' 'asSymbol' 'isSymbol' 'size' 'at: anIndex' 'do: aBlock' 'isEmpty' 'utf8Encoded' 'isNil' 'notNil').
	save := self programClass: 'MV6Save' superclass: #MethodSave failing: #('applyIn: aManager' 'kind' 'source').
	entry := self programClass: 'MV6Entry' superclass: #ChangeJournalEntry failing: #('kind' 'source').
	"Group 10: the manager's own classes alone (PackageManager class >> isPlainChange:)."
	self deny: (PackageManager isPlainChange: (save behavior: McpEndpointFixture source: 'mv6Probe ^ 1' category: #probes)).
	self should: [ PackageManager apply: (save behavior: McpEndpointFixture source: 'mv6Probe ^ 1' category: #probes) ] raise: InvalidArgument.
	self deny: (McpEndpointFixture includesSelector: #mv6Probe).
	self should: [ (PackageManager service request: #applyMethodSave: with: (MethodSave behavior: McpEndpointFixture source: 'mv6Probe ^ 2' category: #probes)) value ] raise: Error.
	self deny: (McpEndpointFixture includesSelector: #mv6Probe).
	self assert: (PackageManager isPlainChange: (MethodSave behavior: McpEndpointFixture source: 'mv6Probe ^ 1' category: #probes)).
	"Group 9: an entry of the journal's own class alone; a recorder told by class."
	queue := SharedQueue new: 4 producers: #many consumers: #one.
	ChangeJournal install: queue reference.
	self should: [ ChangeJournal record: entry basicNew complete ] raise: InvalidArgument.
	self assert: queue isEmpty.
	ChangeJournal record: (ChangeJournalEntry gap: 1 epoch: 0).
	self assert: (SystemChange classOf: queue next) == ChangeJournalEntry.
	self should: [ ChangeJournal install: odd basicNew complete ] raise: InvalidArgument.
	ChangeJournal install: recorder.
	"The Transcript (the audit's group 6): the text asString answered, told by class."
	self assert: ((TranscriptStream plainText: odd basicNew complete) beginsWith: 'the transcript text answered a').
	self assert: 'plain' equals: (TranscriptStream plainText: 'plain').
	self should: [ (TranscriptStream service request: #instVarAt:put: with: 1 with: nil) value ] raise: Error.
	"Group 7: the listener and its board."
	server := HttpServer on: 0.
	self assert: #refused equals: (server answerApproval: 1 decision: #yes presenting: odd basicNew complete).
	server approvals asked: odd basicNew complete.
	server approvals asked: { 1. #write. 'w0'. 1. 'save_method'. odd basicNew complete. #(). 0. 1. #pending. nil } asReadOnlyCopy.
	self assert: server approvals pending isEmpty.
	server approvals asked: { 2. #write. 'w0'. 1. 'save_method'. 'the text'. #('y' 'n' 'a' 'b') asReadOnlyCopy. 0. 1. #pending. nil } asReadOnlyCopy.
	self assert: 1 equals: server approvals pending size.
	self deny: (server acceptsActorMessage: #instVarAt:put:).
	self assert: (server acceptsActorMessage: #answerApproval:decision:presenting:).
	"Group 8: the sources writer."
	writer := SourcesWriterBeside on: '/granted-never-written' files: nil applicationPackages: nil.
	answer := writer syncPackage: odd basicNew complete.
	self assert: #() asArray equals: (answer at: 1) asArray.
	self assert: (((answer at: 2) at: 1) includesSubstring: 'plain data').
	self deny: (writer acceptsActorMessage: #write:to:).
	"The review's M2: an argument asked isNil or notNil before its class was told ran its method."
	self assert: nil equals: ((PackageManager service request: #packageNamed: with: odd basicNew complete) value).
	self assert: false equals: ((SystemChangeNotifier service request: #isImageName: with: odd basicNew complete) value).
	self assert: false equals: (server adoptMcpApprovals: odd basicNew complete).
	self assert: #() asArray equals: (writer methodKeysIn: odd basicNew complete) asArray
]

{ #category : #'tests - plain data' }
McpEndpointTest >> testWhatCrossesBackIsAStringAndTheInspectorRunsAsTheEvaluation [
	"Slice WS-MV6 (the audit's groups 4, 5 and 11): a result whose printString answers an object of a program's own class crosses back as a text saying so — its methods never run in the JSON writer, the session's front process or the endpoint's —; the inspector prints an object an evaluation left as that evaluation's own (ToolEvaluator >> answer:), so that its printOn: changes code as the evaluation's, refused the image's own code (D143); the control: a plain result prints as before."
	| var result ws odd printing noting inspected |
	ws := self open: 'mv6-text'.
	odd := self programClass: 'MV6Printed' superclass: #ValueObject failing: #('isKindOf: aClass' 'size' 'utf8Encoded' 'asString' 'isSymbol' 'printString').
	printing := Behavior primDefine: { #name -> (self freshName: 'MV6Printing'). #superclass -> #ValueObject. #kind -> #value }.
	printing privateSealDefined.
	printing primBind.
	printing addSelector: #printString withMethod: (Compiler compile: 'printString ^ (Smalltalk at: #', (Behavior nameOf: odd), ') basicNew complete' in: printing classified: #probes).
	odd primBind.
	result := self evaluate: (Behavior nameOf: printing), ' basicNew complete' in: ws.
	self assert: false equals: (result at: 'isError').
	self assert: ((self text: result) includesSubstring: 'the result''s printString answered a').
	noting := Behavior primDefine: { #name -> (self freshName: 'MV6Noting'). #superclass -> #ValueObject. #kind -> #value. #fields -> #(#x) }.
	noting privateSealDefined.
	noting primBind.
	noting addSelector: #printOn: withMethod: (Compiler compile: 'printOn: aStream aStream nextPutAll: ''noted: '', ([ McpEndpoint addSelector: #othersOf:for: withMethod: (Compiler compile: ''othersOf: someTargets for: aCall ^ #()'' in: McpEndpoint classified: nil). ''patched'' ] on: CodeChangeConflict do: [ :error | error return: ''refused'' ])' in: noting classified: #probes).
	result := self evaluate: (Behavior nameOf: noting), ' basicNew complete' in: ws.
	self assert: false equals: (result at: 'isError').
	inspected := self call: 'inspect' arguments: (Dictionary new at: 'workspace' put: ws; at: 'handle' put: ((self structured: result) at: 'object'); yourself).
	self assert: ((self text: inspected) includesSubstring: 'noted: refused').
	self deny: ((self text: inspected) includesSubstring: 'patched').
	"The control."
	self assert: ((self text: (self evaluate: '3 + 4' in: ws)) beginsWith: '7')
]

{ #category : #'tests - writers' }
McpEndpointTest >> testAnEvaluationDoesNotReplaceAnotherWritersClassOrGlobal [
	"Slice WS-MV3b (WS-MV3's follow-up 1; ADR-035 K.4 item 6): B's evaluation that would change a class another writer changed last through the code-modification primitives' own selectors — its header in place (primUpdate:), a new version declared under its name (Behavior primDefine:) or bound over it (primBind), its name rebound or unbound (Smalltalk at:put:, removeKey:), a value class declared under it (ValueClass named:…) — or a global another writer bound, or a class one of whose methods another writer changed last, is refused with CodeChangeConflict naming the class or the global and its writer, before any effect; a class B's own evaluation defined, B's evaluation may change."
	| a b theirs global methodOwner version own |
	a := self open: 'theirs'.
	b := self open: 'mine'.
	theirs := self freshName: 'McpContested'.
	global := self freshName: 'McpContestedGlobal'.
	methodOwner := self freshName: 'McpContestedMethods'.
	version := self freshName: 'McpContestedVersion'.
	own := self freshName: 'McpOwnClass'.
	[ | define class declared refusals removed ownAnswer |
	define := [ :aName | | made |
		made := Behavior primDefine: { #name -> aName. #superclass -> #IdentityObject. #category -> #'Mcp-Server'. #package -> #'Mcp-Server' }.
		made privateSealDefined.
		made primBind.
		made ].
	ChangeJournal writer: 'browser session 99' during: [
		define value: theirs.
		Smalltalk at: global put: 1 ].
	class := define value: methodOwner.
	ChangeJournal writer: 'browser session 99' during: [
		class addSelector: #mcpTheirs withMethod: (Compiler compile: 'mcpTheirs ^ 1' in: class classified: nil) ].
	"A new version of theirs, declared by an unnamed writer, which B's evaluation would bind."
	declared := Behavior primDefine: { #name -> theirs. #superclass -> #IdentityObject. #category -> #'Mcp-Server'. #package -> #'Mcp-Server' }.
	declared privateSealDefined.
	Smalltalk at: version put: declared.
	SystemChangeNotifier flush.
	refusals := {
		'(Smalltalk at: #', theirs, ') primUpdate: { #comment -> ''mine'' }. 0'.
		'Behavior primDefine: { #name -> #', theirs, '. #superclass -> #IdentityObject. #category -> #''Mcp-Server''. #package -> #''Mcp-Server'' }. 0'.
		'(Smalltalk at: #', version, ') primBind. 0'.
		'Smalltalk at: #', theirs, ' put: 3. 0'.
		'Smalltalk removeKey: #', theirs, '. 0'.
		'ValueClass named: #', theirs, ' fields: #(#x) equalityKey: #(#x) constraints: nil. 0'.
		'Smalltalk at: #', global, ' put: 2. 0'.
		'Smalltalk removeKey: #', global, '. 0' } collect: [ :each | self evaluate: each in: b ].
	refusals do: [ :each |
		self assert: ((self text: each) includesSubstring: 'CodeChangeConflict') description: (self text: each).
		self assert: true equals: (each at: 'isError').
		self assert: ((self text: each) includesSubstring: 'was changed last by browser session 99') ].
	self assert: ((self text: refusals first) includesSubstring: theirs).
	self assert: ((self text: refusals last) includesSubstring: global).
	self assert: ((Smalltalk at: theirs) comment ifNil: [ '' ]) isEmpty.
	self deny: (Smalltalk at: theirs) == (Smalltalk at: version).
	self assert: 1 equals: (Smalltalk at: global).
	removed := self evaluate: 'Smalltalk removeKey: #', methodOwner, '. 0' in: b.
	self assert: ((self text: removed) includesSubstring: methodOwner, ' >> mcpTheirs was changed last by browser session 99') description: (self text: removed).
	self assert: (Smalltalk includesKey: methodOwner).
	ownAnswer := self evaluate: '| made | made := Behavior primDefine: { #name -> #', own, '. #superclass -> #IdentityObject. #category -> #''Mcp-Server''. #package -> #''Mcp-Server'' }. made privateSealDefined. made primBind. made primUpdate: { #comment -> ''mine'' }. (Smalltalk at: #', own, ') comment' in: b.
	self assert: false equals: (ownAnswer at: 'isError').
	self assert: ((self text: ownAnswer) includesSubstring: 'mine') description: (self text: ownAnswer) ]
		ensure: [ { theirs. global. methodOwner. version. own } do: [ :each | self removeGlobal: each ] ]
]

{ #category : #'tests - writers' }
McpEndpointTest >> testAnEvaluationsApplyDoesNotReplaceAnotherWritersClass [
	"Slice WS-MV3b (WS-MV3's follow-up 1; ADR-035 K.4 item 6): B's evaluation's own PackageManager apply: of a class change over a class another writer changed last — a ClassUpdate, a ClassRemoval, a ClassSave of a new version whose methods the manager installs by its private sequence — is refused with CodeChangeConflict before its request, nothing changed; B's own class B's evaluation may change through the manager, and with new variables and methods too (section 28.3), or by Behavior primReshape:."
	| a b package theirs own fresh |
	a := self open: 'theirs'.
	b := self open: 'mine'.
	fresh := self freshName: 'McpReshapedByAnEvaluation'.
	package := self freshName: 'McpContestedPackage'.
	theirs := self freshName: 'McpContestedManaged'.
	own := self freshName: 'McpOwnManaged'.
	[ | header var refusals var ownAnswer |
	PackageManager apply: (PackageDefinition name: package requires: #() comment: 'A scratch package of McpEndpointTest.').
	header := [ :aName :someVariables | 'Class { #name : #', aName, ', #superclass : #IdentityObject, #instVars : [ ', someVariables, ' ], #category : ''', package, ''' }' ].
	PackageManager apply: (ClassSave package: package definition: (header value: theirs value: '''a''') comment: 'theirs') origin: nil writer: 'browser session 99' filesFollow: false expecting: nil ifRefused: [ :refusal | self fail: refusal printString ].
	SystemChangeNotifier flush.
	refusals := {
		'PackageManager apply: (ClassUpdate className: #', theirs, ' definition: ', (self literal: (header value: theirs value: '''a''')), ' comment: ''mine''). 0'.
		'PackageManager apply: (ClassRemoval className: #', theirs, '). 0'.
		'PackageManager apply: (ClassSave package: #', package, ' definition: ', (self literal: (header value: theirs value: '''a'', ''b''')), ' comment: ''mine'' newVersion: true methods: { { #instance. ''mcpVersioned ^ 2''. #accessing } }). 0' } collect: [ :each | self evaluate: each in: b ].
	refusals do: [ :each |
		self assert: ((self text: each) includesSubstring: 'CodeChangeConflict') description: (self text: each).
		self assert: true equals: (each at: 'isError').
		self assert: ((self text: each) includesSubstring: theirs, ' was changed last by browser session 99') ].
	self assert: 'theirs' equals: (Smalltalk at: theirs) comment.
	self assert: #(#a) asArray equals: (Smalltalk at: theirs) instanceVariableNames asArray.
	ownAnswer := self evaluate: 'PackageManager apply: (ClassSave package: #', package, ' definition: ', (self literal: (header value: own value: '''a''')), ' comment: ''first''). PackageManager apply: (ClassUpdate className: #', own, ' definition: ', (self literal: (header value: own value: '''a''')), ' comment: ''second''). (Smalltalk at: #', own, ') comment' in: b.
	self deny: (ownAnswer at: 'isError') description: ((self text: ownAnswer) substrings: String lf) printString.
	self assert: ((self text: ownAnswer) includesSubstring: 'second').
	"New variables with a method that comes along, by B's evaluation: into its own class, and not over another writer's method."
	ownAnswer := self evaluate: 'PackageManager apply: (ClassUpdate className: #', own, ' definition: ', (self literal: (header value: own value: '''a'', ''b''')), ' comment: ''second'' methods: { { #instance. ''b ^ b''. #accessing } }). ((Smalltalk at: #', own, ') comment), (((Smalltalk at: #', own, ') new perform: #b) printString)' in: b.
	self deny: (ownAnswer at: 'isError') description: ((self text: ownAnswer) substrings: String lf) printString.
	self assert: ((self text: ownAnswer) includesSubstring: 'secondnil') description: ((self text: ownAnswer) substrings: String lf) printString.
	PackageManager apply: (MethodSave className: own side: #instance source: 'b ^ 1' category: nil epoch: nil) origin: nil writer: 'browser session 99' filesFollow: false expecting: nil ifRefused: [ :refusal | self fail: refusal printString ].
	SystemChangeNotifier flush.
	refusals := { self evaluate: 'PackageManager apply: (ClassUpdate className: #', own, ' definition: ', (self literal: (header value: own value: '''a'', ''b'', ''c''')), ' comment: ''third'' methods: { { #instance. ''b ^ c''. #accessing } }). 0' in: b }.
	self assert: ((self text: refusals first) includesSubstring: 'CodeChangeConflict') description: ((self text: refusals first) substrings: String lf) printString.
	self assert: 2 equals: (Smalltalk at: own) instSize.
	refusals := { self evaluate: 'Behavior primReshape: { #classes -> { { Smalltalk at: #', own, '. #(#a #b #d) } }. #layoutEpoch -> RuntimeDiagnostics layoutEpoch }' in: a }.
	self assert: ((self text: refusals first) includesSubstring: 'CodeChangeConflict') description: ((self text: refusals first) substrings: String lf) printString.
	self assert: 2 equals: (Smalltalk at: own) instSize.
	ownAnswer := self evaluate: 'PackageManager apply: (ClassSave package: #', package, ' definition: ', (self literal: (header value: fresh value: '''a''')), ' comment: nil). Behavior primReshape: { #classes -> { { Smalltalk at: #', fresh, '. #(#a #b) } }. #layoutEpoch -> RuntimeDiagnostics layoutEpoch }. 0' in: a.
	self deny: (ownAnswer at: 'isError') description: ((self text: ownAnswer) substrings: String lf) printString.
	self assert: 2 equals: (Smalltalk at: fresh) instSize ]
		ensure: [
			{ theirs. own. fresh } do: [ :each | PackageManager apply: (ClassRemoval className: each) ifRefused: [ :refusal | nil ] ].
			PackageManager apply: (PackageRemoval name: package) ifRefused: [ :refusal | nil ] ]
]

{ #category : #'support - page' }
McpEndpointTest >> withPage [
	"The endpoint started again with a listener serving browser tabs (ToolSessionListenerFixture, a stand-in that takes answers from its one live tab), so that its approvals are listed in the page (slice WS-MV3b; D142)."
	endpoint stop.
	listener := Actor spawn: ToolSessionListenerFixture.
	endpoint := (McpEndpoint on: transport) listener: listener reference; yourself.
	endpoint start
]

{ #category : #'support - page' }
McpEndpointTest >> board [
	"The approvals the page lists now: the listener's records, once the endpoint's messages before were taken."
	^ (listener reference request: #pendingApprovals) value
]

{ #category : #'support - page' }
McpEndpointTest >> pageAnswers: aNumber decision: aDecision [
	"The page's answer, #yes or #no, from the listener's live tab, then served until the endpoint took it; the listener's answer."
	^ self pageAnswers: aNumber decision: aDecision presenting: ToolSessionListenerFixture liveTabId
]

{ #category : #'support - page' }
McpEndpointTest >> pageAnswers: aNumber decision: aDecision presenting: aSessionId [
	| taken |
	taken := (listener reference request: #answerApproval:decision:presenting: withArguments: { aNumber. aDecision. aSessionId }) value.
	1 to: 5 do: [ :i | endpoint serveSlice ].
	^ taken
]

{ #category : #'support - page' }
McpEndpointTest >> retry: someArguments state: aState answer: anElicitResult [
	"As retry:state:decision:, with the whole ElicitResult — decline, cancel — or nil for none; not waited for: its id."
	| id params |
	id := self nextId.
	params := Dictionary new
		at: 'name' put: 'save_method';
		at: 'arguments' put: someArguments;
		at: 'requestState' put: aState;
		yourself.
	anElicitResult isNil ifFalse: [ params at: 'inputResponses' put: (Dictionary new at: 'approval' put: anElicitResult; yourself) ].
	self request: 'tools/call' params: params id: id.
	^ id
]

{ #category : #'tests - browser approval' }
McpEndpointTest >> testABrowserAnswerApprovesTheRetry [
	"The administrator's decision D142 (slice WS-MV3b; ADR-035 K.4 item 6 as amended): where a page serves the image, the approval a write asks is listed there too — its number, the tool, the dialog's text naming who changed the target — and the dialog's text says so; the page's yes, taken from a live tab, is kept for the 2026-07-28 retry, which it decides whatever the dialog answered — the first answer decides — and the write is applied; the approval goes from the page. A presenter that is no live tab is refused, nothing taken."
	| a b |
	self withPage.
	a := self open: 'theirs'.
	b := self open: 'mine'.
	self removeFixtureSelector: #mcpPaged.
	[ | base asked record params applied |
	self browserChange: 'mcpPaged ^ 1'.
	base := self baseOf: #mcpPaged in: b.
	capabilities := self asking.
	asked := self call: 'save_method' arguments: (self saveArguments: 'mcpPaged ^ 2' in: b base: base).
	self assert: 'input_required' equals: (asked at: 'resultType').
	params := ((asked at: 'inputRequests') at: 'approval') at: 'params'.
	self assert: ((params at: 'message') includesSubstring: 'browser page, under Approvals (approval ') description: (params at: 'message').
	self assert: 1 equals: self board size.
	record := self board first.
	self assert: 'save_method' equals: (record at: 5).
	self assert: ((record at: 6) includesSubstring: 'session 99') description: (record at: 6).
	self assert: #pending equals: (record at: 10).
	self assert: #refused equals: (self pageAnswers: (record at: 1) decision: #yes presenting: 'not a live tab').
	self assert: #pending equals: (self board first at: 10).
	self assert: #taken equals: (self pageAnswers: (record at: 1) decision: #yes).
	self assert: #answered equals: (self board first at: 10).
	self assert: #answered equals: (self pageAnswers: (record at: 1) decision: #no).
	self assert: 1 equals: McpEndpointFixture new mcpPaged.
	applied := self retry: (self saveArguments: 'mcpPaged ^ 2' in: b base: base) state: (asked at: 'requestState') decision: 'keep'.
	self assert: false equals: (applied at: 'isError').
	self assert: 2 equals: McpEndpointFixture new mcpPaged.
	self assert: self board isEmpty ]
		ensure: [
			capabilities := nil.
			self removeFixtureSelector: #mcpPaged ]
]

{ #category : #'tests - browser approval' }
McpEndpointTest >> testTheModelsRetryFindsTheBrowsersAnswer [
	"D142 (slice WS-MV3b): a client that shows no dialog (it declares no elicitation) is answered approvalPending while a page serves — the approval's number in it, nothing written, the approval listed in the page —, where it was refused approvalUnavailable; the model's repeated call, the same tool, arguments and workspace and no requestState, finds the page's answer: unanswered it is pending again, the same approval; the page's yes applies it; another write the page answers no is declined with theirs."
	| a b |
	self withPage.
	a := self open: 'theirs'.
	b := self open: 'mine'.
	self removeFixtureSelector: #mcpModelRetried.
	[ | base var arguments var pending again applied refused number |
	self browserChange: 'mcpModelRetried ^ 1'.
	base := self baseOf: #mcpModelRetried in: b.
	arguments := self saveArguments: 'mcpModelRetried ^ 2' in: b base: base.
	pending := self call: 'save_method' arguments: arguments.
	self assert: 'approvalPending' equals: (self tagOf: pending).
	number := ((self structured: pending) at: 'error') at: 'approval'.
	self assert: number equals: (self board first at: 1).
	"The review of slice WS-MV3b, n1: the number carries the endpoint's own prefix."
	self assert: endpoint approvalBase * McpEndpoint approvalsPerEndpoint + 1 equals: number.
	self assert: (endpoint approvalBase between: 1000 and: 9999).
	self assert: ((self text: pending) includesSubstring: 'Approvals (approval ', number printString).
	again := self call: 'save_method' arguments: arguments.
	self assert: 'approvalPending' equals: (self tagOf: again).
	self assert: number equals: (((self structured: again) at: 'error') at: 'approval').
	self assert: 1 equals: self board size.
	self assert: 1 equals: McpEndpointFixture new mcpModelRetried.
	self assert: #taken equals: (self pageAnswers: number decision: #yes).
	applied := self call: 'save_method' arguments: arguments.
	self assert: false equals: (applied at: 'isError').
	self assert: 2 equals: McpEndpointFixture new mcpModelRetried.
	self assert: self board isEmpty.
	self browserChange: 'mcpModelRetried ^ 3'.
	arguments := self saveArguments: 'mcpModelRetried ^ 4' in: b base: (self baseOf: #mcpModelRetried in: b).
	pending := self call: 'save_method' arguments: arguments.
	self assert: #taken equals: (self pageAnswers: (((self structured: pending) at: 'error') at: 'approval') decision: #no).
	refused := self call: 'save_method' arguments: arguments.
	self assert: 'declined' equals: (self tagOf: refused).
	self assert: ((self text: refused) includesSubstring: 'in the browser page, browser session 7').
	self assert: 3 equals: McpEndpointFixture new mcpModelRetried ]
		ensure: [ self removeFixtureSelector: #mcpModelRetried ]
]

{ #category : #'tests - browser approval' }
McpEndpointTest >> testAnExpiredBrowserApprovalAsksAgain [
	"D142 (slice WS-MV3b): an approval past its ten minutes is forgotten and withdrawn from the page; the page's late answer is refused (notFound), and the model's next call asks again, a new approval with a new number."
	| a b |
	self withPage.
	a := self open: 'theirs'.
	b := self open: 'mine'.
	self removeFixtureSelector: #mcpExpired.
	[ | arguments first second number |
	self browserChange: 'mcpExpired ^ 1'.
	arguments := self saveArguments: 'mcpExpired ^ 2' in: b base: (self baseOf: #mcpExpired in: b).
	first := self call: 'save_method' arguments: arguments.
	number := ((self structured: first) at: 'error') at: 'approval'.
	(endpoint approvalNumbered: number) expireNow.
	endpoint serveSlice.
	self assert: self board isEmpty.
	self assert: #notFound equals: (self pageAnswers: number decision: #yes).
	second := self call: 'save_method' arguments: arguments.
	self assert: 'approvalPending' equals: (self tagOf: second).
	self assert: number + 1 equals: (((self structured: second) at: 'error') at: 'approval').
	self assert: 1 equals: McpEndpointFixture new mcpExpired ]
		ensure: [ self removeFixtureSelector: #mcpExpired ]
]

{ #category : #'tests - browser approval' }
McpEndpointTest >> testUnderTheBrowserSettingTheDialogAloneIsRefused [
	"D142's per-image setting (--approve-in browser; slice WS-MV3b): the dialog offers continue and keep and names the approval in the page; a replace the dialog sends anyway writes nothing — declined —, and so does keep; continue holds the retry for the page's answer, the page's yes then applies it at once; a held retry the page does not answer within the hold is asked again, the same requestState. image_info names the setting."
	| a b |
	self withPage.
	endpoint approveIn: #browser.
	a := self open: 'theirs'.
	b := self open: 'mine'.
	self removeFixtureSelector: #mcpBrowserOnly.
	[ | var arguments var asked schema refused var id number reasked |
	self browserChange: 'mcpBrowserOnly ^ 1'.
	capabilities := self asking.
	self assert: 'browser' equals: ((self structured: (self call: 'image_info' arguments: Dictionary new)) at: 'approveIn').
	arguments := self saveArguments: 'mcpBrowserOnly ^ 2' in: b base: (self baseOf: #mcpBrowserOnly in: b).
	asked := self call: 'save_method' arguments: arguments.
	self assert: 'input_required' equals: (asked at: 'resultType').
	schema := ((((asked at: 'inputRequests') at: 'approval') at: 'params') at: 'requestedSchema').
	self assert: #('continue' 'keep') asArray equals: (((schema at: 'properties') at: 'decision') at: 'enum').
	self assert: (((((asked at: 'inputRequests') at: 'approval') at: 'params') at: 'message') includesSubstring: 'in its browser page alone').
	refused := self retry: arguments state: (asked at: 'requestState') decision: 'replace'.
	self assert: 'declined' equals: (self tagOf: refused).
	self assert: 1 equals: McpEndpointFixture new mcpBrowserOnly.
	self assert: self board isEmpty.
	asked := self call: 'save_method' arguments: arguments.
	number := self board first at: 1.
	id := self retry: arguments state: (asked at: 'requestState') answer: (self answer: 'continue').
	1 to: 20 do: [ :i | endpoint serveSlice ].
	self assert: (transport responseTo: id) isNil.
	self assert: 1 equals: McpEndpointFixture new mcpBrowserOnly.
	self assert: #taken equals: (self pageAnswers: number decision: #yes).
	self assert: false equals: (((self awaitResponse: id) at: 'result') at: 'isError').
	self assert: 2 equals: McpEndpointFixture new mcpBrowserOnly.
	self browserChange: 'mcpBrowserOnly ^ 3'.
	arguments := self saveArguments: 'mcpBrowserOnly ^ 4' in: b base: (self baseOf: #mcpBrowserOnly in: b).
	asked := self call: 'save_method' arguments: arguments.
	endpoint browserHoldMillis: 50.
	id := self retry: arguments state: (asked at: 'requestState') answer: (self answer: 'continue').
	reasked := (self serveSleepingUntil: [ (transport responseTo: id) notNil ]; awaitResponse: id) at: 'result'.
	self assert: 'input_required' equals: (reasked at: 'resultType').
	self assert: (asked at: 'requestState') equals: (reasked at: 'requestState').
	self assert: 'declined' equals: (self tagOf: (self retry: arguments state: (asked at: 'requestState') decision: 'keep')).
	self assert: 3 equals: McpEndpointFixture new mcpBrowserOnly ]
		ensure: [
			capabilities := nil.
			self removeFixtureSelector: #mcpBrowserOnly ]
]

{ #category : #'tests - writers' }
McpEndpointTest >> testAnEvaluationIsRefusedTheToolsFormsOfApply [
	"The review of slice WS-MV3b, m1: B's evaluation that applies a change through the tools' forms of PackageManager apply: — apply:origin:writer:filesFollow:expecting:ifRefused: naming any writer, apply:origin:filesFollow:ifRefused: — is refused with CodeChangeConflict before its request, nothing replaced; through apply: its change is checked as its installs are."
	| a b |
	a := self open: 'theirs'.
	b := self open: 'mine'.
	self removeFixtureSelector: #mcpToolsForm.
	[ | named plain checked |
	self browserChange: 'mcpToolsForm ^ 1'.
	named := self evaluate: 'PackageManager apply: (MethodSave className: #McpEndpointFixture side: #instance source: ''mcpToolsForm ^ 2'' category: nil epoch: nil) origin: nil writer: ''tools'' filesFollow: false expecting: nil ifRefused: [ :x | x ]. 0' in: b.
	self assert: ((self text: named) includesSubstring: 'CodeChangeConflict') description: (self text: named).
	plain := self evaluate: 'PackageManager apply: (MethodSave className: #McpEndpointFixture side: #instance source: ''mcpToolsForm ^ 3'' category: nil epoch: nil) origin: nil filesFollow: false ifRefused: [ :x | x ]. 0' in: b.
	self assert: ((self text: plain) includesSubstring: 'CodeChangeConflict') description: (self text: plain).
	checked := self evaluate: 'PackageManager apply: (MethodSave className: #McpEndpointFixture side: #instance source: ''mcpToolsForm ^ 4'' category: nil epoch: nil). 0' in: b.
	self assert: ((self text: checked) includesSubstring: 'was changed last by browser session 99') description: (self text: checked).
	self assert: 1 equals: McpEndpointFixture new mcpToolsForm ]
		ensure: [ self removeFixtureSelector: #mcpToolsForm ]
]

{ #category : #support }
McpEndpointTest >> replace: anOldString with: aNewString in: aText [
	"aText with its first anOldString made aNewString."
	| at |
	at := aText indexOfSubstring: anOldString.
	self assert: at > 0.
	^ (aText copyFrom: 1 to: at - 1), aNewString, (aText copyFrom: at + anOldString size to: aText size)
]

{ #category : #support }
McpEndpointTest >> retryTool: aTool arguments: someArguments state: aState decision: aDecision [
	"The retry of a tools/call asked for the user's approval: its arguments again, the requestState and the dialog's answer in params; its result."
	| id |
	id := self nextId.
	self request: 'tools/call' params: (Dictionary new
		at: 'name' put: aTool;
		at: 'arguments' put: someArguments;
		at: 'requestState' put: aState;
		at: 'inputResponses' put: (Dictionary new at: 'approval' put: (self answer: aDecision); yourself);
		yourself) id: id.
	^ (self awaitResponse: id) at: 'result'
]

{ #category : #'tests - disk' }
McpEndpointTest >> testAPackageStChangedOnDiskIsTakenInOnTheUsersYes [
	"Slice WS-K45 (ADR-035 K.8; WS-K42's point 6 changed): a package.st edited on disk — its comment and a requirement more — refuses define_package's redefinition on the base list_packages answered (conflict, before effect); adopt_changes asks the user, the dialog naming the target package <name>, that its requirements and comment are taken, and the difference; on adopt the record is the file's, under the writer disk, and nothing differs. A package.st naming a package the image does not hold is reported and left untaken on adopt: the record as it was, the file still diverged."
	| files writer w name path var arguments var id var adopted var refused var reply |
	files := RecordingFiles new.
	writer := SourcesWriterBeside on: '/sources' files: files.
	endpoint stop.
	endpoint := (McpEndpoint on: transport) sourcesWriter: writer; start; yourself.
	w := self open: 'disk package'.
	name := (self freshName: 'K45Package') asString.
	path := '/sources/', name, '/package.st'.
	[ | base asked message record |
	reply := self call: 'define_package' arguments: (self packageArguments: name in: w base: 'absent' with: #(#('requires' #('Kernel-Objects')) #('comment' 'Defined through the tools.'))).
	self assert: false equals: (reply at: 'isError').
	self assert: ((files textAt: path) includesSubstring: 'Defined through the tools.').
	files takeBases.
	base := self packageBaseOf: name in: w.
	files at: path put: '"Edited on disk."
Package {
	#name : #''', name, ''',
	#requires : [ #''Kernel-Objects'', #''Kernel-Collections'' ]
}
'.
	"The poll before the next call publishes the change on disk, whose notice a read delivers (the gate holds a write meanwhile)."
	reply := self call: 'list_packages' arguments: (Dictionary new at: 'workspace' put: w; yourself).
	self assert: false equals: (reply at: 'isError').
	refused := self call: 'define_package' arguments: (self packageArguments: name in: w base: base with: #(#('comment' 'Over the disk.'))).
	self assert: 'conflict' equals: (self tagOf: refused).
	self assert: 'Defined through the tools.' equals: (PackageManager packageNamed: name asSymbol) comment.
	capabilities := self asking.
	arguments := Dictionary new at: 'workspace' put: w; yourself.
	id := self nextId.
	self callAsync: 'adopt_changes' arguments: arguments id: id.
	asked := (self awaitResponse: id) at: 'result'.
	self assert: 'input_required' equals: (asked at: 'resultType').
	message := ((((asked at: 'inputRequests') at: 'approval') at: 'params') at: 'message').
	self assert: (message includesSubstring: 'package ', name).
	self assert: (message includesSubstring: 'its requirements and comment are taken').
	self assert: (message includesSubstring: 'Edited on disk.').
	adopted := self retryTool: 'adopt_changes' arguments: arguments state: (asked at: 'requestState') decision: 'adopt'.
	self assert: false equals: (adopted at: 'isError').
	self assert: 'adopted' equals: ((((self structured: adopted) at: 'files') at: 1) at: 'state').
	record := PackageManager packageNamed: name asSymbol.
	self assert: { #(#'Kernel-Objects' #'Kernel-Collections') asArray. 'Edited on disk.' } equals: { record requires asArray. record comment }.
	self assert: #() asArray equals: ((self structured: (self call: 'image_info' arguments: Dictionary new)) at: 'diverged').
	"A requirement the image does not hold: reported, nothing taken in."
	files at: path put: 'Package { #name : #''', name, ''', #requires : [ #''Kernel-Objects'', #''No-Such-Package'' ] }'.
	self call: 'list_packages' arguments: (Dictionary new at: 'workspace' put: w; yourself).
	id := self nextId.
	self callAsync: 'adopt_changes' arguments: arguments id: id.
	adopted := self retryTool: 'adopt_changes' arguments: arguments state: (((self awaitResponse: id) at: 'result') at: 'requestState') decision: 'adopt'.
	self assert: 'remaining' equals: ((((self structured: adopted) at: 'files') at: 1) at: 'state').
	self assert: 'package ', name equals: ((((self structured: adopted) at: 'refused') at: 1) at: 'target').
	self assert: ((self text: adopted) includesSubstring: 'package ', name, ' was not taken in').
	self assert: #(#'Kernel-Objects' #'Kernel-Collections') asArray equals: (PackageManager packageNamed: name asSymbol) requires asArray.
	self assert: { name, '/package.st' } equals: ((((self structured: (self call: 'image_info' arguments: Dictionary new)) at: 'diverged') collect: [ :each | each at: 'path' ]) asArray) ]
		ensure: [
			capabilities := nil.
			PackageManager apply: (PackageRemoval name: name asSymbol) ifRefused: [ :each | each ] ]
]

{ #category : #'tests - disk' }
McpEndpointTest >> testAFileThatDoesNotReadAsTonelIsNoticedSoAndNeverOffered [
	"The review of slice WS-K45b (1): a class file edited on disk so that it no longer reads as Tonel is a notice marked unread — does not read as Tonel, fix the file or restart, no removal and no adopt_changes offered —, and adopt_changes, which nothing it could take in is left for, answers at once, naming the file, without asking the user."
	| files path |
	files := RecordingFiles new.
	path := '/sources/Mcp-Server/McpEndpointFixture.class.st'.
	[ | writer w original var reply notice |
	files at: path put: ((ToolSession on: nil) tonelOfClass: McpEndpointFixture).
	files takeBases.
	original := files textAt: path.
	writer := SourcesWriterBeside on: '/sources' files: files.
	endpoint stop.
	endpoint := (McpEndpoint on: transport) sourcesWriter: writer; start; yourself.
	w := self open: 'unread'.
	self call: 'describe_class' arguments: (Dictionary new at: 'workspace' put: w; at: 'class' put: 'McpEndpointFixture'; yourself).
	files at: path put: (self replace: 'Class {' with: 'Class (' in: original).
	reply := self call: 'list_packages' arguments: (Dictionary new at: 'workspace' put: w; yourself).
	notice := ((self structured: reply) at: 'notices' ifAbsent: [ #() ]) detect: [ :each | (each at: 'unread' ifAbsent: [ false ]) == true ] ifNone: [ nil ].
	self assert: notice notNil description: 'no unread notice: ', (self text: reply).
	self assert: ((self text: reply) includesSubstring: 'does not read as Tonel') description: (self text: reply).
	self deny: ((self text: reply) includesSubstring: 'removed on disk') description: (self text: reply).
	self deny: ((self text: reply) includesSubstring: 'adopt_changes takes it in') description: (self text: reply).
	capabilities := self asking.
	reply := self call: 'adopt_changes' arguments: (Dictionary new at: 'workspace' put: w; yourself).
	self assert: false equals: (reply at: 'isError').
	self deny: ((reply at: 'resultType' ifAbsent: [ nil ]) = 'input_required').
	self assert: #('Mcp-Server/McpEndpointFixture.class.st') asArray equals: ((self structured: reply) at: 'unread' ifAbsent: [ #() ]) asArray.
	self assert: ((self text: reply) includesSubstring: 'does not read as Tonel') ]
		ensure: [ capabilities := nil ]
]

{ #category : #'tests - disk' }
McpEndpointTest >> testAFileBackAtItsBaseIsANoticeMarkedReturned [
	"Slice WS-K45b (the re-check of WS-K45): a method a workspace read, edited on disk and noticed as changed on disk, then put back as the image had it, heads the next reply as a notice marked returned — returned on disk, back to what the image last read or wrote there, no source repeated —; adopt_changes isn't held by that notice: its reply heads it, and says that nothing differs and what the mark means."
	| files path |
	files := RecordingFiles new.
	path := '/sources/Mcp-Server/McpEndpointFixture.class.st'.
	self removeFixtureSelector: #mcpBack.
	[ | writer w original var reply var notice |
	McpEndpointFixture addSelector: #mcpBack withMethod: (Compiler compile: 'mcpBack
	^ #image' in: McpEndpointFixture classified: #checks).
	files at: path put: ((ToolSession on: nil) tonelOfClass: McpEndpointFixture).
	files takeBases.
	original := files textAt: path.
	writer := SourcesWriterBeside on: '/sources' files: files.
	endpoint stop.
	endpoint := (McpEndpoint on: transport) sourcesWriter: writer; start; yourself.
	w := self open: 'back'.
	self baseOf: #mcpBack in: w.
	files at: path put: (self replace: '^ #image' with: '^ #disk' in: original).
	reply := self call: 'list_packages' arguments: (Dictionary new at: 'workspace' put: w; yourself).
	notice := ((self structured: reply) at: 'notices' ifAbsent: [ #() ]) detect: [ :each | (each at: 'selector') = 'mcpBack' ] ifNone: [ nil ].
	self assert: notice notNil.
	self deny: (notice at: 'returned' ifAbsent: [ false ]).
	files at: path put: original.
	reply := self call: 'list_packages' arguments: (Dictionary new at: 'workspace' put: w; yourself).
	notice := ((self structured: reply) at: 'notices' ifAbsent: [ #() ]) detect: [ :each | (each at: 'selector') = 'mcpBack' ] ifNone: [ nil ].
	self assert: notice notNil.
	self assert: true equals: (notice at: 'returned').
	self assert: true equals: (notice at: 'onDisk').
	self deny: (notice includesKey: 'source').
	self assert: ((self text: reply) includesSubstring: 'McpEndpointFixture >> mcpBack returned on disk by a file on disk').
	self assert: ((self text: reply) includesSubstring: 'back to what the image last read or wrote there').
	"Once more on disk, then back: adopt_changes finds nothing, and its reply heads the returned notice."
	files at: path put: (self replace: '^ #image' with: '^ #again' in: original).
	self call: 'list_packages' arguments: (Dictionary new at: 'workspace' put: w; yourself).
	files at: path put: original.
	reply := self call: 'adopt_changes' arguments: (Dictionary new at: 'workspace' put: w; yourself).
	self assert: false equals: (reply at: 'isError').
	self assert: ((self text: reply) includesSubstring: 'returned on disk').
	self assert: ((self text: reply) includesSubstring: 'a notice marked returned says a file came back to that') ]
		ensure: [ self removeFixtureSelector: #mcpBack ]
]

{ #category : #'tests - disk' }
McpEndpointTest >> testAChangeOnDiskIsANoticeRefusesAWriteAndIsTakenInOnTheUsersYes [
	"ADR-035 K.7, K.8 (the administrator's decision D140, K7 (a); slice WS-MV5): with a sources writer whose bases are taken (RecordingFiles), a method a workspace read and then edited on disk is polled before the next call and heads its reply as a notice — changed on disk, by a file on disk, its source on disk, the image unchanged —; a save of it is refused conflict before any effect; image_info lists the file under diverged; adopt_changes asks the user (input_required, the dialog naming the target and the difference), keep takes nothing in, adopt takes the disk's version — the image's method now the file's, nothing differing any more."
	| files path |
	files := RecordingFiles new.
	path := '/sources/Mcp-Server/McpEndpointFixture.class.st'.
	self removeFixtureSelector: #mcpDisk.
	[ | writer w base noticed notice refused info arguments var id asked state kept adopted conflict |
	McpEndpointFixture addSelector: #mcpDisk withMethod: (Compiler compile: 'mcpDisk
	^ #image' in: McpEndpointFixture classified: #checks).
	files at: path put: ((ToolSession on: nil) tonelOfClass: McpEndpointFixture).
	files takeBases.
	writer := SourcesWriterBeside on: '/sources' files: files.
	endpoint stop.
	endpoint := (McpEndpoint on: transport) sourcesWriter: writer; start; yourself.
	w := self open: 'disk'.
	base := self baseOf: #mcpDisk in: w.
	files at: path put: (self replace: '^ #image' with: '^ #disk' in: (files textAt: path)).
	noticed := self call: 'list_packages' arguments: (Dictionary new at: 'workspace' put: w; yourself).
	notice := ((self structured: noticed) at: 'notices' ifAbsent: [ self fail: 'no notices: ', ((Json render: noticed) copyFrom: 1 to: ((Json render: noticed) size min: 600)) ]) detect: [ :each | (each at: 'selector') = 'mcpDisk' ] ifNone: [ nil ].
	self assert: notice notNil.
	self assert: 'methodOnDisk' equals: (notice at: 'change').
	self assert: true equals: (notice at: 'onDisk').
	self assert: ((notice at: 'source') includesSubstring: '^ #disk').
	self assert: ((self text: noticed) includesSubstring: 'changed on disk by a file on disk').
	refused := self save: 'mcpDisk ^ #mine' in: w base: base.
	self assert: 'conflict' equals: (self tagOf: refused).
	self assert: #image equals: McpEndpointFixture new mcpDisk.
	info := self structured: (self call: 'image_info' arguments: Dictionary new).
	self assert: #('Mcp-Server/McpEndpointFixture.class.st') asArray equals: ((info at: 'diverged') collect: [ :each | each at: 'path' ]) asArray.
	capabilities := self asking.
	arguments := Dictionary new at: 'workspace' put: w; yourself.
	id := self nextId.
	self callAsync: 'adopt_changes' arguments: arguments id: id.
	asked := (self awaitResponse: id) at: 'result'.
	self assert: 'input_required' equals: (asked at: 'resultType').
	state := asked at: 'requestState'.
	self assert: (((((asked at: 'inputRequests') at: 'approval') at: 'params') at: 'message') includesSubstring: 'McpEndpointFixture >> mcpDisk').
	self assert: (((((asked at: 'inputRequests') at: 'approval') at: 'params') at: 'message') includesSubstring: '+ ').
	kept := self retryTool: 'adopt_changes' arguments: arguments state: state decision: 'keep'.
	self assert: 'declined' equals: (self tagOf: kept).
	self assert: #image equals: McpEndpointFixture new mcpDisk.
	id := self nextId.
	self callAsync: 'adopt_changes' arguments: arguments id: id.
	adopted := self retryTool: 'adopt_changes' arguments: arguments state: (((self awaitResponse: id) at: 'result') at: 'requestState') decision: 'adopt'.
	self assert: false equals: (adopted at: 'isError').
	self assert: 'adopted' equals: ((((self structured: adopted) at: 'files') at: 1) at: 'state').
	self assert: #disk equals: McpEndpointFixture new mcpDisk.
	self assert: #() asArray equals: ((self structured: (self call: 'image_info' arguments: Dictionary new)) at: 'diverged').
	"After the merge with WS-MV5 (slice WS-MV3b; D143): what was taken in from disk is the writer disk's, another writer's to a workspace's evaluation, as the image's own code is — refused, nothing changed."
	conflict := self evaluate: '[ McpEndpointFixture addSelector: #mcpDisk withMethod: (Compiler compile: ''mcpDisk ^ #evaluated'' in: McpEndpointFixture classified: nil). #replaced ] on: CodeChangeConflict do: [ :error | error return: error messageText asString ]' in: w.
	self assert: ((self text: conflict) includesSubstring: 'McpEndpointFixture >> mcpDisk was changed last by disk').
	self assert: #disk equals: McpEndpointFixture new mcpDisk ]
		ensure: [
			capabilities := nil.
			self removeFixtureSelector: #mcpDisk ]
]

{ #category : #tests }
McpEndpointTest >> testAReadOnlyEndpointTakesWritingOverWhenTheWriterEnds [
	"ADR-035 K.7 (slice WS-MV10): an endpoint whose process serves the project read-only refuses a save readOnly and names the writer in image_info; when the host says this process took writing over but its change journal waits for the image (takingOver), a save is still refused; once it records, the next reply says once that this process writes now — the writer before, the file it changed that this image has not taken in, adopt_changes, the writer's session set aside unrecovered —, image_info answers the new role, a save of that file's class is refused conflict and the file left as it is, and once the file is the image's again the save is written."
	| files path |
	files := RecordingFiles new.
	path := '/sources/Mcp-Server/McpEndpointFixture.class.st'.
	self removeFixtureSelector: #mcpTakeOver.
	[ | writer w base var refused var info reply floor theirs written |
	McpEndpointFixture addSelector: #mcpTakeOver withMethod: (Compiler compile: 'mcpTakeOver
	^ #image' in: McpEndpointFixture classified: #checks).
	files at: path put: ((ToolSession on: nil) tonelOfClass: McpEndpointFixture).
	files takeBases.
	files readOnly: 'process 7 (manytalk mcp, over stdio)'.
	writer := SourcesWriterBeside on: '/sources' files: files.
	endpoint stop.
	endpoint := (McpEndpoint on: transport) sourcesWriter: writer; start; yourself.
	w := self open: 'takeover'.
	base := self baseOf: #mcpTakeOver in: w.
	refused := self save: 'mcpTakeOver ^ #mine' in: w base: base.
	self assert: 'readOnly' equals: (self tagOf: refused).
	info := self structured: (self call: 'image_info' arguments: Dictionary new).
	self assert: 'process 7 (manytalk mcp, over stdio)' equals: (info at: 'readOnly' ifAbsent: [ nil ]).
	"The writer ended without its stop and this process took writing over, the writer's session set aside; its change journal waits for the image: still refused."
	files setAside: 'build/journal/previous/1'.
	files takeOver: true.
	refused := self save: 'mcpTakeOver ^ #mine' in: w base: base.
	self assert: 'readOnly' equals: (self tagOf: refused).
	"What the writer before wrote, which this image never took in; then the journal records."
	theirs := self replace: '^ #image' with: '^ #theirs' in: (files textAt: path).
	files at: path put: theirs.
	files journalStarted.
	reply := self call: 'list_packages' arguments: (Dictionary new at: 'workspace' put: w; yourself).
	floor := (self structured: reply) at: 'floor' ifAbsent: [ self fail: 'no floor in the reply' ].
	self assert: true equals: (floor at: 'writes').
	self assert: 'process 7 (manytalk mcp, over stdio)' equals: (floor at: 'before').
	self assert: #('Mcp-Server/McpEndpointFixture.class.st') asArray equals: (floor at: 'diverged') asArray.
	self assert: ((self text: reply) includesSubstring: 'This process writes the project now').
	self assert: ((self text: reply) includesSubstring: 'adopt_changes').
	self assert: 'build/journal/previous/1' equals: (floor at: 'setAside').
	self assert: ((self text: reply) includesSubstring: 'was not recovered').
	self assert: ((self text: reply) includesSubstring: 'build/journal/previous/1').
	self deny: ((self structured: (self call: 'list_packages' arguments: Dictionary new)) includesKey: 'floor').
	info := self structured: (self call: 'image_info' arguments: Dictionary new).
	self assert: nil equals: (info at: 'readOnly' ifAbsent: [ nil ]).
	self assert: 'process 7 (manytalk mcp, over stdio)' equals: (info at: 'tookOverFrom' ifAbsent: [ nil ]).
	refused := self save: 'mcpTakeOver ^ #mine' in: w base: base.
	self assert: 'conflict' equals: (self tagOf: refused).
	self assert: theirs equals: (files textAt: path).
	self assert: #image equals: McpEndpointFixture new mcpTakeOver.
	"The file is the image's again: the save is written."
	files at: path put: ((ToolSession on: nil) tonelOfClass: McpEndpointFixture).
	self call: 'list_packages' arguments: (Dictionary new at: 'workspace' put: w; yourself).
	written := self save: 'mcpTakeOver ^ #mine' in: w base: base.
	self assert: false equals: (written at: 'isError').
	self assert: ((files textAt: path) includesSubstring: '^ #mine').
	self assert: #mine equals: McpEndpointFixture new mcpTakeOver ]
		ensure: [ self removeFixtureSelector: #mcpTakeOver ]
]

{ #category : #'support - writers' }
McpEndpointTest >> open: aName client: aClientOrNil [
	"Open a workspace named aName for the Claude Code session aClientOrNil (open_workspace's client; slice WS-MV7); its handle."
	| arguments |
	arguments := Dictionary new at: 'name' put: aName; yourself.
	aClientOrNil isNil ifFalse: [ arguments at: 'client' put: aClientOrNil ].
	^ (self structured: (self call: 'open_workspace' arguments: arguments)) at: 'workspace'
]

{ #category : #'support - writers' }
McpEndpointTest >> freshSession [
	"A Claude Code session id of the test's own, a UUID of entropy never used in this image before: the notifier keeps a workspace's session for the image's run (slice WS-MV7), and only a UUID names a session (its review, n1)."
	| hex |
	hex := Hex encode: (SystemEntropy bytes: 16).
	^ (hex copyFrom: 1 to: 8), '-', (hex copyFrom: 9 to: 12), '-', (hex copyFrom: 13 to: 16), '-', (hex copyFrom: 17 to: 20), '-', (hex copyFrom: 21 to: 32)
]

{ #category : #'support - writers' }
McpEndpointTest >> enumOf: anInputRequiredResult [
	"The choices the dialog of an InputRequiredResult offers."
	^ (((((((anInputRequiredResult at: 'inputRequests') at: 'approval') at: 'params') at: 'requestedSchema') at: 'properties') at: 'decision') at: 'enum') asArray
]

{ #category : #'support - writers' }
McpEndpointTest >> dialogTextOf: anInputRequiredResult [
	"The text of the dialog of an InputRequiredResult."
	^ (((anInputRequiredResult at: 'inputRequests') at: 'approval') at: 'params') at: 'message'
]

{ #category : #'tests - writers' }
McpEndpointTest >> testEveryWorkspaceOfOneClaudeCodeSessionIsOneWriter [
	"The administrator's decision D144 (slice WS-MV7): the writer of an MCP change is the Claude Code session that made it, open_workspace's client. Workspace B of session S replaces the version workspace A of S saved, with no dialog, and A's evaluation then replaces B's — the install point compares writers too —; the notices stay the workspace's (A hears of B's change); a workspace of another session, C, is asked and its evaluation refused, and so is one that named no client, D, a writer of its own as before; a placeholder left unexpanded names no session, so two workspaces that pass it are two writers."
	| s a b c d e f |
	s := self freshSession.
	a := self open: 'first' client: s.
	b := self open: 'second' client: s.
	c := self open: 'other' client: self freshSession.
	d := self open: 'plain' client: nil.
	e := self open: 'unexpanded' client: '${CLAUDE_SESSION_ID}'.
	f := self open: 'unexpandedToo' client: '${CLAUDE_SESSION_ID}'.
	#(#mcpOneWriter #mcpPlaceholder) do: [ :each | self removeFixtureSelector: each ].
	[ | saved own notice evaluated asked refused plain placeholder unexpanded |
	capabilities := self asking.
	saved := self save: 'mcpOneWriter ^ 1' in: a base: 'absent'.
	self assert: false equals: (saved at: 'isError').
	own := self save: 'mcpOneWriter ^ 2' in: b base: (self baseOf: #mcpOneWriter in: b).
	self assert: false equals: (own at: 'isError').
	self assert: 2 equals: McpEndpointFixture new mcpOneWriter.
	notice := self call: 'list_packages' arguments: (Dictionary new at: 'workspace' put: a; yourself).
	self assert: (((self structured: notice) at: 'notices') anySatisfy: [ :each | (each at: 'selector') = 'mcpOneWriter' ]).
	evaluated := self change: 'mcpOneWriter ^ 3' by: a.
	self assert: false equals: (evaluated at: 'isError').
	self assert: 3 equals: McpEndpointFixture new mcpOneWriter.
	asked := self call: 'save_method' arguments: (self saveArguments: 'mcpOneWriter ^ 4' in: c base: (self baseOf: #mcpOneWriter in: c)).
	self assert: 'input_required' equals: (asked at: 'resultType').
	refused := self change: 'mcpOneWriter ^ 4' by: c.
	self assert: ((self text: refused) includesSubstring: 'CodeChangeConflict').
	plain := self call: 'save_method' arguments: (self saveArguments: 'mcpOneWriter ^ 5' in: d base: (self baseOf: #mcpOneWriter in: d)).
	self assert: 'input_required' equals: (plain at: 'resultType').
	self assert: 3 equals: McpEndpointFixture new mcpOneWriter.
	placeholder := self save: 'mcpPlaceholder ^ 1' in: e base: 'absent'.
	self assert: false equals: (placeholder at: 'isError').
	unexpanded := self call: 'save_method' arguments: (self saveArguments: 'mcpPlaceholder ^ 2' in: f base: (self baseOf: #mcpPlaceholder in: f)).
	self assert: 'input_required' equals: (unexpanded at: 'resultType').
	self assert: 1 equals: McpEndpointFixture new mcpPlaceholder ]
		ensure: [
			capabilities := nil.
			#(#mcpOneWriter #mcpPlaceholder) do: [ :each | self removeFixtureSelector: each ] ]
]

{ #category : #'support - writers' }
McpEndpointTest >> freshWriterName [
	"A writer name of the test's own for all of one's Claude Code sessions (manytalk mcp --writer; the administrator's decision D146, slice WS-MV8): no session id's shape, never used in this image before, since the notifier keeps a workspace's writer for the image's run."
	^ 'mv8-', (Hex encode: (SystemEntropy bytes: 6))
]

{ #category : #'tests - writers' }
McpEndpointTest >> testOneWriterNameMakesEveryClaudeCodeSessionOneWriter [
	"The administrator's decision D146 (slice WS-MV8): under a writer name (manytalk mcp --writer, the plugin's writer option) every workspace a Claude Code session opens with its client is one writer, Claude Code and the name. Workspace B of session T replaces what workspace A of session S saved, both open at once, with no dialog, and A's evaluation then replaces B's — the install point compares the named writer too —; the notices stay the workspace's (A hears of B's change), open_workspace still answers the workspace's own session and the hook counts that session's workspaces alone; a workspace that named no client, D, is a writer of its own and asked; image_info names the writer."
	| name s t a b d |
	name := self freshWriterName.
	endpoint writerName: name.
	s := self freshSession.
	t := self freshSession.
	a := self open: 'first' client: s.
	b := self open: 'second' client: t.
	d := self open: 'plain' client: nil.
	self removeFixtureSelector: #mcpNamedWriter.
	[ | saved own notice evaluated plain opened hook quiet info |
	capabilities := self asking.
	saved := self save: 'mcpNamedWriter ^ 1' in: a base: 'absent'.
	self assert: false equals: (saved at: 'isError').
	own := self save: 'mcpNamedWriter ^ 2' in: b base: (self baseOf: #mcpNamedWriter in: b).
	self assert: false equals: (own at: 'isError').
	self assert: 2 equals: McpEndpointFixture new mcpNamedWriter.
	hook := self call: 'notices' arguments: (Dictionary new at: 'client' put: s; yourself).
	self assert: ((self text: hook) includesSubstring: '1 change by other writers').
	quiet := self call: 'notices' arguments: (Dictionary new at: 'client' put: t; yourself).
	self assert: '{}' equals: (self text: quiet).
	notice := self call: 'list_packages' arguments: (Dictionary new at: 'workspace' put: a; yourself).
	self assert: (((self structured: notice) at: 'notices') anySatisfy: [ :each | (each at: 'selector') = 'mcpNamedWriter' ]).
	evaluated := self change: 'mcpNamedWriter ^ 3' by: a.
	self assert: false equals: (evaluated at: 'isError').
	self assert: 3 equals: McpEndpointFixture new mcpNamedWriter.
	plain := self call: 'save_method' arguments: (self saveArguments: 'mcpNamedWriter ^ 4' in: d base: (self baseOf: #mcpNamedWriter in: d)).
	self assert: 'input_required' equals: (plain at: 'resultType').
	self assert: 3 equals: McpEndpointFixture new mcpNamedWriter.
	opened := self structured: (self call: 'open_workspace' arguments: (Dictionary new at: 'name' put: 'third'; at: 'client' put: t; yourself)).
	self assert: t equals: (opened at: 'client').
	info := self structured: (self call: 'image_info' arguments: Dictionary new).
	self assert: name equals: (info at: 'writer') ]
		ensure: [
			capabilities := nil.
			self removeFixtureSelector: #mcpNamedWriter ]
]

{ #category : #'tests - writers' }
McpEndpointTest >> testAnotherWriterNameAsksAndNoNameKeepsAWriterPerSession [
	"D146 (slice WS-MV8): the host's writer is a writer name or nothing — empty, absent, the word session (the review's m1) or in a session id's shape it is none —; a workspace opened under another writer name is another writer, asked about the first name's version, its grant worded for its own name; with no name (an empty --writer: D144) each Claude Code session is a writer of its own again — another workspace of the same session unasked, another session asked and offered this session's grant — and the same session's workspace is not the name's writer either."
	| first second s t |
	first := self freshWriterName.
	second := self freshWriterName.
	s := self freshSession.
	t := self freshSession.
	endpoint host: (Dictionary new at: 'writer' put: first; yourself).
	self assert: first equals: endpoint writerName.
	#('' 'session' '8d6e3a52-9c41-4f7e-b2a0-5e1d3c7f9a10' 'two words') do: [ :each |
		endpoint host: (Dictionary new at: 'writer' put: each; yourself).
		self assert: endpoint writerName isNil ].
	endpoint host: Dictionary new.
	self assert: endpoint writerName isNil.
	self should: [ endpoint writerName: 'two words' ] raise: InvalidArgument.
	#(#mcpNamedOther #mcpUnnamed) do: [ :each | self removeFixtureSelector: each ].
	[ | a b c d e saved asked savedToo own other askedToo |
	capabilities := self asking.
	endpoint writerName: first.
	a := self open: 'first' client: s.
	saved := self save: 'mcpNamedOther ^ 1' in: a base: 'absent'.
	self assert: false equals: (saved at: 'isError').
	endpoint writerName: second.
	b := self open: 'second' client: s.
	asked := self call: 'save_method' arguments: (self saveArguments: 'mcpNamedOther ^ 2' in: b base: (self baseOf: #mcpNamedOther in: b)).
	self assert: 'input_required' equals: (asked at: 'resultType').
	self assert: { 'replace'. 'keep'. McpApproval grantWordFor: 'Claude Code ', second } equals: (self enumOf: asked).
	self assert: 1 equals: McpEndpointFixture new mcpNamedOther.
	endpoint writerName: nil.
	c := self open: 'third' client: s.
	d := self open: 'fourth' client: s.
	e := self open: 'fifth' client: t.
	savedToo := self save: 'mcpUnnamed ^ 1' in: c base: 'absent'.
	self assert: false equals: (savedToo at: 'isError').
	own := self save: 'mcpUnnamed ^ 2' in: d base: (self baseOf: #mcpUnnamed in: d).
	self assert: false equals: (own at: 'isError').
	other := self call: 'save_method' arguments: (self saveArguments: 'mcpUnnamed ^ 3' in: e base: (self baseOf: #mcpUnnamed in: e)).
	self assert: 'input_required' equals: (other at: 'resultType').
	self assert: { 'replace'. 'keep'. McpApproval grantWord } equals: (self enumOf: other).
	self assert: 2 equals: McpEndpointFixture new mcpUnnamed.
	askedToo := self call: 'save_method' arguments: (self saveArguments: 'mcpNamedOther ^ 3' in: c base: (self baseOf: #mcpNamedOther in: c)).
	self assert: 'input_required' equals: (askedToo at: 'resultType').
	self assert: 1 equals: McpEndpointFixture new mcpNamedOther ]
		ensure: [
			capabilities := nil.
			#(#mcpNamedOther #mcpUnnamed) do: [ :each | self removeFixtureSelector: each ] ]
]

{ #category : #'tests - writers' }
McpEndpointTest >> testUnderAWriterNameTheGrantIsTheNames [
	"D145 under D146 (slice WS-MV8): the grant offered to a workspace that writes under a writer name is the name's — its word and meaning name Claude Code and the name, in the dialog's enum and text and on the page's board —; given in one session's workspace, it lets another session's workspace under the name replace other writers' versions unasked; the page's record of it names the writer; it lasts while a workspace of the name is open — closing one of two keeps it, closing the last ends it —, and a workspace opened later is asked again."
	| name writer word b c |
	self withPage.
	name := self freshWriterName.
	writer := 'Claude Code ', name.
	word := McpApproval grantWordFor: writer.
	endpoint writerName: name.
	b := self open: 'granted' client: self freshSession.
	c := self open: 'other' client: self freshSession.
	self removeFixtureSelector: #mcpNamedGrant.
	[ | arguments asked granted grants other e again |
	self browserChange: 'mcpNamedGrant ^ 1'.
	capabilities := self asking.
	arguments := self saveArguments: 'mcpNamedGrant ^ 2' in: b base: (self baseOf: #mcpNamedGrant in: b).
	asked := self call: 'save_method' arguments: arguments.
	self assert: 'input_required' equals: (asked at: 'resultType').
	self assert: { 'replace'. 'keep'. word } equals: (self enumOf: asked).
	self assert: ((self dialogTextOf: asked) includesSubstring: (McpApproval grantMeaningFor: writer)).
	self assert: ((self board first at: 7) includes: word).
	granted := self retry: arguments state: (asked at: 'requestState') decision: word.
	self assert: false equals: (granted at: 'isError').
	self assert: 2 equals: McpEndpointFixture new mcpNamedGrant.
	self assert: 1 equals: endpoint grants size.
	self assert: writer equals: (endpoint grants first at: 'writer').
	grants := (listener reference request: #standingGrants) value.
	self assert: 1 equals: grants size.
	self assert: writer equals: (grants first at: 7).
	self browserChange: 'mcpNamedGrant ^ 3'.
	other := self save: 'mcpNamedGrant ^ 4' in: c base: (self baseOf: #mcpNamedGrant in: c).
	self assert: false equals: (other at: 'isError').
	self assert: 4 equals: McpEndpointFixture new mcpNamedGrant.
	self call: 'close_workspace' arguments: (Dictionary new at: 'workspace' put: b; yourself).
	self assert: 1 equals: endpoint grants size.
	self call: 'close_workspace' arguments: (Dictionary new at: 'workspace' put: c; yourself).
	self assert: endpoint grants isEmpty.
	e := self open: 'later' client: self freshSession.
	self browserChange: 'mcpNamedGrant ^ 5'.
	again := self call: 'save_method' arguments: (self saveArguments: 'mcpNamedGrant ^ 6' in: e base: (self baseOf: #mcpNamedGrant in: e)).
	self assert: 'input_required' equals: (again at: 'resultType').
	self assert: 5 equals: McpEndpointFixture new mcpNamedGrant ]
		ensure: [
			capabilities := nil.
			self removeFixtureSelector: #mcpNamedGrant ]
]

{ #category : #'tests - writers' }
McpEndpointTest >> testAWriterNameIsTheSameWriterAfterARestart [
	"D146 and WS-MV7's restore (slice WS-MV8): a change journal entry written under a writer name — its client the name — is the name's after a restart, whatever name the new endpoint was given: a new workspace of another Claude Code session under the same name replaces it with no dialog, its evaluation too, and one under another name is asked."
	| name old selectors |
	name := self freshWriterName.
	old := 'w', (Hex encode: (SystemEntropy bytes: 8)).
	selectors := #(#mcpRestartNamed #mcpRestartNamedToo).
	selectors do: [ :each | self removeFixtureSelector: each ].
	[ | entry b c asked own evaluated |
	endpoint stop.
	selectors do: [ :each |
		McpEndpointFixture addSelector: each withMethod: (Compiler compile: each asString, ' ^ 1' in: McpEndpointFixture classified: nil) ].
	SystemChangeNotifier flush.
	endpoint := McpEndpoint on: transport.
	endpoint start.
	entry := [ :selector | Dictionary new
		at: 'key' put: 'method McpEndpointFixture instance ', selector;
		at: 'writer' put: 'workspace ', old;
		at: 'client' put: name;
		at: 'seq' put: 1;
		at: 'time' put: nil;
		at: 'kind' put: 'methodChanged';
		yourself ].
	endpoint restoreWriters: { entry value: 'mcpRestartNamed'. entry value: 'mcpRestartNamedToo' }.
	endpoint writerName: self freshWriterName.
	c := self open: 'another name' client: self freshSession.
	endpoint writerName: name.
	b := self open: 'the name' client: self freshSession.
	capabilities := self asking.
	asked := self call: 'save_method' arguments: (self saveArguments: 'mcpRestartNamed ^ 2' in: c base: (self baseOf: #mcpRestartNamed in: c)).
	self assert: 'input_required' equals: (asked at: 'resultType').
	self assert: 1 equals: McpEndpointFixture new mcpRestartNamed.
	own := self save: 'mcpRestartNamed ^ 3' in: b base: (self baseOf: #mcpRestartNamed in: b).
	self assert: false equals: (own at: 'isError').
	self assert: 3 equals: McpEndpointFixture new mcpRestartNamed.
	evaluated := self change: 'mcpRestartNamedToo ^ 2' by: b.
	self assert: false equals: (evaluated at: 'isError').
	self assert: 2 equals: McpEndpointFixture new mcpRestartNamedToo ]
		ensure: [
			capabilities := nil.
			selectors do: [ :each | self removeFixtureSelector: each ] ]
]

{ #category : #'tests - writers' }
McpEndpointTest >> testTheSameSessionIsTheSameWriterAfterARestart [
	"D144 and WS-MV3's m5 (slice WS-MV7): after a restart — here a new endpoint over the image, its record of latest writers restored as the host hands it from the change journal, each entry naming the Claude Code session of its line's workspace (client) — a new workspace of that session replaces what its workspace wrote before the restart with no dialog; the same session is asked about an entry that named no session (a workspace of its own) and a tab's (the browser's), its evaluation refused the tab's (the install point's record restored too), and another session is asked about the session's own."
	| s old plain selectors |
	s := self freshSession.
	old := 'w', (Hex encode: (SystemEntropy bytes: 8)).
	plain := 'w', (Hex encode: (SystemEntropy bytes: 8)).
	selectors := #(#mcpRestartOwn #mcpRestartPlain #mcpRestartTab).
	selectors do: [ :each | self removeFixtureSelector: each ].
	[ | entry b own asked tab c other |
	endpoint stop.
	selectors do: [ :each |
		McpEndpointFixture addSelector: each withMethod: (Compiler compile: each asString, ' ^ 1' in: McpEndpointFixture classified: nil) ].
	SystemChangeNotifier flush.
	endpoint := McpEndpoint on: transport.
	endpoint start.
	entry := [ :selector :writer :client | | each |
		each := Dictionary new
			at: 'key' put: 'method McpEndpointFixture instance ', selector;
			at: 'writer' put: writer;
			at: 'seq' put: 1;
			at: 'time' put: nil;
			at: 'kind' put: 'methodChanged';
			yourself.
		client isNil ifFalse: [ each at: 'client' put: client ].
		each ].
	endpoint restoreWriters: {
		entry value: 'mcpRestartOwn' value: 'workspace ', old value: s.
		entry value: 'mcpRestartPlain' value: 'workspace ', plain value: nil.
		entry value: 'mcpRestartTab' value: 'browser session 4' value: nil }.
	b := self open: 'after' client: s.
	capabilities := self asking.
	own := self save: 'mcpRestartOwn ^ 2' in: b base: (self baseOf: #mcpRestartOwn in: b).
	self assert: false equals: (own at: 'isError').
	self assert: 2 equals: McpEndpointFixture new mcpRestartOwn.
	asked := self call: 'save_method' arguments: (self saveArguments: 'mcpRestartPlain ^ 2' in: b base: (self baseOf: #mcpRestartPlain in: b)).
	self assert: 'input_required' equals: (asked at: 'resultType').
	self assert: ((self dialogTextOf: asked) includesSubstring: '(before the restart)').
	tab := self call: 'save_method' arguments: (self saveArguments: 'mcpRestartTab ^ 2' in: b base: (self baseOf: #mcpRestartTab in: b)).
	self assert: 'input_required' equals: (tab at: 'resultType').
	self assert: ((self dialogTextOf: tab) includesSubstring: 'the browser').
	"The install point's record is restored too: an evaluation of the session is refused the tab's version."
	self assert: ((self text: (self change: 'mcpRestartTab ^ 3' by: b)) includesSubstring: 'was changed last by browser session 4').
	self assert: 1 equals: McpEndpointFixture new mcpRestartTab.
	c := self open: 'another' client: self freshSession.
	other := self call: 'save_method' arguments: (self saveArguments: 'mcpRestartOwn ^ 3' in: c base: (self baseOf: #mcpRestartOwn in: c)).
	self assert: 'input_required' equals: (other at: 'resultType').
	self assert: 2 equals: McpEndpointFixture new mcpRestartOwn ]
		ensure: [
			capabilities := nil.
			selectors do: [ :each | self removeFixtureSelector: each ] ]
]

{ #category : #'tests - writers' }
McpEndpointTest >> testTheTabsOfThePageAreOneWriterAndStayAnotherOne [
	"D144's principle for the browser (slice WS-MV7): every tab of the page is one writer, the browser — a change of browser session 3 and one of an evaluation in browser session 5 are the same writer's —, and stays another writer to a workspace: a save over a tab's version asks, the dialog naming the browser, and an evaluation is refused it."
	| b |
	b := self open: 'mine' client: self freshSession.
	self removeFixtureSelector: #mcpTabs.
	[ | asked refused |
	self deny: (SystemChangeNotifier isAnotherWriter: 'browser session 3' than: 'browser session 5').
	self deny: (SystemChangeNotifier isAnotherWriter: 'evaluation in browser session 5' than: 'browser session 3').
	self assert: 'browser' equals: (endpoint writerNameOf: 'evaluation in browser session 5').
	self browserChange: 'mcpTabs ^ 1'.
	ChangeJournal writer: 'evaluation in browser session 98' during: [
		McpEndpointFixture addSelector: #mcpTabs withMethod: (Compiler compile: 'mcpTabs ^ 2' in: McpEndpointFixture classified: nil) ].
	SystemChangeNotifier flush.
	capabilities := self asking.
	asked := self call: 'save_method' arguments: (self saveArguments: 'mcpTabs ^ 3' in: b base: (self baseOf: #mcpTabs in: b)).
	self assert: 'input_required' equals: (asked at: 'resultType').
	self assert: ((self dialogTextOf: asked) includesSubstring: 'the browser (session 98)').
	refused := self change: 'mcpTabs ^ 4' by: b.
	self assert: ((self text: refused) includesSubstring: 'CodeChangeConflict').
	self assert: 2 equals: McpEndpointFixture new mcpTabs ]
		ensure: [
			capabilities := nil.
			self removeFixtureSelector: #mcpTabs ]
]

{ #category : #'tests - grants' }
McpEndpointTest >> testAGrantLetsOneSessionReplaceOtherWritersVersionsUnasked [
	"The administrator's decision D145 (slice WS-MV7): the approval of an overwrite asked for a Claude Code session offers a third choice, replace and don't ask again for this session, in the dialog and in the page; the dialog's answer grants it — the write applied, the grant listed in the page —; the session's later writes over other writers' versions are applied unasked, the notices' gate still first; the image's own code still asks; another session is still asked; an approval for a workspace that named no session offers no grant; the page's Revoke, from a live tab alone, ends it and the next write asks again; a grant the page gives is the page's; a restart — a new endpoint — knows none."
	| s fixed var b c d |
	self withPage.
	s := self freshSession.
	fixed := McpEndpointFixture >> #fixed.
	b := self open: 'granted' client: s.
	c := self open: 'other' client: self freshSession.
	d := self open: 'plain' client: nil.
	#(#mcpGranted #mcpGrantedToo) do: [ :each | self removeFixtureSelector: each ].
	[ | var arguments asked granted grants gated later too image other plain number again paged restarted |
	self browserChange: 'mcpGranted ^ 1'.
	self browserChange: 'mcpGrantedToo ^ 1'.
	capabilities := self asking.
	arguments := self saveArguments: 'mcpGranted ^ 2' in: b base: (self baseOf: #mcpGranted in: b).
	asked := self call: 'save_method' arguments: arguments.
	self assert: 'input_required' equals: (asked at: 'resultType').
	self assert: { 'replace'. 'keep'. McpApproval grantWord } equals: (self enumOf: asked).
	self assert: ((self dialogTextOf: asked) includesSubstring: McpApproval grantWord).
	self assert: ((self board first at: 7) includes: McpApproval grantWord).
	granted := self retry: arguments state: (asked at: 'requestState') decision: McpApproval grantWord.
	self assert: false equals: (granted at: 'isError').
	self assert: 2 equals: McpEndpointFixture new mcpGranted.
	self assert: 1 equals: endpoint grants size.
	grants := (listener reference request: #standingGrants) value.
	self assert: 1 equals: grants size.
	self assert: s equals: (grants first at: 2).
	self assert: 'the dialog' equals: (grants first at: 4).
	self browserChange: 'mcpGranted ^ 3'.
	gated := self save: 'mcpGranted ^ 4' in: b base: ((self structured: granted) at: 'base').
	self assert: 'dependenciesChanged' equals: (self tagOf: gated).
	later := self save: 'mcpGranted ^ 4' in: b base: (self baseOf: #mcpGranted in: b).
	self assert: false equals: (later at: 'isError').
	self assert: 4 equals: McpEndpointFixture new mcpGranted.
	too := self save: 'mcpGrantedToo ^ 2' in: b base: (self baseOf: #mcpGrantedToo in: b).
	self assert: false equals: (too at: 'isError').
	self assert: 2 equals: McpEndpointFixture new mcpGrantedToo.
	image := self call: 'save_method' arguments: (self saveArguments: 'fixed ^ 0' in: b base: (self baseOf: #fixed in: b)).
	self assert: 'input_required' equals: (image at: 'resultType').
	self assert: (McpEndpointFixture >> #fixed) == fixed.
	other := self call: 'save_method' arguments: (self saveArguments: 'mcpGranted ^ 5' in: c base: (self baseOf: #mcpGranted in: c)).
	self assert: 'input_required' equals: (other at: 'resultType').
	self assert: { 'replace'. 'keep'. McpApproval grantWord } equals: (self enumOf: other).
	plain := self call: 'save_method' arguments: (self saveArguments: 'mcpGranted ^ 6' in: d base: (self baseOf: #mcpGranted in: d)).
	self assert: #('replace' 'keep') asArray equals: (self enumOf: plain).
	self assert: 4 equals: McpEndpointFixture new mcpGranted.
	number := (endpoint grants first) at: 'number'.
	self assert: #refused equals: ((listener reference request: #revokeGrant:presenting: withArguments: { number. 'notalivetab' }) value).
	self assert: 1 equals: endpoint grants size.
	self assert: #taken equals: ((listener reference request: #revokeGrant:presenting: withArguments: { number. ToolSessionListenerFixture liveTabId }) value).
	1 to: 5 do: [ :i | endpoint serveSlice ].
	self assert: endpoint grants isEmpty.
	self assert: (listener reference request: #standingGrants) value isEmpty.
	self browserChange: 'mcpGranted ^ 7'.
	arguments := self saveArguments: 'mcpGranted ^ 8' in: b base: (self baseOf: #mcpGranted in: b).
	again := self call: 'save_method' arguments: arguments.
	self assert: 'input_required' equals: (again at: 'resultType').
	"The newest approval on the board, again's (the image's code, C's and D's still wait there)."
	paged := self board last.
	self assert: 'save_method' equals: (paged at: 5).
	self assert: #taken equals: (self pageAnswers: (paged at: 1) decision: #grant).
	self assert: false equals: ((self retry: arguments state: (again at: 'requestState') decision: 'keep') at: 'isError').
	self assert: 8 equals: McpEndpointFixture new mcpGranted.
	self assert: 'browser session 7' equals: (endpoint grants first at: 'by').
	endpoint stop.
	listener close.
	self withPage.
	b := self open: 'restarted' client: s.
	self browserChange: 'mcpGranted ^ 9'.
	restarted := self call: 'save_method' arguments: (self saveArguments: 'mcpGranted ^ 10' in: b base: (self baseOf: #mcpGranted in: b)).
	self assert: 'input_required' equals: (restarted at: 'resultType').
	self assert: endpoint grants isEmpty.
	self assert: 9 equals: McpEndpointFixture new mcpGranted ]
		ensure: [
			capabilities := nil.
			#(#mcpGranted #mcpGrantedToo) do: [ :each | self removeFixtureSelector: each ] ]
]

{ #category : #'tests - grants' }
McpEndpointTest >> testUnderTheBrowserSettingTheGrantIsGivenInThePageAlone [
	"D145 under --approve-in browser (slice WS-MV7): the dialog offers continue and keep and no grant, and the grant's word sent to it anyway writes nothing; the page offers the grant and its answer grants it, the model's repeated call applied; the grant is the session's, every workspace of it, and lasts while the session has a workspace open: closing one of two keeps it, closing the last ends it, withdrawn from the page."
	| s b b2 |
	self withPage.
	endpoint approveIn: #browser.
	s := self freshSession.
	b := self open: 'granted' client: s.
	b2 := self open: 'also' client: s.
	self removeFixtureSelector: #mcpPageGrant.
	[ | arguments var asked refused number applied later |
	self browserChange: 'mcpPageGrant ^ 1'.
	capabilities := self asking.
	arguments := self saveArguments: 'mcpPageGrant ^ 2' in: b base: (self baseOf: #mcpPageGrant in: b).
	asked := self call: 'save_method' arguments: arguments.
	self assert: #('continue' 'keep') asArray equals: (self enumOf: asked).
	refused := self retry: arguments state: (asked at: 'requestState') decision: McpApproval grantWord.
	self assert: 'declined' equals: (self tagOf: refused).
	self assert: endpoint grants isEmpty.
	self assert: 1 equals: McpEndpointFixture new mcpPageGrant.
	asked := self call: 'save_method' arguments: arguments.
	number := self board first at: 1.
	self assert: ((self board first at: 7) includes: McpApproval grantWord).
	self assert: #taken equals: (self pageAnswers: number decision: #grant).
	applied := self call: 'save_method' arguments: arguments.
	self assert: false equals: (applied at: 'isError').
	self assert: 2 equals: McpEndpointFixture new mcpPageGrant.
	self assert: 'browser session 7' equals: (endpoint grants first at: 'by').
	self browserChange: 'mcpPageGrant ^ 3'.
	later := self save: 'mcpPageGrant ^ 4' in: b2 base: (self baseOf: #mcpPageGrant in: b2).
	self assert: false equals: (later at: 'isError').
	self assert: 4 equals: McpEndpointFixture new mcpPageGrant.
	self call: 'close_workspace' arguments: (Dictionary new at: 'workspace' put: b; yourself).
	self assert: 1 equals: endpoint grants size.
	self call: 'close_workspace' arguments: (Dictionary new at: 'workspace' put: b2; yourself).
	self assert: endpoint grants isEmpty.
	self assert: (listener reference request: #standingGrants) value isEmpty ]
		ensure: [
			capabilities := nil.
			self removeFixtureSelector: #mcpPageGrant ]
]

{ #category : #'tests - grants' }
McpEndpointTest >> testAKeepStandsBeforeTheGrant [
	"The review of slice WS-MV7, M1 (its probe): two approvals of one session pending, the user grants on one and keeps on the other — the dialog's keep on its retry, and the page's keep found by the model's repeated call —: the kept write is declined, nothing written, and its approval leaves the page; a question asked before the grant and unanswered is applied under it, withdrawn from the page."
	| s b b2 |
	self withPage.
	s := self freshSession.
	b := self open: 'one' client: s.
	b2 := self open: 'two' client: s.
	#(#mcpKeepA #mcpKeepB #mcpKeepC #mcpKeepD #mcpKeepE) do: [ :each | self removeFixtureSelector: each ].
	[ | argsA argsB askedA askedB kept argsC argsD argsE pendingC pendingD pendingE declined withdrawn |
	#('mcpKeepA ^ 1' 'mcpKeepB ^ 1' 'mcpKeepC ^ 1' 'mcpKeepD ^ 1' 'mcpKeepE ^ 1') do: [ :each | self browserChange: each ].
	capabilities := self asking.
	argsA := self saveArguments: 'mcpKeepA ^ 2' in: b base: (self baseOf: #mcpKeepA in: b).
	askedA := self call: 'save_method' arguments: argsA.
	argsB := self saveArguments: 'mcpKeepB ^ 2' in: b2 base: (self baseOf: #mcpKeepB in: b2).
	askedB := self call: 'save_method' arguments: argsB.
	self assert: 'input_required' equals: (askedB at: 'resultType').
	self assert: false equals: ((self retry: argsA state: (askedA at: 'requestState') decision: McpApproval grantWord) at: 'isError').
	self assert: 1 equals: endpoint grants size.
	kept := self retry: argsB state: (askedB at: 'requestState') decision: 'keep'.
	self assert: 'declined' equals: (self tagOf: kept).
	self assert: 1 equals: McpEndpointFixture new mcpKeepB.
	1 to: 5 do: [ :i | endpoint serveSlice ].
	self assert: self board isEmpty.
	"The page's keep, found by the model's repeated call (a client without the dialog); and an unanswered question the grant now covers."
	endpoint revokeGrant: (endpoint grants first at: 'number') by: nil.
	capabilities := nil.
	argsC := self saveArguments: 'mcpKeepC ^ 2' in: b base: (self baseOf: #mcpKeepC in: b).
	pendingC := self call: 'save_method' arguments: argsC.
	self assert: 'approvalPending' equals: (self tagOf: pendingC).
	argsD := self saveArguments: 'mcpKeepD ^ 2' in: b2 base: (self baseOf: #mcpKeepD in: b2).
	pendingD := self call: 'save_method' arguments: argsD.
	self assert: 'approvalPending' equals: (self tagOf: pendingD).
	argsE := self saveArguments: 'mcpKeepE ^ 2' in: b2 base: (self baseOf: #mcpKeepE in: b2).
	pendingE := self call: 'save_method' arguments: argsE.
	self assert: 'approvalPending' equals: (self tagOf: pendingE).
	self assert: #taken equals: (self pageAnswers: (((self structured: pendingC) at: 'error') at: 'approval') decision: #grant).
	self assert: false equals: ((self call: 'save_method' arguments: argsC) at: 'isError').
	self assert: 1 equals: endpoint grants size.
	self assert: #taken equals: (self pageAnswers: (((self structured: pendingD) at: 'error') at: 'approval') decision: #no).
	declined := self call: 'save_method' arguments: argsD.
	self assert: 'declined' equals: (self tagOf: declined).
	self assert: 1 equals: McpEndpointFixture new mcpKeepD.
	1 to: 5 do: [ :i | endpoint serveSlice ].
	self assert: 1 equals: self board size.
	withdrawn := self call: 'save_method' arguments: argsE.
	self assert: false equals: (withdrawn at: 'isError').
	self assert: 2 equals: McpEndpointFixture new mcpKeepE.
	1 to: 5 do: [ :i | endpoint serveSlice ].
	self assert: self board isEmpty ]
		ensure: [
			capabilities := nil.
			#(#mcpKeepA #mcpKeepB #mcpKeepC #mcpKeepD #mcpKeepE) do: [ :each | self removeFixtureSelector: each ] ]
]

{ #category : #'tests - writers' }
McpEndpointTest >> testImageInfoNamesNoWorkspacesClient [
	"The review of slice WS-MV7, m2 (its probe): image_info lists the workspaces without their clients, so that no session's id — which names its writer — reaches another session's model; open_workspace answers the workspace's own."
	| s1 s2 opened info |
	s1 := self freshSession.
	s2 := self freshSession.
	opened := self structured: (self call: 'open_workspace' arguments: (Dictionary new at: 'name' put: 'a'; at: 'client' put: s1; yourself)).
	self assert: s1 equals: (opened at: 'client').
	self open: 'b' client: s2.
	info := self structured: (self call: 'image_info' arguments: Dictionary new).
	self assert: 2 equals: (info at: 'workspaces') size.
	self deny: ((info at: 'workspaces') anySatisfy: [ :each | each includesKey: 'client' ]).
	self deny: ((Json render: info) includesSubstring: s1)
]

{ #category : #'tests - writers' }
McpEndpointTest >> testOnlyASessionIdNamesASession [
	"The review of slice WS-MV7, n1 (its probe): only a UUID, a Claude Code session id's shape, names a session; two workspaces that pass $CLAUDE_SESSION_ID without braces, or unknown, are writers of their own and ask each other."
	#('$CLAUDE_SESSION_ID' 'unknown') do: [ :client | | e f |
		e := self open: 'x' client: client.
		f := self open: 'y' client: client.
		self removeFixtureSelector: #mcpNoSession.
		[ | other |
		capabilities := self asking.
		self assert: false equals: ((self save: 'mcpNoSession ^ 1' in: e base: 'absent') at: 'isError').
		other := self call: 'save_method' arguments: (self saveArguments: 'mcpNoSession ^ 2' in: f base: (self baseOf: #mcpNoSession in: f)).
		self assert: 'input_required' equals: (other at: 'resultType').
		self assert: #('replace' 'keep') asArray equals: (self enumOf: other) ]
			ensure: [
				capabilities := nil.
				self removeFixtureSelector: #mcpNoSession ] ].
	self assert: (McpEndpoint isSessionId: '8d6e3a52-9c41-4f7e-b2a0-5e1d3c7f9a10').
	self deny: (McpEndpoint isSessionId: '8d6e3a52-9c41-4f7e-b2a0-5e1d3c7f9a1').
	self deny: (McpEndpoint isSessionId: '8d6e3a52x9c41-4f7e-b2a0-5e1d3c7f9a10').
	self deny: (McpEndpoint isSessionId: '8d6e3a52-9c41-4f7e-b2a0-5e1d3c7f9a1g')
]

{ #category : #'tests - grants' }
McpEndpointTest >> testAnApprovalOfTheImagesCodeAloneOffersNoGrant [
	"The review of slice WS-MV7, n2 (its probe): an approval whose only target is the image's own code offers replace and keep alone, since no grant covers it; one over a tab's version beside it offers the grant."
	| b |
	b := self open: 'img' client: self freshSession.
	capabilities := self asking.
	[ | asked |
	asked := self call: 'save_method' arguments: (self saveArguments: 'fixed ^ 0' in: b base: (self baseOf: #fixed in: b)).
	self assert: 'input_required' equals: (asked at: 'resultType').
	self assert: #('replace' 'keep') asArray equals: (self enumOf: asked).
	self deny: ((self dialogTextOf: asked) includesSubstring: McpApproval grantWord) ]
		ensure: [ capabilities := nil ]
]

{ #category : #'tests - writers' }
McpEndpointTest >> testAWorkspaceIsBoundToTheSessionTheHookNamed [
	"The review of slice WS-MV7, m3: over stdio the plugin's prompt hook names the channel's Claude Code session through notices — Claude Code's own ${session_id}, which the model does not write —; a workspace opened after it whose client differs — a forked session copying its parent's id from the conversation — is a writer of its own, told so (clientRefused), and asked about the parent's code; one opened with the hook's id is the session's."
	| parent fork early |
	parent := self freshSession.
	fork := self freshSession.
	early := self open: 'parent' client: parent.
	self removeFixtureSelector: #mcpBound.
	[ | opened forked asked own mine |
	capabilities := self asking.
	self assert: false equals: ((self save: 'mcpBound ^ 1' in: early base: 'absent') at: 'isError').
	self call: 'notices' arguments: (Dictionary new at: 'client' put: fork; yourself).
	opened := self structured: (self call: 'open_workspace' arguments: (Dictionary new at: 'name' put: 'copied'; at: 'client' put: parent; yourself)).
	forked := opened at: 'workspace'.
	self assert: nil equals: (opened at: 'client').
	self assert: true equals: (opened at: 'clientRefused').
	asked := self call: 'save_method' arguments: (self saveArguments: 'mcpBound ^ 2' in: forked base: (self baseOf: #mcpBound in: forked)).
	self assert: 'input_required' equals: (asked at: 'resultType').
	own := self open: 'fork' client: fork.
	self assert: false equals: ((self save: 'mcpOwnBound ^ 1' in: own base: 'absent') at: 'isError').
	mine := self open: 'forkToo' client: fork.
	self assert: false equals: ((self save: 'mcpOwnBound ^ 2' in: mine base: (self baseOf: #mcpOwnBound in: mine)) at: 'isError') ]
		ensure: [
			capabilities := nil.
			#(#mcpBound #mcpOwnBound) do: [ :each | self removeFixtureSelector: each ] ]
]

{ #category : #'tests - writers' }
McpEndpointTest >> testTheBindingMovesWithTheSessionTheHookNames [
	"The re-check of slice WS-MV7, m5: the hook names session A, then — after /clear or a /resume inside the same Claude Code process — session B; the binding is the latest: a workspace B opens is B's, and the hook counts its notices; one opened with A after the switch is refused its client; the workspace A opened before stays A's writer, so that B's save over A's code asks."
	| a b |
	a := self freshSession.
	b := self freshSession.
	self removeFixtureSelector: #mcpMoved.
	[ | first second late counted asked |
	capabilities := self asking.
	self call: 'notices' arguments: (Dictionary new at: 'client' put: a; yourself).
	first := self open: 'first' client: a.
	self assert: false equals: ((self save: 'mcpMoved ^ 1' in: first base: 'absent') at: 'isError').
	self call: 'notices' arguments: (Dictionary new at: 'client' put: b; yourself).
	second := self structured: (self call: 'open_workspace' arguments: (Dictionary new at: 'name' put: 'second'; at: 'client' put: b; yourself)).
	self assert: b equals: (second at: 'client').
	self assert: false equals: (second at: 'clientRefused').
	late := self structured: (self call: 'open_workspace' arguments: (Dictionary new at: 'name' put: 'late'; at: 'client' put: a; yourself)).
	self assert: true equals: (late at: 'clientRefused').
	asked := self call: 'save_method' arguments: (self saveArguments: 'mcpMoved ^ 2' in: (second at: 'workspace') base: (self baseOf: #mcpMoved in: (second at: 'workspace'))).
	self assert: 'input_required' equals: (asked at: 'resultType').
	self assert: false equals: ((self save: 'mcpMoved ^ 3' in: first base: (self baseOf: #mcpMoved in: first)) at: 'isError').
	counted := self call: 'notices' arguments: (Dictionary new at: 'client' put: b; yourself).
	self assert: ((self text: counted) includesSubstring: '1 change') ]
		ensure: [
			capabilities := nil.
			self removeFixtureSelector: #mcpMoved ]
]

{ #category : #'tests - browser tools' }
McpEndpointTest >> testTheBrowserToolsKeepTheirPortAndTokenAndGiveWayToAFreePortWhenTheirsIsTaken [
	"Slice WS-MC5 (0.7.0's walkthrough, D160) and its review (S1): manytalk mcp's browser tools start on the port and under the page's token the host keeps across the image's restarts (McpStdio browserToolsOn:token:writer:fallBack:), so that a tab opened before reconnects to the next image by itself — a port freed is bound again under the kept token —; a kept port another listener holds gives way to a free one under a fresh token (the tab's reconnection, its token among it, may have reached that listener), whose URL the host then opens the browser on; a port the command named at the first start, held, fails the start (NetError), as it always did."
	| token holder var port |
	token := '00112233445566778899aabbccddeeff'.
	holder := McpStdio browserToolsOn: 0 token: nil writer: nil fallBack: false.
	port := holder port.
	[ | moved |
	self should: [ McpStdio browserToolsOn: port token: token writer: nil fallBack: false ] raise: NetError.
	moved := McpStdio browserToolsOn: port token: token writer: nil fallBack: true.
	[ self deny: port = moved port.
	self deny: token = moved token text.
	self assert: 32 equals: moved token text size ]
		ensure: [ moved shutDown ] ]
		ensure: [ holder shutDown ].
	[ | again |
	again := McpStdio browserToolsOn: port token: token writer: nil fallBack: true.
	[ self assert: port equals: again port.
	self assert: ('http://127.0.0.1:', port printString, '/?token=', token) equals: again url ]
		ensure: [ again shutDown ] ] value
]

{ #category : #'tests - code' }
McpEndpointTest >> testAWriteWithoutItsBaseIsToldTheStringAbsent [
	"Slice WS-MC5 (0.7.0's walkthrough, D160): without the plugin's skills a session read save_method's 'absent for a new method' as leave base out and met badRequest. The texts of the writes that make their target — save_method, define_class, define_package — name the string ""absent"", in quotes; a write that leaves base out is refused before any effect, naming the reader whose base it takes and, where the target may be new, the string ""absent""; remove_method's refusal names its reader alone. Nothing is saved."
	| tools handle var refused |
	tools := ((self respond: 'tools/list' params: Dictionary new) at: 'result') at: 'tools'.
	#('save_method' 'define_class' 'define_package') do: [ :name | | tool |
		tool := tools detect: [ :each | (each at: 'name') = name ].
		self assert: ((tool at: 'description') includesSubstring: 'the string "absent"').
		self assert: (((((tool at: 'inputSchema') at: 'properties') at: 'base') at: 'description') includesSubstring: '"absent"') ].
	handle := self open: 'base'.
	[ refused := self call: 'save_method' arguments: ((self saveArguments: 'mcpNoBase ^ 1' in: handle base: nil) removeKey: 'base'; yourself).
	self assert: true equals: (refused at: 'isError').
	self assert: 'badRequest' equals: (self tagOf: refused).
	self assert: ((self text: refused) includesSubstring: 'save_method needs the argument base: the base method_source answered, or the string "absent"').
	self deny: (McpEndpointFixture includesSelector: #mcpNoBase).
	refused := self call: 'define_package' arguments: (Dictionary new at: 'workspace' put: handle; at: 'name' put: 'Mcp-NoBase'; yourself).
	self assert: ((self text: refused) includesSubstring: 'the base list_packages answered, or the string "absent"').
	refused := self call: 'remove_method' arguments: (Dictionary new at: 'workspace' put: handle; at: 'class' put: 'McpEndpointFixture'; at: 'side' put: 'instance'; at: 'selector' put: 'mcpNoBase'; yourself).
	self assert: ((self text: refused) includesSubstring: 'remove_method needs the argument base: the base method_source answered').
	self deny: ((self text: refused) includesSubstring: 'absent') ]
		ensure: [ self removeFixtureSelector: #mcpNoBase ]
]

{ #category : #'support - waiting' }
McpEndpointTest >> waitingInbox [
	"A queue of the host's lines for the endpoint's own loop (slice WS-K89), watched by this process — the endpoint's —, the endpoint's backstop an hour and ending its wait: on the reference executor's virtual clock a wait ends at a signal or, once nothing else can run, at a deadline or the backstop, which loopOver:until: refuses. With it the queue begun, on which the loop says that it is about to wait."
	| inbox |
	begun := SharedQueue new: 4.
	inbox := SharedQueue new: 16.
	inbox watchPuts.
	endpoint backstopMillis: 3600000.
	endpoint backstopEnds: true.
	^ inbox
]

{ #category : #'support - waiting' }
McpEndpointTest >> loopOver: anInbox until: aBlock [
	"The endpoint's own loop over anInbox — serveFrom:'s round (serveRoundOf:) and, when it found nothing to do, its wait (awaitEventAfter:over:) — until aBlock answers true after a round: every wait ended at a signal, none at a deadline or the backstop, and no wake was missed (slice WS-K89), so the input the test started signalled the endpoint. Answers how many waits there were. Before the first wait it says so on begun: what a test starts from outside waits for that and for no time, so that it finds the loop waiting, or about to, however late the loop began. Its signal is counted from before the round that found nothing, and ends the wait also where it comes first."
	| var waits |
	waits := 0.
	1 to: 2000 do: [ :round | | epoch outcome |
		epoch := Processor eventCount.
		outcome := endpoint serveRoundOf: anInbox.
		self deny: outcome == #ended description: 'the input ended'.
		aBlock value ifTrue: [
			self assert: 0 equals: endpoint missedWakes.
			^ waits ].
		outcome == #idle ifTrue: [ | before after |
			before := endpoint wakeCounts.
			waits = 0 ifTrue: [ begun nextPut: #waits ].
			endpoint awaitEventAfter: epoch over: anInbox.
			after := endpoint wakeCounts.
			waits := waits + 1.
			self assert: (before at: 2) = (after at: 2) description: 'a wait ended at a deadline: ', self state.
			self assert: (before at: 3) = (after at: 3) description: 'a wait ended at the backstop: ', self state ] ].
	self fail: 'the awaited condition never held: ', self state
]

{ #category : #'tests - waiting' }
McpEndpointTest >> testTheLoopWaitsForTheHostsLine [
	"M0 (slice WS-K89; D189): the loop finds nothing to do and waits; a line the host puts then signals it, and it answers."
	| inbox reference line waiting |
	inbox := self waitingInbox.
	reference := inbox reference.
	line := Json render: (Dictionary new at: 'jsonrpc' put: '2.0'; at: 'id' put: 4711; at: 'method' put: 'server/discover'; at: 'params' put: (Dictionary new at: '_meta' put: self meta; yourself); yourself).
	waiting := begun reference.
	[ Task execute: [ (SharedQueue on: waiting) next. (SharedQueue on: reference) nextPut: line ].
	self assert: (self loopOver: inbox until: [ (transport responseTo: 4711) notNil ]) >= 1 ]
		ensure: [ inbox unwatchPuts ]
]

{ #category : #'tests - waiting' }
McpEndpointTest >> testTheLoopEndsAtTheInputsEnd [
	"Slice WS-K89: the end of the input, put while the loop waits, signals it, and the round answers false."
	| inbox reference waiting var epoch var ended |
	inbox := self waitingInbox.
	reference := inbox reference.
	ended := false.
	waiting := begun reference.
	[ Task execute: [ (SharedQueue on: waiting) next. (SharedQueue on: reference) nextPut: McpWorkspace endMark ].
	epoch := Processor eventCount.
	self assert: #idle equals: (endpoint serveRoundOf: inbox).
	begun nextPut: #waits.
	endpoint awaitEventAfter: epoch over: inbox.
	1 to: 100 do: [ :round | ended ifFalse: [ ended := (endpoint serveFrom: inbox) not ] ].
	"The round that took the end mark answered false: one wait before it, ended by the signal."
	self assert: ended.
	self assert: 1 equals: (endpoint wakeCounts at: 1).
	self assert: #(0 0) asArray equals: (endpoint wakeCounts copyFrom: 2 to: 3) ]
		ensure: [ inbox unwatchPuts ]
]

{ #category : #'tests - waiting' }
McpEndpointTest >> testTheLoopWaitsForTheTranscript [
	"Slice WS-K89: what another process writes to the Transcript reaches the endpoint's buffer by a signal, not by a look every 20 ms."
	| inbox waiting |
	inbox := self waitingInbox.
	waiting := begun reference.
	[ Task execute: [ (SharedQueue on: waiting) next. Transcript show: 'mcp wake k89' ].
	self assert: (self loopOver: inbox until: [ (endpoint transcriptBuffer textSince: 0) includesSubstring: 'mcp wake k89' ]) >= 1 ]
		ensure: [ inbox unwatchPuts ]
]

{ #category : #'tests - waiting' }
McpEndpointTest >> testTheLoopWaitsForAChangeRecordAndANotice [
	"Slice WS-K89: another writer's change of a method a workspace read comes as a change record and as the workspace's notice, each a put that signals the endpoint."
	self removeFixtureSelector: #mcpWakeNotice.
	[ | handle inbox waiting |
	self browserChange: 'mcpWakeNotice ^ 1'.
	handle := self open: 'wake'.
	self sourceOf: #mcpWakeNotice in: handle.
	inbox := self waitingInbox.
	waiting := begun reference.
	[ Task execute: [
		(SharedQueue on: waiting) next.
		ChangeJournal writer: 'browser session 99' during: [
			McpEndpointFixture addSelector: #mcpWakeNotice withMethod: (Compiler compile: 'mcpWakeNotice ^ 2' in: McpEndpointFixture classified: nil) ] ].
	self assert: (self loopOver: inbox until: [ (endpoint workspaceAt: handle) hasPendingNotices ]) >= 1 ]
		ensure: [ inbox unwatchPuts ] ]
		ensure: [ self removeFixtureSelector: #mcpWakeNotice ]
]

{ #category : #'tests - waiting' }
McpEndpointTest >> testTheLoopWaitsForAWorkspacesReply [
	"Slice WS-K89: a call sent to a workspace's session is answered when its reply's put on the outbox signals the endpoint."
	| handle inbox |
	handle := self open: 'reply'.
	inbox := self waitingInbox.
	[ self callAsync: 'evaluate' arguments: (Dictionary new at: 'workspace' put: handle; at: 'source' put: '3 + 4'; yourself) id: 4712.
	self loopOver: inbox until: [ (transport responseTo: 4712) notNil ].
	self assert: '7' equals: ((self structured: ((transport responseTo: 4712) at: 'result')) at: 'printString') ]
		ensure: [ inbox unwatchPuts ]
]

{ #category : #'tests - waiting' }
McpEndpointTest >> testTheLoopHandsACancelWhenTheEvaluationsPidIsRecorded [
	"Slice WS-K89: the client's cancel of an evaluation that may not have begun. It is handed at once since slice WS-LIM — it used to wait until the evaluator had recorded the turn's pid, whence the name —, whatever the turn has done by then: not begun, begun, or just written its pid. The evaluation sleeps two hours, past the endpoint's backstop, so that only the cancel can end it in time, and the pid is cleared."
	| handle inbox |
	handle := self open: 'cancel'.
	inbox := self waitingInbox.
	[ self callAsync: 'evaluate' arguments: (Dictionary new at: 'workspace' put: handle; at: 'source' put: 'SystemClock sleepMillis: 7200000. 1'; at: 'timeoutSeconds' put: 1500; yourself) id: 4713.
	self send: (Dictionary new at: 'jsonrpc' put: '2.0'; at: 'method' put: 'notifications/cancelled'; at: 'params' put: (Dictionary new at: 'requestId' put: 4713; at: 'reason' put: 'the test'; yourself); yourself).
	self loopOver: inbox until: [ endpoint isQuiet and: [ (endpoint workspaceAt: handle) evaluationPid isNil ] ].
	self assert: (transport responseTo: 4713) isNil ]
		ensure: [ inbox unwatchPuts ]
]

{ #category : #'tests - waiting' }
McpEndpointTest >> testTheLoopForgetsAClosedWorkspaceWhenItsFrontProcessEnds [
	"Slice WS-K89: a closed workspace's front process retires; its settlement, which the endpoint watches (Future >> watchSettlement), signals the endpoint, which forgets the workspace — no wait for the grace's deadline."
	| handle inbox |
	handle := self open: 'closing'.
	inbox := self waitingInbox.
	[ self callAsync: 'close_workspace' arguments: (Dictionary new at: 'workspace' put: handle; yourself) id: 4714.
	self loopOver: inbox until: [ (transport responseTo: 4714) notNil and: [ endpoint closingCount = 0 ] ] ]
		ensure: [ inbox unwatchPuts ]
]

{ #category : #'tests - waiting' }
McpEndpointTest >> testTheLoopTakesThePagesAnswerBySignal [
	"Slice WS-K89 (D142's page): the page's answer to an approval, which the listener puts on the endpoint's queue while the loop waits, signals the endpoint, which decides the approval for the model's retry."
	| a b |
	self withPage.
	a := self open: 'theirs'.
	b := self open: 'mine'.
	self removeFixtureSelector: #mcpWakePage.
	[ | first number listenerReference inbox waiting |
	self browserChange: 'mcpWakePage ^ 1'.
	first := self call: 'save_method' arguments: (self saveArguments: 'mcpWakePage ^ 2' in: b base: (self baseOf: #mcpWakePage in: b)).
	number := ((self structured: first) at: 'error') at: 'approval'.
	inbox := self waitingInbox.
	listenerReference := listener reference.
	waiting := begun reference.
	[ Task execute: [
		(SharedQueue on: waiting) next.
		(listenerReference request: #answerApproval:decision:presenting: withArguments: { number. #yes. ToolSessionListenerFixture liveTabId }) value ].
	self assert: (self loopOver: inbox until: [ (endpoint approvalNumbered: number) decision == #yes ]) >= 1 ]
		ensure: [ inbox unwatchPuts ] ]
		ensure: [ self removeFixtureSelector: #mcpWakePage ]
]

{ #category : #'tests - waiting' }
McpEndpointTest >> testTheNextDeadlineNamesEveryTimeSource [
	"Slice WS-K89: what falls due without an event is in nextDeadline — none in an idle endpoint without workspaces; a workspace's idle close; an evaluation's limit; an approval's expiry —, so that the loop's wait ends on time."
	| handle due |
	self assert: endpoint nextDeadline isNil.
	handle := self open: 'deadline'.
	due := endpoint nextDeadline.
	self assert: due equals: (endpoint workspaceAt: handle) lastUsed + McpEndpoint idleMillis.
	self assert: due > SystemClock monotonicMillis
]

{ #category : #'tests - waiting' }
McpEndpointTest >> testAQuietLoopsBackstopFindsNothing [
	"Slice WS-K89 (the backstop): with nothing to do and a workspace open, the loop's backstop wakes look at every input and find nothing — no missed wake. That the look allocates nothing the quiet image's measurement shows (words an hour)."
	| inbox |
	inbox := SharedQueue new: 4.
	inbox watchPuts.
	[ self open: 'quiet'.
	endpoint backstopMillis: 10.
	endpoint backstopEnds: true.
	1 to: 5 do: [ :i | endpoint serveFrom: inbox ].
	self deny: (endpoint probe: inbox).
	self assert: (endpoint wakeCounts at: 3) >= 1.
	self assert: 0 equals: endpoint missedWakes ]
		ensure: [ inbox unwatchPuts ]
]

{ #category : #'tests - waiting' }
McpEndpointTest >> testAWorkspacesSessionWaitsForItsRequestAndItsEvaluatorsAnswer [
	"Slice WS-K89 (the integrator's message of 2026-12-15: the workspaces' sessions wait as the endpoint does): an MCP workspace's durable session over its McpChannel, served here in this process, waits for events — a request the endpoint puts on its inbox 50 ms later, then its evaluator's answer to an evaluation that sleeps 50 ms (the Task's settlement, Future >> watchSettlement) — and every wait ends at a signal, none at a deadline or the backstop, with no missed wake; closed while an evaluation runs, it waits for the evaluation's end and retires."
	| inbox outbox inboxReference session var replies |
	inbox := SharedQueue new: 16.
	outbox := SharedQueue new: 16.
	inboxReference := inbox reference.
	session := ToolSession on: (McpChannel inbox: inboxReference outbox: outbox reference).
	session beWorkspace: 'wk89test' named: 'k89'.
	session graceMillis: 0.
	session
		serveAs: 990000 + (self identityHash \\ 9973)
		token: SessionToken generate
		queue: (SharedQueue new: 16)
		control: (SharedStorage size: 12 initial: nil).
	session backstopEnds: true.
	self assert: #(0 0 0) asArray equals: session eventWaits.
	replies := OrderedCollection new.
	[ | var rounds |
	Task execute: [
		SystemClock sleepMillis: 50.
		(SharedQueue on: inboxReference) nextPut: '{"id": 1, "op": "session.ping", "args": {}}' ].
	rounds := 0.
	[ replies isEmpty and: [ rounds < 200 ] ] whileTrue: [
		rounds := rounds + 1.
		self assert: session serveSlice.
		self assert: (session eventWaits at: 3) = 0 description: 'the request: ', session eventWaits printString, ' ', replies printString.
		[ outbox isEmpty ] whileFalse: [ replies add: (Json parse: outbox next) ] ].
	self assert: 'pong' equals: ((replies detect: [ :each | (each at: 'id' ifAbsent: [ nil ]) = 1 ]) at: 'result').
	inbox nextPut: '{"id": 2, "op": "eval.evaluate", "args": {"source": "SystemClock sleepMillis: 50. 3 + 4"}}'.
	rounds := 0.
	[ (replies anySatisfy: [ :each | (each at: 'id' ifAbsent: [ nil ]) = 2 ]) or: [ rounds >= 400 ] ] whileFalse: [
		rounds := rounds + 1.
		self assert: session serveSlice.
		self assert: (session eventWaits at: 3) = 0 description: 'the answer: ', session eventWaits printString, ' ', replies printString.
		[ outbox isEmpty ] whileFalse: [ replies add: (Json parse: outbox next) ] ].
	self assert: '7' equals: (((replies detect: [ :each | (each at: 'id' ifAbsent: [ nil ]) = 2 ]) at: 'result') at: 'printString').
	self assert: (session eventWaits at: 1) >= 2.
	self assert: #(0 0) asArray equals: (session eventWaits copyFrom: 2 to: 3).
	"Closed while an evaluation runs: detached, it waits for the evaluation's end — its grace no deadline meanwhile, so no spin, which on the virtual clock would never let the evaluation's sleep end — and retires."
	inbox nextPut: '{"id": 3, "op": "eval.evaluate", "args": {"source": "SystemClock sleepMillis: 50. 6 * 7"}}'.
	inbox nextPut: McpWorkspace endMark.
	rounds := 0.
	[ rounds < 50 and: [ session serveSlice ] ] whileTrue: [ rounds := rounds + 1 ].
	self assert: rounds < 50 description: 'the detached session did not retire: ', session eventWaits printString.
	self deny: session isEvaluating ]
		ensure: [ session finish ].
	self assert: 0 equals: session missedWakes
]

{ #category : #'tests - waiting' }
McpEndpointTest >> testAWorkspacesSessionWaitsForAnEvaluationThatWaits [
	"D243: a workspace's session, which waits for events, hears of an evaluation that waits at its error and of a refused choice as of an answer, by a signal, with no missed wake; its client's cancel ends the wait; and with its client gone the wait ends with the grace period, none here, and the session retires."
	| inbox outbox session replies ask |
	inbox := SharedQueue new: 16.
	outbox := SharedQueue new: 16.
	session := ToolSession on: (McpChannel inbox: inbox reference outbox: outbox reference).
	session beWorkspace: 'wd243test' named: 'd243'.
	session graceMillis: 0.
	session
		serveAs: 992000 + (self identityHash \\ 997)
		token: SessionToken generate
		queue: (SharedQueue new: 16)
		control: (SharedStorage size: 12 initial: nil).
	session backstopEnds: true.
	replies := OrderedCollection new.
	ask := [ :text :id | | var rounds |
		inbox nextPut: text.
		rounds := 0.
		[ (replies anySatisfy: [ :each | (each at: 'id' ifAbsent: [ nil ]) = id ]) or: [ rounds >= 400 ] ] whileFalse: [
			rounds := rounds + 1.
			self assert: session serveSlice description: 'retired: ', text.
			[ outbox isEmpty ] whileFalse: [ replies add: (Json parse: outbox next) ] ].
		replies detect: [ :each | (each at: 'id' ifAbsent: [ nil ]) = id ] ].
	[ | var waiting var rounds |
	waiting := ((ask value: '{"id": 1, "op": "eval.evaluate", "args": {"source": "SystemClock sleepMillis: 50. 1 / 0", "waitAtError": true}}' value: 1) at: 'result') at: 'waiting'.
	self assert: 'badRequest' equals: (((ask value: '{"id": 2, "op": "eval.choose", "args": {"number": ', (waiting at: 'number') printString, ', "choice": "sendAgain"}}' value: 2) at: 'error') at: 'tag').
	self assert: '7' equals: (((ask value: '{"id": 3, "op": "eval.choose", "args": {"number": ', (waiting at: 'number') printString, ', "choice": "value", "sources": ["7"]}}' value: 3) at: 'result') at: 'printString').
	ask value: '{"id": 4, "op": "eval.evaluate", "args": {"source": "[ 1 ] ensure: [ 1 / 0 ]", "waitAtError": true}}' value: 4.
	self assert: (session take: (SessionRequest cancelEvaluation: nil through: 4)) description: 'the cancel'.
	rounds := 0.
	[ session isEvaluating and: [ rounds < 400 ] ] whileTrue: [
		rounds := rounds + 1.
		session serveSlice ].
	[ outbox isEmpty ] whileFalse: [ replies add: (Json parse: outbox next) ].
	self assert: 'evaluationCancelled' equals: ((((replies detect: [ :each | (each at: 'event' ifAbsent: [ nil ]) = 'eval.completed' ]) at: 'data') at: 'error') at: 'tag').
	self assert: ((((ask value: '{"id": 5, "op": "eval.evaluate", "args": {"source": "1 / 0", "waitAtError": true}}' value: 5) at: 'result') at: 'waiting') at: 'secondsLeft') > 500 description: 'the time left'.
	inbox nextPut: McpWorkspace endMark.
	rounds := 0.
	[ rounds < 400 and: [ session serveSlice ] ] whileTrue: [ rounds := rounds + 1 ].
	self assert: session isRetired description: 'not retired after ', rounds printString, ' slices: ', session eventWaits printString.
	self deny: session isEvaluating ]
		ensure: [ session finish ].
	self assert: 0 equals: session missedWakes
]

{ #category : #'tests - waiting' }
McpEndpointTest >> testAWorkspacesSessionsBackstopLooksAtEveryQueueItsSliceTakes [
	"Slice WS-K89 (the review's point 4): the backstop's look (ToolSession >> probe) and the slice take the same inputs — every queue the session's slice takes (the listener's requests, the shared actors) or its pump takes (the transcript's, the code changes', the stream's, each view's, the activity's, the approvals') is one it watches, kept in watchedQueues, the list probe looks at —, so that the two cannot drift apart; a put on a view's queue, which the look once missed, makes it answer true."
	| inbox outbox session |
	inbox := SharedQueue new: 16.
	outbox := SharedQueue new: 64.
	session := ToolSession on: (McpChannel inbox: inbox reference outbox: outbox reference).
	session beWorkspace: 'wk89probe' named: 'k89p'.
	session graceMillis: 0.
	session
		serveAs: 991000 + (self identityHash \\ 997)
		token: SessionToken generate
		queue: (SharedQueue new: 16)
		control: (SharedStorage size: 12 initial: nil).
	[ | watched names |
	session subscribeTranscript.
	session subscribeChanges.
	session subscribeStream: Dictionary new id: 1.
	session viewNamed: 'k89view'.
	session subscribeActivity: 2.
	session subscribeApprovals: 3.
	watched := session watchedQueues.
	names := #('requests' 'actorQueue' 'queue' 'changeQueue' 'stream' 'activityQueue' 'approvalQueue').
	names do: [ :name | | each |
		each := session instVarNamed: name.
		each isNil ifFalse: [
			self assert: (watched anySatisfy: [ :queue | queue == each ]) description: name, ' is taken but not watched' ] ].
	session views do: [ :view |
		self assert: (watched anySatisfy: [ :queue | queue == view queue ]) description: 'a view''s queue is taken but not watched' ].
	self assert: (watched size >= 5).
	(session views at: 'k89view') queue nextPut: #k89.
	self assert: session probe ]
		ensure: [ session finish ]
]

{ #category : #'support - low space' }
McpEndpointTest >> stubLowSpace: aState changes: anInteger [
	"The endpoint's low-space reading stubbed (slice WS-LS4; ADR-032 E.11.10): the count of level changes anInteger and the level aState, 820 of 1 000 words live."
	endpoint stubLowSpace: (Dictionary new
		at: 'changes' put: anInteger;
		at: 'reading' put: (Dictionary new
			at: 'state' put: aState;
			at: 'episodes' put: 1;
			at: 'criticals' put: (aState = 'critical' ifTrue: [ 1 ] ifFalse: [ 0 ]);
			at: 'liveWords' put: (aState = 'normal' ifTrue: [ 410 ] ifFalse: [ 820 ]);
			at: 'boundWords' put: 1000;
			at: 'lowestRoomWords' put: 180;
			yourself);
		yourself).
	endpoint serveLowSpace
]

{ #category : #'support - low space' }
McpEndpointTest >> lowSpaceNoticesOf: aResult [
	"The low-space notices heading aResult."
	^ ((self structured: aResult) at: 'notices' ifAbsent: [ #() ]) select: [ :each | (each at: 'kind') = 'lowSpace' ]
]

{ #category : #'tests - low space' }
McpEndpointTest >> testALowSpaceChangeHeadsEveryOpenWorkspacesNextReplyOnce [
	"ADR-032 E.11.10 (slice WS-LS4; the administrator's decision D200), from a stubbed reading: a change heads the next reply of every open workspace with exactly one low-space notice, with its line of text; a workspace whose state is back where it was delivered gets none; two changes between calls head one, of the present state; an exit is told; image_info shows the present state."
	| a b |
	a := self open: 'one'.
	b := self open: 'two'.
	[ | var first |
	self stubLowSpace: 'normal' changes: 0.
	self stubLowSpace: 'low' changes: 1.
	first := self lowSpaceNoticesOf: (self call: 'list_packages' arguments: (Dictionary new at: 'workspace' put: a; yourself)).
	self assert: 1 equals: first size.
	self assert: 'low' equals: (first first at: 'state').
	self assert: ((first first at: 'text') beginsWith: 'low space: 82 % of the heap''s bound live after a collection').
	self assert: 1 equals: (self lowSpaceNoticesOf: (self call: 'list_packages' arguments: (Dictionary new at: 'workspace' put: b; yourself))) size.
	self assert: 0 equals: (self lowSpaceNoticesOf: (self call: 'list_packages' arguments: (Dictionary new at: 'workspace' put: a; yourself))) size.
	self stubLowSpace: 'critical' changes: 2.
	self stubLowSpace: 'low' changes: 3.
	self assert: 0 equals: (self lowSpaceNoticesOf: (self call: 'list_packages' arguments: (Dictionary new at: 'workspace' put: a; yourself))) size.
	self stubLowSpace: 'normal' changes: 4.
	self stubLowSpace: 'low' changes: 5.
	self stubLowSpace: 'critical' changes: 6.
	first := self lowSpaceNoticesOf: (self call: 'list_packages' arguments: (Dictionary new at: 'workspace' put: a; yourself)).
	self assert: #('critical') asArray equals: (first collect: [ :each | each at: 'state' ]) asArray.
	self stubLowSpace: 'normal' changes: 7.
	first := self lowSpaceNoticesOf: (self call: 'list_packages' arguments: (Dictionary new at: 'workspace' put: a; yourself)).
	self assert: #('normal') asArray equals: (first collect: [ :each | each at: 'state' ]) asArray.
	self assert: ((first first at: 'text') beginsWith: 'low space ended: 41 %').
	self assert: 'normal' equals: (((self structured: (self call: 'image_info' arguments: Dictionary new)) at: 'lowSpace') at: 'state') ]
		ensure: [ endpoint stubLowSpace: nil ]
]

{ #category : #'tests - low space' }
McpEndpointTest >> testALowSpaceNoticeHoldsNoCallAndReachesANewWorkspaceTheHookAndAWatchTask [
	"ADR-032 E.11.10 (slice WS-LS4): a workspace whose only pending notice is a low-space one is not gated — its evaluation goes on, its reply heading the notice —; a workspace opened in low space is told with its first reply; the hook's notices tool counts the notice; a watch task completes with it, a statement to report, not to act on."
	| a |
	a := self open: 'gate'.
	[ | late hooked task var done |
	self stubLowSpace: 'normal' changes: 0.
	self stubLowSpace: 'low' changes: 1.
	done := self evaluate: '3 + 4' in: a.
	self assert: false equals: ((self structured: done) at: 'isError' ifAbsent: [ false ]).
	self assert: 1 equals: (self lowSpaceNoticesOf: done) size.
	self assert: (self text: done) notEmpty.
	late := self open: 'late'.
	self assert: 1 equals: (self lowSpaceNoticesOf: (self call: 'list_packages' arguments: (Dictionary new at: 'workspace' put: late; yourself))) size.
	hooked := (self structured: (self call: 'open_workspace' arguments: (Dictionary new at: 'name' put: 'hooked'; at: 'client' put: '5e1d3c7f-0123-4f7e-b2a0-8d6e3a529c41'; yourself))) at: 'workspace'.
	self assert: '{}' ~= (self text: (self call: 'notices' arguments: (Dictionary new at: 'client' put: '5e1d3c7f-0123-4f7e-b2a0-8d6e3a529c41'; yourself))).
	self call: 'list_packages' arguments: (Dictionary new at: 'workspace' put: hooked; yourself).
	capabilities := self askingWithTasks.
	endpoint watch: true.
	task := self taskOf: 'watch_changes' arguments: (Dictionary new at: 'workspace' put: a; yourself).
	self assert: 'working' equals: (task at: 'status').
	self stubLowSpace: 'critical' changes: 2.
	self serveUntil: [ ((self taskDetail: (task at: 'taskId')) at: 'status') = 'completed' ].
	done := (self taskDetail: (task at: 'taskId')) at: 'result'.
	self assert: #('critical') asArray equals: (((done at: 'structuredContent') at: 'notices') collect: [ :each | each at: 'state' ]) asArray.
	self assert: (((done at: 'content') first at: 'text') includesSubstring: 'do not act on it unasked') ]
		ensure: [
			capabilities := nil.
			endpoint watch: false.
			endpoint stubLowSpace: nil ]
]

{ #category : #'tests - low space' }
McpEndpointTest >> testALowSpaceNoticeReachesAWorkspaceHoldingItsLimitOfNotices [
	"ADR-032 E.11.10 (slice WS-LS4; RV-LS's note 1): a workspace that already holds CodeDependent noticeLimit notices still keeps the low-space notice — never counted among the changes beyond the limit (noticesMore), which would say other writers changed code and leave the state untold —, one at most, of the present state."
	| handle workspace |
	handle := self open: 'full'.
	workspace := endpoint workspaces detect: [ :each | each handle = handle ].
	[ CodeDependent noticeLimit timesRepeat: [
		workspace addNotice: (Dictionary new at: 'kind' put: 'gap'; at: 'count' put: 1; at: 'text' put: 'a change'; yourself) ].
	self stubLowSpace: 'normal' changes: 0.
	self stubLowSpace: 'low' changes: 1.
	self stubLowSpace: 'critical' changes: 2.
	self assert: 0 equals: workspace noticesMore.
	self assert: #('critical') asArray equals: ((workspace pendingNotices select: [ :each | (each at: 'kind') = 'lowSpace' ]) collect: [ :each | each at: 'state' ]) asArray.
	self assert: CodeDependent noticeLimit + 1 equals: workspace pendingNotices size ]
		ensure: [ endpoint stubLowSpace: nil ]
]

{ #category : #'support - waiting evaluations' }
McpEndpointTest >> evaluateWaiting: aSource in: aHandle [
	"evaluate's result with waitAtError, which waits: { result. what waiting says }."
	| result |
	result := self call: 'evaluate' arguments: (Dictionary new at: 'workspace' put: aHandle; at: 'source' put: aSource; at: 'waitAtError' put: true; yourself).
	^ { result. self waitingOf: result }
]

{ #category : #'support - waiting evaluations' }
McpEndpointTest >> waitingOf: aResult [
	"What a result, no tool error, says of the evaluation that waits."
	self assert: false equals: (aResult at: 'isError').
	^ (self structured: aResult) at: 'waiting' ifAbsent: [ self fail: 'the evaluation does not wait: ', (self text: aResult) ]
]

{ #category : #'support - waiting evaluations' }
McpEndpointTest >> answerArguments: aChoice number: anInteger in: aHandle with: somePairs [
	| arguments |
	arguments := Dictionary new at: 'workspace' put: aHandle; at: 'number' put: anInteger; at: 'choice' put: aChoice; yourself.
	somePairs pairsDo: [ :key :value | arguments at: key put: value ].
	^ arguments
]

{ #category : #'support - waiting evaluations' }
McpEndpointTest >> answer: aChoice number: anInteger in: aHandle with: somePairs [
	"answer_evaluation's result."
	^ self call: 'answer_evaluation' arguments: (self answerArguments: aChoice number: anInteger in: aHandle with: somePairs)
]

{ #category : #'support - waiting evaluations' }
McpEndpointTest >> printed: aResult [
	"The print string of a result that is a value."
	self assert: false equals: (aResult at: 'isError').
	^ (self structured: aResult) at: 'printString' ifAbsent: [ self fail: 'no value: ', (self text: aResult) ]
]

{ #category : #'support - waiting evaluations' }
McpEndpointTest >> limitWaitsTo: aSeconds during: aBlock [
	"aBlock with the image's limit of a wait bound to aSeconds."
	| kept |
	kept := Smalltalk at: EvaluationWait limitName.
	Smalltalk at: EvaluationWait limitName put: aSeconds.
	^ aBlock ensure: [ Smalltalk at: EvaluationWait limitName put: kept ]
]

{ #category : #'support - waiting evaluations' }
McpEndpointTest >> sleepServingUntil: aBlock [
	"serveUntil: without a bound of its own, for a condition that time brings, by sleeping, in which the reference executor's clock moves."
	[ aBlock value ] whileFalse: [
		endpoint serveSlice.
		SystemClock sleepMillis: 1 ]
]

{ #category : #'support - waiting evaluations' }
McpEndpointTest >> unservedUntil: aBlock [
	"Wait until aBlock is true while the endpoint is not served: what a workspace's session answers meanwhile it finds afterwards, all of it."
	1 to: 20000 do: [ :i |
		aBlock value ifTrue: [ ^ self ].
		SystemClock sleepMillis: 1 ].
	self fail: 'the awaited condition never held: ', self state
]

{ #category : #'tests - waiting evaluations' }
McpEndpointTest >> testAnEvaluationWaitsAtItsErrorAndGoesOnWithAValue [
	"D243, D267: evaluate with waitAtError answers at once, no tool error, with what there is to know and to choose, in structuredContent and in the text, and the transcript written before; no call is in flight while it waits. A value goes on, and the reply is the evaluation's value; with a second error it is the next wait, under a new number."
	| handle waits var waiting next |
	handle := self open: 'waits'.
	waits := self evaluateWaiting: 'Transcript show: ''asked''; cr. [ #(3 0) collect: [ :each | 6 / each ] ] withRestart: #skip report: ''Answer nothing'' do: [ #() ]' in: handle.
	waiting := waits at: 2.
	self assert: endpoint isQuiet.
	self assert: #('transcript' 'waiting') asArray equals: (self structured: (waits at: 1)) keys asSortedCollection asArray.
	self assert: #('borrows' 'number' 'restarts' 'resumable' 'secondsLeft' 'sendAgain' 'stack' 'text') asArray equals: waiting keys asSortedCollection asArray.
	self assert: 1 equals: (waiting at: 'number').
	self assert: 'division by zero' equals: (waiting at: 'text').
	self assert: true equals: (waiting at: 'resumable').
	self assert: false equals: (waiting at: 'sendAgain').
	self assert: 0 equals: (waiting at: 'borrows').
	self assert: ((waiting at: 'secondsLeft') between: 500 and: 600).
	self assert: 'skip' equals: ((waiting at: 'restarts') first at: 'name').
	self assert: 1 equals: (waiting at: 'restarts') size.
	self assert: '/' equals: ((waiting at: 'stack') first at: 'selector').
	self assert: ((((self structured: (waits at: 1)) at: 'transcript') at: 'text') includesSubstring: 'asked').
	#('The evaluation waits under number 1: division by zero' 'in SmallInteger >> /' 'choice "restart", restart "skip", no arguments — Answer nothing' 'choice "value", 1 argument' 'choice "giveUp"' 'number: 1' 'asked') do: [ :part |
		self assert: ((self text: (waits at: 1)) includesSubstring: part) description: part ].
	self deny: ((self text: (waits at: 1)) includesSubstring: 'choice "sendAgain"').
	self assert: '#(2 7)' equals: (self printed: (self answer: 'value' number: 1 in: handle with: #('sources' #('7')))).
	waiting := (self evaluateWaiting: '(1 / 0) + (2 / 0)' in: handle) at: 2.
	next := self waitingOf: (self answer: 'value' number: (waiting at: 'number') in: handle with: #('sources' #('40'))).
	self assert: (waiting at: 'number') + 1 equals: (next at: 'number').
	self assert: '42' equals: (self printed: (self answer: 'value' number: (next at: 'number') in: handle with: #('sources' #('2')))).
	self assert: '7' equals: (self printed: (self evaluate: '3 + 4' in: handle))
]

{ #category : #'tests - waiting evaluations' }
McpEndpointTest >> testAWaitingEvaluationGoesOnWithARestartAndGivesUp [
	"A restart takes its arguments from sources and handles, null holding the place of the one in the other. giveUp answers what evaluate without waitAtError answers, but for the transcript's cursor."
	| handle object var waiting plain given |
	handle := self open: 'restart'.
	object := (self structured: (self evaluate: 'OrderedCollection with: 1' in: handle)) at: 'object'.
	waiting := (self evaluateWaiting: '[ Error signal: ''in the middle'' ] withRestart: #use report: ''Use two objects'' do: [ :a :b | { a. b } ]' in: handle) at: 2.
	self assert: false equals: (waiting at: 'resumable').
	self assert: 2 equals: ((waiting at: 'restarts') first at: 'parameterCount').
	self assert: '#(''a text'' an OrderedCollection(1))'
		equals: (self printed: (self answer: 'restart' number: (waiting at: 'number') in: handle with: { 'restart'. 'use'. 'sources'. { '''a text'''. nil }. 'handles'. { nil. object } })).
	plain := self evaluate: '#(1 2) third' in: handle.
	waiting := (self evaluateWaiting: '[ #(1 2) third ] withRestart: #zero do: [ 0 ]' in: handle) at: 2.
	self assert: 'evaluationFailed' equals: (self tagOf: plain).
	given := self answer: 'giveUp' number: (waiting at: 'number') in: handle with: #().
	self assert: true equals: (given at: 'isError').
	self assert: 'evaluationFailed' equals: (self tagOf: given).
	self assert: (((self structured: plain) at: 'error') at: 'text') equals: (((self structured: given) at: 'error') at: 'text').
	self assert: ((self structured: plain) at: 'error') keys asSortedCollection asArray equals: ((self structured: given) at: 'error') keys asSortedCollection asArray
]

{ #category : #'tests - waiting evaluations' }
McpEndpointTest >> testTheMissingMethodIsSavedWhileTheEvaluationWaits [
	"The loop of an agent: evaluate, waiting with sendAgain, save the missing method through the tools in the same workspace, sendAgain. Sent too early the evaluation waits again."
	| handle var waiting var saved |
	handle := self open: 'loop'.
	self removeFixtureSelector: #mcpMissing.
	[ waiting := (self evaluateWaiting: 'McpEndpointFixture new mcpMissing + 1' in: handle) at: 2.
	self assert: true equals: (waiting at: 'sendAgain').
	waiting := self waitingOf: (self answer: 'sendAgain' number: (waiting at: 'number') in: handle with: #()).
	saved := self save: 'mcpMissing ^ 41' in: handle base: 'absent'.
	self assert: false equals: (saved at: 'isError').
	self assert: '42' equals: (self printed: (self answer: 'sendAgain' number: (waiting at: 'number') in: handle with: #())) ]
		ensure: [ self removeFixtureSelector: #mcpMissing ]
]

{ #category : #'tests - waiting evaluations' }
McpEndpointTest >> testRepliesWithoutWaitAtErrorAreAsBefore [
	"The whole result of a value, of an object, of a failure and of one with a restart, as text, without waitAtError and with false. The transcript's cursor and the handle are the only parts that vary."
	| handle blank |
	handle := self open: 'plain'.
	blank := [ :result | | structured |
		structured := self structured: result.
		((structured includesKey: 'error') ifTrue: [ structured at: 'error' ] ifFalse: [ structured ]) removeKey: 'transcript'.
		(structured includesKey: 'object') ifTrue: [ structured at: 'object' put: 0 ].
		Json render: structured ].
	{ { '3 + 4'. '7
(a SmallInteger)' }.
	{ '1 / 0'. 'evaluationFailed: division by zero
  in SmallInteger >> /
  in UndefinedObject >> DoIt, line 1: «1 / 0»' }.
	{ '[ Error signal: ''no'' ] withRestart: #skip do: [ 1 ]'. nil }.
	{ 'McpEndpointFixture new mcpNever'. nil } } do: [ :pair | | plain given |
		plain := self evaluate: (pair at: 1) in: handle.
		given := self call: 'evaluate' arguments: (Dictionary new at: 'workspace' put: handle; at: 'source' put: (pair at: 1); at: 'waitAtError' put: false; yourself).
		"Where the kernel's own method is in its source is the kernel's matter."
		(pair at: 2) isNil ifFalse: [
			self assert: (pair at: 2) equals: (((self text: plain) lines collect: [ :line | (line startsWith: '  in SmallInteger >> /, line ') ifTrue: [ '  in SmallInteger >> /' ] ifFalse: [ line ] ])
				inject: nil into: [ :all :line | all isNil ifTrue: [ line ] ifFalse: [ all, (String with: (Character value: 10)), line ] ]) ].
		self deny: ((self text: plain) includesSubstring: 'answer_evaluation').
		self assert: (self text: plain) equals: (self text: given).
		self assert: (plain at: 'isError') equals: (given at: 'isError').
		self assert: (blank value: plain) equals: (blank value: given) ].
	self assert: #('className' 'printString' 'transcript') asArray equals: (self structured: (self evaluate: '3 + 4' in: handle)) keys asSortedCollection asArray.
	self assert: #('stack' 'tag' 'text' 'transcript') asArray equals: ((self structured: (self evaluate: '1 / 0' in: handle)) at: 'error') keys asSortedCollection asArray.
	self deny: ((((self structured: (self call: 'image_info' arguments: Dictionary new)) at: 'workspaces') first) includesKey: 'waiting')
]

{ #category : #'tests - waiting evaluations' }
McpEndpointTest >> testWhatAWorkspaceAnswersWhileItsEvaluationWaits [
	"What needs the evaluator is refused evaluationWaiting, naming the number and every choice, in the text and under waiting: an agent that lost the first reply goes on from any of them. A choice that does not fit says the same. image_info shows the wait and an evaluation. Browsing, saving and the other workspaces go on, and the workspace is not idle, so it is neither closed for that nor to make room."
	| handle other waiting shown |
	handle := self open: 'busy'.
	other := self open: 'other'.
	waiting := (self evaluateWaiting: '[ 1 / 0 ] withRestart: #use report: ''Use another number'' do: [ :n | n ]' in: handle) at: 2.
	{ { 'evaluate'. #('source' '1') }. { 'inspect'. #('handle' 1) }. { 'release'. #('handles' #(1)) }. { 'run_tests'. #() }. { 'diagnostics'. #('view' 'regions') }.
	  { 'answer_evaluation'. { 'number'. waiting at: 'number'. 'choice'. 'value' } }.
	  { 'answer_evaluation'. { 'number'. waiting at: 'number'. 'choice'. 'value'. 'sources'. #('3 + 4') } }.
	  { 'answer_evaluation'. { 'number'. waiting at: 'number'. 'choice'. 'restart'. 'restart'. 'other' } }.
	  { 'answer_evaluation'. { 'number'. waiting at: 'number'. 'choice'. 'restart' } }.
	  { 'answer_evaluation'. { 'number'. (waiting at: 'number') + 1. 'choice'. 'giveUp' } } } do: [ :pair | | arguments result told |
		arguments := Dictionary new at: 'workspace' put: handle; yourself.
		(pair at: 2) pairsDo: [ :key :value | arguments at: key put: value ].
		result := self call: (pair at: 1) arguments: arguments.
		self assert: true equals: (result at: 'isError').
		(pair at: 1) = 'answer_evaluation'
			ifFalse: [ self assert: 'evaluationWaiting' equals: (self tagOf: result) ]
			ifTrue: [ self assert: ((arguments at: 'number') = (waiting at: 'number') ifTrue: [ 'badRequest' ] ifFalse: [ 'evaluationNotWaiting' ]) equals: (self tagOf: result) ].
		told := ((self structured: result) at: 'error') at: 'waiting'.
		self assert: (waiting at: 'number') equals: (told at: 'number').
		self assert: 'use' equals: ((told at: 'restarts') first at: 'name').
		{ 'answer_evaluation { workspace, number: ', (waiting at: 'number') printString, ', choice }'. 'division by zero'. 'choice "restart", restart "use", 1 argument — Use another number'. 'choice "value"'. 'choice "giveUp"' } do: [ :part |
			self assert: ((self text: result) includesSubstring: part) description: (pair at: 1), ': ', part ] ].
	shown := ((self structured: (self call: 'image_info' arguments: Dictionary new)) at: 'workspaces') detect: [ :each | (each at: 'workspace') = handle ].
	self assert: true equals: (shown at: 'evaluating').
	self assert: (waiting at: 'number') equals: ((shown at: 'waiting') at: 'number').
	self assert: false equals: ((self call: 'method_source' arguments: (Dictionary new at: 'workspace' put: handle; at: 'class' put: 'McpEndpointFixture'; at: 'side' put: 'instance'; at: 'selector' put: 'fixed'; yourself)) at: 'isError').
	self removeFixtureSelector: #mcpMeanwhile.
	[ self assert: false equals: ((self save: 'mcpMeanwhile ^ 1' in: handle base: 'absent') at: 'isError').
	self assert: '7' equals: (self printed: (self evaluate: '3 + 4' in: other)).
	endpoint idleMillis: 0.
	3 timesRepeat: [ endpoint serveSlice ].
	self assert: (endpoint workspaceAt: handle) notNil.
	self assert: (endpoint workspaceAt: other) isNil.
	endpoint idleMillis: 3600000; workspaceLimit: 1.
	self assert: 'refused' equals: (self tagOf: (self call: 'open_workspace' arguments: Dictionary new)).
	self assert: '5' equals: (self printed: (self answer: 'restart' number: (waiting at: 'number') in: handle with: #('restart' 'use' 'sources' #('5')))) ]
		ensure: [ self removeFixtureSelector: #mcpMeanwhile ]
]

{ #category : #'tests - waiting evaluations' }
McpEndpointTest >> testARefusalThatNamesTheChoicesStaysShort [
	"An error with a text of 20 000 characters and 40 restarts with long reports: the first reply has the text whole, and the refusals keep within what Claude Code shows whole of an error, every restart named that can be chosen."
	| handle waits refused shown |
	handle := self open: 'long'.
	waits := self evaluateWaiting: '| var nest | nest := nil. nest := [ :n | n = 0 ifTrue: [ Error signal: (String new: 20000 withAll: $e) ] ifFalse: [ [ nest value: n - 1 ] withRestart: (#skip , n printString) asSymbol report: (String new: 900 withAll: $r) do: [ n ] ] ]. nest value: 40' in: handle.
	self assert: (self text: (waits at: 1)) size > 20000.
	self assert: 32 equals: ((waits at: 2) at: 'restarts') size.
	self assert: 8 equals: ((waits at: 2) at: 'restartsOmitted').
	refused := self evaluate: '1' in: handle.
	self assert: 'evaluationWaiting' equals: (self tagOf: refused).
	self assert: (self text: refused) size <= McpEndpoint errorTextLimit description: (self text: refused) size printString.
	((waits at: 2) at: 'restarts') do: [ :each | self assert: ((self text: refused) includesSubstring: '"', (each at: 'name'), '"') ].
	self assert: ((self text: refused) includesSubstring: '8 more restarts').
	shown := ((self structured: (self call: 'image_info' arguments: Dictionary new)) at: 'workspaces') first at: 'waiting'.
	self assert: (shown at: 'text') size < 1100.
	self deny: (shown includesKey: 'stack').
	self assert: '1' equals: (self printed: (self answer: 'restart' number: ((waits at: 2) at: 'number') in: handle with: #('restart' 'skip1')))
]

{ #category : #'tests - waiting evaluations' }
McpEndpointTest >> testTheGateHoldsAnAnswerButNotGivingUp [
	"The notice gate: an evaluation that goes on runs code, so answer_evaluation is held until the notices are delivered, as evaluate is, and the refusal says that the evaluation still waits; the next answer goes on. Giving up is never held."
	| handle var waiting var held |
	handle := self open: 'gated'.
	self removeFixtureSelector: #mcpGatedWait.
	[ self browserChange: 'mcpGatedWait ^ 1'.
	self sourceOf: #mcpGatedWait in: handle.
	waiting := (self evaluateWaiting: '1 / 0' in: handle) at: 2.
	self browserChange: 'mcpGatedWait ^ 2'.
	held := self answer: 'value' number: (waiting at: 'number') in: handle with: #('sources' #('5')).
	self assert: 'dependenciesChanged' equals: (self tagOf: held).
	self assert: (((self structured: held) at: 'notices') anySatisfy: [ :each | (each at: 'selector') = 'mcpGatedWait' ]).
	self assert: (waiting at: 'number') equals: ((((self structured: held) at: 'error') at: 'waiting') at: 'number').
	self assert: ((self text: held) includesSubstring: 'choice "giveUp"').
	self assert: '5' equals: (self printed: (self answer: 'value' number: (waiting at: 'number') in: handle with: #('sources' #('5')))).
	waiting := (self evaluateWaiting: '1 / 0' in: handle) at: 2.
	self browserChange: 'mcpGatedWait ^ 3'.
	held := self answer: 'giveUp' number: (waiting at: 'number') in: handle with: #().
	self assert: 'evaluationFailed' equals: (self tagOf: held).
	self assert: ((self structured: held) includesKey: 'notices') ]
		ensure: [ self removeFixtureSelector: #mcpGatedWait ]
]

{ #category : #'tests - waiting evaluations' }
McpEndpointTest >> testOneOfTwoAnswersGoesOn [
	"Two clients answer the same wait at once. The first that comes makes the evaluation go on; the other is told evaluationNotWaiting, with the next wait under its own number where there is one."
	| handle waiting first second var late |
	handle := self open: 'two'.
	waiting := (self evaluateWaiting: '(1 / 0) + (2 / 0)' in: handle) at: 2.
	first := self nextId.
	second := self nextId.
	#('40' '50') with: { first. second } do: [ :source :id |
		self callAsync: 'answer_evaluation' arguments: (self answerArguments: 'value' number: (waiting at: 'number') in: handle with: { 'sources'. { source } }) id: id ].
	self assert: (waiting at: 'number') + 1 equals: ((self waitingOf: ((self awaitResponse: first) at: 'result')) at: 'number').
	late := (self awaitResponse: second) at: 'result'.
	self assert: 'evaluationNotWaiting' equals: (self tagOf: late).
	self assert: (waiting at: 'number') + 1 equals: ((((self structured: late) at: 'error') at: 'waiting') at: 'number').
	self assert: '42' equals: (self printed: (self answer: 'value' number: (waiting at: 'number') + 1 in: handle with: #('sources' #('2')))).
	late := self answer: 'value' number: (waiting at: 'number') + 1 in: handle with: #('sources' #('2')).
	self assert: 'evaluationNotWaiting' equals: (self tagOf: late).
	self deny: (((self structured: late) at: 'error') includesKey: 'waiting')
]

{ #category : #'tests - waiting evaluations' }
McpEndpointTest >> testAnAnswerThatComesTooLateIsToldHowTheEvaluationEnded [
	"The time of a wait is up, and cancel_evaluation ends another: nobody's call is open. The workspace is free, image_info shows no wait, and a late answer is told how that evaluation ended."
	| handle var waiting var late pid |
	handle := self open: 'late'.
	waiting := self limitWaitsTo: 1 during: [ (self evaluateWaiting: '1 / 0' in: handle) at: 2 ].
	self assert: 1 equals: (waiting at: 'secondsLeft').
	self sleepServingUntil: [ ((endpoint workspaceAt: handle) endOf: (waiting at: 'number')) notNil ].
	late := self answer: 'value' number: (waiting at: 'number') in: handle with: #('sources' #('5')).
	self assert: 'evaluationNotWaiting' equals: (self tagOf: late).
	self assert: 'evaluationFailed' equals: ((((self structured: late) at: 'error') at: 'ended') at: 'tag').
	self assert: ((self text: late) includesSubstring: 'That evaluation has ended: evaluationFailed: division by zero').
	waiting := (self evaluateWaiting: '[ 3 ] ensure: [ 1 / 0 ]' in: handle) at: 2.
	pid := (endpoint workspaceAt: handle) evaluationPid.
	self assert: true equals: ((self structured: (self call: 'cancel_evaluation' arguments: (Dictionary new at: 'pid' put: pid; yourself))) at: 'cancelled').
	self serveUntil: [ ((endpoint workspaceAt: handle) endOf: (waiting at: 'number')) notNil ].
	late := self answer: 'value' number: (waiting at: 'number') in: handle with: #('sources' #('5')).
	self assert: 'evaluationCancelled' equals: ((((self structured: late) at: 'error') at: 'ended') at: 'tag').
	self deny: (((self structured: (self call: 'image_info' arguments: Dictionary new)) at: 'workspaces') first includesKey: 'waiting').
	self assert: '7' equals: (self printed: (self evaluate: '3 + 4' in: handle))
]

{ #category : #'support - waiting evaluations' }
McpEndpointTest >> waitingShownOf: aHandle [
	"What image_info says of a wait of the workspace aHandle, which evaluates, or nil."
	| shown |
	shown := ((self structured: (self call: 'image_info' arguments: Dictionary new)) at: 'workspaces') detect: [ :each | (each at: 'workspace') = aHandle ].
	self assert: true equals: (shown at: 'evaluating').
	^ shown at: 'waiting' ifAbsent: [ nil ]
]

{ #category : #'tests - waiting evaluations' }
McpEndpointTest >> testNoWaitIsShownWhileAnAnswerRuns [
	"An evaluation that goes on waits for nobody: neither image_info nor the gate's refusal of a second answer shows its wait."
	| handle waiting var id var held |
	handle := self open: 'answered'.
	self removeFixtureSelector: #mcpAnswered.
	self browserChange: 'mcpAnswered ^ 1'.
	self sourceOf: #mcpAnswered in: handle.
	waiting := (self evaluateWaiting: '1 / 0. LastingCleanupFixture cleanUpAfter42' in: handle) at: 2.
	self assert: (waiting at: 'number') equals: ((self waitingShownOf: handle) at: 'number').
	LastingCleanupFixture hold: #waiting.
	[ id := self begin: 'answer_evaluation' with: { 'number'. waiting at: 'number'. 'choice'. 'value'. 'sources'. #('5') } in: handle.
	self serveUntil: [ LastingCleanupFixture hasBegun ].
	self assert: (self waitingShownOf: handle) isNil.
	self browserChange: 'mcpAnswered ^ 2'.
	held := self answer: 'value' number: (waiting at: 'number') in: handle with: #('sources' #('5')).
	self assert: 'dependenciesChanged' equals: (self tagOf: held).
	self deny: (((self structured: held) at: 'error') includesKey: 'waiting') ]
		ensure: [
			LastingCleanupFixture release.
			self removeFixtureSelector: #mcpAnswered ].
	self assert: '42' equals: (self printed: ((self awaitResponse: id) at: 'result'))
]

{ #category : #'tests - waiting evaluations' }
McpEndpointTest >> testAnAnswerBetweenTheTimeAndTheEnd [
	"The time is up and a cleanup of the evaluation still runs: image_info shows no wait, and an answer is told evaluationNotWaiting, with no end yet. Once the evaluation has ended, a later answer is told how, the one before notwithstanding."
	| handle workspace var waiting var late |
	handle := self open: 'between'.
	workspace := endpoint workspaceAt: handle.
	LastingCleanupFixture hold: #waiting.
	[ waiting := self limitWaitsTo: 1 during: [ (self evaluateWaiting: '[ 1 / 0 ] ensure: [ LastingCleanupFixture cleanUp ]' in: handle) at: 2 ].
	self sleepServingUntil: [ LastingCleanupFixture hasBegun ].
	self serveSleepingUntil: [ workspace waitingNow isNil ].
	self assert: (self waitingShownOf: handle) isNil.
	late := self answer: 'value' number: (waiting at: 'number') in: handle with: #('sources' #('5')).
	self assert: 'evaluationNotWaiting' equals: (self tagOf: late).
	self deny: (((self structured: late) at: 'error') includesKey: 'ended') ]
		ensure: [ LastingCleanupFixture release ].
	self serveSleepingUntil: [ workspace evaluationPid isNil ].
	self assert: '7' equals: (self printed: (self evaluate: '3 + 4' in: handle)).
	late := self answer: 'value' number: (waiting at: 'number') in: handle with: #('sources' #('5')).
	self assert: 'evaluationFailed' equals: ((((self structured: late) at: 'error') at: 'ended') at: 'tag')
]

{ #category : #'tests - waiting evaluations' }
McpEndpointTest >> testTheEndOfAWaitNobodyWasToldOfIsNoOthers [
	"A wait that a cancelled call was not told of ends under its own number: an answer to the wait before it, which a value ended, is not told of that end."
	| handle workspace first id late |
	handle := self open: 'own'.
	workspace := endpoint workspaceAt: handle.
	first := (self evaluateWaiting: '1 / 0' in: handle) at: 2.
	self assert: '5' equals: (self printed: (self answer: 'value' number: (first at: 'number') in: handle with: #('sources' #('5')))).
	id := self nextId.
	self callAsync: 'evaluate' arguments: (Dictionary new at: 'workspace' put: handle; at: 'source' put: '1 / 0'; at: 'waitAtError' put: true; yourself) id: id.
	self unservedUntil: [ workspace outbox isEmpty not ].
	self cancelByItsClient: id.
	self serveUntil: [ endpoint isQuiet ].
	self assert: 'evaluationCancelled' equals: ((workspace endOf: (first at: 'number') + 1) at: 'tag').
	late := self answer: 'value' number: (first at: 'number') in: handle with: #('sources' #('5')).
	self assert: 'evaluationNotWaiting' equals: (self tagOf: late).
	self deny: (((self structured: late) at: 'error') includesKey: 'ended')
]

{ #category : #'tests - waiting evaluations' }
McpEndpointTest >> testARefusedTextIsNotWhatIsAdvised [
	"An agent leaves out the String's own quotes: the refusal shows the source as it came and the JSON that is right."
	| handle waiting text |
	handle := self open: 'quotes'.
	waiting := (self evaluateWaiting: '1 / 0' in: handle) at: 2.
	text := ((self structured: (self answer: 'value' number: (waiting at: 'number') in: handle with: #('sources' #('a text')))) at: 'error') at: 'text'.
	self assert: (text beginsWith: 'the source a text is neither a number nor a String. Write sources: ["42"], or ["''a text''"] with the String''s own quotes inside,') description: text.
	self assert: '''a text''' equals: (self printed: (self answer: 'value' number: (waiting at: 'number') in: handle with: #('sources' #('''a text'''))))
]

{ #category : #'tests - waiting evaluations' }
McpEndpointTest >> testALateCancelLeavesAWaitingEvaluation [
	"No cancel ends an evaluation that waits but one of a call that runs it. The cancel of the evaluate that has answered finds no call. An inspect that is refused meanwhile is cancelled when the session has its refusal ready and the endpoint has not looked: the cancel reaches the session, whose one evaluation is not that call's. An answer still queued behind another call is dropped."
	| handle id waiting var inspection var behind |
	handle := self open: 'spared'.
	id := self nextId.
	self callAsync: 'evaluate' arguments: (Dictionary new at: 'workspace' put: handle; at: 'source' put: '1 / 0'; at: 'waitAtError' put: true; yourself) id: id.
	waiting := self waitingOf: ((self awaitResponse: id) at: 'result').
	self cancelByItsClient: id.
	#(#client #timeout) do: [ :reason |
		inspection := self nextId.
		self callAsync: 'inspect' arguments: (Dictionary new at: 'workspace' put: handle; at: 'handle' put: 1; yourself) id: inspection.
		behind := self nextId.
		self callAsync: 'answer_evaluation' arguments: (self answerArguments: 'giveUp' number: (waiting at: 'number') in: handle with: #()) id: behind.
		self unservedUntil: [ (endpoint workspaceAt: handle) outbox isEmpty not ].
		self cancelByItsClient: behind.
		reason == #client
			ifTrue: [ self cancelByItsClient: inspection ]
			ifFalse: [ endpoint cancel: (endpoint workspaceAt: handle) current for: #timeout ].
		self serveUntil: [ endpoint isQuiet ].
		reason == #client
			ifTrue: [ self assert: (transport responseTo: inspection) isNil ]
			ifFalse: [ self assert: 'evaluationWaiting' equals: (self tagOf: ((transport responseTo: inspection) at: 'result')) ].
		self assert: (transport responseTo: behind) isNil ].
	"The session has taken both cancels by the time it answers this."
	self assert: 'evaluationWaiting' equals: (self tagOf: (self evaluate: '1' in: handle)).
	self assert: '5' equals: (self printed: (self answer: 'value' number: (waiting at: 'number') in: handle with: #('sources' #('5'))))
]

{ #category : #'tests - waiting evaluations' }
McpEndpointTest >> testACallCancelledAsItsEvaluationBeginsToWaitIsNotToldOfTheWait [
	"The session has told of the wait, and the call is cancelled before the endpoint has looked: the cancel ends the evaluation, since nobody has learned of the wait, and the evaluation's end is the call's reply: nothing for its client's cancel, timeout at its limit. For evaluate and for an answer that led to the next wait. The workspace is free afterwards."
	#(#evaluate #answer) do: [ :kind | #(#client #timeout) do: [ :reason | | handle id reply workspace name |
		name := kind , ' ' , reason.
		handle := self open: 'dropped'.
		workspace := endpoint workspaceAt: handle.
		id := self nextId.
		kind == #evaluate
			ifTrue: [ self callAsync: 'evaluate' arguments: (Dictionary new at: 'workspace' put: handle; at: 'source' put: '1 / 0'; at: 'waitAtError' put: true; yourself) id: id ]
			ifFalse: [ | waiting |
				waiting := (self evaluateWaiting: '(1 / 0) + (2 / 0)' in: handle) at: 2.
				self callAsync: 'answer_evaluation' arguments: (self answerArguments: 'value' number: (waiting at: 'number') in: handle with: #('sources' #('1'))) id: id ].
		self unservedUntil: [ workspace outbox isEmpty not ].
		reason == #client
			ifTrue: [ self cancelByItsClient: id ]
			ifFalse: [ endpoint cancel: workspace current for: #timeout ].
		self serveUntil: [ endpoint isQuiet ].
		reply := transport responseTo: id.
		reason == #client
			ifTrue: [ self assert: reply isNil description: name ]
			ifFalse: [
				self assert: 'timeout' equals: (self tagOf: (reply at: 'result')).
				self deny: (((self structured: (reply at: 'result')) at: 'error') includesKey: 'waiting') ].
		self assert: workspace waitingNow isNil description: name.
		self assert: '7' equals: (self printed: (self evaluate: '3 + 4' in: handle)).
		self call: 'close_workspace' arguments: (Dictionary new at: 'workspace' put: handle; yourself) ] ]
]

{ #category : #'tests - waiting evaluations' }
McpEndpointTest >> testWhatRunsAfterAnAnswerHasTheAnswersLimit [
	"answer_evaluation's timeoutSeconds limits what runs after the choice, with progress for a call that asks for it, as evaluate's does; a limit out of its range is refused before the choice is put."
	| handle var waiting var id progress |
	endpoint progressIntervalMillis: 0.
	handle := self open: 'limit'.
	waiting := (self evaluateWaiting: '1 / 0. LastingCleanupFixture cleanUpAfter42' in: handle) at: 2.
	self assert: 'badRequest' equals: (self tagOf: (self answer: 'value' number: (waiting at: 'number') in: handle with: #('sources' #('5') 'timeoutSeconds' 0))).
	LastingCleanupFixture hold: #waiting.
	[ id := self begin: 'answer_evaluation' with: { 'number'. waiting at: 'number'. 'choice'. 'value'. 'sources'. #('5') } in: handle.
	self serveUntil: [ LastingCleanupFixture hasBegun ].
	self serveUntil: [ self progressCount > 0 ].
	self passTheLimitOf: handle.
	self serveUntilTheTurnIsCancelledIn: handle ]
		ensure: [ LastingCleanupFixture release ].
	progress := (self awaitResponse: id) at: 'result'.
	self assert: 'timeout' equals: (self tagOf: progress).
	self assert: ((self text: progress) includesSubstring: 'answer_evaluation passed its limit of 7 seconds').
	self assert: '7' equals: (self printed: (self evaluate: '3 + 4' in: handle))
]

{ #category : #'tests - waiting evaluations' }
McpEndpointTest >> testALimitThatPassesBeforeTheChoiceIsPutLeavesTheWait [
	"The session refuses a choice whose cancel came first and says that the evaluation still waits (EvaluationWaitTest >> testACancelOfALaterRequestLeavesTheWait). For a call past its limit the answer is timeout, with the choices. The session's reply is put here by the test, since a session that reads so late cannot be made at will."
	| handle waiting var id var error workspace |
	handle := self open: 'unread'.
	workspace := endpoint workspaceAt: handle.
	waiting := (self evaluateWaiting: '1 / 0. LastingCleanupFixture cleanUpAfter42' in: handle) at: 2.
	LastingCleanupFixture hold: #waiting.
	[ id := self begin: 'answer_evaluation' with: { 'number'. waiting at: 'number'. 'choice'. 'value'. 'sources'. #('5') } in: handle.
	self serveUntil: [ LastingCleanupFixture hasBegun ].
	self passTheLimitOf: handle.
	self serveUntil: [ workspace current isCancelHanded ].
	error := Dictionary new at: 'tag' put: 'evaluationCancelled'; at: 'text' put: 'the choice was cancelled before it was put'; at: 'waiting' put: waiting; yourself.
	endpoint takeReply: (Json render: (Dictionary new at: 'id' put: workspace current requestIds first; at: 'error' put: error; yourself)) from: workspace ]
		ensure: [ LastingCleanupFixture release ].
	error := (transport responseTo: id) at: 'result'.
	self assert: 'timeout' equals: (self tagOf: error).
	self assert: ((self text: error) includesSubstring: 'answer_evaluation passed its limit of 7 seconds and was cancelled before the choice was put: the evaluation still waits').
	self assert: (waiting at: 'number') equals: ((((self structured: error) at: 'error') at: 'waiting') at: 'number').
	self assert: (waiting at: 'number') equals: (workspace waitingNow at: 'number')
]

{ #category : #'tests - waiting evaluations' }
McpEndpointTest >> testTheCloseOfAWorkspaceEndsItsWait [
	"close_workspace ends the evaluation that waits, in a cleanup too, where a cancellation is masked (section 8.3), and names its process; the front process ends."
	#('1 / 0' '[ 3 ] ensure: [ 1 / 0 ]') do: [ :source | | handle closed |
		handle := self open: 'closed'.
		self evaluateWaiting: source in: handle.
		closed := self call: 'close_workspace' arguments: (Dictionary new at: 'workspace' put: handle; yourself).
		self assert: 1 equals: ((self structured: closed) at: 'stillRunning') size.
		self serveUntil: [ endpoint closingCount = 0 ].
		self assert: 'closed' equals: (self tagOf: (self answer: 'giveUp' number: 1 in: handle with: #())) ]
]

{ #category : #'tests - waiting evaluations' }
McpEndpointTest >> testAChoiceOfAWorkspaceIsJournaled [
	"A choice that is taken has its entry before the reply it leads to, with the workspace; a refused one and giving up without a choice of anybody have none. The evaluation's own entry follows at its end."
	| journal handle var waiting entries |
	journal := SharedQueue new: 64 producers: #many consumers: #one.
	handle := self open: 'journaled'.
	ChangeJournal install: journal reference.
	[ waiting := (self evaluateWaiting: '1 / 0' in: handle) at: 2.
	self assert: journal isEmpty.
	self answer: 'sendAgain' number: (waiting at: 'number') in: handle with: #().
	self assert: journal isEmpty.
	self answer: 'value' number: (waiting at: 'number') in: handle with: #('sources' #('5')) ]
		ensure: [ ChangeJournal install: recorder ].
	entries := OrderedCollection new.
	[ journal isEmpty ] whileFalse: [ entries add: journal next ].
	self assert: #(#choice #evaluation) asArray equals: (entries collect: [ :each | each kind ]) asArray.
	self assert: 'value with 5' equals: entries first source.
	self assert: 'division by zero' equals: entries first printed.
	entries do: [ :each | self assert: handle equals: each workspace ].
	self assert: #succeeded equals: entries last outcome
]

{ #category : #'tests - code' }
McpEndpointTest >> testTheUserIsAskedForWhatComesInAlone [
	"adopt_changes judges the files before its question: that names what would come in, and apart from it what stays out whatever the answer is, and why. Where nothing would come in nobody is asked. The yes is good for no more than it was told of: if the image has the package by now that a category names, the question is asked again."
	| files path var w package var adopt method |
	files := RecordingFiles new.
	path := '/sources/Mcp-Server/McpEndpointFixture.class.st'.
	package := (self freshName: 'McpCategory') asString.
	method := [ :selector :category | '
{ #category : ', category, ' }
McpEndpointFixture >> ', selector, ' [
	^ #disk
]
' ].
	[ | base var reply var message state |
	base := (ToolSession on: nil) tonelOfClass: McpEndpointFixture.
	files at: path put: base.
	files takeBases.
	endpoint stop.
	endpoint := (McpEndpoint on: transport) sourcesWriter: (SourcesWriterBeside on: '/sources' files: files); start; yourself.
	w := self open: 'judged'.
	capabilities := self asking.
	adopt := [
		self call: 'list_packages' arguments: (Dictionary new at: 'workspace' put: w; yourself).
		self call: 'adopt_changes' arguments: (Dictionary new at: 'workspace' put: w; yourself) ].
	files at: path put: base, (method value: 'mcpOut' value: '#''*Nowhere-x''').
	reply := adopt value.
	self assert: false equals: (reply at: 'isError' ifAbsent: [ 'asked' ]).
	self assert: ((self text: reply) beginsWith: 'Nothing was taken in, and the user was not asked, since none of it could be:
- McpEndpointFixture >> mcpOut in Mcp-Server/McpEndpointFixture.class.st: McpEndpointFixture is a class of Mcp-Server itself, and `*Nowhere-x` names no package') description: (self text: reply).
	self assert: #('refused') asArray equals: (((self structured: reply) at: 'files') collect: [ :each | each at: 'state' ]) asArray.
	files at: path put: base, (method value: 'mcpIn' value: '#checks'), (method value: 'mcpOut' value: '#''*', package, '''').
	reply := adopt value.
	self assert: 'input_required' equals: (reply at: 'resultType').
	message := (((reply at: 'inputRequests') at: 'approval') at: 'params') at: 'message'.
	self assert: (message includesSubstring: '- McpEndpointFixture >> mcpIn: changed on disk; the file''s version is taken') description: message.
	self deny: (message includesSubstring: '- McpEndpointFixture >> mcpOut: changed on disk').
	self assert: (message includesSubstring: 'Not taken in, whatever you answer:
- McpEndpointFixture >> mcpOut in Mcp-Server/McpEndpointFixture.class.st: McpEndpointFixture is a class of Mcp-Server itself, and `*', package, '` names no package') description: message.
	state := reply at: 'requestState'.
	reply := self retryTool: 'adopt_changes' arguments: (Dictionary new at: 'workspace' put: w; yourself) state: state decision: 'adopt'.
	self assert: false equals: (reply at: 'isError' ifAbsent: [ 'asked again' ]).
	self assert: { true. false } equals: { McpEndpointFixture includesSelector: #mcpIn. McpEndpointFixture includesSelector: #mcpOut }.
	self assert: ((self text: reply) includesSubstring: 'McpEndpointFixture >> mcpOut was not taken in: McpEndpointFixture is a class') description: (self text: reply).
	"What was said to stay out would compile by now: no yes to it."
	files at: path put: base, (method value: 'mcpIn' value: '#checks'), '
{ #category : #checks }
McpEndpointFixture >> mcpOut [
	^ ', package, '
]
'.
	reply := adopt value.
	self assert: false equals: (reply at: 'isError' ifAbsent: [ 'asked' ]).
	files at: path put: (self replace: '#disk' with: '#again' in: (files textAt: path)).
	reply := adopt value.
	message := (((reply at: 'inputRequests') at: 'approval') at: 'params') at: 'message'.
	self assert: (message includesSubstring: 'Not taken in, whatever you answer:
- McpEndpointFixture >> mcpOut') description: message.
	Smalltalk at: package asSymbol put: 1.
	reply := self retryTool: 'adopt_changes' arguments: (Dictionary new at: 'workspace' put: w; yourself) state: (reply at: 'requestState') decision: 'adopt'.
	self assert: 'input_required' equals: (reply at: 'resultType' ifAbsent: [ self text: reply ]).
	self assert: { #disk. false } equals: { McpEndpointFixture new mcpIn. McpEndpointFixture includesSelector: #mcpOut } ]
		ensure: [
			capabilities := nil.
			self removeGlobal: package asSymbol.
			#(#mcpIn #mcpOut) do: [ :each | self removeFixtureSelector: each ] ]
]

{ #category : #'tests - code' }
McpEndpointTest >> testNoToolTakesAMethodUnderAStarThatNamesNoPackage [
	"save_method, define_class with methods, an evaluation's own PackageManager apply:, and the journal's replay of an entry that an older image wrote. An evaluation that installs a method itself writes none; its method is said to be in no file."
	| w package name var line var outcome var reply |
	w := self open: 'stars'.
	package := (self freshName: 'McpStars') asString.
	name := (self freshName: 'McpStar') asString.
	[ PackageManager apply: (PackageDefinition name: package asSymbol requires: #() comment: 'A scratch package of McpEndpointTest.').
	reply := self call: 'save_method' arguments: (Dictionary new at: 'workspace' put: w; at: 'class' put: 'McpEndpointFixture'; at: 'side' put: 'instance'; at: 'source' put: 'mcpOut ^ 1'; at: 'category' put: '*Nowhere-x'; at: 'base' put: 'absent'; yourself).
	self assert: 'refused' equals: (self tagOf: reply).
	self deny: (McpEndpointFixture includesSelector: #mcpOut).
	reply := self call: 'define_class' arguments: (Dictionary new
		at: 'workspace' put: w; at: 'package' put: package; at: 'base' put: 'absent';
		at: 'definition' put: 'Class { #name : #', name, ', #superclass : #IdentityObject, #category : ''', package, ''' }';
		at: 'methods' put: { (self method: 'lost ^ 1' base: nil) at: 'category' put: '*Nowhere-x'; yourself }; yourself).
	self assert: 'refused' equals: (self tagOf: reply).
	self assert: ((self text: reply) includesSubstring: name, '>>lost in `*Nowhere-x`: the category names no package that the image has') description: (self text: reply).
	reply := self evaluate: '(PackageManager apply: (ClassSave package: #', package, ' definition: ''Class { #name : #', name, ', #superclass : #IdentityObject, #category : #', package, ' }'' comment: nil newVersion: false methods: { { #instance. ''lost ^ 1''. #''*Nowhere-x'' } }) ifRefused: [ :each | each ]) text' in: w.
	self assert: ((self text: reply) includesSubstring: name, '>>lost in `*Nowhere-x`') description: (self text: reply).
	line := Dictionary new
		at: 'change' put: (Dictionary new
			at: 'kind' put: 'classSave'; at: 'package' put: package;
			at: 'definition' put: 'Class { #name : #', name, ', #superclass : #IdentityObject, #category : ''', package, ''' }';
			at: 'methods' put: { Dictionary new at: 'side' put: 'instance'; at: 'source' put: 'lost ^ 1'; at: 'category' put: '*Nowhere-x'; yourself };
			yourself);
		at: 'writer' put: 'workspace ', w;
		at: 'prior' put: #();
		yourself.
	outcome := endpoint replayChange: line seq: 1 for: McpCall new into: Dictionary new.
	self assert: 'refused' equals: (outcome at: 'outcome').
	self assert: ((outcome at: 'text') includesSubstring: name, '>>lost in `*Nowhere-x`') description: (outcome at: 'text').
	self deny: (Smalltalk includesKey: name asSymbol) ]
		ensure: [
			self removeFixtureSelector: #mcpOut.
			PackageManager apply: (ClassRemoval className: name) ifRefused: [ :refusal | nil ].
			PackageManager apply: (PackageRemoval name: package asSymbol) ifRefused: [ :refusal | nil ] ]
]

{ #category : #'tests - code' }
McpEndpointTest >> testTheQuestionSaysWhatNobodyCanTellYet [
	"Beside a class that comes in, whether a method compiles shows only then; and a class whose superclass is nowhere stays out."
	| files path package w |
	files := RecordingFiles new.
	path := '/sources/Mcp-Server/McpEndpointFixture.class.st'.
	package := (self freshName: 'McpOpen') asString.
	files at: path put: ((ToolSession on: nil) tonelOfClass: McpEndpointFixture).
	files takeBases.
	endpoint stop.
	endpoint := (McpEndpoint on: transport) sourcesWriter: (SourcesWriterBeside on: '/sources' files: files); start; yourself.
	w := self open: 'open'.
	capabilities := self asking.
	files at: path put: (files textAt: path), '
{ #category : #checks }
McpEndpointFixture >> mcpIn [
	^ ', package, '
]
'.
	#('New' 'Lost') with: #('IdentityObject' 'Nowhere') do: [ :name :superclass |
		files at: '/sources/Mcp-Server/', package, name, '.class.st' put: 'Class { #name : #', package, name, ', #superclass : #', superclass, ', #category : ''Mcp-Server'' }
' ].
	self call: 'list_packages' arguments: (Dictionary new at: 'workspace' put: w; yourself).
	[ | message |
	message := ((((self call: 'adopt_changes' arguments: (Dictionary new at: 'workspace' put: w; yourself)) at: 'inputRequests') at: 'approval') at: 'params') at: 'message'.
	{ '- McpEndpointFixture >> mcpIn: changed on disk; the file''s version is taken, if it compiles'.
		'- class ', package, 'New: changed on disk; the file''s version is taken, if the image accepts the class'.
		'- class ', package, 'Lost in Mcp-Server/', package, 'Lost.class.st: no class named Nowhere to define ', package, 'Lost under' }
		do: [ :each | self assert: (message includesSubstring: each) description: message ] ]
		ensure: [ capabilities := nil ]
]

{ #category : #'support - work beside' }
McpEndpointTest >> lineOf: aMethod params: someParams id: anIdOrNil [
	"The text of a modern request, or of a notification for nil, as a carrier's inbox has it."
	| message |
	someParams at: '_meta' put: self meta.
	message := Dictionary new at: 'jsonrpc' put: '2.0'; at: 'method' put: aMethod; at: 'params' put: someParams; yourself.
	anIdOrNil isNil ifFalse: [ message at: 'id' put: anIdOrNil ].
	^ Json render: message
]

{ #category : #'support - work beside' }
McpEndpointTest >> lineOfCall: aTool arguments: someArguments id: anId [
	^ self lineOf: 'tools/call' params: (Dictionary new at: 'name' put: aTool; at: 'arguments' put: someArguments; yourself) id: anId
]

{ #category : #'support - work beside' }
McpEndpointTest >> lineOfPing: anId [
	"A ping of the supervisor's: no version, so it is a legacy one before any initialize."
	^ Json render: (Dictionary new at: 'jsonrpc' put: '2.0'; at: 'id' put: anId; at: 'method' put: 'ping'; yourself)
]

{ #category : #'support - work beside' }
McpEndpointTest >> lineOfCancel: anId [
	^ self lineOf: 'notifications/cancelled' params: (Dictionary new at: 'requestId' put: anId; yourself) id: nil
]

{ #category : #'support - work beside' }
McpEndpointTest >> delayed: aSymbol with: someLines do: aBlock [
	"Evaluate aBlock, which calls a tool, while every work is delayed as aSymbol says (McpWork class >> delay:millis:), and someLines wait at the endpoint's inbox from the beginning. Answers the inbox."
	| inbox |
	inbox := SharedQueue new: 64.
	someLines do: [ :each | inbox nextPut: each ].
	endpoint inbox: inbox.
	McpWork delay: aSymbol millis: 0.
	[ aBlock value: inbox ] ensure: [ McpWork delay: nil millis: 0 ].
	^ inbox
]

{ #category : #'support - work beside' }
McpEndpointTest >> passMillis: anInteger [
	"Let anInteger milliseconds of the monotonic clock pass, which the reference executor's sleeps don't wait for."
	| until |
	until := SystemClock monotonicMillis + anInteger.
	[ SystemClock monotonicMillis < until ] whileTrue: [ SystemClock sleepMillis: 1 ]
]

{ #category : #'support - work beside' }
McpEndpointTest >> serveDeferred [
	"What the serving loop does with the messages put aside, before it takes another."
	[ endpoint hasDeferred ] whileTrue: [ endpoint receive: endpoint takeDeferred ]
]

{ #category : #'support - work beside' }
McpEndpointTest >> orderOf: someIds [
	"someIds in the order in which they were answered, those that were."
	^ ((transport sentObjects select: [ :each | (each includesKey: 'id') and: [ someIds includes: (each at: 'id') ] ]) collect: [ :each | each at: 'id' ]) asArray
]

{ #category : #'tests - work beside' }
McpEndpointTest >> testWhileAWorkReadsTheOthersAreServed [
	"A read that takes long: a ping, a list and another workspace's evaluation are answered before it, and it is the evaluation that lets it go on. What asks for code waits, and comes after it in its order."
	| handle other |
	handle := self open: 'reads'.
	other := self open: 'goes on'.
	self
		delayed: #waits
		with: {
			self lineOfPing: 'ping'.
			self lineOfCall: 'find_class' arguments: (Dictionary new at: 'pattern' put: 'McpWork'; yourself) id: 'find'.
			self lineOfCall: 'evaluate' arguments: (Dictionary new at: 'workspace' put: other; at: 'source' put: 'McpWork goOn. 3 + 4'; yourself) id: 'evaluate'.
			self lineOf: 'tools/list' params: Dictionary new id: 'list' }
		do: [ :inbox |
			self callAsync: 'senders' arguments: (Dictionary new at: 'workspace' put: handle; at: 'selector' put: 'goOn'; yourself) id: 'senders' ].
	self serveUntil: [ (transport responseTo: 'evaluate') notNil ].
	self assert: (transport responseTo: 'find') isNil.
	self serveDeferred.
	self assert: #('ping' 'list') asArray equals: ((self orderOf: #('ping' 'list' 'evaluate' 'senders' 'find')) copyFrom: 1 to: 2).
	self assert: 'find' equals: (self orderOf: #('ping' 'list' 'evaluate' 'senders' 'find')) last.
	self assert: '7' equals: ((self structured: ((transport responseTo: 'evaluate') at: 'result')) at: 'printString').
	self assert: (((transport responseTo: 'senders') at: 'result') at: 'isError') equals: false
]

{ #category : #'tests - work beside' }
McpEndpointTest >> testWhileAWorkWritesNoEvaluationBegins [
	"A write that takes long: an evaluation that runs already is answered meanwhile, as a ping is; one that is asked for now begins after the write, which goes on once the first is answered."
	| handle other inbox answered |
	handle := self open: 'writes'.
	other := self open: 'runs'.
	self removeFixtureSelector: #besideAWrite.
	answered := [ (transport responseTo: 'running') notNil and: [
		McpWork goOn.
		true ] ].
	inbox := McpScriptedInbox new.
	inbox
		line: (self lineOfCall: 'evaluate' arguments: (Dictionary new at: 'workspace' put: other; at: 'source' put: 'McpEndpointFixture includesSelector: #besideAWrite'; yourself) id: 'new') when: [ true ];
		line: (self lineOfPing: 'ping') when: answered.
	endpoint inbox: inbox.
	[ self callAsync: 'evaluate' arguments: (Dictionary new at: 'workspace' put: other; at: 'source' put: '[ McpWork isWaiting ] whileFalse: [ SystemClock sleepMillis: 1 ]. 5'; yourself) id: 'running'.
	  McpWork delay: #waits millis: 0.
	  self callAsync: 'save_method' arguments: (self saveArguments: 'besideAWrite ^ 1' in: handle base: 'absent') id: 'save'.
	  self serveDeferred.
	  self awaitResponse: 'new'.
	  self assert: #('running' 'ping' 'save' 'new') asArray equals: (self orderOf: #('ping' 'running' 'save' 'new')).
	  self assert: 'true' equals: ((self structured: ((transport responseTo: 'new') at: 'result')) at: 'printString') ]
		ensure: [ self removeFixtureSelector: #besideAWrite ]
]

{ #category : #'support - work beside' }
McpEndpointTest >> serveToTheEnd: someCalls haste: aBlock [
	"The endpoint's loop over a tool's calls, { tool. arguments. id } each, and the end of the input right behind them; aBlock answers for the number of messages in hand how much of it I may still do (McpScriptedInbox >> haste:). Answers the inbox."
	| inbox |
	inbox := McpScriptedInbox new.
	someCalls do: [ :each | inbox line: (self lineOfCall: (each at: 1) arguments: (each at: 2) id: (each at: 3)) when: [ true ] ].
	inbox line: McpWorkspace endMark when: [ true ]; haste: aBlock.
	endpoint serveInbox: inbox.
	^ inbox
]

{ #category : #'tests - work beside' }
McpEndpointTest >> testAnEvaluationBeforeTheEndOfTheInputIsAnswered [
	"Who pipes evaluations in and closes the input gets their answers: the one that runs, here until I have seen the end, and the one that waits for it; then the workspaces close. The carrier hears how many are open until then."
	| handle var inbox evaluation |
	handle := self open: 'piped'.
	inbox := nil.
	evaluation := [ :source :id | { 'evaluate'. Dictionary new at: 'workspace' put: handle; at: 'source' put: source; yourself. id } ].
	McpEndpointFixture hold.
	[ inbox := self
		serveToTheEnd: { evaluation value: '[ McpEndpointFixture isHeld ] whileTrue: [ SystemClock sleepMillis: 1 ]. 6 * 7' value: 'held'. evaluation value: '1 + 1' value: 'next' }
		haste: [ :count |
			count = 2 ifTrue: [ McpEndpointFixture releaseHold ].
			0 ] ] ensure: [ McpEndpointFixture releaseHold ].
	self assert: '42' equals: ((self structured: ((transport responseTo: 'held') at: 'result')) at: 'printString').
	self assert: '2' equals: ((self structured: ((transport responseTo: 'next') at: 'result')) at: 'printString').
	self assert: #(2 1 0) asArray equals: (inbox words last: 3)
]

{ #category : #'tests - work beside' }
McpEndpointTest >> testASignalEndsEvaluationsAndNoSave [
	"After the end of the input, here with two evaluations and a class to save behind them: what evaluates is answered closed, the one that runs, the one that waits and one that comes only then, and what writes is done. A signal that leaves nothing is obeyed too."
	#(1 2) do: [ :haste | | handle evaluation calls |
		handle := self open: 'hurried', haste printString.
		evaluation := [ :id | { 'evaluate'. Dictionary new at: 'workspace' put: handle; at: 'source' put: '[ McpEndpointFixture isHeld ] whileTrue: [ SystemClock sleepMillis: 1 ]. 1'; yourself. id, haste printString } ].
		calls := { evaluation value: 'runs'. evaluation value: 'waits'. { 'find_class'. Dictionary new at: 'pattern' put: 'McpWork'; yourself. 'find', haste printString }. evaluation value: 'late' }.
		McpEndpointFixture hold.
		[ self serveToTheEnd: calls haste: [ :count | (transport responseTo: 'find', haste printString) isNil ifTrue: [ 0 ] ifFalse: [ haste ] ] ] ensure: [ McpEndpointFixture releaseHold ].
		#('runs' 'waits' 'late') do: [ :each |
			self assert: 'closed' equals: (self tagOf: ((transport responseTo: each, haste printString) at: 'result')) ].
		self assert: false equals: (((transport responseTo: 'find', haste printString) at: 'result') at: 'isError').
		self setUp ]
]

{ #category : #'tests - work beside' }
McpEndpointTest >> testTheEndOfTheInputWaitsForNoChoice [
	"An evaluation that waits at its error after the end of the input: its call is answered with what there is to choose, as ever, and since nobody can choose any more, I stop."
	| handle inbox |
	handle := self open: 'waits'.
	inbox := self
		serveToTheEnd: { { 'evaluate'. Dictionary new at: 'workspace' put: handle; at: 'source' put: '[ Error signal: ''halt'' ] withRestart: #skip do: [ 1 ]'; at: 'waitAtError' put: true; yourself. 'waits' } }
		haste: nil.
	self assert: ((self structured: ((transport responseTo: 'waits') at: 'result')) includesKey: 'waiting').
	self assert: 0 equals: inbox words last
]

{ #category : #'tests - work beside' }
McpEndpointTest >> testTheEndOfTheInputWaitsForWhatWasPutAside [
	"A call that takes long lets me take what waits, the end of the input too. I tell the carrier how many messages I have in hand: that call, and one put aside with it, then the one alone, and none when my stop begins. So the host counts the time for the stop from there. What came before the end is answered."
	| inbox |
	inbox := McpScriptedInbox new.
	inbox
		line: (self lineOfCall: 'senders' arguments: (Dictionary new at: 'selector' put: 'goOn'; yourself) id: 'senders') when: [ true ];
		line: (self lineOfPing: 'ping') when: [ McpWork isWaiting ];
		line: (self lineOfCall: 'find_class' arguments: (Dictionary new at: 'pattern' put: 'McpWork'; yourself) id: 'find') when: [ true ];
		line: McpWorkspace endMark when: [
			McpWork goOn.
			true ];
		line: 'never taken' when: [ true ].
	McpWork delay: #waits millis: 0.
	[ endpoint serveInbox: inbox ] ensure: [ McpWork delay: nil millis: 0 ].
	self assert: #('ping' 'senders' 'find') asArray equals: (self orderOf: #('ping' 'senders' 'find')).
	self assert: #(1 2 1 0) asArray equals: inbox words
]

{ #category : #'tests - work beside' }
McpEndpointTest >> testACancelEndsAReadThatWouldNeverEnd [
	"The client's cancel of a read that waits for what never comes: no reply, and the next call is served."
	self
		delayed: #stands
		with: { self lineOfCancel: 'senders' }
		do: [ :inbox | self callAsync: 'senders' arguments: (Dictionary new at: 'selector' put: 'goOn'; yourself) id: 'senders' ].
	self assert: (transport responseTo: 'senders') isNil.
	self assert: 0 equals: endpoint callsInFlight.
	self assert: ((self structured: (self call: 'find_class' arguments: (Dictionary new at: 'pattern' put: 'McpWork'; yourself))) at: 'classes') notEmpty
]

{ #category : #'tests - work beside' }
McpEndpointTest >> testAWriteGoesToItsEndInSpiteOfItsCancel [
	"The client's cancel of a write that has begun: no reply, the method is there, and the next reply says so, once."
	| handle other var reply |
	handle := self open: 'writes'.
	other := self open: 'lets go on'.
	self removeFixtureSelector: #besideAWrite.
	[ self callAsync: 'evaluate' arguments: (Dictionary new at: 'workspace' put: other; at: 'source' put: '| until | [ McpWork isWaiting ] whileFalse: [ SystemClock sleepMillis: 1 ]. until := SystemClock monotonicMillis + 500. [ SystemClock monotonicMillis < until ] whileTrue: [ SystemClock sleepMillis: 1 ]. McpWork goOn'; yourself) id: 'running'.
	  self
		delayed: #waits
		with: { self lineOfCancel: 'save' }
		do: [ :inbox | self callAsync: 'save_method' arguments: (self saveArguments: 'besideAWrite ^ 1' in: handle base: 'absent') id: 'save' ].
	  self assert: (transport responseTo: 'save') isNil.
	  self assert: (McpEndpointFixture includesSelector: #besideAWrite).
	  reply := self call: 'image_info' arguments: Dictionary new.
	  self assert: 1 equals: ((self structured: reply) at: 'completedAfterCancel') size.
	  self assert: ((self text: reply) includesSubstring: 'save_method had begun to write when it was cancelled, and was completed: McpEndpointFixture').
	  self deny: ((self structured: (self call: 'image_info' arguments: Dictionary new)) includesKey: 'completedAfterCancel') ]
		ensure: [ self removeFixtureSelector: #besideAWrite ]
]

{ #category : #'tests - work beside' }
McpEndpointTest >> testACancelAfterTheWriteIsToldAsCompleted [
	"define_class is cancelled when the class is there and the call reads its base: it goes to its end, without a reply, and the next reply names the class. The class's initialize lets the work after the write wait."
	| handle name inbox |
	handle := self open: 'defines'.
	name := (self freshName: 'McpCancelled') asString.
	inbox := McpScriptedInbox new.
	inbox
		line: (self lineOfCancel: 'define') when: [ McpWork isWaiting ];
		line: (self lineOfPing: 'ping') when: [
			McpWork goOn.
			true ].
	endpoint inbox: inbox.
	[ | reply |
	  self
		callAsync: 'define_class'
		arguments: (Dictionary new
			at: 'workspace' put: handle;
			at: 'package' put: 'Mcp-Server';
			at: 'base' put: 'absent';
			at: 'definition' put: 'Class { #name : #', name, ', #superclass : #IdentityObject, #category : ''Mcp-Server'' }';
			at: 'methods' put: { Dictionary new at: 'side' put: 'class'; at: 'source' put: 'initialize McpWork delay: #waits millis: 0'; yourself };
			yourself)
		id: 'define'.
	  self assert: (transport responseTo: 'define') isNil description: (transport responseTo: 'define') printString.
	  self assert: 0 equals: endpoint callsInFlight.
	  self assert: (Smalltalk includesKey: name asSymbol).
	  reply := self call: 'image_info' arguments: Dictionary new.
	  self assert: { 'define_class had begun to write when it was cancelled, and was completed: ', name } equals: ((self structured: reply) at: 'completedAfterCancel') asArray ]
		ensure: [
			McpWork delay: nil millis: 0.
			(Smalltalk includesKey: name asSymbol) ifTrue: [ PackageManager apply: (ClassRemoval className: name asSymbol) ].
			SystemChangeNotifier flush ]
]

{ #category : #'tests - work beside' }
McpEndpointTest >> testAPingWaitsWhileTheWorkStandsStill [
	"A work that waits for what never comes: pings are answered until it has stood still for the limit, and not from then on. The supervisor restarts the image for that. Lists and cancels are still heard; the ping is answered where the work ends after all."
	| inbox stands |
	endpoint stillMillis: 200 workMillis: 3600000.
	stands := [ endpoint workStands ].
	inbox := McpScriptedInbox new.
	inbox
		line: (self lineOfPing: 'early') when: [ true ];
		line: (self lineOfPing: 'late') when: stands;
		line: (self lineOf: 'tools/list' params: Dictionary new id: 'list') when: stands;
		line: (self lineOfCancel: 'senders') when: stands.
	endpoint inbox: inbox.
	McpWork delay: #stands millis: 0.
	self callAsync: 'senders' arguments: (Dictionary new at: 'selector' put: 'goOn'; yourself) id: 'senders'.
	self assert: #('early' 'list' 'late') asArray equals: (self orderOf: #('early' 'late' 'list'))
]

{ #category : #'tests - work beside' }
McpEndpointTest >> testAWorkThatGoesOnForEverIsFoundInTheEnd [
	"A work that computes stands never still, and is no work any more after the limit for all of it."
	| work |
	work := McpWork call: nil steps: nil.
	self passMillis: 20.
	work lookWithin: 3600000 inAll: 0.
	self deny: work stands description: 'too early for a look'.
	work lookWithin: 4 inAll: 1.
	self assert: work stands
]

{ #category : #'tests - work beside' }
McpEndpointTest >> testACallThatWaitsForTheWorkCanBeCancelledAndKeepsItsPlace [
	"A call put aside is dropped by its cancel, and a workspace's later call isn't served before its earlier one."
	| handle other |
	handle := self open: 'in order'.
	other := self open: 'goes on'.
	self
		delayed: #waits
		with: {
			self lineOfCall: 'method_source' arguments: (Dictionary new at: 'workspace' put: handle; at: 'class' put: 'McpWork'; at: 'side' put: 'class'; at: 'selector' put: 'goOn'; yourself) id: 'first'.
			self lineOfCall: 'evaluate' arguments: (Dictionary new at: 'workspace' put: handle; at: 'source' put: '1'; yourself) id: 'second'.
			self lineOfCall: 'find_class' arguments: (Dictionary new at: 'pattern' put: 'McpWork'; yourself) id: 'dropped'.
			self lineOfCancel: 'dropped'.
			self lineOfCall: 'evaluate' arguments: (Dictionary new at: 'workspace' put: other; at: 'source' put: 'McpWork goOn'; yourself) id: 'other' }
		do: [ :inbox | self callAsync: 'senders' arguments: (Dictionary new at: 'selector' put: 'goOn'; yourself) id: 'senders' ].
	self serveDeferred.
	self awaitResponse: 'second'.
	self assert: #('senders' 'first' 'second') asArray equals: (self orderOf: #('senders' 'first' 'second' 'dropped'))
]

{ #category : #'tests - work beside' }
McpEndpointTest >> testALongWorkReportsItsProgress [
	"A call with a progress token hears how long its work goes on, each time more, and how many steps are done where the work tells them."
	| handle reports params work |
	handle := self open: 'goes on'.
	endpoint progressIntervalMillis: 1.
	self callAsync: 'evaluate' arguments: (Dictionary new at: 'workspace' put: handle; at: 'source' put: '| until | [ McpWork isWaiting ] whileFalse: [ SystemClock sleepMillis: 1 ]. until := SystemClock monotonicMillis + 700. [ SystemClock monotonicMillis < until ] whileTrue: [ SystemClock sleepMillis: 1 ]. McpWork goOn'; yourself) id: 'running'.
	params := Dictionary new at: 'name' put: 'senders'; at: 'arguments' put: (Dictionary new at: 'selector' put: 'goOn'; yourself); yourself.
	self
		delayed: #waits
		with: #()
		do: [ :inbox | | meta |
			meta := self meta.
			meta at: 'progressToken' put: 'token'.
			params at: '_meta' put: meta.
			self send: (Dictionary new at: 'jsonrpc' put: '2.0'; at: 'id' put: 'senders'; at: 'method' put: 'tools/call'; at: 'params' put: params; yourself) ].
	reports := ((transport notifications: 'notifications/progress') select: [ :each | ((each at: 'params') at: 'progressToken') = 'token' ]) collect: [ :each | each at: 'params' ].
	self assert: reports notEmpty.
	self assert: (reports allSatisfy: [ :each | (each at: 'message') beginsWith: 'senders: ' ]).
	2 to: reports size do: [ :index | self assert: ((reports at: index) at: 'progress') > ((reports at: index - 1) at: 'progress') ].
	work := McpWork newSteps.
	(ToolSession on: McpReplyCapture new) steps: work; noteStep: 3 of: 10 what: 'changes'.
	self assert: 2 equals: (McpWork call: nil steps: work) done.
	self assert: 10 equals: (McpWork call: nil steps: work) total
]

{ #category : #'tests - work beside' }
McpEndpointTest >> testOnlyWhatNeedsItsWorkspaceIsServedBesideAWork [
	"The calls that are served while the endpoint waits for a work, by name, over the whole tool table: a tool added is not one of them until somebody has looked whether it asks for code."
	| handle reading writing |
	handle := self open: 'asks'.
	reading := OrderedCollection new.
	writing := OrderedCollection new.
	(McpTools rowsFor: #all) do: [ :row | | params |
		params := Dictionary new at: 'name' put: (row at: 1); at: 'arguments' put: (Dictionary new at: 'workspace' put: handle; yourself); yourself.
		(endpoint serves: params besideACallOf: 'senders') ifTrue: [ reading add: (row at: 1) ].
		(endpoint serves: params besideACallOf: 'adopt_changes') ifTrue: [ writing add: (row at: 1) ] ].
	self assert: #('answer_evaluation' 'evaluate' 'inspect' 'release' 'run_tests') asArray equals: reading asArray sorted.
	self assert: #('answer_evaluation') asArray equals: writing asArray
]

{ #category : #'tests - work beside' }
McpEndpointTest >> testAHandlerThatGoesOverManyFilesBreathes [
	"A loop in the endpoint's own process: a ping is answered in it, and a cancel ends the call there. Without a call in hand nothing is served. The cancel is sent once the loop has begun, and is heard before it ends: each round takes at least the time after which the endpoint serves again, so the second one hears it at the latest, however slow the machine is."
	| inbox call var rounds var goneOn |
	inbox := McpScriptedInbox new.
	inbox
		line: (self lineOfPing: 'ping') when: [ true ];
		line: (self lineOfCancel: 'long') when: [ (transport responseTo: 'ping') notNil ].
	endpoint inbox: inbox.
	self passMillis: McpEndpoint graceMillis + 1.
	endpoint breathe.
	self assert: (transport responseTo: 'ping') isNil.
	call := McpCall
		id: 'long'
		scope: #stdio
		exchange: nil
		era: #modern
		version: '2026-07-28'
		row: (McpTools rows detect: [ :each | (each at: 1) = 'adopt_changes' ])
		arguments: Dictionary new
		progressToken: nil.
	rounds := 0.
	goneOn := false.
	endpoint calls add: call.
	endpoint working: call do: [
		[ rounds < 5 ] whileTrue: [
			rounds := rounds + 1.
			self passMillis: McpEndpoint graceMillis + 1.
			endpoint breathe ].
		goneOn := true ].
	self deny: goneOn.
	self assert: rounds <= 2 description: rounds printString.
	self assert: (transport responseTo: 'ping') notNil.
	self assert: 0 equals: endpoint callsInFlight
]

{ #category : #'tests - long replies' }
McpEndpointTest >> pagesOf: aTool rows: aKey arguments: someArguments limit: anInteger [
	"All rows of a list, page by page as next says."
	| all var from |
	all := OrderedCollection new.
	from := 1.
	[ from isNil ] whileFalse: [ | page |
		page := self structured: (self call: aTool arguments: (someArguments copy at: 'from' put: from; at: 'limit' put: anInteger; yourself)).
		self assert: (page at: aKey) size <= anInteger.
		self assert: from equals: (page at: 'from').
		all addAll: (page at: aKey).
		from := page at: 'next' ifAbsent: [ self assert: all size equals: (page at: 'total'). nil ] ].
	^ all asArray
]

{ #category : #'tests - long replies' }
McpEndpointTest >> testTheListsAreAnsweredByPages [
	"list_packages and list_classes, as implementors: from and limit, the total, and where to go on. A program of 5,000 classes in a package got 805,000 characters."
	| names var whole past |
	names := [ :rows | rows collect: [ :each | each at: 'name' ] ].
	whole := names value: (self pagesOf: 'list_packages' rows: 'packages' arguments: Dictionary new limit: 1000).
	self assert: (PackageManager packageNames allSatisfy: [ :each | whole includes: each asString ]).
	self assert: whole equals: (names value: (self pagesOf: 'list_packages' rows: 'packages' arguments: Dictionary new limit: 7)).
	whole := self pagesOf: 'list_classes' rows: 'classes' arguments: (Dictionary new at: 'package' put: 'Mcp-Server'; yourself) limit: 1000.
	self assert: ((names value: whole) includes: 'McpEndpoint').
	self assert: (names value: whole) asArray sorted equals: (names value: whole).
	self assert: (names value: whole) equals: (names value: (self pagesOf: 'list_classes' rows: 'classes' arguments: (Dictionary new at: 'package' put: 'Mcp-Server'; yourself) limit: 5)).
	past := self structured: (self call: 'list_classes' arguments: (Dictionary new at: 'package' put: 'Mcp-Server'; at: 'from' put: whole size + 1; yourself)).
	self assert: #() asArray equals: (past at: 'classes').
	self assert: whole size equals: (past at: 'total').
	self deny: (past includesKey: 'next').
	self assert: 'badRequest' equals: (self tagOf: (self call: 'list_packages' arguments: (Dictionary new at: 'limit' put: 0; yourself)))
]

{ #category : #'tests - long replies' }
McpEndpointTest >> testAPageIsNotLongerThanAReplyShows [
	"Whatever limit asks for: what is cut off comes with next. A row that is too long by itself comes alone."
	| page shown |
	page := [ :count :size | ((endpoint
		fitting: (Dictionary new at: 'result' put: (Dictionary new
			at: 'total' put: count + 10; at: 'from' put: 11; at: 'limit' put: 1000;
			at: 'rows' put: ((1 to: count) collect: [ :each | Dictionary new at: 'name' put: (String new: size withAll: $x); yourself ]) asArray; yourself); yourself)
		rows: 'rows') at: 'result') ].
	shown := #(500 1000) collect: [ :count | | result |
		result := page value: count value: 150.
		self assert: (Json render: result) size <= (McpEndpoint textLimit + 20).
		self assert: 11 + (result at: 'rows') size equals: (result at: 'next').
		(result at: 'rows') size ].
	self assert: shown first equals: shown last.
	self assert: shown first > 200.
	self deny: ((page value: 200 value: 150) includesKey: 'next').
	self assert: 1 equals: ((page value: 3 value: McpEndpoint textLimit) at: 'rows') size
]

{ #category : #'tests - long replies' }
McpEndpointTest >> testAnExportThatNoReplyHoldsIsRefused [
	"With what to do instead: here no file of the project has it, so its classes one by one."
	| refused |
	refused := self call: 'export_tonel' arguments: (Dictionary new at: 'package' put: 'Kernel-Collections'; yourself).
	self assert: 'tooLong' equals: (self tagOf: refused).
	self assert: ((self text: refused) includesSubstring: 'export its classes one by one').
	self deny: ((self text: refused) includesSubstring: 'Read the files').
	self deny: ((self call: 'export_tonel' arguments: (Dictionary new at: 'class' put: 'Set'; yourself)) at: 'isError')
]

{ #category : #'tests - long replies' }
McpEndpointTest >> testAnExportThatIsInTheFilesNamesThem [
	| refused |
	endpoint stop.
	endpoint := (McpEndpoint on: transport) sourcesWriter: (SourcesWriterBeside on: '/sources' files: (RecordingFiles new takeBases; yourself) applicationPackages: #(#System)); start; yourself.
	refused := self call: 'export_tonel' arguments: (Dictionary new at: 'class' put: 'PackageManager'; yourself).
	self assert: 'tooLong' equals: (self tagOf: refused).
	self assert: ((self text: refused) includesSubstring: 'Read the files instead: System/PackageManager.class.st')
]

{ #category : #'tests - long replies' }
McpEndpointTest >> filesChanged: aNumber [
	"An endpoint over files of which aNumber differ from what was read (files:)."
	^ self answer: 2 in: (self files: aNumber) from: 1 to: aNumber
]

{ #category : #'tests - long replies' }
McpEndpointTest >> files: aNumber [
	"An endpoint over aNumber files, each as it was read, a third of them in the package Many-A and the rest in Many-B; each has a class that the image doesn't have, with one method. Answers the files."
	| files |
	files := RecordingFiles new.
	self answer: 1 in: files from: 1 to: aNumber.
	files takeBases.
	endpoint stop.
	endpoint := (McpEndpoint on: transport) sourcesWriter: (SourcesWriterBeside on: '/sources' files: files); start; yourself.
	^ files
]

{ #category : #'tests - long replies' }
McpEndpointTest >> answer: anInteger in: files from: aFirst to: aLast [
	"The method in the files with these numbers (files:) answers anInteger from now on. Answers files."
	aFirst to: aLast do: [ :index | | package name |
		package := index \\ 3 = 0 ifTrue: [ 'Many-A' ] ifFalse: [ 'Many-B' ].
		name := 'ManyProbe', index printString.
		files at: '/sources/', package, '/', name, '.class.st' put: 'Class {
	#name : #', name, ',
	#superclass : #IdentityObject,
	#category : ''', package, '''
}

{ #category : #probe }
', name, ' >> answer [
	^ ', anInteger printString, '
]
' ].
	^ files
]

{ #category : #'tests - long replies' }
McpEndpointTest >> testImageInfoCountsManyChangedFilesByPackage [
	"Up to fifty are named. Of more the first fifty, and how many files and changes each package has. 2,000 changed files were 428,000 characters."
	| var info sizes |
	self filesChanged: 30.
	info := self structured: (self call: 'image_info' arguments: Dictionary new).
	self assert: 30 equals: (info at: 'diverged') size.
	self deny: (info includesKey: 'divergedMore').
	self deny: (info includesKey: 'divergedByPackage').
	sizes := #(120 240) collect: [ :count | | reply |
		self filesChanged: count.
		reply := self call: 'image_info' arguments: Dictionary new.
		info := self structured: reply.
		self assert: 50 equals: (info at: 'diverged') size.
		self assert: count - 50 equals: (info at: 'divergedMore').
		self assert: { 'Many-B'. 'Many-A' } equals: ((info at: 'divergedByPackage') collect: [ :each | each at: 'package' ]) asArray.
		self assert: { count * 2 // 3. count // 3 } equals: ((info at: 'divergedByPackage') collect: [ :each | each at: 'files' ]) asArray.
		(self text: reply) size ].
	self assert: sizes last - sizes first < 200 description: sizes printString
]

{ #category : #'tests - long replies' }
McpEndpointTest >> noticesOf: aResult [
	^ (self structured: aResult) at: 'notices' ifAbsent: [ #() ]
]

{ #category : #'tests - long replies' }
McpEndpointTest >> testManyFilesChangedAtOnceAreOneNotice [
	"A workspace that watches a package of which many files changed, as after a branch was switched, is told once, with the number of files and packages, and the gate holds its next evaluation once. For 300 files it was told of 14 changes in each of 22 calls."
	#(60 120) do: [ :count | | files w var reply notice |
		files := self files: count.
		files textFiles: 16.
		w := self watching: 'Many-A'.
		self answer: 2 in: files from: 1 to: count.
		reply := self evaluate: '3 + 4' in: w.
		self assert: 'dependenciesChanged' equals: (self tagOf: reply).
		self assert: 1 equals: (self noticesOf: reply) size.
		notice := (self noticesOf: reply) first.
		self assert: 'disk' equals: (notice at: 'kind').
		self assert: count equals: (notice at: 'files').
		self assert: { count * 2 // 3. count // 3 } equals: ((notice at: 'packages') collect: [ :each | each at: 'files' ]) asArray.
		"Each call compares the next few files with the image, and has nothing new to tell."
		count // 16 + 2 timesRepeat: [
			reply := self evaluate: '3 + 4' in: w.
			self deny: (reply at: 'isError').
			self assert: #() asArray equals: (self noticesOf: reply) asArray ] ]
]

{ #category : #'tests - long replies' }
McpEndpointTest >> testWhatChangesAfterManyFilesIsNewsAgain [
	"One file more, and the same files with something else in them; then all of them as they were. A workspace that took nothing of them into account hears of none."
	| files w other told |
	files := self files: 60.
	w := self watching: 'Many-A'.
	other := self open: 'elsewhere'.
	told := [ :handle | | reply notices |
		reply := self evaluate: '3 + 4' in: handle.
		notices := self noticesOf: reply.
		self assert: notices isEmpty equals: (reply at: 'isError') not.
		self assert: notices size <= 1.
		notices isEmpty ifTrue: [ nil ] ifFalse: [ { notices first at: 'files'. notices first at: 'returned' } ] ].
	self answer: 2 in: files from: 1 to: 45.
	self assert: { 45. 0 } equals: (told value: w).
	self assert: nil equals: (told value: w).
	self answer: 2 in: files from: 46 to: 48.
	self assert: { 3. 0 } equals: (told value: w).
	self answer: 3 in: files from: 1 to: 40.
	self assert: { 40. 0 } equals: (told value: w).
	self answer: 1 in: files from: 1 to: 48.
	self assert: { 0. 48 } equals: (told value: w).
	self assert: nil equals: (told value: w).
	self answer: 3 in: files from: 1 to: 40.
	self assert: { 40. 0 } equals: (told value: w).
	self assert: nil equals: (told value: other)
]

{ #category : #'tests - long replies' }
McpEndpointTest >> testFewChangedFilesAreToldOneByOne [
	| files w reply |
	files := self files: 60.
	w := self watching: 'Many-A'.
	self answer: 2 in: files from: 1 to: 30.
	reply := self evaluate: '3 + 4' in: w.
	self assert: 'dependenciesChanged' equals: (self tagOf: reply).
	self assert: ((self noticesOf: reply) allSatisfy: [ :each | (each at: 'kind') = 'changed' and: [ (each at: 'package') = 'Many-A' ] ]).
	self assert: 10 equals: (self noticesOf: reply) size + ((self structured: reply) at: 'noticesWaiting' ifAbsent: [ 0 ])
]

{ #category : #'tests - long replies' }
McpEndpointTest >> testTheGateHoldsAnotherWritersChangeAmongManyFiles [
	"The one notice of the disk takes no other's place: a method that the workspace read and the user saves meanwhile is told beside it. adopt_changes passes with changes on disk alone, and is held by that one."
	| files w var reply var kinds |
	files := self files: 60.
	w := self watching: 'Many-A'.
	self call: 'watch' arguments: (Dictionary new at: 'workspace' put: w; at: 'items' put: { Dictionary new at: 'class' put: 'McpEndpointFixture'; yourself }; yourself).
	self answer: 2 in: files from: 1 to: 60.
	[ McpEndpointFixture addSelector: #mcpAmongMany withMethod: (Compiler compile: 'mcpAmongMany ^ 1' in: McpEndpointFixture classified: #checks).
	reply := self call: 'adopt_changes' arguments: (Dictionary new at: 'workspace' put: w; yourself).
	self assert: 'dependenciesChanged' equals: (self tagOf: reply).
	kinds := ((self noticesOf: reply) collect: [ :each | each at: 'kind' ]) asArray sorted.
	self assert: #('changed' 'disk') asArray equals: kinds.
	self answer: 3 in: files from: 1 to: 60.
	reply := self call: 'adopt_changes' arguments: (Dictionary new at: 'workspace' put: w; yourself).
	"None of it can come in, since the image has none of the classes; but the call was carried out."
	self deny: (reply at: 'isError').
	self assert: 50 equals: ((self structured: reply) at: 'files') size.
	self assert: 10 equals: ((self structured: reply) at: 'filesMore') ]
		ensure: [ self removeFixtureSelector: #mcpAmongMany ]
]

{ #category : #'tests - long replies' }
McpEndpointTest >> watching: aPackageName [
	"A workspace that watches aPackageName."
	| w |
	w := self open: 'many'.
	self call: 'watch' arguments: (Dictionary new at: 'workspace' put: w; at: 'items' put: { Dictionary new at: 'package' put: aPackageName; yourself }; yourself).
	^ w
]

{ #category : #'tests - long replies' }
McpEndpointTest >> adopting: someArguments [
	"adopt_changes with the user's yes; its result."
	| id |
	capabilities := self asking.
	id := self nextId.
	self callAsync: 'adopt_changes' arguments: someArguments id: id.
	^ self retryTool: 'adopt_changes' arguments: someArguments state: (((self awaitResponse: id) at: 'result') at: 'requestState') decision: 'adopt'
]

{ #category : #'tests - long replies' }
McpEndpointTest >> testWhatManyFilesBroughtInIsOneNotice [
	"Forty methods that come in from the disk, or 130, more than a workspace's queue has room for, are one notice, for the workspace that took them in and for one that had read them, and what it had not been told yet of the change on disk is over. Three are told one by one."
	| selectors |
	selectors := (1 to: 130) collect: [ :each | ('mcpBroughtIn', each printString) asSymbol ].
	[ #(130 40 3) do: [ :count | | files path asks reads install changed var reply |
		path := '/sources/Mcp-Server/McpEndpointFixture.class.st'.
		install := [ :answer | (selectors first: count) do: [ :each | McpEndpointFixture addSelector: each withMethod: (Compiler compile: each, ' ^ ', answer in: McpEndpointFixture classified: #checks) ] ].
		(selectors copyFrom: count + 1 to: selectors size) do: [ :each | self removeFixtureSelector: each ].
		install value: '2'.
		files := RecordingFiles new.
		changed := (ToolSession on: nil) tonelOfClass: McpEndpointFixture.
		install value: '1'.
		files at: path put: ((ToolSession on: nil) tonelOfClass: McpEndpointFixture).
		files takeBases.
		endpoint stop.
		endpoint := (McpEndpoint on: transport) sourcesWriter: (SourcesWriterBeside on: '/sources' files: files); start; yourself.
		asks := self watching: 'Mcp-Server'.
		reads := self watching: 'Mcp-Server'.
		files at: path put: changed.
		reply := self adopting: (Dictionary new at: 'workspace' put: asks; yourself).
		self deny: (reply at: 'isError').
		self assert: 2 equals: McpEndpointFixture new mcpBroughtIn1.
		self assertBroughtIn: count by: (self noticesOf: reply).
		reply := self evaluate: '3 + 4' in: reads.
		self assert: 'dependenciesChanged' equals: (self tagOf: reply).
		self assertBroughtIn: count by: (self noticesOf: reply).
		{ asks. reads } do: [ :each |
			reply := self evaluate: '3 + 4' in: each.
			self deny: (reply at: 'isError') description: (self text: reply) ] ] ]
			ensure: [ selectors do: [ :each | self removeFixtureSelector: each ] ]
]

{ #category : #'tests - long replies' }
McpEndpointTest >> assertBroughtIn: aNumber by: someNotices [
	(aNumber > 30)
		ifTrue: [
			self assert: #('takenIn') asArray equals: (someNotices collect: [ :each | each at: 'kind' ]) asArray.
			self assert: aNumber = ((someNotices first at: 'count') + (someNotices first at: 'untold')) description: (someNotices first at: 'text').
			self assert: aNumber < 100 equals: (someNotices first at: 'untold') = 0.
			self assert: #('Mcp-Server') asArray equals: (someNotices first at: 'packages') asArray ]
		ifFalse: [
			self assert: aNumber equals: someNotices size.
			self assert: (someNotices allSatisfy: [ :each | (each at: 'change') = 'methodChanged' ]) ]
]

{ #category : #'tests - long replies' }
McpEndpointTest >> testAnAdoptionOfManyFilesIsOneAndKeepsItsPace [
	"The user is asked once about all files, each of them compared with the image before, and on the yes all come in. From a workspace that had been told of nothing only those came in that the polls had compared, sixteen each, and the rest said that it remained. And the writer gets each text three times at most, and lists the files that differ a few times: each was polled by itself
	once it had come in, and each poll listed all that still differed."
	| counts |
	counts := #(40 80) collect: [ :count | | files names writer |
		files := RecordingFiles new.
		writer := McpCountingWriter on: '/sources' files: files.
		names := (1 to: count) collect: [ :each | 'ManyAdopted', each printString ].
		[ | w reply result |
		names do: [ :name | PackageManager apply: (ClassSave package: #'Mcp-Server' definition: 'Class { #name : #', name, ', #superclass : #IdentityObject, #category : ''Mcp-Server'' }' comment: nil newVersion: false methods: { { #instance. 'answer ^ 1'. #probe } }) ifRefused: [ :refusal | self fail: refusal text ] ].
		names do: [ :name | files at: '/sources/Mcp-Server/', name, '.class.st' put: ((ToolSession on: nil) tonelOfClass: (Smalltalk at: name asSymbol)) ].
		files takeBases; textFiles: 4.
		endpoint stop.
		endpoint := (McpEndpoint on: transport) sourcesWriter: writer; start; yourself.
		w := self open: 'many'.
		names do: [ :name | | path |
			path := '/sources/Mcp-Server/', name, '.class.st'.
			files at: path put: (self replace: '^ 1' with: '^ 2' in: (files textAt: path)) ].
		reply := self adopting: (Dictionary new at: 'workspace' put: w; yourself).
		self deny: (reply at: 'isError').
		self assert: (names allSatisfy: [ :name | (Smalltalk at: name asSymbol) new answer = 2 ]).
		result := self structured: reply.
		count > 50
			ifTrue: [
				self assert: count equals: (result at: 'adopted').
				self assert: #() asArray equals: (result at: 'files') ]
			ifFalse: [ self assert: count equals: ((result at: 'files') select: [ :each | (each at: 'state') = 'adopted' ]) size ].
		self assert: #() asArray equals: (result at: 'remaining').
		self assert: writer texts <= (count * 3) description: writer texts printString.
		writer listed ]
			ensure: [ names do: [ :name | PackageManager apply: (ClassRemoval className: name asSymbol) ifRefused: [ :refusal | nil ] ] ] ].
	self assert: counts last <= (counts first * 2 + 10) description: counts printString
]

{ #category : #'tests - long replies' }
McpEndpointTest >> testANoticeThatWaitsAsksTheWriterNothing [
	"The notice of many files is made for the files as they are when a reply heads it. While it waits for its workspace's next call, the rounds of the loop, for whatever they serve, leave it alone."
	| files writer waits other before |
	files := self files: 60.
	writer := McpCountingWriter on: '/sources' files: files.
	endpoint stop.
	endpoint := (McpEndpoint on: transport) sourcesWriter: writer; start; yourself.
	waits := self watching: 'Many-A'.
	other := self open: 'other'.
	self answer: 2 in: files from: 1 to: 60.
	6 timesRepeat: [ self evaluate: '3 + 4' in: other ].
	before := writer events.
	self assert: before > 0.
	6 timesRepeat: [ self evaluate: '3 + 4' in: other ].
	self assert: before equals: writer events.
	self assert: 60 equals: ((self noticesOf: (self evaluate: '3 + 4' in: waits)) first at: 'files')
]

{ #category : #'tests - long replies' }
McpEndpointTest >> questionOfAdopting: someKeys in: aHandle [
	"What the user is asked when everything is to be taken in and the image's version of someKeys stays."
	^ ((((self call: 'adopt_changes' arguments: (Dictionary new at: 'workspace' put: aHandle; at: 'keep' put: someKeys; yourself)) at: 'inputRequests') at: 'approval') at: 'params') at: 'message'
]

{ #category : #'tests - long replies' }
McpEndpointTest >> testTheQuestionNamesWhatIsGraveHoweverManyFilesThereAre [
	"Up to fifty files each stands with its changes. Of more the user reads by name what goes, what loses something and what somebody made in the image, though these files are the last ones, then the first of the others, and of the rest the numbers for each package. So twice the files make the question no longer. A class that went to another package's folder is none that goes."
	| files names specials define path change graves words var shown |
	files := RecordingFiles new.
	names := (1 to: 140) collect: [ :each | 'GraveAdopt', each printString ].
	specials := #('GraveZBoth' 'GraveZGoes' 'GraveZKept' 'GraveZLoses' 'GraveZMethod' 'GraveZMoved').
	path := [ :name | '/sources/Mcp-Server/', name, '.class.st' ].
	define := [ :name :variables |
		PackageManager apply: (ClassSave package: #'Mcp-Server' definition: 'Class { #name : #', name, ', #superclass : #IdentityObject, ', variables, '#category : ''Mcp-Server'' }' comment: nil newVersion: false methods: (#('answer' 'more') collect: [ :each | { #instance. each, ' ^ 1'. #probe } ])) ifRefused: [ :refusal | self fail: refusal text ].
		files at: (path value: name) put: ((ToolSession on: nil) tonelOfClass: (Smalltalk at: name asSymbol)) ].
	change := [ :name :old :new | files at: (path value: name) put: (self replace: old with: new in: (files textAt: (path value: name))) ].
	graves := #('class GraveZGoes' 'class GraveZLoses' 'GraveZBoth >> answer' 'GraveZKept >> answer' 'GraveZMethod >> more').
	words := #('changed on disk; removed from the image, as on disk, with 2 methods'
		'changed on disk; the file''s version is taken, if the image accepts the class. Its objects lose `plain`. With it goes what the class has in `Shared`'
		'changed on disk and in the image; the file''s version is taken, if it compiles'
		'changed on disk and in the image; the image''s version is kept and written over the file'
		'changed on disk; removed from the image, as on disk').
	[ | w sizes |
	names do: [ :name | define value: name value: '' ].
	specials do: [ :name | define value: name value: (name = 'GraveZLoses' ifTrue: [ '#instVars : [ ''kept'', ''plain'' ], #classVars : [ ''var Shared'' ], ' ] ifFalse: [ '' ]) ].
	files takeBases; textFiles: 16.
	endpoint stop.
	endpoint := (McpEndpoint on: transport) sourcesWriter: (SourcesWriterBeside on: '/sources' files: files); start; yourself.
	capabilities := self asking.
	w := self open: 'grave'.
	#('GraveZBoth' 'GraveZKept') do: [ :name |
		PackageManager apply: (MethodSave behavior: (Smalltalk at: name asSymbol) source: 'answer ^ 3' category: #probe) ifRefused: [ :refusal | self fail: refusal text ].
		change value: name value: '^ 1' value: '^ 2' ].
	files at: '/sources/Web-Tools/GraveZMoved.class.st' put: (self replace: '''Mcp-Server''' with: '''Web-Tools''' in: (files textAt: (path value: 'GraveZMoved'))).
	#('GraveZGoes' 'GraveZMoved') do: [ :name | files remove: (path value: name) ].
	change value: 'GraveZLoses' value: '''kept'', ''plain''' value: '''kept'''.
	change value: 'GraveZLoses' value: '	#classVars : [ ''var Shared'' ],
' value: ''.
	files at: (path value: 'GraveZMethod') put: ([ :text | text copyFrom: 1 to: (text indexOfSubstring: '{ #category : #probe }
GraveZMethod >> more') - 1 ] value: (files textAt: (path value: 'GraveZMethod'))).
	shown := 0.
	sizes := #(20 70 140) collect: [ :count | | message |
		names doWithIndex: [ :name :index | (index > shown and: [ index <= count ]) ifTrue: [ change value: name value: '^ 1' value: '^ 2' ] ].
		shown := count.
		message := self questionOfAdopting: #('GraveZKept >> answer') in: w.
		graves with: words do: [ :key :line | | class place |
			class := key copyFrom: (key indexOfSubstring: 'Grave') to: key size.
			place := count > 50 ifTrue: [ ' in Mcp-Server/', ((class includesSubstring: ' ') ifTrue: [ class copyUpTo: $  ] ifFalse: [ class ]), '.class.st' ] ifFalse: [ '' ].
			self assert: (message includesSubstring: '- ', key, place, ': ', line) description: message ].
		self assert: (message includesSubstring: 'GraveZMoved: changed on disk; it stays in the image, since another file has it now') = (count <= 50) description: message.
		count > 50 ifTrue: [ | others |
			self assert: (message includesSubstring: (count + 7) printString, ' files with ', (count + 9) printString, ' changes. Look at these first: 1 class goes; 1 class loses or renames a variable; 1 change takes the place of one that was made in the image; 1 version in a file is written over with the image''s; 1 method goes.') description: message.
			self assert: (message includesSubstring: 'git diff @{-1}').
			others := message indexOfSubstring: 'The first of the others:'.
			graves do: [ :key | self assert: (message indexOfSubstring: '- ', key) < others description: key ].
			"Fifty files of the others with a change each, and what is left: the rest of the methods, and the class that went to another folder."
			self assert: (message includesSubstring: 'And ', (count - 50 + 4) printString, ' more changes, where the file''s version is taken (', (count - 50) printString, ' of them if they compile or the image accepts the class), by package:
- Mcp-Server: ', (count - 50 + 3) printString, ' changes in ', (count - 50 + 1) printString, ' files
- Web-Tools: 1 change in 1 file') description: message ].
		message size ].
	self assert: (sizes at: 3) - (sizes at: 2) < 200 description: sizes printString ]
		ensure: [ names, specials do: [ :name | PackageManager apply: (ClassRemoval className: name asSymbol) ifRefused: [ :refusal | nil ] ] ]
]

{ #category : #'tests - long replies' }
McpEndpointTest >> testTheQuestionCountsWhatIsGraveWhereItIsTooMuchToName [
	"Two hundred are named, the gravest first, whatever their files. How many there are of each kind stands above them, and that the others are to be read elsewhere."
	| files path |
	files := RecordingFiles new.
	path := [ :name | '/sources/Mcp-Server/', name, '.class.st' ].
	[ | w message text |
	#('GraveAll' 'GraveZLast') do: [ :name |
		PackageManager apply: (ClassSave package: #'Mcp-Server' definition: 'Class { #name : #', name, ', #superclass : #IdentityObject, #category : ''Mcp-Server'' }' comment: nil newVersion: false methods: ((1 to: 210) collect: [ :each | { #instance. 'answer', each printString, ' ^ 1'. #probe } ]) asArray) ifRefused: [ :refusal | self fail: refusal text ].
		files at: (path value: name) put: ((ToolSession on: nil) tonelOfClass: (Smalltalk at: name asSymbol)) ].
	files takeBases.
	endpoint stop.
	endpoint := (McpEndpoint on: transport) sourcesWriter: (SourcesWriterBeside on: '/sources' files: files); start; yourself.
	capabilities := self asking.
	w := self open: 'too much'.
	text := files textAt: (path value: 'GraveAll').
	files at: (path value: 'GraveAll') put: (text copyFrom: 1 to: (text indexOfSubstring: '{ #category : #probe }') - 1).
	files remove: (path value: 'GraveZLast').
	message := self questionOfAdopting: #() in: w.
	self assert: (message includesSubstring: '2 files with 211 changes. Look at these first: 1 class goes; 210 methods go. These are more than a dialog can name. The first 200 follow in this order: read the others before you answer.') description: message.
	self assert: (message indexOfSubstring: '- class GraveZLast in Mcp-Server/GraveZLast.class.st: changed on disk; removed from the image, as on disk, with 210 methods') < (message indexOfSubstring: '- GraveAll >> answer') description: message.
	self assert: (message includesSubstring: '- and 11 more of these') description: message ]
		ensure: [ #('GraveAll' 'GraveZLast') do: [ :name | PackageManager apply: (ClassRemoval className: name asSymbol) ifRefused: [ :refusal | nil ] ] ]
]

{ #category : #'tests - long replies' }
McpEndpointTest >> testAMethodThatWentToAnotherFileIsNotSaidToGo [
	"A method that left its class's file and stands in another package's extension of the class now stays in the image, and the question says so. If the other file's version doesn't compile, the method goes, and the question says that."
	| files class extension |
	files := RecordingFiles new.
	class := '/sources/Mcp-Server/GraveHome.class.st'.
	extension := '/sources/Web-Tools/GraveHome.extension.st'.
	[ | text w |
	PackageManager apply: (ClassSave package: #'Mcp-Server' definition: 'Class { #name : #GraveHome, #superclass : #IdentityObject, #category : ''Mcp-Server'' }' comment: nil newVersion: false methods: { { #instance. 'answer ^ 1'. #probe }. { #instance. 'more ^ 1'. #probe } }) ifRefused: [ :refusal | self fail: refusal text ].
	files at: class put: ((ToolSession on: nil) tonelOfClass: (Smalltalk at: #GraveHome)).
	files takeBases.
	endpoint stop.
	endpoint := (McpEndpoint on: transport) sourcesWriter: (SourcesWriterBeside on: '/sources' files: files); start; yourself.
	capabilities := self asking.
	w := self open: 'moved'.
	text := files textAt: class.
	files at: class put: (text copyFrom: 1 to: (text indexOfSubstring: '{ #category : #probe }
GraveHome >> more') - 1).
	#(']' '')
		with: #('GraveHome >> more: changed on disk; it stays in the image, since another file has it now' 'GraveHome >> more: changed on disk; removed from the image, as on disk')
		do: [ :end :words |
			files at: extension put: 'Extension { #name : #GraveHome }

{ #category : #''*Web-Tools'' }
GraveHome >> more [
	^ ', (end isEmpty ifTrue: [ ':= 2' ] ifFalse: [ '2' ]), '
]
'.
			[ :question | self assert: (question includesSubstring: '- ', words) description: question ] value: (self questionOfAdopting: #() in: w) ].
	files at: extension put: (self replace: ':= 2' with: '2' in: (files textAt: extension)).
	self deny: ((self adopting: (Dictionary new at: 'workspace' put: w; yourself)) at: 'isError').
	self assert: 2 equals: (Smalltalk at: #GraveHome) new more ]
		ensure: [ PackageManager apply: (ClassRemoval className: #GraveHome) ifRefused: [ :refusal | nil ] ]
]

{ #category : #'tests - long replies' }
McpEndpointTest >> testAWorkspaceHearsThatTheWriterDidNotSayWhichFilesChanged [
	"Where the sources writer can't say which of many files changed, the workspace hears that, and its next step is held as by any such notice. It heard nothing, and went on with what it had read. Once the writer answers again the notice says which."
	| files writer w var reply |
	files := self files: 60.
	writer := McpCountingWriter on: '/sources' files: files.
	endpoint stop.
	endpoint := (McpEndpoint on: transport) sourcesWriter: writer; start; yourself.
	w := self watching: 'Many-A'.
	self answer: 2 in: files from: 1 to: 60.
	writer fails: true.
	reply := self evaluate: '3 + 4' in: w.
	self assert: 'dependenciesChanged' equals: (self tagOf: reply).
	self assert: #('disk') asArray equals: ((self noticesOf: reply) collect: [ :each | each at: 'kind' ]) asArray.
	self assert: (((self noticesOf: reply) first at: 'text') includesSubstring: 'the sources writer did not say which (out of order)') description: ((self noticesOf: reply) first at: 'text').
	writer fails: false.
	self answer: 3 in: files from: 1 to: 60.
	reply := self evaluate: '3 + 4' in: w.
	self assert: 60 equals: ((self noticesOf: reply) first at: 'files')
]

{ #category : #'tests - long replies' }
McpEndpointTest >> testWhatChangesAgainAfterItCameInIsTold [
	"A file that was taken in and edited again before another workspace's next call: it hears of both, in this order. What it hadn't heard yet of the first edit is over. The newer edit was dropped with it, and the workspace took the version that came in for the file's."
	| files path edit |
	path := '/sources/Mcp-Server/McpEndpointFixture.class.st'.
	files := RecordingFiles new.
	edit := [ :answer |
		McpEndpointFixture addSelector: #mcpTwice withMethod: (Compiler compile: 'mcpTwice ^ ', answer in: McpEndpointFixture classified: #checks).
		(ToolSession on: nil) tonelOfClass: McpEndpointFixture ].
	[ | second third asks reads notices |
	second := edit value: '2'.
	third := edit value: '3'.
	files at: path put: (edit value: '1').
	files takeBases.
	endpoint stop.
	endpoint := (McpEndpoint on: transport) sourcesWriter: (SourcesWriterBeside on: '/sources' files: files); start; yourself.
	asks := self watching: 'Mcp-Server'.
	reads := self watching: 'Mcp-Server'.
	files at: path put: second.
	self deny: ((self adopting: (Dictionary new at: 'workspace' put: asks; yourself)) at: 'isError').
	files at: path put: third.
	self call: 'list_packages' arguments: (Dictionary new at: 'workspace' put: asks; yourself).
	notices := self noticesOf: (self evaluate: '3 + 4' in: reads).
	self assert: #(false true) asArray equals: (notices collect: [ :each | each at: 'onDisk' ifAbsent: [ false ] ]) asArray.
	self assert: #('mcpTwice' 'mcpTwice') asArray equals: (notices collect: [ :each | each at: 'selector' ]) asArray ]
		ensure: [ self removeFixtureSelector: #mcpTwice ]
]

{ #category : #'tests - long replies' }
McpEndpointTest >> testTheQuestionShowsTheFilesAsTheyAreAfterASecondEdit [
	"Files that were shown once and edited again before the next question: each is compared anew, also those whose text the next poll doesn't get, and one yes takes the newer version in. They were shown with the older one, and the yes was asked for a second time."
	| names files |
	names := (1 to: 12) collect: [ :each | 'TwiceEdited', each printString ].
	files := RecordingFiles new.
	[ | w edit |
	names do: [ :name |
		PackageManager apply: (ClassSave package: #'Mcp-Server' definition: 'Class { #name : #', name, ', #superclass : #IdentityObject, #category : ''Mcp-Server'' }' comment: nil newVersion: false methods: { { #instance. 'answer ^ 1'. #probe } }) ifRefused: [ :refusal | self fail: refusal text ].
		files at: '/sources/Mcp-Server/', name, '.class.st' put: ((ToolSession on: nil) tonelOfClass: (Smalltalk at: name asSymbol)) ].
	files takeBases; textFiles: 4.
	endpoint stop.
	endpoint := (McpEndpoint on: transport) sourcesWriter: (SourcesWriterBeside on: '/sources' files: files); start; yourself.
	w := self open: 'twice'.
	edit := [ :old :new | names do: [ :name | | path |
		path := '/sources/Mcp-Server/', name, '.class.st'.
		files at: path put: (self replace: old with: new in: (files textAt: path)) ] ].
	edit value: '^ 1' value: '^ 2'.
	capabilities := self asking.
	self questionOfAdopting: #() in: w.
	edit value: '^ 2' value: '^ 3'.
	capabilities := nil.
	self deny: ((self adopting: (Dictionary new at: 'workspace' put: w; yourself)) at: 'isError').
	self assert: (names collect: [ :name | 3 ]) asArray equals: (names collect: [ :name | (Smalltalk at: name asSymbol) new answer ]) asArray ]
		ensure: [ names do: [ :name | PackageManager apply: (ClassRemoval className: name asSymbol) ifRefused: [ :refusal | nil ] ] ]
]

{ #category : #'support - no answer' }
McpEndpointTest >> withoutAnswerFrom: someNames [
	"The endpoint started again as one that gets no answer from someNames."
	endpoint stop.
	endpoint := (McpUnansweredEndpoint on: transport) silent: someNames; start; yourself
]

{ #category : #'tests - no answer' }
McpEndpointTest >> testAReadThatCannotBeRegisteredSaysSo [
	"Nobody will tell the workspace of a change to what it read: the reply says that, and the workspace counts as not told, so its next step is held once. It said nothing, and the workspace went on with what it had read."
	| w reply |
	self withoutAnswerFrom: #('the code registry').
	w := self open: 'unregistered'.
	reply := self call: 'method_source' arguments: (Dictionary new at: 'workspace' put: w; at: 'class' put: 'McpEndpointFixture'; at: 'side' put: 'instance'; at: 'selector' put: 'fixed'; yourself).
	self deny: (reply at: 'isError') description: (self text: reply).
	self assert: 'out of order' equals: ((self structured: reply) at: 'notRegistered').
	self assert: ((self text: reply) includesSubstring: 'No notice will tell of a later change to what method_source answers here, since it could not be registered (out of order)') description: (self text: reply).
	self deny: ((self structured: reply) includesKey: 'notices').
	self heldOnce: w notice: 'whether what method_source answered has changed since is not known'
]

{ #category : #'tests - no answer' }
McpEndpointTest >> heldOnce: aHandle notice: aString [
	"The next evaluation in aHandle is held by the one notice aString, and the one after it is not."
	| held done |
	held := self evaluate: '3 + 4' in: aHandle.
	self assert: 'dependenciesChanged' equals: (self tagOf: held).
	self assert: 1 equals: (self noticesOf: held) size.
	self assert: (((self noticesOf: held) first at: 'text') includesSubstring: aString) description: ((self noticesOf: held) first at: 'text').
	done := self evaluate: '3 + 4' in: aHandle.
	self deny: (done at: 'isError') description: (self text: done)
]

{ #category : #'tests - no answer' }
McpEndpointTest >> testAPackageOfWhichNobodyKnowsIsNotAbsent [
	"Where PackageManager doesn't answer, a call that needs to know what a package holds fails and says why. The package counted as absent, so that define_package with the base absent was no conflict."
	| var w var reply |
	self withoutAnswerFrom: #('the package manager').
	w := self open: 'unknown package'.
	reply := self call: 'define_package' arguments: (self packageArguments: 'Mcp-Server' in: w base: 'absent' with: #(#('comment' 'Another.'))).
	self assert: 'unavailable' equals: (self tagOf: reply).
	self assert: ((self text: reply) includesSubstring: 'the package manager did not say what the package Mcp-Server holds (out of order)') description: (self text: reply).
	self deny: 'Another.' = (PackageManager packageNamed: #'Mcp-Server') comment.
	reply := self call: 'list_packages' arguments: (Dictionary new at: 'workspace' put: w; yourself).
	self assert: 'unavailable' equals: (self tagOf: reply).
	self withoutAnswerFrom: #().
	w := self open: 'known package'.
	self assert: 'stale' equals: (self tagOf: (self call: 'define_package' arguments: (self packageArguments: 'Mcp-Server' in: w base: 'absent' with: #(#('comment' 'Another.')))))
]

{ #category : #'tests - no answer' }
McpEndpointTest >> testARewindAsksWhereNobodyKnowsWhetherAProgramServes [
	"Whether an application serves, and how many objects it has, are unknown where nobody says it: the user is asked as if one served, and reads that it isn't known. The image was built anew without a question."
	| servers message |
	self withoutAnswerFrom: #('the list of open ports' 'the package manager').
	servers := endpoint serversOfPrograms.
	self assert: 1 equals: servers size.
	message := endpoint messageOfRewinding: #() evaluations: nil servers: servers to: nil.
	#('Whether an application in this image serves on a port is not known (out of order). If one does, what people have entered there is gone' 'Every object in the image goes; how many of them are the project''s is not known.') do: [ :each |
		self assert: (message includesSubstring: each) description: message ]
]

{ #category : #'tests - no answer' }
McpEndpointTest >> testFilesThatNobodyComparedCountAsChanged [
	"Where the host can't compare the files with the last snapshot they count as changed: no unit closes, and the intent to close it stays for the next quiet point; likewise where the journal doesn't say how it stands. They counted as matching, and the intent was spent."
	| intent var state |
	intent := { 'stop'. nil. nil }.
	self withoutAnswerFrom: #('the change journal').
	"A host that understands none of it."
	[ endpoint journalHost: 3.
	endpoint journalStatus: nil intents: { intent }.
	endpoint closeUnitIfDue.
	self assert: 1 equals: endpoint intents size.
	endpoint journalStatus: { 4. 2. true. false. 100. nil } intents: { intent }.
	endpoint closeUnitIfDue.
	self assert: 1 equals: endpoint intents size.
	self assert: (endpoint journalNote includesSubstring: 'is not closed yet: whether the project''s files match the image is not known (') description: endpoint journalNote.
	state := endpoint compareFiles.
	self assert: #('the project''s files') asArray equals: (endpoint conflictsOf: { { #class. 'McpEndpointFixture' } } in: state) asArray.
	self assert: #() asArray equals: (endpoint conflictsOf: #() in: state) asArray.
	self assert: ((endpoint textOfFiles: state) includesSubstring: 'They count as changed: a call that writes code is refused, and no unit closes, until they can be compared.') description: (endpoint textOfFiles: state) ]
		ensure: [ endpoint journalStatus: nil intents: nil ]
]

{ #category : #'tests - no answer' }
McpEndpointTest >> testWhoeverDoesNotAnswerIsInTheLogOnce [
	"A line in the log for each one that doesn't answer, not for each question; and another one when it fails again after it has answered. Each goes out in one piece: in several, the last ones could be on their way still when the log was read, and another process's output could come between them."
	| asked line text var at var count pieces |
	pieces := SharedQueue new.
	Transcript subscribe: pieces reference.
	self withoutAnswerFrom: #('somebody').
	asked := [ endpoint asking: 'somebody' do: [ 1 ] ifFailed: [ :why | why ] ].
	self assert: 'out of order' equals: asked value.
	self assert: 'out of order' equals: asked value.
	endpoint silent: #().
	self assert: 1 equals: asked value.
	endpoint silent: #('somebody').
	asked value.
	line := 'mcp endpoint: no answer from somebody: out of order'.
	"Once the service has answered, it has all that this process wrote before, and has given it to the queues."
	Transcript flush.
	Transcript unsubscribe: pieces reference.
	count := 0.
	[ pieces isEmpty ] whileFalse: [ pieces next = (line, String cr) ifTrue: [ count := count + 1 ] ].
	self assert: 2 equals: count.
	text := (self structured: (self call: 'transcript' arguments: Dictionary new)) at: 'text'.
	count := 0.
	at := text indexOfSubstring: line.
	[ at > 0 ] whileTrue: [ | rest next |
		count := count + 1.
		rest := text copyFrom: at + line size to: text size.
		next := rest indexOfSubstring: line.
		at := next = 0 ifTrue: [ 0 ] ifFalse: [ at + line size - 1 + next ] ].
	self assert: count = 2 description: text
]

{ #category : #'tests - no answer' }
McpEndpointTest >> testAQuestionThatThePageDoesNotHaveIsAnsweredInTheDialog [
	"The browser page's listener is an actor that takes no question of mine: the dialog doesn't send the user to the page, and says why. It said that the answer could be given there as well."
	| w message files path |
	path := '/sources/Mcp-Server/McpEndpointFixture.class.st'.
	files := RecordingFiles new.
	files at: path put: ((ToolSession on: nil) tonelOfClass: McpEndpointFixture).
	files takeBases.
	endpoint stop.
	listener := Actor spawn: McpActorFixture.
	endpoint := (McpEndpoint on: transport) listener: listener reference; sourcesWriter: (SourcesWriterBeside on: '/sources' files: files); yourself.
	endpoint start.
	capabilities := self asking.
	w := self open: 'no page'.
	files at: path put: (self replace: '
}' with: '
}

{ #category : #checks }
McpEndpointFixture >> mcpOfThePage [
	^ 1
]' in: (files textAt: path)).
	message := self questionOfAdopting: #() in: w.
	self assert: (message includesSubstring: 'Answer here: the image''s browser page does not have the question (') description: message.
	self deny: (message includesSubstring: 'You can answer here or in')
]

{ #category : #'tests - long replies' }
McpEndpointTest >> testAClassThatIsRemovedOnDiskIsTakenInOnce [
	"A class whose file is gone leaves the image, and its file differs no more, though objects of the class are still there and find it. It remained, and each adoption asked for it again."
	| files path held w var reply |
	path := '/sources/Mcp-Server/GoneOnDisk.class.st'.
	files := RecordingFiles new.
	held := OrderedCollection new.
	[ PackageManager apply: (ClassSave package: #'Mcp-Server' definition: 'Class { #name : #GoneOnDisk, #superclass : #IdentityObject, #category : ''Mcp-Server'' }' comment: nil newVersion: false methods: { { #instance. 'answer ^ 1'. #probe } }) ifRefused: [ :refusal | self fail: refusal text ].
	held add: (Smalltalk at: #GoneOnDisk) new.
	files at: path put: ((ToolSession on: nil) tonelOfClass: (Smalltalk at: #GoneOnDisk)).
	files takeBases.
	endpoint stop.
	endpoint := (McpEndpoint on: transport) sourcesWriter: (SourcesWriterBeside on: '/sources' files: files); start; yourself ]
		value.
	w := self open: 'gone'.
	files remove: path.
	reply := self structured: (self adopting: (Dictionary new at: 'workspace' put: w; yourself)).
	self assert: #('adopted') asArray equals: ((reply at: 'files') collect: [ :each | each at: 'state' ]) asArray.
	self assert: #() asArray equals: (reply at: 'remaining').
	self deny: (Smalltalk includesKey: #GoneOnDisk).
	self assert: 1 equals: held size.
	reply := self call: 'adopt_changes' arguments: (Dictionary new at: 'workspace' put: w; yourself).
	self assert: ((self text: reply) beginsWith: 'Nothing differs on disk') description: (self text: reply)
]

{ #category : #'tests - long replies' }
McpEndpointTest >> testManyClassesThatGoOrMoveAreTakenInByOnePoll [
	"Classes whose files are gone, or are in another package's folder now: whether a file went elsewhere is asked once for all of them, whatever their number, and each class goes with its methods in one change. Each was asked for by itself, and each question polled every file: 150 moved classes took a minute."
	| names polls |
	names := (1 to: 24) collect: [ :each | 'GoesOrMoves', each printString ].
	polls := #(6 12) collect: [ :count | | files |
		files := RecordingFiles new.
		[ | writer w var reply changes |
		(names first: count * 2) do: [ :name |
			PackageManager apply: (ClassSave package: #'Mcp-Server' definition: 'Class { #name : #', name, ', #superclass : #IdentityObject, #category : ''Mcp-Server'' }' comment: nil newVersion: false methods: { { #instance. 'answer ^ 1'. #probe }. { #instance. 'more ^ 1'. #probe } }) ifRefused: [ :refusal | self fail: refusal text ].
			files at: '/sources/Mcp-Server/', name, '.class.st' put: ((ToolSession on: nil) tonelOfClass: (Smalltalk at: name asSymbol)) ].
		files takeBases.
		writer := McpCountingWriter on: '/sources' files: files.
		endpoint stop.
		endpoint := (McpEndpoint on: transport) sourcesWriter: writer; start; yourself.
		w := self open: 'goes'.
		(names first: count * 2) doWithIndex: [ :name :index | | path |
			path := '/sources/Mcp-Server/', name, '.class.st'.
			index > count ifTrue: [ files at: '/sources/Web-Tools/', name, '.class.st' put: (self replace: '''Mcp-Server''' with: '''Web-Tools''' in: (files textAt: path)) ].
			files remove: path ].
		changes := RuntimeDiagnostics codeModificationEpoch.
		reply := self structured: (self adopting: (Dictionary new at: 'workspace' put: w; yourself)).
		self assert: count * 3 equals: ((reply at: 'files') count: [ :each | (each at: 'state') = 'adopted' ]).
		self assert: RuntimeDiagnostics codeModificationEpoch - changes <= (count * 2) description: (RuntimeDiagnostics codeModificationEpoch - changes) printString.
		(names first: count * 2) doWithIndex: [ :name :index |
			self assert: (Smalltalk includesKey: name asSymbol) = (index > count) description: name.
			index > count ifTrue: [
				self assert: 2 equals: (Smalltalk at: name asSymbol) new answer + (Smalltalk at: name asSymbol) new more.
				self assert: #'Web-Tools' equals: (Behavior packageOf: (Smalltalk at: name asSymbol)) ] ].
		reply := self call: 'save_method' arguments: (Dictionary new at: 'workspace' put: w; at: 'class' put: (names at: count * 2); at: 'side' put: 'instance'; at: 'source' put: 'later ^ 3'; at: 'base' put: 'absent'; yourself).
		self deny: (reply at: 'isError') description: (self text: reply).
		self assert: ((files textAt: '/sources/Web-Tools/', (names at: count * 2), '.class.st') includesSubstring: 'later').
		self assert: (((writer filesOfClasses: { names at: count * 2 }) at: 1) at: 2) notEmpty.
		self deny: ((((writer filesOfClasses: { names at: count * 2 }) at: 1) at: 2) includes: 'Mcp-Server/', (names at: count * 2), '.class.st').
		writer polls ]
			ensure: [ names do: [ :name | PackageManager apply: (ClassRemoval className: name asSymbol) ifRefused: [ :refusal | nil ] ] ] ].
	self assert: polls first equals: polls last
]

{ #category : #'tests - long replies' }
McpEndpointTest >> testManyQuestionsAboutVariablesAreAskedInPortions [
	"Sixty classes whose files leave out a variable in which an object has a value: the refusal has as many of the questions as the model gets of an error's text, and says how many more there are. With the answers so far the next call brings the next ones. Sixty-six of them were 63,000 characters, of which the middle was lost."
	| names files |
	names := (1 to: 60) collect: [ :each | 'AsksAbout', each printString ].
	files := RecordingFiles new.
	[ | held w var removed var asked var calls |
	held := OrderedCollection new.
	names do: [ :name | | path |
		PackageManager apply: (ClassSave package: #'Mcp-Server' definition: 'Class { #name : #', name, ', #superclass : #IdentityObject, #instVars : [ ''kept'', ''gone'' ], #category : ''Mcp-Server'' }' comment: nil newVersion: false methods: #()) ifRefused: [ :refusal | self fail: refusal text ].
		held add: ((Smalltalk at: name asSymbol) new instVarNamed: #gone put: 1; yourself).
		path := '/sources/Mcp-Server/', name, '.class.st'.
		files at: path put: ((ToolSession on: nil) tonelOfClass: (Smalltalk at: name asSymbol)) ].
	files takeBases.
	endpoint stop.
	endpoint := (McpEndpoint on: transport) sourcesWriter: (SourcesWriterBeside on: '/sources' files: files); start; yourself.
	w := self open: 'asks'.
	names do: [ :name | | path |
		path := '/sources/Mcp-Server/', name, '.class.st'.
		files at: path put: (self replace: '''kept'', ''gone''' with: '''kept''' in: (files textAt: path)) ].
	removed := Dictionary new.
	asked := 0.
	calls := 0.
	[ asked < 60 ] whileTrue: [ | reply error |
		calls := calls + 1.
		reply := self call: 'adopt_changes' arguments: (Dictionary new at: 'workspace' put: w; at: 'removed' put: removed; yourself).
		self assert: 'refused' equals: (self tagOf: reply).
		self assert: (self text: reply) size <= McpEndpoint errorTextLimit description: (self text: reply) size printString.
		error := (self structured: reply) at: 'error'.
		(error at: 'questions') do: [ :each | removed at: (each at: 'class') put: (Dictionary new at: 'gone' put: 1; yourself) ].
		self assert: removed size equals: asked + (error at: 'questions') size.
		asked := removed size.
		self assert: 60 - asked equals: (error at: 'questionsMore' ifAbsent: [ 0 ]).
		self assert: ((self text: reply) endsWith: 'Nothing was taken in') description: (self text: reply) ].
	self assert: (calls between: 2 and: 15) description: calls printString.
	self assert: 60 equals: held size ]
		ensure: [ names do: [ :name | PackageManager apply: (ClassRemoval className: name asSymbol) ifRefused: [ :refusal | nil ] ] ]
]

{ #category : #'tests - long replies' }
McpEndpointTest >> testALateCancelSaysHowManyFilesCameIn [
	"What is told of an adoption that was completed in spite of its cancel counts the files that its result has as a number: it said 0 files of 200."
	| call result |
	call := McpCall
		id: 'late'
		scope: #stdio
		exchange: nil
		era: #modern
		version: '2026-07-28'
		row: (McpTools rows detect: [ :each | (each at: 1) = 'adopt_changes' ])
		arguments: Dictionary new
		progressToken: nil.
	result := Dictionary new
		at: 'files' put: ((1 to: 200) collect: [ :each | Dictionary new at: 'path' put: 'Many/M', each printString, '.class.st'; at: 'state' put: (each <= 130 ifTrue: [ 'adopted' ] ifFalse: [ 'remaining' ]); yourself ]) asArray;
		yourself.
	self assert: '200 files' equals: (call targetWordsIn: result).
	endpoint shortenAdoption: result.
	self assert: { 130. 50. 20 } equals: { result at: 'adopted'. (result at: 'files') size. result at: 'filesMore' }.
	self assert: '200 files' equals: (call targetWordsIn: result)
]
