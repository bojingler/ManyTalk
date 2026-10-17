"One browser tab's session over an authenticated WebSocketConnection (ADR-008). run reads requests of the form { id, op, args }, dispatches op and answers { id, result } or { id, error: { tag, text } }; server push takes the form { event, data }. Operations: eval.evaluate with args source evaluates Smalltalk source and answers { printString, className }; transcript.subscribe and transcript.unsubscribe switch transcript.output events ({ text }) on and off for this session; session.ping answers pong. Unknown operations get the error tag unknownOperation, unreadable requests badRequest, failed evaluations evaluationFailed with the exception description. Everything here is logical reflection (section 28.1); no diagnostic view is exposed."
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

{ #category : #running }
ToolSession >> run [
	"Serve requests until the connection closes; whatever happens, stop listening to the Transcript."
	[ [ self step ] whileTrue ] ensure: [ self unsubscribeTranscript ]
]

{ #category : #running }
ToolSession >> step [
	"Handle one message; false once the connection is done. Binary messages are ignored."
	| message |
	message := connection receiveMessage.
	message isNil ifTrue: [ ^ false ].
	message isText ifTrue: [ self handleText: message text ].
	^ true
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
	transcriptListener isNil ifFalse: [ ^ self ].
	transcriptListener := [:text | self transcriptOutput: text].
	Transcript addListener: transcriptListener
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
