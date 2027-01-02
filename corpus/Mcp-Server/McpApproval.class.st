"One approval the MCP endpoint asks the user for (ADR-035 K.4 item 6; the administrator's decision D140, K4 (a); slice WS-MV3): a write that would replace a version another writer made — the target's latest change not the asking workspace's, a merge included —, or checkpoint's acceptance of the project's files as they are (WS-RJ1's held accept). I am the server-side record the request's state names: my nonce (requestState: 32 hex digits of operating-system entropy, an unguessable name of this record, never a self-contained state), the tool and its arguments as the call sent them (their JSON text), the workspace, the targets as the user saw them — each { key. seq. token }: the target's key in the endpoint's record of latest writers, the seq of its latest change and its base token —, the dialog's text and its choices — { yes word. no word. what yes does. what no does } —, and my expiry, ten minutes after I was made. A retry is mine only with the same tool, the same arguments and the same workspace (matches:); I am consumed once — the endpoint forgets me at the first retry that names me, whatever its answer —, so a requestState is single-use as the multi round-trip page asks, and the answer reaches the image, never the model: it arrives in the retry's inputResponses (2026-07-28), the client's response to my elicitation/create (2025-11-25, 2025-06-18) or tasks/update (the task fallback), never in a tool's arguments.

The dialog (elicitationParamsFor:): form mode — the target, who changed it and when, the two versions' difference cut to diffLineLimit lines (sources: no credential, as form mode allows) — and one choice, decision, of two words (replace or keep for a write, accept or keep for the files; keep by default). decisionIn: reads an ElicitResult: accept with the first word is the yes, anything else — keep, decline, cancel, a malformed answer — the no.

diffFrom:to: is a line difference by the longest common subsequence (at most diffLinesCompared lines a side; longer texts are shown cut instead), the changed lines with one line of context, - for theirs and + for yours.

The browser page (ADR-035 K.4 item 6 as amended; the administrator's decision D142; slice WS-MV3b). The endpoint numbers me when it keeps me (number:, its count: a name, never my nonce) and, where a listener serves browser tabs on the image (beServedByPage), publishes my board record (boardRecord: the number, kind, workspace, its session number, the tool, the dialog's text, the page's choices, when I was asked and expire, wall clock) for the page's Approvals view; the dialog's text then names me there. The page's answer reaches me as the dialog's does — decide:by:, the endpoint settling a held call at once and keeping the decision for a retry otherwise; the first answer decides (decidedBy says whose). Under --approve-in browser (beBrowserOnly) the dialog's choices are continue and keep (dialogChoices): its continue is #continue (decisionIn:), which holds a retry for the page's answer up to the endpoint's browserHoldMillis (holdUntil:), and anything else is the no — a hook that answers the dialog can decline, never approve.

The grant (the administrator's decision D145; slice WS-MV7). An overwrite's approval asked for a workspace a Claude Code session opened is grantable (beGrantable): its choices gain a third, grantWord — replace, and don't ask again for this session — with grantMeaning, in the dialog's enum and on the page's board (six choices); the dialog's answer with it, under --approve-in any, or the page's #grant, is decide: #grant — a yes that also grants (isGranting) —, which the endpoint records once the write applies (McpEndpoint >> grantFor:). Under --approve-in browser the dialog offers no grant: it is the page's alone. Since slice WS-MV8 (the administrator's decision D146), where the asking workspace writes under the one writer name of all of one's Claude Code sessions, the grant is that writer's and its words name it (beGrantableFor:, grantee, grantWordFor:, grantMeaningFor:): replace, and don't ask again for Claude Code ClaudeMCP."
Class {
	#name : #McpApproval,
	#superclass : #IdentityObject,
	#instVars : [ 'nonce', 'kind', 'tool', 'argumentsText', 'workspaceHandle', 'targets', 'message', 'choices', 'expires', 'serverRequestId', 'call', 'theirs', 'decision', 'number', 'workspaceNumber', 'browserOnly', 'served', 'missing', 'decidedBy', 'holdUntil', 'askedWall', 'grantable', 'granting', 'grantee' ],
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

{ #category : #constants }
McpApproval class >> grantWord [
	"The third choice of an overwrite's approval for a Claude Code session (the administrator's decision D145; slice WS-MV7): replace now, and grant the session to replace other writers' versions without asking."
	^ self grantWordFor: nil
]

{ #category : #constants }
McpApproval class >> grantWordFor: aWriterNameOrNil [
	"The grant's choice for the writer aWriterNameOrNil names — since slice WS-MV8 (the administrator's decision D146) 'Claude Code' and the one writer name of all of one's sessions, every session under it granted —, or for this Claude Code session where nil (D145)."
	aWriterNameOrNil isNil ifTrue: [ ^ 'replace, and don''t ask again for this session' ].
	^ 'replace, and don''t ask again for ', aWriterNameOrNil
]

{ #category : #constants }
McpApproval class >> grantMeaning [
	"What the grant does, as the dialog and the page say it (D145's defaults)."
	^ self grantMeaningFor: nil
]

{ #category : #constants }
McpApproval class >> grantMeaningFor: aWriterNameOrNil [
	"What the grant does for the writer aWriterNameOrNil names (grantWordFor:; D146, slice WS-MV8), or for this Claude Code session where nil (D145's defaults)."
	aWriterNameOrNil isNil ifTrue: [
		^ 'Claude''s version replaces theirs, and this Claude Code session replaces other writers'' versions without asking while it works in this image — not the image''s own code, which still asks; ended by Revoke in the browser page (Approvals), by the session''s last workspace closing and by a restart' ].
	^ 'Claude''s version replaces theirs, and ', aWriterNameOrNil, ' — every Claude Code session under that name, two at once included — replaces other writers'' versions without asking while it works in this image — not the image''s own code, which still asks; ended by Revoke in the browser page (Approvals), by its last workspace closing and by a restart'
]

{ #category : #'instance creation' }
McpApproval class >> kind: aKind tool: aToolName arguments: someArguments workspace: aHandleOrNil targets: someTargets message: aString choices: aPair theirs: aTextOrNil [
	"A new approval of aKind (#write or #accept), with a fresh nonce and its expiry."
	^ self basicNew setKind: aKind tool: aToolName arguments: someArguments workspace: aHandleOrNil targets: someTargets message: aString choices: aPair theirs: aTextOrNil
]

{ #category : #matching }
McpApproval class >> canonicalTextOf: anObject [
	"anObject's JSON text with the members of every object written in the order of their keys, at every depth (slice WS-MV9): a JSON object is an unordered collection of members (RFC 8259, section 4), while Json render: writes a Dictionary's members in its table's order, which hangs on the order its keys were added in where two of them collide — define_class's base and definition do —, so that a retry whose client sent the same arguments in another order rendered another text, was taken for another call's and was refused approvalExpired at once (the TESSERA session's observation 5)."
	| var out |
	(anObject isKindOf: Dictionary) ifTrue: [
		out := StringBuilder new.
		out nextPutAll: '{'.
		((anObject keys asArray collect: [ :each | each asString ]) sorted: [ :x :y | x <= y ]) doWithIndex: [ :key :index |
			index > 1 ifTrue: [ out nextPutAll: ',' ].
			out nextPutAll: (Json render: key); nextPutAll: ':'; nextPutAll: (self canonicalTextOf: (anObject at: key ifAbsent: [ anObject at: key asSymbol ])) ].
		out nextPutAll: '}'.
		^ out contents ].
	((anObject isKindOf: SequenceableCollection) or: [ anObject isKindOf: LiteralArray ]) ifTrue: [
		out := StringBuilder new.
		out nextPutAll: '['.
		anObject doWithIndex: [ :each :index |
			index > 1 ifTrue: [ out nextPutAll: ',' ].
			out nextPutAll: (self canonicalTextOf: each) ].
		out nextPutAll: ']'.
		^ out contents ].
	^ Json render: anObject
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

{ #category : #accessing }
McpApproval class >> targetOfLoss: anArray [
	"{ class. variable. count }, both names Strings, as one of my targets: so many objects have a value in an instance variable that goes (§28.3, D274)."
	^ { { anArray at: 1. anArray at: 2 }. anArray at: 3. #values }
]

{ #category : #accessing }
McpApproval >> losses [
	"The values that go with the yes, { class. variable. count } each: what the user was told (McpApproval class >> targetOfLoss:)."
	^ (targets select: [ :each | (each at: 3) == #values ]) collect: [ :each | { (each at: 1) at: 1. (each at: 1) at: 2. each at: 2 } ]
]

{ #category : #testing }
McpApproval >> tellsOf: someLosses [
	"Whether the user was told of someLosses, { class. variable. count } each, or of more: then my yes covers them. While I am unanswered only the very same numbers will do, for the dialog shows those of when I was asked."
	decision isNil ifTrue: [ ^ self losses asArray = someLosses asArray ].
	^ someLosses allSatisfy: [ :each |
		self losses anySatisfy: [ :told | (told at: 1) = (each at: 1) and: [ (told at: 2) = (each at: 2) and: [ (told at: 3) >= (each at: 3) ] ] ] ]
]

{ #category : #accessing }
McpApproval >> agreed [
	"What the user has said yes to, as the code operations take it (removed): a class's name to { variable: count }; empty without a yes."
	| agreed |
	agreed := Dictionary new.
	decision == #yes ifFalse: [ ^ agreed ].
	self losses do: [ :each | (agreed at: (each at: 1) ifAbsentPut: [ Dictionary new ]) at: (each at: 2) put: (each at: 3) ].
	^ agreed
]

{ #category : #initialization }
McpApproval >> setKind: aKind tool: aToolName arguments: someArguments workspace: aHandleOrNil targets: someTargets message: aString choices: aPair theirs: aTextOrNil [
	nonce := Hex encode: (SystemEntropy bytes: 16).
	kind := aKind.
	tool := aToolName.
	argumentsText := self class canonicalTextOf: someArguments.
	workspaceHandle := aHandleOrNil.
	targets := someTargets asArray.
	message := aString.
	choices := aPair.
	theirs := aTextOrNil.
	expires := SystemClock monotonicMillis + self class lifetimeMillis.
	askedWall := SystemClock wallMillis.
	browserOnly := false.
	served := false.
	grantable := false.
	granting := false
]

{ #category : #accessing }
McpApproval >> nonce [
	"The requestState naming me."
	^ nonce
]

{ #category : #accessing }
McpApproval >> kind [
	"#write (a write replacing another writer's version), #values (a class's change that takes values from objects, and replaces nobody else's version), #accept (checkpoint's acceptance of the files as they are), #adopt (the files' changes taken into the image) or #rewind (the image built anew from a unit's files although others have changed code since, or have evaluated in it)."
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
	"#yes or #no once the user answered (decide:), else nil — a grant's answer is #yes (isGranting)."
	^ decision
]

{ #category : #reading }
McpApproval >> decide: aDecision [
	"Record the user's answer, #yes or #no, however it arrived (the review of slice WS-MV3; D142: a browser page's answer is one more way, the record and its use unchanged) — since slice WS-MV7 also #grant, the third choice of a grantable approval (D145): #yes, and the grant to the asking Claude Code session that the endpoint records once the write applies (isGranting)."
	aDecision == #grant ifTrue: [
		grantable == true ifFalse: [ ^ InvalidArgument signal: 'this approval offers no grant' ].
		decision := #yes.
		granting := true.
		^ self ].
	(aDecision == #yes or: [ aDecision == #no ]) ifFalse: [ ^ InvalidArgument signal: 'a decision is #yes, #no or, for a grantable approval, #grant' ].
	decision := aDecision
]

{ #category : #reading }
McpApproval >> isGranting [
	"Whether the user's yes was the grant's (D145; slice WS-MV7)."
	^ granting == true
]

{ #category : #accessing }
McpApproval >> isGrantable [
	"Whether I offer the third choice, replace and don't ask again for this session (D145): an overwrite's approval asked for a workspace a Claude Code session opened."
	^ grantable == true
]

{ #category : #accessing }
McpApproval >> beGrantable [
	self beGrantableFor: nil
]

{ #category : #accessing }
McpApproval >> beGrantableFor: aWriterNameOrNil [
	"Offer the grant (D145) — since slice WS-MV8 to the writer aWriterNameOrNil names, the one writer name of all of one's Claude Code sessions (D146), or to the asking session where nil."
	kind == #write ifTrue: [
		grantable := true.
		grantee := aWriterNameOrNil ]
]

{ #category : #accessing }
McpApproval >> grantee [
	"The named writer my grant is offered to (D146), or nil for the asking Claude Code session."
	^ grantee
]

{ #category : #accessing }
McpApproval >> grantWord [
	"My grant's choice (grantWordFor:)."
	^ self class grantWordFor: grantee
]

{ #category : #accessing }
McpApproval >> grantMeaning [
	"What my grant does (grantMeaningFor:)."
	^ self class grantMeaningFor: grantee
]

{ #category : #reading }
McpApproval >> decide: aDecision by: aWhoOrNil [
	"decide:, and whose answer it was — 'the dialog', 'browser session 3' — once (slice WS-MV3b): the first answer decides."
	self decide: aDecision.
	decidedBy := aWhoOrNil
]

{ #category : #reading }
McpApproval >> decidedBy [
	"Whose answer decided me — 'the dialog', 'browser session 3' — or nil."
	^ decidedBy
]

{ #category : #accessing }
McpApproval >> number [
	"My number on the page, the endpoint's count, or nil before it kept me (slice WS-MV3b)."
	^ number
]

{ #category : #accessing }
McpApproval >> number: anInteger workspaceNumber: aSessionNumberOrNil [
	"Numbered by the endpoint that keeps me, with the asking workspace's session number for the page."
	number := anInteger.
	workspaceNumber := aSessionNumberOrNil
]

{ #category : #accessing }
McpApproval >> isServedByPage [
	"Whether a browser page lists me (beServedByPage)."
	^ served == true
]

{ #category : #accessing }
McpApproval >> beServedByPage [
	served := true
]

{ #category : #accessing }
McpApproval >> isBrowserOnly [
	"Whether only the page's answer says yes (--approve-in browser)."
	^ browserOnly == true
]

{ #category : #accessing }
McpApproval >> beBrowserOnly [
	browserOnly := true
]

{ #category : #accessing }
McpApproval >> holdUntil [
	"Until when, on the monotonic clock, a 2026-07-28 retry is held for the page's answer, or nil."
	^ holdUntil
]

{ #category : #accessing }
McpApproval >> holdUntil: aMillisOrNil [
	holdUntil := aMillisOrNil
]

{ #category : #accessing }
McpApproval >> choices [
	"The page's choices { yes word. no word. what yes does. what no does }: replace and keep, accept and keep — since slice WS-MV7, for a grantable approval (D145), followed by the grant's word and what it does."
	grantable == true ifFalse: [ ^ choices ].
	^ choices, { self grantWord. self grantMeaning }
]

{ #category : #accessing }
McpApproval >> dialogChoices [
	"The dialog's choices: the page's — the grant's among them when I offer it (D145) —, or under --approve-in browser continue and keep — continue waits for the page's answer, and the grant is given in the page alone."
	browserOnly == true ifFalse: [ ^ self choices ].
	^ { 'continue'. choices at: 2. 'wait here for the answer you give in the browser page (approval ', number printString, ')'. choices at: 4 }
]

{ #category : #accessing }
McpApproval >> beMissingInPage: aString [
	"The browser page could not be told of me, for the reason aString: the dialog says so, and nobody looks for me there."
	served := false.
	missing := aString
]

{ #category : #accessing }
McpApproval >> dialogMessage [
	"The dialog's text: mine, and where a page lists me where to answer there."
	missing isNil ifFalse: [
		^ message, '
', (browserOnly == true
			ifTrue: [ 'This image takes the answer in its browser page alone, and the page does not have the question (', missing, '): choose ', (choices at: 2), '. To answer with ', (choices at: 1), ', start the server anew and let Claude ask again.' ]
			ifFalse: [ 'Answer here: the image''s browser page does not have the question (', missing, ').' ]) ].
	served == true ifFalse: [ ^ message ].
	browserOnly == true ifTrue: [ ^ message, '
This image takes the answer in its browser page alone: under Approvals, approval ', number printString, ', choose ', (choices at: 1), ' or ', (choices at: 2), (grantable == true ifTrue: [ ' — or ', self grantWord, ', the grant, given there alone —' ] ifFalse: [ '' ]), ' there. continue: wait here for that answer.' ].
	^ message, '
You can answer here or in the image''s browser page, under Approvals (approval ', number printString, ').'
]

{ #category : #rendering }
McpApproval >> boardRecord [
	"My record for the browser page's board (Web-Server's ApprovalBoard): a read-only Array of values — number, kind, workspace handle, its session number, tool, the dialog's text without the page's own line, the page's choices (six with the grant's, D145), when asked and when I expire (wall-clock milliseconds), #pending, nil."
	^ { number. kind. workspaceHandle. workspaceNumber. tool. message. self choices asArray asReadOnlyCopy. askedWall. askedWall + self class lifetimeMillis. #pending. nil } asReadOnlyCopy
]

{ #category : #accessing }
McpApproval >> expires [
	"When I expire, on the monotonic clock (the endpoint keeps the earliest of its approvals', McpEndpoint >> approvalsDue; slice WS-K89)."
	^ expires
]

{ #category : #testing }
McpApproval >> isExpired [
	^ SystemClock monotonicMillis >= expires
]

{ #category : #testing }
McpApproval >> expireNow [
	"Expire at once (for the tests: ten minutes are not waited for)."
	expires := SystemClock monotonicMillis
]

{ #category : #testing }
McpApproval >> matches: anMcpCall [
	"Whether anMcpCall is the retry of the call I was made for: the same tool, the same arguments (their canonical JSON text, canonicalTextOf: — the members of every object in the order of their keys, since slice WS-MV9) and the same workspace."
	^ anMcpCall toolName = tool
		and: [ (self class canonicalTextOf: anMcpCall arguments) = argumentsText
			and: [ (anMcpCall argument: 'workspace') = workspaceHandle ] ]
]

{ #category : #rendering }
McpApproval >> elicitationParamsFor: aVersionOrNil [
	"The params of my elicitation/create in form mode: the message and a flat schema of one choice (since slice WS-MV3b the dialog's message and choices, dialogMessage, dialogChoices). The 2025-06-18 revision has no mode field (it came with URL mode in 2025-11-25): left out there."
	| params shown described offered |
	shown := self dialogChoices.
	"The grant (D145; slice WS-MV7), where I offer it: a third choice, last."
	described := (shown at: 1), ': ', (shown at: 3), '; ', (shown at: 2), ': ', (shown at: 4), (shown size >= 6 ifTrue: [ '; ', (shown at: 5), ': ', (shown at: 6) ] ifFalse: [ '' ]).
	offered := shown size >= 6 ifTrue: [ { shown at: 1. shown at: 2. shown at: 5 } ] ifFalse: [ { shown at: 1. shown at: 2 } ].
	params := Dictionary new
		at: 'message' put: self dialogMessage;
		at: 'requestedSchema' put: (Dictionary new
			at: 'type' put: 'object';
			at: 'properties' put: (Dictionary new
				at: 'decision' put: (Dictionary new
					at: 'type' put: 'string';
					at: 'title' put: 'Your choice';
					at: 'description' put: described;
					at: 'enum' put: offered;
					at: 'default' put: (shown at: 2);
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
	"#yes for an accept whose decision is my first choice, #no for anything else — keep, decline, cancel, a missing or malformed answer (the user's word alone says yes). Under --approve-in browser (slice WS-MV3b) the dialog's first choice, continue, is #continue — wait for the page's answer — and nothing the dialog says is #yes. Since slice WS-MV7 the grant's choice of a grantable approval is #grant (D145), never under --approve-in browser."
	| content |
	(anElicitResultOrNil isKindOf: Dictionary) ifFalse: [ ^ #no ].
	(anElicitResultOrNil at: 'action' ifAbsent: [ nil ]) = 'accept' ifFalse: [ ^ #no ].
	content := anElicitResultOrNil at: 'content' ifAbsent: [ nil ].
	(content isKindOf: Dictionary) ifFalse: [ ^ #no ].
	"The grant's choice (D145; slice WS-MV7), offered by the dialog only where it takes a yes."
	((content at: 'decision' ifAbsent: [ nil ]) = self grantWord and: [ grantable == true and: [ browserOnly ~~ true ] ]) ifTrue: [ ^ #grant ].
	(content at: 'decision' ifAbsent: [ nil ]) = (self dialogChoices at: 1) ifFalse: [ ^ #no ].
	^ browserOnly == true ifTrue: [ #continue ] ifFalse: [ #yes ]
]

{ #category : #reading }
McpApproval >> actionIn: anElicitResultOrNil [
	"The answer's action as the reply names it: accept, decline or cancel, or none — since slice WS-MV3b, an answer the page gave, 'in the browser page, browser session 3'."
	((decidedBy isKindOf: String) and: [ decidedBy beginsWith: 'browser' ]) ifTrue: [ ^ 'in the browser page, ', decidedBy ].
	(anElicitResultOrNil isKindOf: Dictionary) ifFalse: [ ^ 'none' ].
	^ ((anElicitResultOrNil at: 'action' ifAbsent: [ nil ]) ifNil: [ 'none' ]) asString
]

{ #category : #printing }
McpApproval >> printOn: aStream [
	aStream nextPutAll: 'an McpApproval('; nextPutAll: kind; space; nextPutAll: tool; nextPut: $)
]
