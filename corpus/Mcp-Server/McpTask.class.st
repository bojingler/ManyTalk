"One task of the MCP tasks extension (io.modelcontextprotocol/tasks; ADR-035 K.4 items 5 and 6, K.9's WS-MV3; the administrator's decision D140, K1 (b) and K4 (a); slice WS-MV3), as the endpoint keeps it from the tools/call it answered with a CreateTaskResult until it is purged: its id (t and 32 hex digits of operating-system entropy, since slice WS-MV3b: at most 128 printable characters, as Claude Code takes one; the bearer handle of the task, which only the response that created it carries), its kind — #watch, a workspace's watch task (watch_changes), which completes with the workspace's pending notices or empty after ten minutes; #approval, a write answered as a task awaiting the user (the fallback of K.4 item 6, approval task), which waits in input_required for the elicitation's answer through tasks/update —, the workspace it belongs to, its status (working, input_required, completed, failed, cancelled), the status message, its times (createdAt and lastUpdatedAt as wall-clock milliseconds, rendered ISO 8601 in UTC), ttlMs and pollIntervalMs, the result of a completed task (a CallToolResult), the input requests of one in input_required, the write's call an approval task applies, and its deadline on the monotonic clock.

A watch task's result tells Claude sooner but delivers nothing (K.4 item 1): the notices it names stay undelivered until a reply to a call naming the workspace heads them, so the gate holds Claude's next write either way. A task is no call in flight (J.5's quiet points): the call that made it was answered with the task.

The endpoint answers tasks/get with detailOn: (the task's DetailedTask: its fields and, by its status, inputRequests, result or error), tasks/cancel by cancel: and tasks/update by the endpoint's approval (McpEndpoint >> updateTask:params:). The terminal statuses — completed, failed, cancelled — never change once reached."
Class {
	#name : #McpTask,
	#superclass : #IdentityObject,
	#instVars : [ 'taskId', 'kind', 'workspace', 'status', 'statusMessage', 'created', 'updated', 'ttl', 'poll', 'result', 'inputRequests', 'call', 'deadline', 'approval', 'ended', 'owner' ],
	#category : 'Mcp-Server'
}

{ #category : #constants }
McpTask class >> watchMillis [
	"How long a watch task waits for a notice before it completes empty (ADR-035 K.4 item 5: ten minutes)."
	^ 600000
]

{ #category : #constants }
McpTask class >> pollIntervalMillis [
	"The poll interval a task suggests (K.4 item 5: 2 000 ms; Claude Code clamps it to 250 .. 30 000)."
	^ 2000
]

{ #category : #constants }
McpTask class >> keepMillis [
	"How long a task's outcome is kept after it ended, for a client that resumes (Claude Code's MCP page: keep a finished task's result for at least an hour)."
	^ 3600000
]

{ #category : #'instance creation' }
McpTask class >> kind: aKind workspace: aWorkspace [
	"A new task of aKind (#watch or #approval) for aWorkspace, working, with a fresh id."
	(aKind == #watch or: [ aKind == #approval ]) ifFalse: [ ^ InvalidArgument signal: 'a task is #watch or #approval' ].
	^ self basicNew setKind: aKind workspace: aWorkspace
]

{ #category : #'instance creation' }
McpTask class >> newId [
	"t and 32 hex digits — 16 bytes, 128 bits — of operating-system entropy: printable ASCII without spaces, as the tasks extension and Claude Code take a task id (at most 128 characters). Since slice WS-MV3b (WS-MV3's review, n1) the id is the task's bearer handle, unguessable as the tasks extension asks of one (SEP-2663, Security Implications: a server MAY use task IDs as bearer tokens and MUST generate them with sufficient entropy; read 2026-11-24), and the endpoint still answers a task's requests only from the transport and the clientInfo name that made it (McpEndpoint >> ownerOf:name:)."
	^ 't', (Hex encode: (SystemEntropy bytes: 16))
]

{ #category : #rendering }
McpTask class >> isoOf: someWallMillis [
	"someWallMillis, milliseconds since 1970 in UTC, as ISO 8601 (2026-11-24T10:42:05Z), as the tasks extension writes createdAt and lastUpdatedAt."
	| seconds days time var year var rest var month monthDays |
	seconds := someWallMillis // 1000.
	days := seconds // 86400.
	time := seconds \\ 86400.
	year := 1970.
	rest := days.
	[ rest >= (self daysInYear: year) ] whileTrue: [
		rest := rest - (self daysInYear: year).
		year := year + 1 ].
	month := 1.
	monthDays := self monthDaysIn: year.
	[ rest >= (monthDays at: month) ] whileTrue: [
		rest := rest - (monthDays at: month).
		month := month + 1 ].
	^ year printString, '-', (self twoDigits: month), '-', (self twoDigits: rest + 1), 'T', (self twoDigits: time // 3600), ':', (self twoDigits: time \\ 3600 // 60), ':', (self twoDigits: time \\ 60), 'Z'
]

{ #category : #rendering }
McpTask class >> agoOf: someWallMillis now: nowMillis [
	"How long before nowMillis someWallMillis was, in words, for a text that a person reads: the image does not know the time zone of whoever reads it, and a clock in UTC beside the clocks of one's own screen misleads."
	| minutes |
	minutes := (nowMillis - someWallMillis max: 0) // 60000.
	minutes < 1 ifTrue: [ ^ 'less than a minute ago' ].
	minutes < 60 ifTrue: [ ^ self count: minutes of: 'minute' ].
	minutes < 2880 ifTrue: [ ^ self count: minutes // 60 of: 'hour' ].
	^ self count: minutes // 1440 of: 'day'
]

{ #category : #rendering }
McpTask class >> count: anInteger of: aNoun [
	^ anInteger printString, ' ', aNoun, (anInteger = 1 ifTrue: [ ' ago' ] ifFalse: [ 's ago' ])
]

{ #category : #rendering }
McpTask class >> clockOf: someWallMillis [
	"The UTC time of day of someWallMillis, HH:MM:SS UTC, for a text that an agent reads; a person's has agoOf:now:."
	| time |
	time := someWallMillis // 1000 \\ 86400.
	^ (self twoDigits: time // 3600), ':', (self twoDigits: time \\ 3600 // 60), ':', (self twoDigits: time \\ 60), ' UTC'
]

{ #category : #rendering }
McpTask class >> daysInYear: aYear [
	^ (self isLeap: aYear) ifTrue: [ 366 ] ifFalse: [ 365 ]
]

{ #category : #rendering }
McpTask class >> isLeap: aYear [
	^ (aYear \\ 4 = 0 and: [ aYear \\ 100 ~= 0 ]) or: [ aYear \\ 400 = 0 ]
]

{ #category : #rendering }
McpTask class >> monthDaysIn: aYear [
	^ { 31. (self isLeap: aYear) ifTrue: [ 29 ] ifFalse: [ 28 ]. 31. 30. 31. 30. 31. 31. 30. 31. 30. 31 }
]

{ #category : #rendering }
McpTask class >> twoDigits: anInteger [
	^ anInteger < 10 ifTrue: [ '0', anInteger printString ] ifFalse: [ anInteger printString ]
]

{ #category : #initialization }
McpTask >> setKind: aKind workspace: aWorkspace [
	taskId := self class newId.
	kind := aKind.
	workspace := aWorkspace.
	status := 'working'.
	created := SystemClock wallMillis.
	updated := created.
	poll := self class pollIntervalMillis.
	ttl := kind == #watch ifTrue: [ self class watchMillis + self class keepMillis ] ifFalse: [ McpApproval lifetimeMillis + self class keepMillis ].
	deadline := SystemClock monotonicMillis + (kind == #watch ifTrue: [ self class watchMillis ] ifFalse: [ McpApproval lifetimeMillis ]).
	ended := nil
]

{ #category : #accessing }
McpTask >> owner [
	"The client that made me — { #stdio or #http. its clientInfo name } —, the one whose tasks/get, tasks/update and tasks/cancel I answer (the review of slice WS-MV3, n1): over stdio the one client of the pipes; over HTTP every holder of the MCP token is one client (D.3), so the name tells two clients of one server apart, a name and no credential."
	^ owner
]

{ #category : #accessing }
McpTask >> owner: aPair [
	owner := aPair
]

{ #category : #accessing }
McpTask >> taskId [
	^ taskId
]

{ #category : #accessing }
McpTask >> kind [
	^ kind
]

{ #category : #accessing }
McpTask >> workspace [
	^ workspace
]

{ #category : #accessing }
McpTask >> status [
	^ status
]

{ #category : #accessing }
McpTask >> result [
	"A completed task's CallToolResult, or nil."
	^ result
]

{ #category : #accessing }
McpTask >> call [
	"The write's call an approval task applies once the user answered, or nil."
	^ call
]

{ #category : #accessing }
McpTask >> call: anMcpCall [
	call := anMcpCall
]

{ #category : #accessing }
McpTask >> approval [
	"An approval task's McpApproval, or nil."
	^ approval
]

{ #category : #accessing }
McpTask >> approval: anMcpApproval [
	approval := anMcpApproval
]

{ #category : #accessing }
McpTask >> inputRequests [
	^ inputRequests
]

{ #category : #testing }
McpTask >> isTerminal [
	"Whether the task reached completed, failed or cancelled."
	^ #('completed' 'failed' 'cancelled') includes: status
]

{ #category : #testing }
McpTask >> isPastDeadline [
	"Whether the task's wait passed (a watch task's ten minutes, an approval's lifetime)."
	^ SystemClock monotonicMillis >= deadline
]

{ #category : #testing }
McpTask >> dueAt [
	"When, on the monotonic clock, the endpoint next has something to do for me without an event (McpEndpoint >> nextDeadline; slice WS-K89): my deadline while I am not terminal — a watch task's ten minutes, an approval's lifetime —, my purge once terminal (isStale)."
	ended isNil ifTrue: [ ^ deadline ].
	^ ended + self class keepMillis
]

{ #category : #testing }
McpTask >> isStale [
	"Whether a terminal task was kept past keepMillis and may be purged."
	^ ended notNil and: [ SystemClock monotonicMillis - ended >= self class keepMillis ]
]

{ #category : #lifecycle }
McpTask >> touch [
	updated := SystemClock wallMillis
]

{ #category : #lifecycle }
McpTask >> requireInput: someInputRequests message: aString [
	"input_required, with the requests the client fulfils through tasks/update (the tasks extension; Claude Code serves elicitation/create in interactive terminal sessions)."
	self isTerminal ifTrue: [ ^ self ].
	status := 'input_required'.
	inputRequests := someInputRequests.
	statusMessage := aString.
	self touch
]

{ #category : #lifecycle }
McpTask >> working: aString [
	"Back to working (an answer taken, the write being applied)."
	self isTerminal ifTrue: [ ^ self ].
	status := 'working'.
	inputRequests := nil.
	statusMessage := aString.
	self touch
]

{ #category : #lifecycle }
McpTask >> complete: aCallToolResult message: aString [
	"completed, with the result the original tools/call would have answered (an isError result included: the tasks extension's failed is for JSON-RPC errors alone)."
	self isTerminal ifTrue: [ ^ self ].
	status := 'completed'.
	result := aCallToolResult.
	inputRequests := nil.
	statusMessage := aString.
	ended := SystemClock monotonicMillis.
	self touch
]

{ #category : #lifecycle }
McpTask >> cancel: aString [
	"cancelled (tasks/cancel, or the workspace closed): nothing more happens for it."
	self isTerminal ifTrue: [ ^ self ].
	status := 'cancelled'.
	inputRequests := nil.
	statusMessage := aString.
	ended := SystemClock monotonicMillis.
	self touch
]

{ #category : #rendering }
McpTask >> fields [
	"The Task fields of the tasks extension: taskId, status, statusMessage, createdAt, lastUpdatedAt, ttlMs, pollIntervalMs."
	| fields |
	fields := Dictionary new
		at: 'taskId' put: taskId;
		at: 'status' put: status;
		at: 'createdAt' put: (self class isoOf: created);
		at: 'lastUpdatedAt' put: (self class isoOf: updated);
		at: 'ttlMs' put: ttl;
		at: 'pollIntervalMs' put: poll;
		yourself.
	statusMessage isNil ifFalse: [ fields at: 'statusMessage' put: statusMessage ].
	^ fields
]

{ #category : #rendering }
McpTask >> detail [
	"The DetailedTask tasks/get answers: the fields and, by the status, inputRequests or result."
	| detail |
	detail := self fields.
	(status = 'input_required' and: [ inputRequests notNil ]) ifTrue: [ detail at: 'inputRequests' put: inputRequests ].
	(status = 'completed' and: [ result notNil ]) ifTrue: [ detail at: 'result' put: result ].
	^ detail
]

{ #category : #printing }
McpTask >> printOn: aStream [
	aStream nextPutAll: 'an McpTask('; nextPutAll: kind; space; nextPutAll: taskId; space; nextPutAll: status; nextPut: $)
]
