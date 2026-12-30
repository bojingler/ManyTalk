Extension { #name : #BlockClosure }

{ #category : #'*Kernel-Exceptions' }
BlockClosure >> on: exceptionSelector do: handlerBlock [
	"Evaluate the receiver; while it runs, this activation is a handler frame for exceptions
	that exceptionSelector handles: (an exception class or an ExceptionSet). Exception>>signal
	finds handler frames by the marker primitive, reads exceptionSelector and handlerBlock from
	this activation's argument slots, and runs handlerBlock (with 0 or 1 argument) above the
	signal context; a handler that completes normally makes its value the value of this
	expression. exceptionSelector is asked at a signal and not before: where it does not
	understand handles:, as nil in the place of a class, or its method signals, that goes to
	the handlers around this expression (§5.5.5). The marker primitive never succeeds; it only
	marks."
	<primitive: #handlerMarker>
	^ self value
]

{ #category : #'*Kernel-Exceptions' }
BlockClosure >> ensure: aBlock [
	"Evaluate the receiver, then aBlock; aBlock also runs when the activation is unwound
	before completing (non-local return, exception return or retry, cancellation, process
	termination): the unwinder evaluates the first argument of a marked ensure: frame once and
	marks it done, so it never runs twice (§8.3). A cancellation requested once the receiver
	completed waits until I have answered: aBlock runs whole. aBlock handles nothing: while the process
	ends by an error that nobody has handled, or by a cancellation, a ^ in aBlock ends aBlock and does not
	save the process, and no handler from before is asked for an error of aBlock (§5.4). The marker
	primitive never succeeds."
	<primitive: #unwindMarker>
	| result |
	result := self value.
	aBlock value.
	^ result
]

{ #category : #'*Kernel-Exceptions' }
BlockClosure >> ifCurtailed: aBlock [
	"Evaluate the receiver; aBlock runs only if the activation is unwound before the receiver
	completes. It is a cleanup block as that of ensure: is: to go on after an error, handle it with
	on:do:. The marker primitive never succeeds."
	<primitive: #unwindMarker>
	^ self value
]

{ #category : #'*Kernel-Exceptions' }
BlockClosure >> withRestart: aName do: restartBlock [
	"Evaluate the receiver and offer the handlers of its exceptions a recovery (§5.5): while it runs,
	such a handler may send invokeRestart: aName with: anObject. That unwinds to here and
	evaluates restartBlock, which takes as many arguments as the handler gives, and its value is the
	value of this expression. aName is a Symbol; restartBlock runs as ordinary code, the restart
	gone. The restart is local: nothing outside the process sees it (withRestart:offering:do:)."
	self checkRestart: aName do: restartBlock.
	^ self privateWithRestart: aName report: nil offering: nil do: restartBlock
]

{ #category : #'*Kernel-Exceptions' }
BlockClosure >> withRestart: aName report: aText do: restartBlock [
	"As withRestart:do:, with a text for people that says what the recovery does
	(RestartDescription >> reportText)."
	self checkRestart: aName do: restartBlock; checkReport: aText.
	^ self privateWithRestart: aName report: aText offering: nil do: restartBlock
]

{ #category : #'*Kernel-Exceptions' }
BlockClosure >> withRestart: aName offering: aDeclaration do: restartBlock [
	"As withRestart:do:, for a restart that may be offered outside the process or the transaction as
	well (§19.12.2). aDeclaration says what its block takes: an Array of Associations, one for each
	argument, from a name to a kind, as { #replacement -> #completedValue }; #() where it takes
	none. The kinds are
		#scalar, #immutableText, #immutableBytes, #completedValue	as in an escape schema
		#admissibleReference	an object with identity that may cross, such as an actor reference
		{ #optional. aKind }	nil, or what aKind says
		{ #boundedSequence. aKind. 10 }	an array literal or read-only Array of at most 10 of aKind
	and #optional and #boundedSequence alone, for any completed value. Any other declaration signals
	InvalidArgument, and the receiver does not run. I copy it, so that a later store into the Array
	changes nothing (RestartDescription >> parameters).
	The declaration is for answers from outside. A handler in the process may choose the restart with
	any arguments, as it may a local one."
	self checkRestart: aName do: restartBlock.
	^ self
		privateWithRestart: aName
		report: nil
		offering: (restartBlock checkedDeclaration: aDeclaration)
		do: restartBlock
]

{ #category : #'*Kernel-Exceptions' }
BlockClosure >> withRestart: aName offering: aDeclaration report: aText do: restartBlock [
	"As withRestart:offering:do:, with a text for people as in withRestart:report:do:."
	self checkRestart: aName do: restartBlock; checkReport: aText.
	^ self
		privateWithRestart: aName
		report: aText
		offering: (restartBlock checkedDeclaration: aDeclaration)
		do: restartBlock
]

{ #category : #'*Kernel-Exceptions' }
BlockClosure >> checkRestart: aName do: restartBlock [
	"Refuse what establishes nothing, before the receiver runs (§5.5.2)."
	aName isSymbol
		ifFalse: [ InvalidArgument signal: 'the name of a restart is a Symbol, not ' , aName printString ].
	restartBlock isBlock
		ifFalse: [ InvalidArgument signal: 'a restart has a block, not ' , restartBlock printString ]
]

{ #category : #'*Kernel-Exceptions' }
BlockClosure >> checkReport: aText [
	(aText isString and: [ aText isCompleted ])
		ifFalse: [ InvalidArgument signal: 'the report of a restart is a String' ]
]

{ #category : #'*Kernel-Exceptions' }
BlockClosure >> checkedDeclaration: anObject [
	"I am the block of a restart: answer the copy of anObject, the declaration of my arguments, that
	the restart holds, an array literal of pairs such as #(#(replacement completedValue)). The
	primitive fails, and nothing is established, when anObject is no such declaration."
	<primitive: #restartDeclaration>
	(anObject isArray and: [ anObject size ~= self numArgs ]) ifTrue: [
		^ InvalidArgument signal: 'arguments of the restart''s block: ' , self numArgs printString
			, ', declared: ' , anObject size printString ].
	^ InvalidArgument signal:
		'a restart declares each argument of its block by an Association from a name, a Symbol of its own, to a supported kind (§19.12.2)'
]

{ #category : #'*Kernel-Exceptions' }
BlockClosure >> privateWithRestart: aName report: aText offering: aDeclaration do: restartBlock [
	"My activation is the restart: the runtime finds it by the marker primitive, which never succeeds,
	and reads the arguments from its slots. aDeclaration is nil or what checkedDeclaration: answered;
	with nil the restart is local, and only a handler of its own process can choose it. The primitive
	checks all four itself: InvalidArgument for any other, and nothing is established."
	<primitive: #restartMarker>
	^ self value
]

{ #category : #'*Kernel-Exceptions' }
BlockClosure >> privateGovernedBy: anAnswerPlan [
	"My activation governs the receiver by anAnswerPlan (§19.12.6; ADR-041 E): the search for a handler
	finds it by the marker primitive, which never succeeds, and reads the plan and counts, how often each
	entry has been applied in this evaluation, from its slots. Before counts are there no exception of the
	receiver's can be."
	<primitive: #planMarker>
	| counts |
	counts := anAnswerPlan privateCounts.
	^ self value
]

{ #category : #'*Kernel-Exceptions' }
BlockClosure >> privateGovernedBy: anAnswerPlan with: anObject [
	"As privateGovernedBy:, for the body of a TaskScope, which takes its scope."
	<primitive: #planMarker>
	| counts |
	counts := anAnswerPlan privateCounts.
	^ self value: anObject
]

{ #category : #'*Kernel-Exceptions' }
BlockClosure >> on: exceptionSelector do: handlerBlock on: secondSelector do: secondHandler [
	^ [ self on: exceptionSelector do: handlerBlock ] on: secondSelector do: secondHandler
]
