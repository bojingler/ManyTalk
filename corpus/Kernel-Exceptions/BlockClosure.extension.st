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
BlockClosure >> on: exceptionSelector do: handlerBlock on: secondSelector do: secondHandler [
	^ [ self on: exceptionSelector do: handlerBlock ] on: secondSelector do: secondHandler
]
