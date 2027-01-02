"A work that the MCP endpoint waits for and serves beside (McpEndpoint >> await:ending:steps:mayEnd:; ADR-035's amendment (a tool call that takes long)): the call it is done for, or nil, when it began, and whether it still moves.

It moves as long as anything of the image but the endpoint runs or could run: the work's own process, a service's turn that it waits for, a primitive that takes long, the host's work on files, which a process does. So neither a long computation nor one long operation stands still, and a collection stops my looks as well. Who waits for what will never come stands still. The time is what passes between two looks, and never more than two intervals of it, so that a process that was stopped, or whose machine slept, has lost nothing (crates/manytalk/src/test/watch.rs counts so too).

The work tells its steps in a storage that both have (newSteps): what is done, of how many, and their name."
Class {
	#name : #McpWork,
	#superclass : #IdentityObject,
	#instVars : [ 'call', 'steps', 'began', 'looked', 'still', 'spent', 'stands', 'pings', 'told', 'ignored' ],
	#classVars : [ 'var Delay', 'var GoesOn' ],
	#category : 'Mcp-Server'
}

{ #category : #'class initialization' }
McpWork class >> initialize [
	Delay := nil.
	GoesOn := true
]

{ #category : #'instance creation' }
McpWork class >> call: aCallOrNil steps: aStorageOrNil [
	^ self basicNew setCall: aCallOrNil steps: aStorageOrNil
]

{ #category : #'instance creation' }
McpWork class >> newSteps [
	"Where a work tells its steps: { how many are done. of how many. what they are }."
	^ SharedStorage size: 3 initial: nil
]

{ #category : #constants }
McpWork class >> lookMillis [
	"How often the endpoint looks whether the work moves."
	^ 5000
]

{ #category : #working }
McpWork class >> answer: aRequest sourcesWriter: aWriterOrNil listener: aListenerOrNil origin: aHandleOrNil expecting: anExpectationOrNil writing: aWriterNameOrNil steps: aStorage [
	"The body of a work that my endpoint's own session would do: the last text a session like it answers to aRequest, of the tool protocol, or nil."
	| capture session texts |
	Processor activeProcess name: 'mcp endpoint''s work'.
	self delay.
	capture := McpReplyCapture new.
	session := ToolSession on: capture.
	session sourcesWriter: aWriterOrNil; listener: aListenerOrNil; origin: aHandleOrNil; steps: aStorage.
	session writing: aWriterNameOrNil during: [ session expecting: anExpectationOrNil during: [ session handleText: aRequest ] ].
	texts := capture take.
	^ texts isEmpty ifTrue: [ nil ] ifFalse: [ texts last ]
]

{ #category : #testing }
McpWork class >> delay: aSymbolOrNil millis: anInteger [
	"For the tests: the next work first computes for anInteger milliseconds (#computes), waits for what never comes (#stands), or until goOn (#waits); none for nil."
	GoesOn := true.
	Delay := aSymbolOrNil isNil ifTrue: [ nil ] ifFalse: [ { aSymbolOrNil. anInteger } asReadOnlyCopy ]
]

{ #category : #testing }
McpWork class >> goOn [
	"End the wait of a work that delay:millis: lets wait."
	GoesOn := true
]

{ #category : #testing }
McpWork class >> isWaiting [
	^ GoesOn not
]

{ #category : #testing }
McpWork class >> delay [
	"Do what delay:millis: says."
	| delay until |
	delay := Delay.
	delay isNil ifTrue: [ ^ self ].
	Delay := nil.
	(delay at: 1) == #stands ifTrue: [ (SharedQueue new: 1) next ].
	(delay at: 1) == #waits ifTrue: [
		GoesOn := false.
		[ GoesOn ] whileFalse: [ SystemClock sleepMillis: 1 ].
		^ self ].
	until := SystemClock monotonicMillis + (delay at: 2).
	[ SystemClock monotonicMillis < until ] whileTrue
]

{ #category : #initialization }
McpWork >> setCall: aCallOrNil steps: aStorageOrNil [
	call := aCallOrNil.
	steps := aStorageOrNil.
	began := SystemClock monotonicMillis.
	looked := began.
	told := began.
	still := 0.
	spent := 0.
	stands := false.
	pings := OrderedCollection new.
	ignored := #()
]

{ #category : #accessing }
McpWork >> call [
	^ call
]

{ #category : #testing }
McpWork >> writes [
	"Whether the call writes code. What is done for none, such as a unit's snapshot, counts as written."
	^ call isNil or: [ call writes ]
]

{ #category : #testing }
McpWork >> isCancelled [
	^ call notNil and: [ call cancelling == #client ]
]

{ #category : #progress }
McpWork >> seconds [
	"How long the call goes on, which may have had other works before me."
	^ (call isNil ifTrue: [ SystemClock monotonicMillis - began ] ifFalse: [ call elapsedMillis ]) // 1000
]

{ #category : #progress }
McpWork >> done [
	"How many steps are done, or nil where the work tells none."
	^ steps isNil ifTrue: [ nil ] ifFalse: [ steps at: 1 ]
]

{ #category : #progress }
McpWork >> total [
	^ steps isNil ifTrue: [ nil ] ifFalse: [ steps at: 2 ]
]

{ #category : #progress }
McpWork >> what [
	^ steps at: 3
]

{ #category : #progress }
McpWork >> isProgressDue: someMillis [
	"Whether someMillis have passed since the last time; if so, this is one."
	| now |
	now := SystemClock monotonicMillis.
	now - told < someMillis ifTrue: [ ^ false ].
	told := now.
	^ true
]

{ #category : #looking }
McpWork >> stands [
	"Whether the work is no work any more, as last looked at."
	^ stands
]

{ #category : #looking }
McpWork >> lookWithin: someMillis inAll: allMillis [
	"Look, if lookMillis have passed, whether anything moves, and note whether the work stands: nothing has moved for someMillis, or it goes on for allMillis."
	| now every passed |
	every := self class lookMillis min: (someMillis // 4 max: 1).
	now := SystemClock monotonicMillis.
	now - looked < every ifTrue: [ ^ self ].
	passed := now - looked min: every * 2.
	looked := now.
	spent := spent + passed.
	still := self anythingMoves ifTrue: [ 0 ] ifFalse: [ still + passed ].
	stands := still >= someMillis or: [ spent >= allMillis ]
]

{ #category : #looking }
McpWork >> ignore: somePids [
	"The processes that are no sign of my moving."
	ignored := somePids
]

{ #category : #looking }
McpWork >> anythingMoves [
	"Whether a process besides the active one and those ignored runs or could run. The workers are asked first: a look at the processes stops every worker, which one in a long operation does not do before that ends."
	| workers rows |
	workers := RuntimeDiagnostics workers.
	((workers at: 1) == #parallel and: [ (workers at: 3) > (1 + ignored size) ]) ifTrue: [ ^ true ].
	"The first row is the active process's."
	rows := RuntimeDiagnostics processes.
	2 to: rows size do: [ :index | | row state |
		row := rows at: index.
		state := row at: 4.
		((state == #runnable or: [ state == #running ]) and: [ (ignored includes: (row at: 1)) not ]) ifTrue: [ ^ true ] ].
	^ false
]

{ #category : #pings }
McpWork >> holdPing: anArray [
	pings addLast: anArray
]

{ #category : #pings }
McpWork >> heldPings [
	"The pings held, taken."
	| held |
	held := pings.
	pings := OrderedCollection new.
	^ held
]
