"One approval the MCP endpoint asks the user for (ADR-035 K.4 item 6; the administrator's decision D140, K4 (a); slice WS-MV3): a write that would replace a version another writer made — the target's latest change not the asking workspace's, a merge included —, or checkpoint's acceptance of the project's files as they are (WS-RJ1's held accept). I am the server-side record the request's state names: my nonce (requestState: 32 hex digits of operating-system entropy, an unguessable name of this record, never a self-contained state), the tool and its arguments as the call sent them (their JSON text), the workspace, the targets as the user saw them — each { key. seq. token }: the target's key in the endpoint's record of latest writers, the seq of its latest change and its base token —, the dialog's text and its choices — { yes word. no word. what yes does. what no does } —, and my expiry, ten minutes after I was made. A retry is mine only with the same tool, the same arguments and the same workspace (matches:); I am consumed once — the endpoint forgets me at the first retry that names me, whatever its answer —, so a requestState is single-use as the multi round-trip page asks, and the answer reaches the image, never the model: it arrives in the retry's inputResponses (2026-07-28), the client's response to my elicitation/create (2025-11-25, 2025-06-18) or tasks/update (the task fallback), never in a tool's arguments.

The dialog (elicitationParamsFor:): form mode — the target, who changed it and when, the two versions' difference cut to diffLineLimit lines (sources: no credential, as form mode allows) — and one choice, decision, of two words (replace or keep for a write, accept or keep for the files; keep by default). decisionIn: reads an ElicitResult: accept with the first word is the yes, anything else — keep, decline, cancel, a malformed answer — the no.

diffFrom:to: is a line difference by the longest common subsequence (at most diffLinesCompared lines a side; longer texts are shown cut instead), the changed lines with one line of context, - for theirs and + for yours."
Class {
	#name : #McpApproval,
	#superclass : #IdentityObject,
	#instVars : [ 'nonce', 'kind', 'tool', 'argumentsText', 'workspaceHandle', 'targets', 'message', 'choices', 'expires', 'serverRequestId', 'call', 'theirs', 'decision' ],
	#category : 'Mcp-Server'
}

{ #category : #constants }
McpApproval class >> lifetimeMillis [
	"How long an asked approval stays answerable (K.4 item 6: ten minutes)."
	^ 600000
]

{ #category : #constants }
McpApproval class >> diffLineLimit [
	"The most lines of difference a dialog shows (K.4 item 6: 40)."
	^ 40
]

{ #category : #constants }
McpApproval class >> diffLinesCompared [
	"The most lines a side the difference compares line by line; longer texts are shown cut."
	^ 400
]

{ #category : #constants }
McpApproval class >> inputKey [
	"The key of the dialog among a result's inputRequests (the multi round-trip page: a server-assigned identifier, unique within the request)."
	^ 'approval'
]

{ #category : #'instance creation' }
McpApproval class >> kind: aKind tool: aToolName arguments: someArguments workspace: aHandleOrNil targets: someTargets message: aString choices: aPair theirs: aTextOrNil [
	"A new approval of aKind (#write or #accept), with a fresh nonce and its expiry."
	^ self basicNew setKind: aKind tool: aToolName arguments: someArguments workspace: aHandleOrNil targets: someTargets message: aString choices: aPair theirs: aTextOrNil
]

{ #category : #diffing }
McpApproval class >> linesOf: aStringOrNil [
	"The lines of a text (cr, lf and crlf ends), an empty Array for nil."
	| var lines var current |
	aStringOrNil isNil ifTrue: [ ^ #() ].
	lines := OrderedCollection new.
	current := StringBuilder new.
	aStringOrNil do: [ :each |
		each = Character lf
			ifTrue: [ lines add: current contents. current := StringBuilder new ]
			ifFalse: [ each = Character cr ifFalse: [ current nextPut: each ] ] ].
	lines add: current contents.
	^ lines asArray
]

{ #category : #diffing }
McpApproval class >> diffFrom: theirsText to: yoursText [
	"diffFrom:to:limit: within diffLineLimit lines."
	^ self diffFrom: theirsText to: yoursText limit: self diffLineLimit
]

{ #category : #diffing }
McpApproval class >> diffFrom: theirsText to: yoursText limit: aLineLimit [
	"The lines of the difference from theirsText to yoursText: '- ' a line of theirs that yours drops, '+ ' one yours adds, '  ' a line both keep shown as context, '  …' where unchanged lines are left out; cut at aLineLimit lines with a line counting the rest. Equal texts answer one line saying so."
	| a b marked shown cut |
	a := self linesOf: theirsText.
	b := self linesOf: yoursText.
	(theirsText ifNil: [ '' ]) = (yoursText ifNil: [ '' ]) ifTrue: [ ^ #('  (the two versions are the same text)') ].
	marked := (a size > self diffLinesCompared or: [ b size > self diffLinesCompared ])
		ifTrue: [ (a collect: [ :each | '- ', each ]), (b collect: [ :each | '+ ', each ]) ]
		ifFalse: [ self markedLinesFrom: a to: b ].
	shown := self contextOf: marked.
	shown size <= aLineLimit ifTrue: [ ^ shown ].
	cut := shown copyFrom: 1 to: aLineLimit - 1.
	^ cut, { '  … and ', (shown size - cut size) printString, ' more lines of difference' }
]

{ #category : #diffing }
McpApproval class >> markedLinesFrom: a to: b [
	"Every line of a and b marked by the longest common subsequence: '  ' common, '- ' a's alone, '+ ' b's alone, in order."
	| n m table var i var j out |
	n := a size.
	m := b size.
	table := Array new: (n + 1) * (m + 1).
	1 to: table size do: [ :k | table at: k put: 0 ].
	n to: 1 by: -1 do: [ :x |
		m to: 1 by: -1 do: [ :y |
			table
				at: (x - 1) * (m + 1) + y
				put: ((a at: x) = (b at: y)
					ifTrue: [ 1 + (table at: x * (m + 1) + y + 1) ]
					ifFalse: [ (table at: x * (m + 1) + y) max: (table at: (x - 1) * (m + 1) + y + 1) ]) ] ].
	out := OrderedCollection new.
	i := 1.
	j := 1.
	[ i <= n and: [ j <= m ] ] whileTrue: [
		(a at: i) = (b at: j)
			ifTrue: [ out add: '  ', (a at: i). i := i + 1. j := j + 1 ]
			ifFalse: [
				(table at: i * (m + 1) + j) >= (table at: (i - 1) * (m + 1) + j + 1)
					ifTrue: [ out add: '- ', (a at: i). i := i + 1 ]
					ifFalse: [ out add: '+ ', (b at: j). j := j + 1 ] ] ].
	[ i <= n ] whileTrue: [ out add: '- ', (a at: i). i := i + 1 ].
	[ j <= m ] whileTrue: [ out add: '+ ', (b at: j). j := j + 1 ].
	^ out asArray
]

{ #category : #diffing }
McpApproval class >> contextOf: someMarkedLines [
	"The changed lines of someMarkedLines with one line of context each side, '  …' for every run of unchanged lines left out."
	| keep var out var gap |
	keep := (1 to: someMarkedLines size) collect: [ :index |
		((index - 1 max: 1) to: (index + 1 min: someMarkedLines size)) anySatisfy: [ :near |
			((someMarkedLines at: near) beginsWith: '  ') not ] ].
	out := OrderedCollection new.
	gap := false.
	1 to: someMarkedLines size do: [ :index |
		(keep at: index)
			ifTrue: [
				gap ifTrue: [ out add: '  …'. gap := false ].
				out add: (someMarkedLines at: index) ]
			ifFalse: [ gap := true ] ].
	gap ifTrue: [ out add: '  …' ].
	^ out asArray
]

{ #category : #initialization }
McpApproval >> setKind: aKind tool: aToolName arguments: someArguments workspace: aHandleOrNil targets: someTargets message: aString choices: aPair theirs: aTextOrNil [
	nonce := Hex encode: (SystemEntropy bytes: 16).
	kind := aKind.
	tool := aToolName.
	argumentsText := Json render: someArguments.
	workspaceHandle := aHandleOrNil.
	targets := someTargets asArray.
	message := aString.
	choices := aPair.
	theirs := aTextOrNil.
	expires := SystemClock monotonicMillis + self class lifetimeMillis
]

{ #category : #accessing }
McpApproval >> nonce [
	"The requestState naming me."
	^ nonce
]

{ #category : #accessing }
McpApproval >> kind [
	"#write (a write replacing another writer's version) or #accept (checkpoint's acceptance of the files as they are)."
	^ kind
]

{ #category : #accessing }
McpApproval >> tool [
	^ tool
]

{ #category : #accessing }
McpApproval >> workspaceHandle [
	^ workspaceHandle
]

{ #category : #accessing }
McpApproval >> targets [
	"The targets as the user saw them: { key. seq. token } each."
	^ targets
]

{ #category : #accessing }
McpApproval >> theirs [
	"The other writer's version, for the declined answer, or nil."
	^ theirs
]

{ #category : #accessing }
McpApproval >> serverRequestId [
	"The id of my elicitation/create request in the legacy era, or nil."
	^ serverRequestId
]

{ #category : #accessing }
McpApproval >> serverRequestId: anId [
	serverRequestId := anId
]

{ #category : #accessing }
McpApproval >> call [
	"The call a legacy elicitation holds in flight, or a task's write call; nil for a modern retry, which brings its own."
	^ call
]

{ #category : #accessing }
McpApproval >> call: anMcpCall [
	call := anMcpCall
]

{ #category : #reading }
McpApproval >> decision [
	"#yes or #no once the user answered (decide:), else nil."
	^ decision
]

{ #category : #reading }
McpApproval >> decide: aDecision [
	"Record the user's answer, #yes or #no, however it arrived (the review of slice WS-MV3; D142: a browser page's answer is one more way, the record and its use unchanged)."
	(aDecision == #yes or: [ aDecision == #no ]) ifFalse: [ ^ InvalidArgument signal: 'a decision is #yes or #no' ].
	decision := aDecision
]

{ #category : #testing }
McpApproval >> isExpired [
	^ SystemClock monotonicMillis >= expires
]

{ #category : #testing }
McpApproval >> matches: anMcpCall [
	"Whether anMcpCall is the retry of the call I was made for: the same tool, the same arguments (their JSON text) and the same workspace."
	^ anMcpCall toolName = tool
		and: [ (Json render: anMcpCall arguments) = argumentsText
			and: [ (anMcpCall argument: 'workspace') = workspaceHandle ] ]
]

{ #category : #rendering }
McpApproval >> elicitationParamsFor: aVersionOrNil [
	"The params of my elicitation/create in form mode: the message and a flat schema of one choice. The 2025-06-18 revision has no mode field (it came with URL mode in 2025-11-25): left out there."
	| params |
	params := Dictionary new
		at: 'message' put: message;
		at: 'requestedSchema' put: (Dictionary new
			at: 'type' put: 'object';
			at: 'properties' put: (Dictionary new
				at: 'decision' put: (Dictionary new
					at: 'type' put: 'string';
					at: 'title' put: 'Your choice';
					at: 'description' put: (choices at: 1), ': ', (choices at: 3), '; ', (choices at: 2), ': ', (choices at: 4);
					at: 'enum' put: { choices at: 1. choices at: 2 };
					at: 'default' put: (choices at: 2);
					yourself);
				yourself);
			at: 'required' put: #('decision');
			yourself);
		yourself.
	aVersionOrNil = '2025-06-18' ifFalse: [ params at: 'mode' put: 'form' ].
	^ params
]

{ #category : #rendering }
McpApproval >> inputRequestsFor: aVersionOrNil [
	"The InputRequests map of my dialog, under inputKey."
	^ Dictionary new
		at: self class inputKey put: (Dictionary new
			at: 'method' put: 'elicitation/create';
			at: 'params' put: (self elicitationParamsFor: aVersionOrNil);
			yourself);
		yourself
]

{ #category : #reading }
McpApproval >> decisionIn: anElicitResultOrNil [
	"#yes for an accept whose decision is my first choice, #no for anything else — keep, decline, cancel, a missing or malformed answer (the user's word alone says yes)."
	| content |
	(anElicitResultOrNil isKindOf: Dictionary) ifFalse: [ ^ #no ].
	(anElicitResultOrNil at: 'action' ifAbsent: [ nil ]) = 'accept' ifFalse: [ ^ #no ].
	content := anElicitResultOrNil at: 'content' ifAbsent: [ nil ].
	(content isKindOf: Dictionary) ifFalse: [ ^ #no ].
	^ (content at: 'decision' ifAbsent: [ nil ]) = (choices at: 1) ifTrue: [ #yes ] ifFalse: [ #no ]
]

{ #category : #reading }
McpApproval >> actionIn: anElicitResultOrNil [
	"The answer's action as the reply names it: accept, decline or cancel, or none."
	(anElicitResultOrNil isKindOf: Dictionary) ifFalse: [ ^ 'none' ].
	^ ((anElicitResultOrNil at: 'action' ifAbsent: [ nil ]) ifNil: [ 'none' ]) asString
]

{ #category : #printing }
McpApproval >> printOn: aStream [
	aStream nextPutAll: 'an McpApproval('; nextPutAll: kind; space; nextPutAll: tool; nextPut: $)
]
