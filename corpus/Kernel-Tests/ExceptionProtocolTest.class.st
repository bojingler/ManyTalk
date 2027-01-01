"The exception selectors slice WS-L1a adds (library audit section 7, L1a; §5.1, §5.4): tag and
tag:, isNested, resignalAs:, and its two fixes — description answers the signaller's text, read
from the field (messageText answers description when there is none), and ZeroDivide is resumable
(ANSI's <ZeroDivide>). Of the eleven description methods, Exception's and the four with a text of
their own (ZeroDivide, KeyNotFound, SubscriptOutOfBounds, MessageNotUnderstood) answer the
signaller's text first; CompileError and VerifyError answer it already; TransactionFailure,
IndependentFailure, ProducerCancelled and CodeChangeRefused answer a description of their own, an
object, which they keep. AssertionFailure is the Error of Object >> assert:."
Class {
	#name : #ExceptionProtocolTest,
	#superclass : #TestCase,
	#category : 'Kernel-Tests'
}

{ #category : #private }
ExceptionProtocolTest >> descriptionOf: aBlock [
	^ aBlock on: Error do: [ :e | e description ]
]

{ #category : #tests }
ExceptionProtocolTest >> testDescriptionAnswersTheSignallersText [
	self assert: 'three' equals: (self descriptionOf: [ Error signal: 'three' ]).
	self assert: #Error equals: (self descriptionOf: [ Error signal ]).
	self assert: #Error equals: Error new messageText.
	self assert: 'mine' equals: (self descriptionOf: [ ZeroDivide new signal: 'mine' ]).
	self assert: 'division by zero' equals: (self descriptionOf: [ 1 / 0 ]).
	self assert: 'key not found: #k' equals: (self descriptionOf: [ Dictionary new at: #k ]).
	self assert: 'mine' equals: (self descriptionOf: [ KeyNotFound new signal: 'mine' ]).
	self assert: 'subscript out of bounds: 5' equals: (self descriptionOf: [ #(1) at: 5 ]).
	self assert: 'mine' equals: (self descriptionOf: [ SubscriptOutOfBounds new signal: 'mine' ]).
	self assert: 'Message not understood: fooBar' equals: (self descriptionOf: [ nil fooBar ]).
	self assert: 'mine' equals: (self descriptionOf: [ MessageNotUnderstood new signal: 'mine' ])
]

{ #category : #tests }
ExceptionProtocolTest >> testTag [
	self assert: #x equals: ([ Error new tag: #x; signal: 'm' ] on: Error do: [ :e | e tag ]).
	self assert: 'm' equals: ([ Error signal: 'm' ] on: Error do: [ :e | e tag ]).
	self assert: #Error equals: ([ Error signal ] on: Error do: [ :e | e tag ])
]

{ #category : #tests }
ExceptionProtocolTest >> testIsNested [
	self assert: ([ [ Error signal: 'm' ] on: Error do: [ :e | e isNested ] ] on: Error do: [ :e | 0 ]).
	self deny: ([ [ Error signal: 'm' ] on: Error do: [ :e | e isNested ] ] on: ZeroDivide do: [ :e | 0 ]).
	self deny: ([ Error signal: 'm' ] on: Error do: [ :e | e isNested ]).
	self assert: ([ [ 1 / 0 ] on: ZeroDivide do: [ :e | e isNested ] ] on: MessageNotUnderstood, ZeroDivide do: [ :e | 0 ]).
	self should: [ Error new isNested ] raise: Error
]

{ #category : #tests }
ExceptionProtocolTest >> testIsNestedStopsAtATransactionsBoundary [
	"An outer search from inside an attempt stops at its boundary (ADR-019 L.1)."
	self deny: ([ Transaction atomic: [ [ Error signal ] on: Error do: [ :e | e isNested ] ] ] on: Error do: [ :e | 0 ])
]

{ #category : #tests }
ExceptionProtocolTest >> testResignalAs [
	self assert: 9 equals: ([ [ 1 / 0 ] on: ZeroDivide do: [ :e | e resignalAs: (Warning new messageText: 'w') ] ]
		on: Warning do: [ :w | w resume: 9 ]).
	self assert: 'r' equals: ([ [ 1 / 0 ] on: ZeroDivide do: [ :e | e resignalAs: (Error new messageText: 'r') ] ]
		on: Error do: [ :e | e messageText ])
]

{ #category : #tests }
ExceptionProtocolTest >> testResignalAsUnwindsToTheSignalEnvironment [
	"ANSI's resignalAs: (§5.5.4; the library audit's row): the handler's activations are unwound
	first, their ensure: blocks run, and the replacement is signalled from the signal environment,
	where the handler that was active is armed again and catches it; what it resumes with is the
	value of the original signal."
	| log result |
	log := OrderedCollection new.
	result := [ (1 / 0) + 1 ]
		on: ZeroDivide, Warning
		do: [ :e |
			(e isKindOf: ZeroDivide)
				ifTrue: [
					[ log add: #original. e resignalAs: (Warning new messageText: 'w'). log add: #notReached ]
						ensure: [ log add: #ensure ] ]
				ifFalse: [ log add: e messageText. e resume: 6 ] ].
	self assert: result equals: 7.
	self assert: log asArray equals: #(#original #ensure 'w') asArray
]

{ #category : #tests }
ExceptionProtocolTest >> testResignalAsOfANonResumableError [
	"resignalAs: applies to any exception: the replacement's resumption value is the value of the
	original Error's signal, and a reconstruction is refused first."
	self assert: 5 equals: ([ (Error signal: 'e') + 1 ] on: Error, Warning do: [ :e |
		(e isKindOf: Warning) ifTrue: [ e resume: 4 ] ifFalse: [ e resignalAs: Warning new ] ]).
	self should: [ Error new resignalAs: Warning new ] raise: Error
]

{ #category : #private }
ExceptionProtocolTest >> withMethodDefinedAfter: aCount failuresOf: aSelector during: aBlock [
	"aBlock with a handler that sends the message aSelector again, after it has seen to a method of mine at the failure aCount: { its value. the number of failures. what happened }."
	| var failures log value |
	failures := 0.
	log := OrderedCollection new.
	value := [ [ aBlock value: log ] on: MessageNotUnderstood do: [ :error |
		failures := failures + 1.
		failures = aCount ifTrue: [
			ExceptionProtocolTest
				addSelector: aSelector
				withMethod: (Compiler compile: aSelector asString , ' n ^ n + 1' in: ExceptionProtocolTest classified: #fixtures) ].
		[ error sendAgain ] ensure: [ log add: #handlerLeft ] ] ]
		ensure: [ (ExceptionProtocolTest includesSelector: aSelector) ifTrue: [ ExceptionProtocolTest removeSelector: aSelector ] ].
	^ { value. failures. log asArray }
]

{ #category : #tests }
ExceptionProtocolTest >> testSendAgain [
	"The failed send has the value of the message sent once more. While the method is missing the same handler is asked again; the block around the send goes on where it was, and the handler's own cleanup has run."
	self assert: { 42. 1. #(#handlerLeft #after) asArray }
		equals: (self withMethodDefinedAfter: 1 failuresOf: #sendAgainOnce: during: [ :log | | value |
			value := (self perform: #sendAgainOnce: with: 40) + 1.
			log add: #after.
			value ]).
	self assert: { 3. 3. #(#handlerLeft #handlerLeft #handlerLeft) asArray }
		equals: (self withMethodDefinedAfter: 3 failuresOf: #sendAgainThrice: during: [ :log | self perform: #sendAgainThrice: with: 2 ])
]

{ #category : #tests }
ExceptionProtocolTest >> testSendAgainAfterPassAndOuterAndInACleanup [
	"The send that failed is the one that is made again, whichever handler asks for it: after pass its value is the send's, after outer that of the outer expression; in a cleanup block the rest of the cleanup runs."
	self assert: { 11. 1. #(#passed #handlerLeft) asArray }
		equals: (self withMethodDefinedAfter: 1 failuresOf: #sendAgainPassed: during: [ :log |
			[ self perform: #sendAgainPassed: with: 10 ] on: MessageNotUnderstood do: [ :error |
				log add: #passed.
				error pass ] ]).
	self assert: { 22. 1. #(#handlerLeft) asArray }
		equals: (self withMethodDefinedAfter: 1 failuresOf: #sendAgainOuter: during: [ :log |
			[ self perform: #sendAgainOuter: with: 10 ] on: MessageNotUnderstood do: [ :error | error resume: error outer * 2 ] ]).
	self assert: { #body. 1. #(#handlerLeft 2) asArray }
		equals: (self withMethodDefinedAfter: 1 failuresOf: #sendAgainCleanup: during: [ :log |
			[ #body ] ensure: [ log add: (self perform: #sendAgainCleanup: with: 1) ] ])
]

{ #category : #tests }
ExceptionProtocolTest >> testSendAgainIsRefusedWithoutASend [
	"Outside a handler CannotReturn, as resignalAs: signals; without a message an Error; for a reconstruction, whose send is gone with its transaction, TransactionBoundaryError (section 18.3)."
	| kept |
	kept := [ self perform: #sendAgainNever ] on: MessageNotUnderstood do: [ :error | error return: error ].
	self should: [ kept sendAgain ] raise: CannotReturn.
	self should: [ MessageNotUnderstood new sendAgain ] raise: Error.
	self assert: #TransactionBoundaryError
		equals: ([ Transaction atomic: [ self perform: #sendAgainNever ] ] on: MessageNotUnderstood do: [ :error |
			error return: ([ error sendAgain ] on: Error do: [ :refusal | refusal return: refusal class name ]) ])
]

{ #category : #tests }
ExceptionProtocolTest >> testTagIsUndoneByAnAbort [
	"tag: inside an attempt is a store into the process's table, undone when the attempt aborts."
	| kept fresh |
	kept := Error new.
	kept tag: #before.
	fresh := Error new messageText: 'text'.
	[ Transaction atomic: [ kept tag: #inside. fresh tag: #inside. Error signal: 'abort' ] ]
		on: Error
		do: [ :e | nil ].
	self assert: kept tag equals: #before.
	self assert: fresh tag equals: 'text'
]

{ #category : #tests }
ExceptionProtocolTest >> testTagIsRefusedWhereTheClassAnswersItsOwn [
	"TransactionFailure, IndependentFailure and CodeChangeRefused answer the failure's tag; tag:
	refuses rather than keep one they would never answer."
	self should: [ TransactionFailure new tag: #x ] raise: InvalidArgument.
	self should: [ IndependentFailure new tag: #x ] raise: InvalidArgument.
	self should: [ CodeChangeRefused new tag: #x ] raise: InvalidArgument
]

{ #category : #tests }
ExceptionProtocolTest >> testIsNestedStopsAtATaskScopesBoundaryForAnError [
	"An Error's outer search stops at a task scope's boundary (ADR-018 E.6), so a handler outside
	the scope does not make it nested; a Warning's search crosses the boundary."
	self deny: ([ TaskScope run: [ :scope | [ Error signal: 'm' ] on: Error do: [ :e | e isNested ] ] ]
		on: Error do: [ :e | #outside ]).
	self assert: ([ TaskScope run: [ :scope | [ Warning signal: 'w' ] on: Warning do: [ :e | e isNested ] ] ]
		on: Warning do: [ :e | #outside ])
]

{ #category : #tests }
ExceptionProtocolTest >> testZeroDivideIsResumable [
	self assert: ZeroDivide new isResumable.
	self assert: 7 equals: ([ 1 / 0 ] on: ZeroDivide do: [ :e | e resume: 7 ]).
	self assert: 0 equals: ([ 10 // 0 ] on: ZeroDivide do: [ :e | e resume: 0 ]).
	self assert: 3 equals: ([ (10 \\ 0.0) + 3 ] on: ZeroDivide do: [ :e | e resume: 0 ])
]

{ #category : #tests }
ExceptionProtocolTest >> testAssertionFailure [
	self assert: (AssertionFailure inheritsFrom: Error).
	self deny: AssertionFailure new isResumable.
	self assert: 'Assertion failed' equals: ([ 3 assert: false ] on: AssertionFailure do: [ :e | e messageText ])
]

{ #category : #tests }
ExceptionProtocolTest >> testAnExceptionWithoutARunningHandlerCannotReturn [
	"§5.5.6, §8.3 (as §5.5.5's completions): once the handler has ended — by its value, by a resumption or by a
	return — the exception's signal is no longer active, and return:, retry, resume: and the rest
	find no handler to complete. Each signals CannotReturn where it is sent, transfers nothing and
	runs no block; so it does for an exception never signaled, and for a non-resumable one. While
	the exception's default action runs, which is because no handler took it, those that need a
	handler do so too, resignalAs: among them (§5.5.5): a handler of another class around the
	signal is none of its own. The signal itself is active then, so that resume: and resume give it
	its value."
	| operations refused var ended var resumed var failed |
	operations := {
		#return -> [ :e | e return ]. #return: -> [ :e | e return: 1 ].
		#retry -> [ :e | e retry ]. #retryUsing: -> [ :e | e retryUsing: [ self fail ] ].
		#resume -> [ :e | e resume ]. #resume: -> [ :e | e resume: 1 ].
		#resignalAs: -> [ :e | e resignalAs: Warning new ].
		#outer -> [ :e | e outer ]. #pass -> [ :e | e pass ]. #isNested -> [ :e | e isNested ] }.
	refused := [ :exception | operations do: [ :each |
		self
			assert: #CannotReturn
			equals: ([ each value value: exception. #went ] on: Exception do: [ :e | e return: e class name asSymbol ]) ] ].
	[ Warning signal ] on: Warning do: [ :e | ended := e ].
	refused value: ended.
	[ Warning signal ] on: Warning do: [ :e | resumed := e. e resume ].
	refused value: resumed.
	[ Error signal ] on: Error do: [ :e | failed := e. e return: 1 ].
	refused value: failed.
	refused value: Warning new.
	refused value: Error new.
	operations do: [ :each | | seen |
		seen := [ (SelfCompletingWarningFixture operation: [ :e |
			[ each value value: e. #went ] on: CannotReturn do: [ :c | c return: c messageText ] ]) signal ]
			on: Error
			do: [ :e | e return: e class name ].
		(#(#resume #resume:) includes: each key)
			ifTrue: [ self assert: (each key == #resume: ifTrue: [ 1 ]) equals: seen ]
			ifFalse: [ self assert: (seen endsWith: ' found no running handler of the exception') ] ].
	"Another signal's handler is no handler of the ended one, and is left alone."
	self assert: #(#CannotReturn #own) asArray equals: ([ Warning signal. #resumed ] on: Warning do: [ :e | | first |
		first := [ ended return: 7 ] on: CannotReturn do: [ :c | c return: #CannotReturn ].
		{ first. #own } asReadOnlyCopy ]).
	"Signaled again, the exception has an active signal again."
	self assert: 8 equals: ([ ended signal ] on: Warning do: [ :e | e resume: 8 ])
]

{ #category : #tests }
ExceptionProtocolTest >> testAnOperandThatIsNoNumberIsNamed [
	"3 + 'a' asks the operand a question that the program never wrote (Number, double dispatch). The exception
	is the same MessageNotUnderstood, and its text says what was wrong, also beyond a boundary."
	| wrong |
	wrong := '+ takes a number, not a String'.
	{ [ 3 + 'a' ]. [ 1.5 + 'a' ]. [ (2 raisedTo: 80) + 'a' ] } do: [ :each |
		self assert: wrong equals: (self descriptionOf: each) ].
	self assert: 'isFraction is a question for a number, not a String' equals: (self descriptionOf: [ 1 / 2 + 'a' ]).
	self assert: 'isScaledDecimal is a question for a number, not nil' equals: (self descriptionOf: [ 1.5s2 * nil ]).
	self assert: '< takes a number, not nil' equals: (self descriptionOf: [ 3 < nil ]).
	self assert: '>= takes a number, not true' equals: (self descriptionOf: [ 1.5 >= true ]).
	self assert: 'quo: takes a number, not an Array' equals: (self descriptionOf: [ 3 quo: (Array new: 1) ]).
	self assert: '- takes a number, not an Object class' equals: (self descriptionOf: [ 3 - Object ]).
	[ 3 + 'a' ] on: MessageNotUnderstood do: [ :e |
		self assert: #adaptToInteger:andSend: equals: e selector.
		self assert: 'a' equals: e receiver ].
	self assert: 9 equals: ([ 3 + 'a' ] on: MessageNotUnderstood do: [ :e | e resume: 9 ]).
	self assert: wrong equals: ([ [ 3 + 'a' ] future value ] on: MessageNotUnderstood do: [ :e | e messageText ]).
	self assert: wrong equals: ([ 3 + 'a' ] future awaitOutcome) failureDescription messageText.
	self assert: wrong equals: ([ Transaction atomic: [ 3 + 'a' ] ] on: MessageNotUnderstood do: [ :e | e messageText ])
]

{ #category : #tests }
ExceptionProtocolTest >> testAnOperandOfOneKindOfNumberIsToldWhatItLacks [
	"An object that takes part in some arithmetic is no number either; whoever writes it needs the selector."
	self assert: 9 equals: 3 + IntegerOperandFixture new.
	self assert: 'Message not understood: adaptToFloat:andSend:' equals: (self descriptionOf: [ 1.5 + IntegerOperandFixture new ])
]

{ #category : #tests }
ExceptionProtocolTest >> testAnOperandThatForwardsTakesPart [
	"A proxy answers by a doesNotUnderstand: of its own, whatever its class has methods for."
	| to |
	to := [ :target | ForwardingFixture to: target ].
	self assert: 7 / 2 equals: 3 + (to value: 1 / 2).
	self assert: 3.5 equals: 1.5 + (to value: 2).
	self assert: 5 / 6 equals: 1 / 2 + (to value: 1 / 3).
	self assert: 3 / 2 equals: 1 / 2 + (to value: 1).
	self assert: 1 / 6 equals: 1 / 2 * (to value: 1 / 3).
	self assert: 2.00s2 equals: 1.5s2 + (to value: 0.5s2).
	self assert: 3.00s2 equals: 1.5s2 * (to value: 2).
	self assert: 3 < (to value: 7 / 2).
	self assert: 1 / 2 < (to value: 4)
]
