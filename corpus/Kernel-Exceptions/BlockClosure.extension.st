Extension { #name : #BlockClosure }

{ #category : #'*Kernel-Exceptions' }
BlockClosure >> on: exceptionSelector do: handlerBlock [
	"Evaluate the receiver; while it runs, this activation is a handler frame for exceptions
	that exceptionSelector handles: (an exception class or an ExceptionSet). Exception>>signal
	finds handler frames by the marker primitive, reads exceptionSelector and handlerBlock from
	this activation's argument slots, and runs handlerBlock (with 0 or 1 argument) above the
	signal context; a handler that completes normally makes its value the value of this
	expression. The marker primitive never succeeds; it only marks."
	<primitive: #handlerMarker>
	^ self value
]

{ #category : #'*Kernel-Exceptions' }
BlockClosure >> ensure: aBlock [
	"Evaluate the receiver, then aBlock; aBlock also runs when the activation is unwound
	before completing (non-local return, exception return or retry, cancellation, process
	termination): the unwinder evaluates the first argument of a marked ensure: frame once and
	marks it done, so it never runs twice (§8.3). A cancellation requested once the receiver
	completed waits until I have answered: aBlock runs whole. The marker primitive never succeeds."
	<primitive: #unwindMarker>
	| result |
	result := self value.
	aBlock value.
	^ result
]

{ #category : #'*Kernel-Exceptions' }
BlockClosure >> ifCurtailed: aBlock [
	"Evaluate the receiver; aBlock runs only if the activation is unwound before the receiver
	completes. The marker primitive never succeeds."
	<primitive: #unwindMarker>
	^ self value
]

{ #category : #'*Kernel-Exceptions' }
BlockClosure >> withRestart: aName do: restartBlock [
	"Evaluate the receiver and offer the handlers of its exceptions a recovery (§5.5): while it runs,
	such a handler may send invokeRestart: aName with: anObject. That unwinds to here and
	evaluates restartBlock, which takes as many arguments as the handler gives, and its value is the
	value of this expression. aName is a Symbol; restartBlock runs as ordinary code, the restart
	gone."
	^ self establishRestart: aName report: nil do: restartBlock
]

{ #category : #'*Kernel-Exceptions' }
BlockClosure >> withRestart: aName report: aText do: restartBlock [
	"As withRestart:do:, with a text for people that says what the recovery does
	(RestartDescription >> reportText)."
	(aText isString and: [ aText isCompleted ])
		ifFalse: [ ^ InvalidArgument signal: 'the report of a restart is a String' ].
	^ self establishRestart: aName report: aText do: restartBlock
]

{ #category : #'*Kernel-Exceptions' }
BlockClosure >> establishRestart: aName report: aText do: restartBlock [
	"Refuse what establishes nothing, before the receiver runs (§5.5.2)."
	aName isSymbol
		ifFalse: [ ^ InvalidArgument signal: 'the name of a restart is a Symbol, not ' , aName printString ].
	restartBlock isBlock
		ifFalse: [ ^ InvalidArgument signal: 'a restart has a block, not ' , restartBlock printString ].
	^ self privateWithRestart: aName report: aText offering: nil do: restartBlock
]

{ #category : #'*Kernel-Exceptions' }
BlockClosure >> privateWithRestart: aName report: aText offering: aDeclaration do: restartBlock [
	"My activation is the restart: the runtime finds it by the marker primitive, which never succeeds,
	and reads the arguments from its slots. aDeclaration is nil: the restart is local, only a
	handler of its own process can choose it."
	<primitive: #restartMarker>
	^ self value
]

{ #category : #'*Kernel-Exceptions' }
BlockClosure >> on: exceptionSelector do: handlerBlock on: secondSelector do: secondHandler [
	^ [ self on: exceptionSelector do: handlerBlock ] on: secondSelector do: secondHandler
]
