"One browser tab's session over an authenticated WebSocketConnection (ADR-008), run by the connection's own Task (ADR-011 H.5; ConnectionTask). Requests have the form { id, op, args }; each is dispatched on op and answered with { id, result } or { id, error: { tag, text } }; server push takes the form { event, data }. run is the task's loop: deliver the transcript text the server queued (pump), handle one message when one is waiting within a short poll (a park of the task, ADR-011 B.3), repeat until the connection ends; step handles one message; close ends the session from the server side.

Transcript (ADR-017 J). transcript.subscribe creates this session's SharedQueue (transcriptQueueCapacity pieces) once and subscribes its reference with the Transcript service (Transcript subscribe:), which puts every later piece of output on it while it has room — the service is the queue's one producer, the session its one consumer; run pushes each piece as a transcript.output event ({ text }) between two polls. transcript.unsubscribe, and the end of the session, withdraw the subscription (Transcript unsubscribe:, a one-way message, safe in the ensure: of run); whatever is still queued is dropped at the next pump. Output written while the session is not subscribed never reaches it; a session that does not drain its queue (an evaluation in progress) loses the pieces beyond its capacity.

Operations. eval.evaluate with args source evaluates Smalltalk source in this session's task — with the task's authority and allocation domain, blocking this connection only — and answers { printString, className }; session.ping answers pong. The read-only browsing operations of the system browser (namespace code.*, logical reflection through Behavior, ClassDescription, CompiledMethod and the descriptors; nothing is compiled or installed): code.packages answers [{ name, classes }] sorted by name, classes declared at run time counted under (unpackaged); code.classes { package } answers [{ name, superclass, kind, category }] sorted by name, kind being identity, value (a concrete value class) or abstract (a value class without a descriptor); code.class { name } answers { name, superclass, package, category, comment, kind, instanceVariableNames, classVariableNames, classInstanceVariableNames, definition } plus fields, equalityKey, constraints and domain for a value class with a descriptor and escapeSchema ({ tag, delivery, version, fields, omissions, causalLimit }) for an exception class with one, definition being a Tonel-style class header rendered for display (without #type, which the corpus cannot read); code.protocols { class, side } with side instance or class answers [{ name, selectors }] sorted, selectors sorted, the protocol being the method category or as yet unclassified; code.source { class, side, selector } answers { source, category, primitive, pragmas } with source nil in an image built without sources and pragmas as [{ selector, arguments }] (printStrings). lifecycle.self answers the lifecycle facts this session's own process holds authority for (section 8.11.7): { name, priority }. The diagnostic operations (section 31; ADR-011 H.10, ADR-017 F) answer what RuntimeDiagnostics answers — implementation observations outside the logical lifecycle APIs, which the page labels as diagnostics: diag.processes { processes: [{ pid, name, band, pool, state, waitKind, steps }], ledger: { children, childrenCapacity, endpoints, endpointsCapacity, pendingEndpoints, readyEndpoints, abandonedEndpoints, discardedUnits, regions, sharedStorages } } (no worker identity, record index or other process's priority); diag.actors { limit } { total, terminated, reclaimed, capacity, actors: [{ name, state, activeTurn, queued, capacity, pendingSenders, turns, failures, referenceHash }] } (section 31.1: counts and pids, never actor contents; at most limit records, 50 by default, the actors that are not terminated first; total and terminated count the actors whose records exist, reclaimed the terminated actors whose records were reclaimed in this session, which are not listed, and capacity the actors that may exist at once — RuntimeDiagnostics actorCounts, ADR-017 M4 slice 0); diag.waitChains { limit } { total, cycles, chains: [{ cycle, edges: [{ pid, actor, waitKind, request, target, targetPid, known }] }] } (the known wait dependencies of processes and actor turns, cycle true where a chain returns to a process or actor already on it, unknown edges marked known false; at most limit chains, the cycles first). server.stop asks the listener actor that serves this connection to stop (ADR-008, ADR-017 J): it answers true first, then sends #stop, which cancels every connection task, this one included, and ends manytalk serve; a session not served by a listener actor answers the error tag unavailable.

Errors. Unknown operations get the error tag unknownOperation, unreadable requests and missing or mistyped arguments badRequest, failed evaluations evaluationFailed with the exception description, an unknown package, class or selector notFound, server.stop without a listener unavailable."
Class {
	#name : #ToolSession,
	#superclass : #Object,
	#instVars : [ 'connection', 'subscribed', 'queue', 'listener' ],
	#category : 'Web-Tools'
}

{ #category : #'instance creation' }
ToolSession class >> on: aWebSocketConnection [
	^ self basicNew setConnection: aWebSocketConnection
]

{ #category : #constants }
ToolSession class >> pollTimeoutMillis [
	"How long run waits for a message before serving the transcript queue again: the server's poll slice."
	^ HttpServer pollTimeoutMillis
]

{ #category : #constants }
ToolSession class >> diagnosticsLimit [
	"How many records diag.actors and diag.waitChains answer without a limit argument: every answer is rendered as JSON by this session's task, and a session may hold as many actors as the actor table admits at once (manytalk --ledger-actors) and as many wait chains as it has parked processes."
	^ 50
]

{ #category : #constants }
ToolSession class >> diagnosticsLimitMaximum [
	"The largest limit argument diag.actors and diag.waitChains accept."
	^ 1000
]

{ #category : #constants }
ToolSession class >> transcriptQueueCapacity [
	"How many pieces of transcript output this session's queue holds before the Transcript service drops further pieces for it; a session drains its queue at every poll, so only an evaluation in progress lets it fill."
	^ 256
]

{ #category : #initialization }
ToolSession >> setConnection: aWebSocketConnection [
	connection := aWebSocketConnection.
	subscribed := false
]

{ #category : #accessing }
ToolSession >> connection [
	^ connection
]

{ #category : #accessing }
ToolSession >> isSubscribed [
	"Whether transcript.output events are on."
	^ subscribed
]

{ #category : #accessing }
ToolSession >> listener [
	"The reference of the listener actor that serves this connection (server.stop), or nil."
	^ listener
]

{ #category : #running }
ToolSession >> listener: anActorReferenceOrNil [
	"The listener actor's reference, set by the connection task (ConnectionTask >> serve)."
	listener := anActorReferenceOrNil
]

{ #category : #accessing }
ToolSession >> transcriptQueue [
	"The consumer side of this session's transcript queue, or nil before the first transcript.subscribe."
	^ queue
]

{ #category : #running }
ToolSession >> run [
	"Serve the connection until it ends (the body of the connection's Task, ADR-011 H.5): deliver the transcript text the server queued, then handle one message if one is waiting within the poll slice, and repeat; whatever ends the loop, the subscription is withdrawn."
	[ [ self pump and: [ self stepIfInput ] ] whileTrue ] ensure: [ self finish ]
]

{ #category : #running }
ToolSession >> stepIfInput [
	"Handle one message when one is waiting within pollTimeoutMillis (the poll parks the task); true to go on."
	^ (connection hasInput: self class pollTimeoutMillis)
		ifTrue: [ self step ]
		ifFalse: [ true ]
]

{ #category : #running }
ToolSession >> pump [
	"Push every piece of transcript text the server queued since the last pump as a transcript.output event, dropping what arrived while unsubscribed; false once the connection is gone."
	queue isNil ifTrue: [ ^ true ].
	[ queue isEmpty ] whileFalse: [ | text |
		text := queue next.
		(subscribed and: [ (self transcriptOutput: text) not ]) ifTrue: [ ^ false ] ].
	^ true
]

{ #category : #running }
ToolSession >> step [
	"Handle one message; false once the connection is done, after which the session no longer receives transcript output. Binary messages are ignored."
	| message |
	message := connection receiveMessage.
	message isNil ifTrue: [
		self finish.
		^ false ].
	message isText ifTrue: [ self handleText: message text ].
	^ true
]

{ #category : #running }
ToolSession >> finish [
	"The connection is done: withdraw the transcript subscription."
	self unsubscribeTranscript
]

{ #category : #running }
ToolSession >> close [
	"End the session from the server side: withdraw the subscription and close the connection."
	self finish.
	connection close
]

{ #category : #dispatching }
ToolSession >> handleText: aString [
	| request id op args |
	request := [ Json parse: aString ] on: Error do: [:ex | nil ].
	(request isKindOf: Dictionary) ifFalse: [ ^ self replyError: nil tag: 'badRequest' text: 'a request is a JSON object with id, op and args' ].
	id := request at: 'id' ifAbsent: [ nil ].
	op := request at: 'op' ifAbsent: [ nil ].
	args := request at: 'args' ifAbsent: [ Dictionary new ].
	(op isKindOf: String) ifFalse: [ ^ self replyError: id tag: 'badRequest' text: 'op must be a string' ].
	(args isKindOf: Dictionary) ifFalse: [ ^ self replyError: id tag: 'badRequest' text: 'args must be an object' ].
	self dispatch: op args: args id: id
]

{ #category : #dispatching }
ToolSession >> dispatch: op args: args id: id [
	op = 'eval.evaluate' ifTrue: [ ^ self evaluate: args id: id ].
	op = 'code.packages' ifTrue: [ ^ self reply: id result: self packages ].
	op = 'code.classes' ifTrue: [ ^ self classes: args id: id ].
	op = 'code.class' ifTrue: [ ^ self classDescription: args id: id ].
	op = 'code.protocols' ifTrue: [ ^ self protocols: args id: id ].
	op = 'code.source' ifTrue: [ ^ self source: args id: id ].
	op = 'transcript.subscribe' ifTrue: [
		self subscribeTranscript.
		^ self reply: id result: true ].
	op = 'transcript.unsubscribe' ifTrue: [
		self unsubscribeTranscript.
		^ self reply: id result: true ].
	op = 'session.ping' ifTrue: [ ^ self reply: id result: 'pong' ].
	op = 'lifecycle.self' ifTrue: [ ^ self reply: id result: self selfDescription ].
	op = 'diag.processes' ifTrue: [ ^ self reply: id result: self processesDiagnostics ].
	op = 'diag.actors' ifTrue: [ ^ self actors: args id: id ].
	op = 'diag.waitChains' ifTrue: [ ^ self waitChains: args id: id ].
	op = 'server.stop' ifTrue: [ ^ self stopServer: id ].
	^ self replyError: id tag: 'unknownOperation' text: 'unknown operation ', op
]

{ #category : #operations }
ToolSession >> evaluate: args id: id [
	| source result |
	source := args at: 'source' ifAbsent: [ nil ].
	(source isKindOf: String) ifFalse: [ ^ self replyError: id tag: 'badRequest' text: 'eval.evaluate needs a source string' ].
	result := [ self describe: (self evaluateSource: source) ]
		on: Error
		do: [:ex | ^ self replyError: id tag: 'evaluationFailed' text: ex description ].
	self reply: id result: result
]

{ #category : #operations }
ToolSession >> evaluateSource: aString [
	"The value of the Smalltalk expression in aString, through the kernel's compiler bridge."
	^ Compiler evaluate: aString
]

{ #category : #operations }
ToolSession >> describe: anObject [
	^ Dictionary new
		at: 'printString' put: anObject printString;
		at: 'className' put: anObject class name asString;
		yourself
]

{ #category : #'operations - browsing' }
ToolSession >> stringArgument: aKey of: args [
	"The String under aKey in args, or nil when it is missing or not a string."
	| value |
	value := args at: aKey ifAbsent: [ nil ].
	^ (value isKindOf: String) ifTrue: [ value ] ifFalse: [ nil ]
]

{ #category : #'operations - browsing' }
ToolSession >> unpackagedName [
	"The package name the browser shows for classes declared at run time, which belong to no package."
	^ '(unpackaged)'
]

{ #category : #'operations - browsing' }
ToolSession >> packageNameOf: aClass [
	^ aClass package ifNil: [ self unpackagedName ] ifNotNil: [ :symbol | symbol asString ]
]

{ #category : #'operations - browsing' }
ToolSession >> classNamed: aString [
	"The class (instance side) named aString, or nil; run-time classes are found through the class enumeration."
	^ Smalltalk classNamed: aString asSymbol
]

{ #category : #'operations - browsing' }
ToolSession >> kindOf: aClass [
	"identity, value (a concrete value class with a descriptor) or abstract (a value class without one)."
	aClass isValueClass ifFalse: [ ^ 'identity' ].
	^ aClass valueDescriptor isNil ifTrue: [ 'abstract' ] ifFalse: [ 'value' ]
]

{ #category : #'operations - browsing' }
ToolSession >> packages [
	"code.packages: every package with its number of classes, sorted by name."
	| counts |
	counts := Dictionary new.
	Smalltalk allClassesDo: [ :class | | name |
		name := self packageNameOf: class.
		counts at: name put: (counts at: name ifAbsent: [ 0 ]) + 1 ].
	^ counts keys sorted collect: [ :name |
		Dictionary new at: 'name' put: name; at: 'classes' put: (counts at: name); yourself ]
]

{ #category : #'operations - browsing' }
ToolSession >> classes: args id: id [
	"code.classes: the classes of one package, sorted by name."
	| package classes |
	package := self stringArgument: 'package' of: args.
	package isNil ifTrue: [ ^ self replyError: id tag: 'badRequest' text: 'code.classes needs a package string' ].
	classes := Smalltalk allClasses select: [ :class | (self packageNameOf: class) = package ].
	classes isEmpty ifTrue: [ ^ self replyError: id tag: 'notFound' text: 'no package named ', package ].
	self reply: id result: (classes collect: [ :class | self classSummary: class ])
]

{ #category : #'operations - browsing' }
ToolSession >> classSummary: aClass [
	^ Dictionary new
		at: 'name' put: aClass name asString;
		at: 'superclass' put: (aClass superclass ifNil: [ nil ] ifNotNil: [ :superclass | superclass name asString ]);
		at: 'kind' put: (self kindOf: aClass);
		at: 'category' put: (aClass category ifNil: [ nil ] ifNotNil: [ :category | category asString ]);
		yourself
]

{ #category : #'operations - browsing' }
ToolSession >> classDescription: args id: id [
	"code.class: everything the browser shows about one class."
	| name class |
	name := self stringArgument: 'name' of: args.
	name isNil ifTrue: [ ^ self replyError: id tag: 'badRequest' text: 'code.class needs a name string' ].
	class := self classNamed: name.
	class isNil ifTrue: [ ^ self replyError: id tag: 'notFound' text: 'no class named ', name ].
	self reply: id result: (self describeClass: class)
]

{ #category : #'operations - browsing' }
ToolSession >> describeClass: aClass [
	| result |
	result := self classSummary: aClass.
	result
		at: 'package' put: (self packageNameOf: aClass);
		at: 'comment' put: aClass comment;
		at: 'instanceVariableNames' put: (aClass instanceVariableNames collect: [ :each | each asString ]);
		at: 'classVariableNames' put: (aClass classVariableNames collect: [ :each | each asString ]);
		at: 'classInstanceVariableNames' put: (aClass class instanceVariableNames collect: [ :each | each asString ]);
		at: 'definition' put: (self definitionOf: aClass).
	aClass isValueClass ifTrue: [
		aClass valueDescriptor ifNotNil: [ :descriptor | self describeValue: descriptor into: result ] ].
	(ExceptionEscapeSchema for: aClass) ifNotNil: [ :schema |
		result at: 'escapeSchema' put: (self describeSchema: schema) ].
	^ result
]

{ #category : #'operations - browsing' }
ToolSession >> describeValue: aDescriptor into: aDictionary [
	"The value-descriptor keys of code.class: fields, equalityKey, constraints (field -> constraint, declared ones only) and domain (the privileged domain name or nominal)."
	| constraints |
	constraints := Dictionary new.
	aDescriptor fieldNames with: aDescriptor constraints do: [ :field :constraint |
		constraint isNil ifFalse: [ constraints at: field asString put: constraint asString ] ].
	aDictionary
		at: 'fields' put: (aDescriptor fieldNames collect: [ :each | each asString ]);
		at: 'equalityKey' put: (aDescriptor equalityKeyNames collect: [ :each | each asString ]);
		at: 'constraints' put: constraints;
		at: 'domain' put: (aDescriptor domain isSymbol ifTrue: [ aDescriptor domain asString ] ifFalse: [ 'nominal' ])
]

{ #category : #'operations - browsing' }
ToolSession >> describeSchema: aSchema [
	"The escapeSchema summary of code.class: tag, delivery, version, fields (field -> representation kind), omissions (field -> default printString) and causalLimit."
	| fields omissions |
	fields := Dictionary new.
	aSchema fields do: [ :pair | fields at: (pair at: 1) asString put: (pair at: 2) asString ].
	omissions := Dictionary new.
	aSchema omissions do: [ :pair | omissions at: (pair at: 1) asString put: (pair at: 2) printString ].
	^ Dictionary new
		at: 'tag' put: aSchema tagName asString;
		at: 'delivery' put: (aSchema delivery ifNil: [ nil ] ifNotNil: [ :delivery | delivery asString ]);
		at: 'version' put: aSchema version;
		at: 'fields' put: fields;
		at: 'omissions' put: omissions;
		at: 'causalLimit' put: aSchema causalLimit;
		yourself
]

{ #category : #'operations - browsing' }
ToolSession >> definitionOf: aClass [
	"A Tonel-style class header for display. The #type key (indexed layouts) is not reconstructed: the corpus does not read the instance format."
	| out |
	out := StringBuilder new.
	out nextPutAll: 'Class {'; lf; tab; nextPutAll: '#name : #'; nextPutAll: aClass name asString; nextPut: $,; lf.
	out tab; nextPutAll: '#superclass : '.
	out nextPutAll: (aClass superclass ifNil: [ 'nil' ] ifNotNil: [ :superclass | '#', superclass name asString ]).
	self listKey: '#instVars' values: aClass instanceVariableNames quoted: true on: out.
	self listKey: '#classVars' values: aClass classVariableNames quoted: true on: out.
	self listKey: '#classInstVars' values: aClass class instanceVariableNames quoted: true on: out.
	aClass isValueClass ifTrue: [ self valueKeysOf: aClass on: out ].
	(ExceptionEscapeSchema for: aClass) ifNotNil: [ :schema | self schemaKeysOf: schema on: out ].
	aClass category ifNotNil: [ :category |
		out nextPut: $,; lf; tab; nextPutAll: '#category : '; nextPutAll: category asString printString ].
	out lf; nextPutAll: '}'.
	^ out contents
]

{ #category : #'operations - browsing' }
ToolSession >> listKey: aKey values: aCollection quoted: aBoolean on: out [
	"Append a header line aKey : [ 'a', 'b' ] (quoted) or aKey : [ #a, #b ] to out when aCollection is not empty."
	aCollection isEmpty ifTrue: [ ^ self ].
	out nextPut: $,; lf; tab; nextPutAll: aKey; nextPutAll: ' : [ '.
	aCollection
		do: [ :each | out nextPutAll: (aBoolean ifTrue: [ each asString printString ] ifFalse: [ '#', each asString ]) ]
		separatedBy: [ out nextPutAll: ', ' ].
	out nextPutAll: ' ]'
]

{ #category : #'operations - browsing' }
ToolSession >> valueKeysOf: aClass on: out [
	"The #kind, #domain, #fields, #equalityKey and #constraints lines of a value class header."
	| descriptor constrained |
	descriptor := aClass valueDescriptor.
	descriptor isNil ifTrue: [ ^ out nextPut: $,; lf; tab; nextPutAll: '#kind : #abstract' ].
	out nextPut: $,; lf; tab; nextPutAll: '#kind : #value'.
	descriptor domain isSymbol ifTrue: [ out nextPut: $,; lf; tab; nextPutAll: '#domain : #'; nextPutAll: descriptor domain asString ].
	self listKey: '#fields' values: descriptor fieldNames quoted: false on: out.
	self listKey: '#equalityKey' values: descriptor equalityKeyNames quoted: false on: out.
	constrained := OrderedCollection new.
	descriptor fieldNames with: descriptor constraints do: [ :field :constraint |
		constraint isNil ifFalse: [ constrained add: field -> constraint ] ].
	constrained isEmpty ifTrue: [ ^ self ].
	out nextPut: $,; lf; tab; nextPutAll: '#constraints : { '.
	constrained
		do: [ :each | out nextPutAll: '#'; nextPutAll: each key asString; nextPutAll: ' : #'; nextPutAll: each value asString ]
		separatedBy: [ out nextPutAll: ', ' ].
	out nextPutAll: ' }'
]

{ #category : #'operations - browsing' }
ToolSession >> schemaKeysOf: aSchema on: out [
	"The #escapeSchema line of an exception class header."
	out nextPut: $,; lf; tab; nextPutAll: '#escapeSchema : { #tag : #'; nextPutAll: aSchema tagName asString.
	aSchema delivery ifNotNil: [ :delivery | out nextPutAll: ', #delivery : #'; nextPutAll: delivery asString ].
	aSchema fields isEmpty ifFalse: [
		out nextPutAll: ', #fields : { '.
		aSchema fields
			do: [ :pair | out nextPutAll: '#'; nextPutAll: (pair at: 1) asString; nextPutAll: ' : #'; nextPutAll: (pair at: 2) asString ]
			separatedBy: [ out nextPutAll: ', ' ].
		out nextPutAll: ' }' ].
	aSchema omissions isEmpty ifFalse: [
		out nextPutAll: ', #omitting : { '.
		aSchema omissions
			do: [ :pair | out nextPutAll: '#'; nextPutAll: (pair at: 1) asString; nextPutAll: ' : '; nextPutAll: (pair at: 2) printString ]
			separatedBy: [ out nextPutAll: ', ' ].
		out nextPutAll: ' }' ].
	aSchema causalLimit ifNotNil: [ :limit | out nextPutAll: ', #causalLimit : '; print: limit ].
	out nextPutAll: ' }'
]

{ #category : #'operations - browsing' }
ToolSession >> behaviorFor: args id: id [
	"The class or metaclass named by the class and side arguments, or nil after the matching error reply."
	| name side class |
	name := self stringArgument: 'class' of: args.
	side := args at: 'side' ifAbsent: [ 'instance' ].
	name isNil ifTrue: [
		self replyError: id tag: 'badRequest' text: 'code.protocols and code.source need a class string'.
		^ nil ].
	(side = 'instance' or: [ side = 'class' ]) ifFalse: [
		self replyError: id tag: 'badRequest' text: 'side must be instance or class'.
		^ nil ].
	class := self classNamed: name.
	class isNil ifTrue: [
		self replyError: id tag: 'notFound' text: 'no class named ', name.
		^ nil ].
	^ side = 'class' ifTrue: [ class class ] ifFalse: [ class ]
]

{ #category : #'operations - browsing' }
ToolSession >> protocols: args id: id [
	"code.protocols: the protocols of one side of a class with their selectors, both sorted."
	| behavior |
	behavior := self behaviorFor: args id: id.
	behavior isNil ifTrue: [ ^ self ].
	self reply: id result: (behavior protocols collect: [ :name |
		Dictionary new at: 'name' put: name; at: 'selectors' put: (behavior selectorsInProtocol: name); yourself ])
]

{ #category : #'operations - browsing' }
ToolSession >> source: args id: id [
	"code.source: the source, category, primitive name and pragmas of one method."
	| behavior selector method |
	behavior := self behaviorFor: args id: id.
	behavior isNil ifTrue: [ ^ self ].
	selector := self stringArgument: 'selector' of: args.
	selector isNil ifTrue: [ ^ self replyError: id tag: 'badRequest' text: 'code.source needs a selector string' ].
	method := behavior compiledMethodAt: selector asSymbol ifAbsent: [ nil ].
	method isNil ifTrue: [ ^ self replyError: id tag: 'notFound' text: behavior name asString, ' does not define ', selector ].
	self reply: id result: (Dictionary new
		at: 'source' put: method sourceCode;
		at: 'category' put: (method category ifNil: [ nil ] ifNotNil: [ :category | category asString ]);
		at: 'primitive' put: (method primitiveName ifNil: [ nil ] ifNotNil: [ :name | name asString ]);
		at: 'pragmas' put: (method pragmas collect: [ :each | self describePragma: each ]);
		yourself)
]

{ #category : #'operations - browsing' }
ToolSession >> describePragma: anAssociation [
	"A pragma as { selector, arguments } with the arguments as printStrings."
	^ Dictionary new
		at: 'selector' put: anAssociation key asString;
		at: 'arguments' put: (anAssociation value collect: [ :each | each printString ]);
		yourself
]

{ #category : #replying }
ToolSession >> reply: id result: anObject [
	self send: (Dictionary new at: 'id' put: id; at: 'result' put: anObject; yourself)
]

{ #category : #replying }
ToolSession >> replyError: id tag: aTag text: aText [
	| error |
	error := Dictionary new at: 'tag' put: aTag; at: 'text' put: aText; yourself.
	self send: (Dictionary new at: 'id' put: id; at: 'error' put: error; yourself)
]

{ #category : #replying }
ToolSession >> pushEvent: aName data: anObject [
	self send: (Dictionary new at: 'event' put: aName; at: 'data' put: anObject; yourself)
]

{ #category : #replying }
ToolSession >> send: aDictionary [
	connection sendText: (Json render: aDictionary)
]

{ #category : #transcript }
ToolSession >> subscribeTranscript [
	"Switch transcript.output events on (ADR-017 J): create this session's queue once and subscribe its reference with the Transcript service, which offers it every later piece of output."
	subscribed ifTrue: [ ^ self ].
	queue isNil ifTrue: [ queue := SharedQueue new: self class transcriptQueueCapacity ].
	subscribed := true.
	Transcript subscribe: queue reference
]

{ #category : #transcript }
ToolSession >> unsubscribeTranscript [
	"Switch transcript.output events off: withdraw the subscription (a one-way message, so this is safe while the session ends); what is still queued is dropped at the next pump."
	subscribed ifFalse: [ ^ self ].
	subscribed := false.
	queue isNil ifFalse: [ Transcript unsubscribe: queue reference ]
]

{ #category : #transcript }
ToolSession >> transcriptOutput: aString [
	"Push one piece of Transcript output; answers whether it went out. When the connection is gone, the subscription is withdrawn."
	[ self pushEvent: 'transcript.output' data: (Dictionary new at: 'text' put: aString; yourself) ]
		on: NetError
		do: [:ex | self unsubscribeTranscript. ^ false ].
	^ true
]

{ #category : #'operations - lifecycle' }
ToolSession >> selfDescription [
	"lifecycle.self: the lifecycle facts this session's own process holds authority for (section 8.11.7; ADR-011 H.10) — its name (connection <handle>, set by the connection task) and its base priority. Nothing about another process is answered here."
	| process |
	process := Processor activeProcess.
	^ Dictionary new
		at: 'name' put: process name;
		at: 'priority' put: process priority;
		yourself
]

{ #category : #'operations - diagnostics' }
ToolSession >> processesDiagnostics [
	"diag.processes: the section 31 diagnostics RuntimeDiagnostics answers — one row per process the scheduler knows and the admission ledger's counts. Implementation observations, not lifecycle state: the page labels them diagnostics (ADR-008)."
	^ Dictionary new
		at: 'processes' put: (RuntimeDiagnostics processes collect: [ :row | self describeProcessRow: row ]);
		at: 'ledger' put: self ledgerDiagnostics;
		yourself
]

{ #category : #'operations - diagnostics' }
ToolSession >> describeProcessRow: anArray [
	"One record of RuntimeDiagnostics processes ({ pid. name. band. state. waitKind. steps. pool }) as { pid, name, band, pool, state, waitKind, steps }: the name a String or null, pool default or secondary (the pool the process is eligible for, section 6.6), state runnable, running, waiting or terminal, waitKind the logical kind of the wait or null."
	^ Dictionary new
		at: 'pid' put: (anArray at: 1);
		at: 'name' put: (anArray at: 2);
		at: 'band' put: (anArray at: 3);
		at: 'pool' put: (anArray at: 7) asString;
		at: 'state' put: (anArray at: 4) asString;
		at: 'waitKind' put: ((anArray at: 5) isNil ifTrue: [ nil ] ifFalse: [ (anArray at: 5) asString ]);
		at: 'steps' put: (anArray at: 6);
		yourself
]

{ #category : #'operations - diagnostics' }
ToolSession >> limitArgument: args [
	"The limit argument of diag.actors and diag.waitChains: a positive Integer up to diagnosticsLimitMaximum, diagnosticsLimit when absent, nil when invalid."
	| limit |
	limit := args at: 'limit' ifAbsent: [ ^ self class diagnosticsLimit ].
	(limit isInteger and: [ limit between: 1 and: self class diagnosticsLimitMaximum ]) ifFalse: [ ^ nil ].
	^ limit
]

{ #category : #'operations - diagnostics' }
ToolSession >> actors: args id: id [
	"diag.actors: the bounded answer of actorsDiagnosticsLimitedTo:."
	| limit |
	limit := self limitArgument: args.
	limit isNil ifTrue: [ ^ self replyError: id tag: 'badRequest' text: 'limit must be an Integer from 1 to ', self class diagnosticsLimitMaximum printString ].
	self reply: id result: (self actorsDiagnosticsLimitedTo: limit)
]

{ #category : #'operations - diagnostics' }
ToolSession >> actorsDiagnostics [
	"diag.actors with the default limit."
	^ self actorsDiagnosticsLimitedTo: self class diagnosticsLimit
]

{ #category : #'operations - diagnostics' }
ToolSession >> actorsDiagnosticsLimitedTo: limit [
	"diag.actors: { total, terminated, reclaimed, capacity, actors } over RuntimeDiagnostics actors and actorCounts (section 31.1; ADR-017 F.1, M4 slice 0) — counts and pids, never actor contents. The answer is bounded: at most limit records, the actors that are not terminated first, then terminated ones whose records are not reclaimed yet, each group in spawn order; total and terminated count them all, reclaimed counts the records reclaimed in this session (no longer listed) and capacity the actors that may exist at once."
	| rows counts live ended shown |
	rows := RuntimeDiagnostics actors.
	counts := RuntimeDiagnostics actorCounts.
	live := rows reject: [ :row | (row at: 2) == #terminated ].
	ended := rows select: [ :row | (row at: 2) == #terminated ].
	shown := OrderedCollection new.
	live do: [ :row | shown size < limit ifTrue: [ shown add: (self describeActorRow: row) ] ].
	ended do: [ :row | shown size < limit ifTrue: [ shown add: (self describeActorRow: row) ] ].
	^ Dictionary new
		at: 'total' put: rows size;
		at: 'terminated' put: ended size;
		at: 'reclaimed' put: (counts at: 2);
		at: 'capacity' put: (counts at: 3);
		at: 'actors' put: shown asArray;
		yourself
]

{ #category : #'operations - diagnostics' }
ToolSession >> describeActorRow: anArray [
	"One record of RuntimeDiagnostics actors ({ name. state. activeTurn. queued. capacity. pendingSenders. turns. failures. referenceHash }) as { name, state, activeTurn, queued, capacity, pendingSenders, turns, failures, referenceHash }: the name a String or null, state accepting, closing or terminated, activeTurn the active turn's pid or null, capacity null for an unbounded mailbox, referenceHash the identity hash of the actor's reference (no table index is exposed)."
	^ Dictionary new
		at: 'name' put: (anArray at: 1);
		at: 'state' put: (anArray at: 2) asString;
		at: 'activeTurn' put: (anArray at: 3);
		at: 'queued' put: (anArray at: 4);
		at: 'capacity' put: (anArray at: 5);
		at: 'pendingSenders' put: (anArray at: 6);
		at: 'turns' put: (anArray at: 7);
		at: 'failures' put: (anArray at: 8);
		at: 'referenceHash' put: (anArray at: 9);
		yourself
]

{ #category : #'operations - diagnostics' }
ToolSession >> waitChains: args id: id [
	"diag.waitChains: the bounded answer of waitChainsDiagnosticsLimitedTo:."
	| limit |
	limit := self limitArgument: args.
	limit isNil ifTrue: [ ^ self replyError: id tag: 'badRequest' text: 'limit must be an Integer from 1 to ', self class diagnosticsLimitMaximum printString ].
	self reply: id result: (self waitChainsDiagnosticsLimitedTo: limit)
]

{ #category : #'operations - diagnostics' }
ToolSession >> waitChainsDiagnostics [
	"diag.waitChains with the default limit."
	^ self waitChainsDiagnosticsLimitedTo: self class diagnosticsLimit
]

{ #category : #'operations - diagnostics' }
ToolSession >> waitChainsDiagnosticsLimitedTo: limit [
	"diag.waitChains: { total, cycles, chains } over the known wait chains of RuntimeDiagnostics waitChains (section 31.1; ADR-017 F.2), each chain { cycle, edges }; at most limit chains, the cycles first — the page highlights them —, total and cycles counting them all."
	| chains cycles others shown |
	chains := RuntimeDiagnostics waitChains.
	cycles := chains select: [ :chain | (chain at: 2) == true ].
	others := chains reject: [ :chain | (chain at: 2) == true ].
	shown := OrderedCollection new.
	cycles do: [ :chain | shown size < limit ifTrue: [ shown add: (self describeChain: chain) ] ].
	others do: [ :chain | shown size < limit ifTrue: [ shown add: (self describeChain: chain) ] ].
	^ Dictionary new
		at: 'total' put: chains size;
		at: 'cycles' put: cycles size;
		at: 'chains' put: shown asArray;
		yourself
]

{ #category : #'operations - diagnostics' }
ToolSession >> describeChain: anArray [
	"One chain { edges. cycle } as { cycle, edges }."
	^ Dictionary new
		at: 'cycle' put: (anArray at: 2);
		at: 'edges' put: ((anArray at: 1) collect: [ :edge | self describeWaitEdge: edge ]);
		yourself
]

{ #category : #'operations - diagnostics' }
ToolSession >> describeWaitEdge: anArray [
	"One edge { pid. actor. waitKind. request. target. targetPid. known } as { pid, actor, waitKind, request, target, targetPid, known }: the waiting process, the actor whose turn it runs (or null), the logical kind of its wait, for a request to an actor whether it is queued or active (pending: a sender waiting for mailbox capacity), the actor waited on, the process the wait depends on, and whether the edge is known (section 31.1: unknown edges — services, sleeps, checkpoints — end their chain)."
	^ Dictionary new
		at: 'pid' put: (anArray at: 1);
		at: 'actor' put: (anArray at: 2);
		at: 'waitKind' put: ((anArray at: 3) isNil ifTrue: [ nil ] ifFalse: [ (anArray at: 3) asString ]);
		at: 'request' put: ((anArray at: 4) isNil ifTrue: [ nil ] ifFalse: [ (anArray at: 4) asString ]);
		at: 'target' put: (anArray at: 5);
		at: 'targetPid' put: (anArray at: 6);
		at: 'known' put: (anArray at: 7);
		yourself
]

{ #category : #'operations - server' }
ToolSession >> stopServer: id [
	"server.stop (ADR-008, ADR-017 J): answer true, then ask the listener actor to stop. The reply goes out first, because the stop cancels every connection task, this one included; the connection then closes, and manytalk serve exits once the listener actor has terminated. Authenticated like every operation: the WebSocket was opened with the session token."
	listener isNil ifTrue: [ ^ self replyError: id tag: 'unavailable' text: 'this session is not served by a listener actor' ].
	self reply: id result: true.
	[ listener send: #stop ] on: ActorUnavailable do: [ :e | e return: nil ]
]

{ #category : #'operations - diagnostics' }
ToolSession >> ledgerDiagnostics [
	"The ten counts of RuntimeDiagnostics ledgerCounts under their names."
	| counts result |
	counts := RuntimeDiagnostics ledgerCounts.
	result := Dictionary new.
	#('children' 'childrenCapacity' 'endpoints' 'endpointsCapacity' 'pendingEndpoints' 'readyEndpoints' 'abandonedEndpoints' 'discardedUnits' 'regions' 'sharedStorages')
		doWithIndex: [ :name :index | result at: name put: (counts at: index) ].
	^ result
]
