"One browser tab's session over an authenticated WebSocketConnection (ADR-008). Requests have the form { id, op, args }; each is dispatched on op and answered with { id, result } or { id, error: { tag, text } }; server push takes the form { event, data }. HttpServer drives the session one message at a time with step whenever the connection has input (the M1 single-process server); run is the loop a Task per connection runs from M2; close ends the session from the server side.

Operations. eval.evaluate with args source evaluates Smalltalk source and answers { printString, className }; transcript.subscribe and transcript.unsubscribe switch transcript.output events ({ text }) on and off for this session; session.ping answers pong. The read-only browsing operations of the system browser (namespace code.*, logical reflection through Behavior, ClassDescription, CompiledMethod and the descriptors; nothing is compiled or installed): code.packages answers [{ name, classes }] sorted by name, classes declared at run time counted under (unpackaged); code.classes { package } answers [{ name, superclass, kind, category }] sorted by name, kind being identity, value (a concrete value class) or abstract (a value class without a descriptor); code.class { name } answers { name, superclass, package, category, comment, kind, instanceVariableNames, classVariableNames, classInstanceVariableNames, definition } plus fields, equalityKey, constraints and domain for a value class with a descriptor and escapeSchema ({ tag, delivery, version, fields, omissions, causalLimit }) for an exception class with one, definition being a Tonel-style class header rendered for display (without #type, which the corpus cannot read); code.protocols { class, side } with side instance or class answers [{ name, selectors }] sorted, selectors sorted, the protocol being the method category or as yet unclassified; code.source { class, side, selector } answers { source, category, primitive, pragmas } with source nil in an image built without sources and pragmas as [{ selector, arguments }] (printStrings).

Errors. Unknown operations get the error tag unknownOperation, unreadable requests and missing or mistyped arguments badRequest, failed evaluations evaluationFailed with the exception description, an unknown package, class or selector notFound. Everything here is logical reflection (section 28.1); no diagnostic view is exposed."
Class {
	#name : #ToolSession,
	#superclass : #Object,
	#instVars : [ 'connection', 'transcriptListener' ],
	#category : 'Web-Tools'
}

{ #category : #'instance creation' }
ToolSession class >> on: aWebSocketConnection [
	^ self basicNew setConnection: aWebSocketConnection
]

{ #category : #initialization }
ToolSession >> setConnection: aWebSocketConnection [
	connection := aWebSocketConnection
]

{ #category : #accessing }
ToolSession >> connection [
	^ connection
]

{ #category : #running }
ToolSession >> run [
	"Serve requests until the connection closes; whatever happens, stop listening to the Transcript."
	[ [ self step ] whileTrue ] ensure: [ self finish ]
]

{ #category : #running }
ToolSession >> step [
	"Handle one message; false once the connection is done, after which the session no longer listens to the Transcript. Binary messages are ignored."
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
	"The connection is done: stop listening to the Transcript."
	self unsubscribeTranscript
]

{ #category : #running }
ToolSession >> close [
	"End the session from the server side: stop listening and close the connection."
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
	"Interim (ADR-011 E.3, H.5): the Transcript registry is shared storage and rejects an
	ordinary block with BoundaryViolation, so no output is pushed until the server's
	transcriptTake fan-out over per-session SharedQueues replaces this listener (WS-E)."
	transcriptListener isNil ifFalse: [ ^ self ].
	transcriptListener := [:text | self transcriptOutput: text].
	[ Transcript addListener: transcriptListener ]
		on: BoundaryViolation
		do: [:ex | transcriptListener := nil. ex return: nil ]
]

{ #category : #transcript }
ToolSession >> unsubscribeTranscript [
	transcriptListener isNil ifTrue: [ ^ self ].
	Transcript removeListener: transcriptListener.
	transcriptListener := nil
]

{ #category : #transcript }
ToolSession >> transcriptOutput: aString [
	"Push one piece of Transcript output; when the connection is gone, stop listening."
	[ self pushEvent: 'transcript.output' data: (Dictionary new at: 'text' put: aString; yourself) ]
		on: NetError
		do: [:ex | self unsubscribeTranscript ]
]
