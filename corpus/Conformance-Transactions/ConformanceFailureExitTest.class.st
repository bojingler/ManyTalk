"A failure that nobody has handled ends its process, or the body of a task scope as far as the scope (spec
§5.4, §10.8; ADR-003, slice NF1): once that has begun, nothing in the cleanup brings it back. The handlers
and restarts from before end as the unwinding begins, as in a cancellation (§8.3) and in a transaction's
abortive exit (§18.4): a cleanup block that fails, completes one of them or returns does not save the
process. What a cleanup block sets up itself works, and while a handler takes the failure nothing ends. Out of a
failing body of a task scope a handler or a restart further out may lead; that transfer does not end what the
cleanup block has set up which it leaves (§10.8). A handler leaves by its block or by its exception selector.

endOf: runs a block as the body of a future and tells how it ended: #value and its value, or #failed and
the class of the failure."
Class {
	#name : #ConformanceFailureExitTest,
	#superclass : #ConformanceTransactionCase,
	#category : 'Conformance-Transactions'
}

{ #category : #fixtures }
ConformanceFailureExitTest class >> endOf: anOutcome [
	^ anOutcome isSucceeded
		ifTrue: [ { #value. anOutcome value } ]
		ifFalse: [ { #failed. anOutcome failureDescription className } ]
]

{ #category : #fixtures }
ConformanceFailureExitTest >> endOf: aBlock [
	^ self class endOf: aBlock future awaitOutcome
]

{ #category : #fixtures }
ConformanceFailureExitTest class >> complete: anException by: aSymbol [
	aSymbol == #return ifTrue: [ ^ anException return: #cameBack ].
	aSymbol == #retry ifTrue: [ ^ anException retry ].
	aSymbol == #retryUsing ifTrue: [ ^ anException retryUsing: [ #cameBack ] ].
	^ anException resume: #cameBack
]

{ #category : #fixtures }
ConformanceFailureExitTest class >> returnFrom: aSymbol [
	"Leave a cleanup block with ^ while ZeroDivide ends the process, or a failure in its place."
	aSymbol == #ensure ifTrue: [ [ ZeroDivide signal ] ensure: [ ^ #returned ] ].
	aSymbol == #ifCurtailed ifTrue: [ [ ZeroDivide signal ] ifCurtailed: [ ^ #returned ] ].
	aSymbol == #second ifTrue: [ [ ZeroDivide signal ] ensure: [ [ KeyNotFound signal ] ensure: [ ^ #returned ] ] ].
	aSymbol == #handler ifTrue: [
		[ [ ZeroDivide signal ] ensure: [ KeyNotFound signal ] ] on: KeyNotFound do: [ :e | ^ #returned ] ].
	aSymbol == #scope ifTrue: [
		TaskScope run: [ :scope |
			scope fork: [ [ self note: #childRuns. [ true ] whileTrue: [ Processor yield ] ] ensure: [ self note: #childSettled ] ].
			Checkpoint await: #childRuns.
			[ ZeroDivide signal ] ensure: [ ^ #returned ] ] ].
	aSymbol == #warning ifTrue: [ TaskScope run: [ :scope | [ Warning signal ] ensure: [ ^ #returned ] ] ].
	^ #late
]

{ #category : #fixtures }
ConformanceFailureExitTest class >> firstFailureOf: aBlock [
	^ [ aBlock value ] on: StructuredFailure do: [ :e | e return: e failures first className ]
]

{ #category : #fixtures }
ConformanceFailureExitTest class >> returningBlock [
	^ [ ^ #returned ]
]

{ #category : #fixtures }
ConformanceFailureExitTest class >> found: anObject in: aCollection [
	aCollection do: [ :each | each == anObject ifTrue: [ ^ each ] ].
	^ #missing
]

{ #category : #fixtures }
ConformanceFailureExitTest class >> commitAndReturn: aCell [
	[ ZeroDivide signal ] ensure: [ Transaction atomic: [ aCell at: 1 put: #written. ^ #returned ] ].
	^ #late
]

{ #category : #fixtures }
ConformanceFailureExitTest class >> leaveAScopeBy: aWay then: anAction [
	"The body of a scope fails. Its first cleanup block leaves the scope, with #transferred as the value: by a
	restart outside, by completing an exception whose handler has entered the scope, or by a signal that a
	handler outside completes. The second cleanup block then does anAction, within a handler and a restart of
	the body. Where it signals, a child runs that the failure has cancelled."
	| began body |
	began := SharedStorage size: 1 initial: 0.
	body := [ :entered |
		[ [ [ ZeroDivide signal ] ensure: [
			aWay == #restart ifTrue: [ [ Error signal ] on: Error do: [ :e | e invokeRestart: #around ] ].
			aWay == #completion ifTrue: [ entered return: #transferred ].
			aWay == #handlerOutside ifTrue: [ ConformanceResumableSignal signal ] ] ]
				ensure: [
					self note: #second.
					anAction == #signal ifTrue: [ KeyNotFound signal ].
					anAction == #return ifTrue: [ ^ #returned ].
					[ Error signal ] on: Error do: [ :e |
						self note: ((e hasRestart: #within) ifTrue: [ #seen ] ifFalse: [ #notSeen ]).
						e return: nil ] ] ]
						withRestart: #within do: [ #cameBack ] ].
	^ [ [ [ Warning signal ] on: Warning do: [ :entered |
		TaskScope run: [ :scope |
			anAction == #signal ifTrue: [
				scope fork: [
					[ began at: 1 put: 1. [ true ] whileTrue: [ Processor yield ] ]
						ensure: [ self note: #childSettled ] ].
				self waitForFlag: began ].
			[ body value: entered ] on: KeyNotFound do: [ :e | self note: #handlerRan. e return: #cameBack ] ] ] ]
				withRestart: #around do: [ #transferred ] ]
					on: ConformanceResumableSignal
					do: [ :e | e return: #transferred ]
]

{ #category : #fixtures }
ConformanceFailureExitTest class >> forward: anException by: aWay outOf: anInteger [
	"The handler of anException opens so many task scopes, each in the body of the one before, and forwards it
	from the innermost. A cleanup block in each body tells whether its scope has cancelled its children."
	^ TaskScope run: [ :scope |
		[ anInteger > 1 ifTrue: [ self forward: anException by: aWay outOf: anInteger - 1 ].
		aWay == #pass ifTrue: [ anException pass ] ifFalse: [ anException outer ] ]
			ensure: [ self note: (scope isCancelled ifTrue: [ #cancelled ] ifFalse: [ #notCancelled ]) ] ]
]

{ #category : #fixtures }
ConformanceFailureExitTest class >> failAnInnerBodyBy: aWay then: anAction [
	"Within the body of an outer scope that of an inner one fails, while a child of it runs: by an Error, by an
	exception that is no Error, or by an Error of the outer body whose handler has opened the inner scope and
	forwards it from there. The cleanup block of the inner body then waits for the child, joins, or leaves the
	scope by a restart, which all last until the child has ended. If nobody has cancelled the child, that
	would be for ever, and the block says so instead."
	^ TaskScope run: [ :outer |
		[ [ [ ZeroDivide signal ] on: ZeroDivide do: [ :forwarded |
			TaskScope run: [ :inner | | began ended |
				began := SharedStorage size: 1 initial: 0.
				ended := SharedStorage size: 1 initial: 0.
				inner fork: [ [ began at: 1 put: 1. [ true ] whileTrue: [ Processor yield ] ] ensure: [ ended at: 1 put: 1 ] ].
				self waitForFlag: began.
				[ aWay == #error ifTrue: [ KeyNotFound signal ].
				aWay == #noError ifTrue: [ TestFailure new signal ].
				aWay == #pass ifTrue: [ forwarded pass ].
				forwarded outer ] ensure: [
					self note: (outer isCancelled ifTrue: [ #outerToo ] ifFalse: [ #innerAlone ]).
					inner isCancelled
						ifTrue: [ self note: #cancelled. self settle: inner childEnding: ended by: anAction ]
						ifFalse: [ self note: #notCancelled ] ] ] ] ]
							withRestart: #around do: [ #transferred ] ]
								ensure: [ outer isCancelled ifTrue: [ self note: #outerThen ] ] ]
]

{ #category : #fixtures }
ConformanceFailureExitTest class >> answerACleanupBy: anAction [
	"The cleanup block of a failing body signals a warning while a child runs, and a handler outside the scope
	leaves by anAction."
	^ [ [ TaskScope run: [ :scope |
		self forkChild: #running in: scope.
		[ ZeroDivide signal ] ensure: [ Warning signal. self note: #notSeen ] ] ]
			withRestart: #around do: [ #restarted ] ]
				on: Warning
				do: [ :w |
					anAction == #restart ifTrue: [ w invokeRestart: #around ].
					anAction == #nonLocalReturn ifTrue: [ ^ #returned ].
					w return: #completed ]
]

{ #category : #fixtures }
ConformanceFailureExitTest class >> settle: aScope childEnding: aFlag by: anAction [
	anAction == #wait ifTrue: [ self waitForFlag: aFlag ].
	anAction == #join ifTrue: [ aScope join ].
	anAction == #restart ifTrue: [ [ Error signal ] on: Error do: [ :e | e invokeRestart: #around ] ]
]

{ #category : #fixtures }
ConformanceFailureExitTest class >> failABodyBy: anExceptionClass with: aChild then: anAction [
	"The body of a scope with that child fails. Its cleanup block joins, or leaves the scope by a restart or by
	the completion of a handler outside, whose value is #transferred. Answer what arrives outside: that, or of
	the scope's failure the class of its cause, those of the children that failed, and whether it retains a
	cancellation. In between it is noted what the join has found recorded."
	^ [ [ [ Warning signal ] on: Warning do: [ :entered |
		TaskScope run: [ :scope |
			self forkChild: aChild in: scope.
			[ anExceptionClass new signal ] ensure: [
				anAction == #join ifTrue: [ scope join. self note: scope recordedOutcome ].
				anAction == #restart ifTrue: [ [ Error signal ] on: Error do: [ :e | e invokeRestart: #around ] ].
				anAction == #completion ifTrue: [ entered return: #transferred ] ] ] ] ]
					withRestart: #around do: [ #transferred ] ]
						on: ScopeFailure
						do: [ :e | e return: {
							e cause ifNotNil: [ :cause | cause class name asSymbol ].
							(e failures collect: [ :each | each className ]) asArray.
							e cancellation notNil } ]
]

{ #category : #fixtures }
ConformanceFailureExitTest class >> forkChild: aChild in: aScope [
	"#running and #failing end when they are cancelled, the latter by a failure; #waiting has not begun;
	#cancelled is running when its owner cancels the scope. There may be #none."
	| began |
	aChild == #none ifTrue: [ ^ nil ].
	aChild == #waiting ifTrue: [ ^ aScope fork: [ 5 ] ].
	aChild == #finished ifTrue: [ ^ (aScope fork: [ 5 ]) value ].
	began := SharedStorage size: 1 initial: 0.
	aScope fork: [
		[ began at: 1 put: 1. [ true ] whileTrue: [ Processor yield ] ] ensure: [
			aChild == #failing ifTrue: [ KeyNotFound signal ] ] ].
	self waitForFlag: began.
	aChild == #cancelled ifTrue: [ aScope cancel ]
]

{ #category : #fixtures }
ConformanceFailureExitTest class >> signalBy: aSignal [
	"The signal of a cleanup block that a handler outside the scope takes: as it is, forwarded by a handler
	inside the block, of the default action of another exception, or in a further scope. With #isNested a handler
	inside the block takes it and asks whether the one outside would."
	aSignal == #defaultAction ifTrue: [
		^ (ConformanceChosenException resumable: true defaultAction: [ ConformanceResumableSignal signal ]) signal ].
	aSignal == #inAScope ifTrue: [ ^ TaskScope run: [ :own | ConformanceResumableSignal signal ] ].
	aSignal == #pass ifTrue: [
		^ [ ConformanceResumableSignal signal ] on: ConformanceResumableSignal do: [ :e | e pass ] ].
	aSignal == #outer ifTrue: [
		^ [ ConformanceResumableSignal signal ] on: ConformanceResumableSignal do: [ :e | e outer ] ].
	aSignal == #isNested ifTrue: [
		^ [ ConformanceResumableSignal signal ] on: ConformanceResumableSignal do: [ :e | e return: e isNested ] ].
	^ ConformanceResumableSignal signal
]

{ #category : #fixtures }
ConformanceFailureExitTest class >> failWith: aChild signalling: aSignal then: anAction [
	"The body of a scope with that child fails. Its first cleanup block signals by aSignal, its second one does
	anAction, within a handler of the body for KeyNotFound."
	^ TaskScope run: [ :scope |
		self forkChild: aChild in: scope.
		[ [ [ ZeroDivide signal ] ensure: [ self signalBy: aSignal. self note: #afterTheSignal ] ]
			ensure: [
				self note: #second.
				anAction == #signal ifTrue: [ KeyNotFound signal ].
				anAction == #return ifTrue: [ ^ #returnedByTheCleanup ] ] ]
					on: KeyNotFound
					do: [ :e | self note: #handlerRan. e return: nil ] ]
]

{ #category : #fixtures }
ConformanceFailureExitTest class >> returnBy: aWay from: aBlock [
	^ self returnBy: aWay from: aBlock asked: false
]

{ #category : #fixtures }
ConformanceFailureExitTest class >> returnBy: aWay from: aBlock asked: aBoolean [
	"aBlock, with a handler outside that leaves by ^ : of its own block, of a block in it, of one from before
	that it evaluates, of a handler that it sets up or of the exception selector of one, of a cleanup block that
	its own ^ runs, or of a handler of its own for what such a cleanup block signals, or for a ^ whose method has
	returned. If aBoolean, its exception selector does all that, while it is asked for the signal."
	| leaving left leave |
	leaving := [ ^ #returned ].
	left := self returningBlock.
	leave := [ :e |
		aWay == #innerSelector ifTrue: [
			[ KeyNotFound signal ]
				on: (ConformanceSelectingBlock selecting: [ :inner | ^ #returned ])
				do: [ :inner | inner return: nil ] ].
		aWay == #nested ifTrue: [ #(1) do: [ :each | ^ #returned ] ].
		aWay == #fromBefore ifTrue: [ leaving value ].
		aWay == #innerHandler ifTrue: [ [ KeyNotFound signal ] on: KeyNotFound do: [ :inner | ^ #returned ] ].
		aWay == #ownCleanup ifTrue: [ [ ^ #first ] ensure: [ ^ #returned ] ].
		aWay == #ownCleanupSignals ifTrue: [
			[ [ ^ #first ] ensure: [ KeyNotFound signal ] ] on: KeyNotFound do: [ :inner | ^ #returned ] ].
		aWay == #afterItsMethod ifTrue: [ [ left value ] on: CannotReturn do: [ :inner | ^ #returned ] ].
		aWay == #inAScope ifTrue: [ TaskScope run: [ :own | (own fork: [ 6 ]) value. ^ #returned ] ].
		^ #returned ].
	aBlock
		on: (aBoolean ifTrue: [ self selecting: leave ] ifFalse: [ ConformanceResumableSignal ])
		do: leave.
	^ #late
]

{ #category : #fixtures }
ConformanceFailureExitTest class >> selecting: aBlock [
	"An exception selector that evaluates aBlock while it is asked for a ConformanceResumableSignal or a Notification.
	It takes nothing."
	^ ConformanceSelectingBlock selecting: [ :e |
		(e class == ConformanceResumableSignal or: [ e class == Notification ]) ifTrue: [ aBlock cull: e ].
		false ]
]

{ #category : #fixtures }
ConformanceFailureExitTest class >> returnBySelectorsOfTheCleanup: aCase [
	"The body of a scope fails, and its cleanup block has a handler whose exception selector tries ^ while it is asked:
	for a signal, for one that a handler further in passes on, or for one in a further scope."
	TaskScope run: [ :scope |
		[ [ ZeroDivide signal ] ensure: [
			[ self signalBy: aCase ]
				on: (self selecting: [ :e | self note: #asked. ^ #returned ])
				do: [ :e | e return: nil ].
			self note: #afterwards ] ] ensure: [ self note: #second ] ].
	^ #late
]

{ #category : #fixtures }
ConformanceFailureExitTest class >> tryToKeep: aBlock by: aCase [
	"aBlock begins an exit that nothing brings back: a transaction's or a cancellation's. Its cleanup block signals. An
	exception selector tries ^ : of a handler #fromBefore, of one #within the cleanup block, or of one there around a
	failing scope whose own cleanup block signals, or around a nested transaction that a signal leaves."
	| returning |
	returning := self selecting: [ :e | self note: #asked. ^ #returned ].
	[ aBlock ensure: [
		aCase == #fromBefore ifTrue: [ Notification signal ].
		aCase == #within ifTrue: [ [ ConformanceResumableSignal signal ] on: returning do: [ :e | e return: nil ] ].
		aCase == #aroundAScope ifTrue: [
			[ self failWith: #none signalling: #signal then: #nothing ] on: returning do: [ :e | e return: nil ] ].
		aCase == #aroundALayer ifTrue: [
			[ Transaction atomicNested: [ ConformanceResumableSignal signal ] ]
				on: returning
				do: [ :e | e return: nil ] ].
		self note: #wentOn ] ]
			on: (self selecting: [ :e | self note: #askedFromBefore. ^ #returned ])
			do: [ :e | e return: nil ].
	^ #late
]

{ #category : #fixtures }
ConformanceFailureExitTest class >> returnByAnInnerHandlerAfterOuter [
	"The handler inside the cleanup block, whose outer has come back, does not leave the block."
	TaskScope run: [ :scope |
		[ ZeroDivide signal ] ensure: [
			[ ConformanceResumableSignal signal ] on: ConformanceResumableSignal do: [ :e |
				self note: (e outer == #resumed ifTrue: [ #cameBack ] ifFalse: [ #other ]).
				^ #returned ] ] ].
	^ #late
]

{ #category : #fixtures }
ConformanceFailureExitTest class >> commitIn: aCell byAHandlerOf: aBlock [
	^ self commitIn: aCell byAHandlerOf: aBlock asked: false
]

{ #category : #fixtures }
ConformanceFailureExitTest class >> commitIn: aCell byAHandlerOf: aBlock asked: aBoolean [
	"If aBoolean, by the exception selector of the handler."
	| leave |
	leave := [ :e | Transaction atomic: [ aCell at: 2 put: #written. ^ #returned ] ].
	aBlock
		on: (aBoolean ifTrue: [ self selecting: leave ] ifFalse: [ ConformanceResumableSignal ])
		do: leave.
	^ #late
]

{ #category : #fixtures }
ConformanceFailureExitTest class >> forward: aClass by: aWay leaving: aNest with: aCell catching: aBoolean [
	"A cleanup block of a failing body signals aClass. The handler outside lets the body fail again, which ends
	that signal and not the handler, and forwards the exception in a cleanup block of its own: there as it is,
	in a transaction, or in an atomicNested: in one; or as it is, to a handler further out that forwards it from
	a transaction. #outerBefore does so with outer before the body fails again as well, and then with pass. With
	aBoolean the handler takes a CannotReturn or a TransactionFailure around that, but not one that the handler
	further out gets."
	| run |
	run := [ [ [ TaskScope run: [ :scope |
		[ [ ZeroDivide signal ] ensure: [ aClass new signal ] ] ensure: [ self note: #first ] ] ]
			ensure: [ self note: #second ] ]
				on: aClass
				do: [ :e | | forwarding leaving |
					aWay == #outerBefore ifTrue: [ e outer. self note: #cameBack ].
					forwarding := [
						aCell at: 1 put: #tentative.
						aWay == #outer ifTrue: [ e outer ] ifFalse: [ e pass ].
						self note: #wentOn ].
					leaving := [
						(aNest == #nothing or: [ aNest == #further ]) ifTrue: [ forwarding value ].
						aNest == #transaction ifTrue: [ Transaction atomic: [ forwarding value ] ].
						aNest == #layer ifTrue: [
							Transaction atomic: [ Transaction atomicNested: [ forwarding value ] ] ].
						self note: #wentOn ].
					[ KeyNotFound signal ] ensure: [
						aBoolean
							ifTrue: [ leaving on: CannotReturn , TransactionFailure do: [ :g | self note: #caught. g return: nil ] ]
							ifFalse: [ leaving value ] ] ] ].
	aNest == #further ifFalse: [ ^ run value ].
	^ run on: aClass do: [ :e | Transaction atomic: [
		aCell at: 2 put: #tentative.
		e pass.
		self note: #wentOn ] ]
]

{ #category : #fixtures }
ConformanceFailureExitTest class >> signalAgainBy: aWay then: anAction [
	"The handler of a signal gives the exception on in a cleanup block of a failing scope: with signal or outer,
	each a signal of its own, or with pass, which is none. A handler further out takes that, lets the scope fail
	again and evaluates anAction with the exception in a cleanup block of its own."
	^ [ [ ConformanceResumableSignal signal ] on: ConformanceResumableSignal do: [ :e |
		TaskScope run: [ :scope | [ ZeroDivide signal ] ensure: [
			aWay == #signal ifTrue: [ e signal ].
			aWay == #outer ifTrue: [ e outer ].
			aWay == #pass ifTrue: [ e pass ] ] ] ] ]
				on: ConformanceResumableSignal
				do: [ :e | [ KeyNotFound signal ] ensure: [ anAction value: e. self note: #wentOn ] ]
]

{ #category : #fixtures }
ConformanceFailureExitTest class >> signalAgainIn: aBlock then: anAction [
	"The handler of a signal lets a scope fail whose cleanup block signals the exception again. aBlock handles
	that outside the scope. When this handler has ended, the first one goes on with anAction."
	^ [ ConformanceResumableSignal signal ] on: ConformanceResumableSignal do: [ :e |
		[ [ TaskScope run: [ :scope | [ ZeroDivide signal ] ensure: [ e signal ] ] ]
			on: ConformanceResumableSignal
			do: aBlock ]
				on: ScopeFailure
				do: [ :failure | failure return: nil ].
		self note: #firstGoesOn.
		anAction value: e ]
]

{ #category : #fixtures }
ConformanceFailureExitTest class >> failAndTry: aBlock [
	"What a handler does that lets the body fail again: aBlock in its cleanup block, for a signal that has ended."
	[ KeyNotFound signal ] ensure: [
		aBlock on: CannotReturn do: [ :e | self note: #cannotReturn. e return: nil ] ]
]

{ #category : #fixtures }
ConformanceFailureExitTest class >> returnTwice [
	[ ^ #one ] ensure: [ ^ #two ]
]

{ #category : #fixtures }
ConformanceFailureExitTest class >> leaveBy: aWay past: aCase failing: aBoolean [
	"The body of a scope signals, in a cleanup block of its failure if aBoolean. The handler outside leaves with
	#first: by ^, by return: or by a restart, or, with #asked, by a ^ of its exception selector, which does then all
	that its block does otherwise. A cleanup block that tries ^ #late runs then; aCase tells where it lies and who
	performs that ^."
	| late leave signals inside handling handled |
	late := [ self note: #tried. ^ #late ].
	leave := [ :e |
		aWay == #return ifTrue: [ e return: #first ].
		aWay == #restart ifTrue: [ [ Error signal ] on: Error do: [ :own | own invokeRestart: #outside ] ].
		^ #first ].
	signals := [ ConformanceResumableSignal signal ].
	inside := [
		aCase == #directly ifTrue: [ signals ensure: late ].
		aCase == #byAHandlerWithin ifTrue: [
			signals ensure: [ [ KeyNotFound signal ] on: KeyNotFound do: [ :own | late value ] ] ].
		aCase == #byASelectorWithin ifTrue: [
			signals ensure: [ [ ConformanceResumableSignal signal ] on: (self selecting: late) do: [ :own | nil ] ] ].
		aCase == #inAScope ifTrue: [ TaskScope run: [ :own | signals ensure: late ] ].
		aCase == #inAScopeByAHandlerWithin ifTrue: [ TaskScope run: [ :own |
			signals ensure: [ [ KeyNotFound signal ] on: KeyNotFound do: [ :other | late value ] ] ] ].
		aCase == #byAHandlerAround ifTrue: [ TaskScope run: [ :own |
			[ signals ensure: [ Warning signal: 'w' ] ] on: Warning do: [ :warning | late value ] ] ].
		aCase == #inAMethod ifTrue: [ signals ensure: [ self note: self returnTwice ] ].
		aCase == #fails ifTrue: [ signals ensure: [ KeyNotFound signal ] ].
		aCase == #anotherSignal ifTrue: [ signals ensure: signals ].
		signals value ].
	handled := OrderedCollection new.
	handling := [ :e |
		handled add: e.
		handled size = 2 ifTrue: [ late value ].
		aCase == #ofTheHandler ifTrue: [ [ leave value: e ] ensure: late ].
		aCase == #ofTheHandlerByOneWithin ifTrue: [
			[ leave value: e ] ensure: [ [ KeyNotFound signal ] on: KeyNotFound do: [ :own | late value ] ] ].
		aCase == #ofTheHandlerByOneAround ifTrue: [
			[ [ leave value: e ] ensure: [ KeyNotFound signal ] ] on: KeyNotFound do: [ :own | late value ] ].
		aCase == #ofTheHandlerByASelectorAround ifTrue: [
			[ [ leave value: e ] ensure: [ ConformanceResumableSignal signal ] ]
				on: (self selecting: late)
				do: [ :own | nil ] ].
		aCase == #ofTheHandlerByOneAroundInABlock ifTrue: [
			[ [ [ leave value: e ] ensure: [ KeyNotFound signal ] ] on: KeyNotFound do: [ :own | late value ] ]
				ensure: [ self note: #around ] ].
		aCase == #ofTheHandlerInACleanup ifTrue: [
			[ leave value: e ] ensure: [
				[ [ 1 ] ensure: [ KeyNotFound signal ] ] on: KeyNotFound do: [ :own | late value ] ] ].
		aCase == #inATransaction ifTrue: [ Transaction atomic: [ [ leave value: e ] ensure: late ] ].
		aCase == #afterItsFailure ifTrue: [ [ [ KeyNotFound signal ] ensure: [ leave value: e ] ] ensure: late ].
		leave value: e ].
	^ [ [ [ TaskScope run: [ :scope |
		aBoolean ifTrue: [ [ ZeroDivide signal ] ensure: inside ] ifFalse: inside ] ]
			on: (aWay == #asked ifTrue: [ self selecting: handling ] ifFalse: [ ConformanceResumableSignal ])
			do: handling ]
				withRestart: #outside do: [ #first ] ]
					ensure: [ aCase == #outsideTheScope ifTrue: late ]
]

{ #category : #fixtures }
ConformanceFailureExitTest class >> handle: aClass around: aBlock times: anInteger scopes: aBoolean do: aHandlerBlock [
	"So many handlers around aBlock, one in the other, and each in a task scope of its own if aBoolean. aHandlerBlock
	gets the exception and the number of the handler, 1 for the innermost."
	| handled |
	anInteger = 0 ifTrue: [ ^ aBlock value ].
	handled := [
		[ self handle: aClass around: aBlock times: anInteger - 1 scopes: aBoolean do: aHandlerBlock ]
			on: aClass
			do: [ :e | aHandlerBlock value: e value: anInteger ] ].
	^ aBoolean ifTrue: [ TaskScope run: [ :own | handled value ] ] ifFalse: [ handled value ]
]

{ #category : #fixtures }
ConformanceFailureExitTest class >> evaluate: aBlock past: aCase late: late [
	"A handler evaluates aBlock, which leaves it. aCase tells where a cleanup block of the handler lies that the
	transfer unwinds, and who tries the ^ of late: the block itself, a handler within it or one around it."
	aCase == #own ifTrue: [ aBlock ensure: late ].
	aCase == #ownInAScope ifTrue: [ TaskScope run: [ :own | aBlock ensure: late ] ].
	aCase == #byOneWithin ifTrue: [
		aBlock ensure: [ [ KeyNotFound signal ] on: KeyNotFound do: [ :own | late value ] ] ].
	aCase == #byOneAroundAnother ifTrue: [
		aBlock ensure: [ [ [ 1 ] ensure: [ KeyNotFound signal ] ] on: KeyNotFound do: [ :own | late value ] ] ].
	aCase == #byOneAround ifTrue: [
		[ aBlock ensure: [ KeyNotFound signal ] ] on: KeyNotFound do: [ :own | late value ] ].
	aCase == #byOneAroundAScope ifTrue: [
		[ TaskScope run: [ :own | aBlock ensure: [ Warning signal ] ] ] on: Warning do: [ :other | late value ] ].
	aBlock value
]

{ #category : #fixtures }
ConformanceFailureExitTest class >> leaveBy: aWay after: anInteger by: anOperation past: aCase in: aNumber nest: aNest [
	"A cleanup block of a failing scope signals. So many handlers outside hand that on with anOperation, one to the
	next, and the one around them leaves with #first: by ^, return:, retry or a restart. With #nobody it hands the
	signal on too, and the body fails with that. aCase (evaluate:past:late:) is for the handler with aNumber. aNest:
	#between puts a scope around each handler, #inner has the cleanup block signal in a scope of its own, and with
	#noFailure the body has not failed."
	| signal runs |
	signal := aWay == #nobody ifTrue: [ TestFailure ] ifFalse: [ ConformanceResumableSignal ].
	runs := OrderedCollection new.
	^ [ self
		handle: signal
		around: [
			runs add: #run.
			runs size > 1 ifTrue: [ #first ] ifFalse: [ TaskScope run: [ :scope |
				[ aNest == #noFailure ifFalse: [ ZeroDivide signal ] ] ensure: [
					aNest == #inner ifTrue: [ TaskScope run: [ :own | signal new signal ] ].
					signal new signal ] ] ] ]
		times: anInteger + 1
		scopes: aNest == #between
		do: [ :e :number |
			self
				evaluate: [
					(number <= anInteger or: [ aWay == #nobody ]) ifTrue: [
						anOperation == #pass ifTrue: [ e pass ] ifFalse: [ e outer ] ].
					aWay == #return ifTrue: [ e return: #first ].
					aWay == #retry ifTrue: [ e retry ].
					aWay == #restart ifTrue: [ [ Error signal ] on: Error do: [ :own | own invokeRestart: #outside ] ].
					^ #first ]
				past: (number = aNumber ifTrue: [ aCase ])
				late: [ self note: #tried. ^ #late ] ] ]
					withRestart: #outside do: [ #first ]
]

{ #category : #fixtures }
ConformanceFailureExitTest class >> noteTransfersOfAHandlerOutside [
	#(#hat #return #restart) do: [ :way |
		#(#directly #inAScope #ofTheHandler) do: [ :each |
			self note: (self leaveBy: way past: each failing: true) ] ]
]

{ #category : #fixtures }
ConformanceFailureExitTest class >> failTheOuterBody [
	"The body of an outer scope fails. Its cleanup block has a handler around an inner scope, whose body fails as
	well and signals in its cleanup block. The handler's ^ leaves the inner scope and ends the outer cleanup
	block."
	^ TaskScope run: [ :outer |
		[ [ ZeroDivide signal ] ensure: [
			self note: (self returnBy: #direct from: [ self failWith: #running signalling: #signal then: #nothing ]).
			[ self failWith: #running signalling: #signal then: #nothing ]
				on: ConformanceResumableSignal
				do: [ :e | ^ #returned ].
			self note: #afterTheReturn ] ]
				ensure: [ self note: #outerSecond ] ]
]

{ #category : #'tests - a process' }
ConformanceFailureExitTest >> testAHandlerFromBeforeDoesNotTakeTheCleanupsFailure [
	"§5.5.3: the second failure ends the process in place of the first."
	self assert: { #failed. #KeyNotFound } equals: (self endOf: [
		[ [ ZeroDivide signal ] ensure: [ KeyNotFound signal ] ]
			on: KeyNotFound
			do: [ :e | ConformanceFailureExitTest note: #handlerRan. e return: #cameBack ] ]).
	self assert: 0 equals: (self arrivalsAt: #handlerRan)
]

{ #category : #'tests - a process' }
ConformanceFailureExitTest >> testWhatLeavesACleanupEndsWhatThatHadSetUp [
	"§8.3, 'A cleanup block runs with those that it establishes itself': the second failure leaves the first
	cleanup block and runs another one inside it, for which the handler and the restart of the first block
	have ended too. The third failure is the last."
	self assert: { #failed. #ConformanceCleanupFailure } equals: (self endOf: [
		[ ZeroDivide signal ] ensure: [
			[ [ [ KeyNotFound signal ] ensure: [
				[ Error signal ] on: Error do: [ :e |
					ConformanceFailureExitTest note: ((e hasRestart: #ofTheBlock) ifTrue: [ #seen ] ifFalse: [ #notSeen ]).
					e return: nil ].
				ConformanceCleanupFailure signal ] ]
					withRestart: #ofTheBlock do: [ #chosen ] ]
						on: ConformanceCleanupFailure
						do: [ :e | ConformanceFailureExitTest note: #handlerRan. e return: nil ] ] ]).
	self assert: 1 equals: (self arrivalsAt: #notSeen).
	self assert: 0 equals: (self arrivalsAt: #handlerRan)
]

{ #category : #'tests - a process' }
ConformanceFailureExitTest >> testAHandledFailureEndsNothing [
	"The border of the rule: a handler outside takes the first failure and unwinds to its on:do:. The process
	does not end, so the handler between the two is asked for the failure of a cleanup block on the way."
	self assert: #between equals: ([ [ [ ZeroDivide signal ] ensure: [ KeyNotFound signal ] ]
		on: KeyNotFound
		do: [ :e | e return: #between ] ]
			on: ZeroDivide
			do: [ :e | e return: #outside ])
]

{ #category : #'tests - a process' }
ConformanceFailureExitTest >> testARestartFromBeforeIsNoChoice [
	"§5.5.3: neither for a handler in the cleanup block nor for the plan of the process, and the second
	failure offers only what the cleanup block has set up."
	| plan offer |
	self assert: { #failed. #ZeroDivide } equals: (self endOf: [
		[ [ ZeroDivide signal ] ensure: [
			[ KeyNotFound signal ] on: KeyNotFound do: [ :e |
				ConformanceFailureExitTest note: ((e hasRestart: #use) ifTrue: [ #seen ] ifFalse: [ #notSeen ]).
				ConformanceFailureExitTest note: (ConformanceFailureExitTest faultOf: [ e invokeRestart: #use with: #cameBack ]).
				e return: nil ] ] ]
					withRestart: #use
					do: [ :given | given ] ]).
	self assert: 1 equals: (self arrivalsAt: #notSeen).
	self assert: 1 equals: (self arrivalsAt: #RestartSelectionError).
	plan := AnswerPlan on: KeyNotFound choose: #use with: #().
	offer := ([ [ [ ZeroDivide signal ]
		ensure: [ [ KeyNotFound signal ] withRestart: #inside offering: #() do: [ #inside ] ] ]
			withRestart: #use offering: #() do: [ #cameBack ] ] futureAnswering: plan) awaitOutcome failureDescription.
	self assert: #KeyNotFound equals: offer className.
	self assert: #(#inside) asArray equals: (offer lapsedOffer restarts collect: [ :each | each name ]) asArray
]

{ #category : #'tests - a process' }
ConformanceFailureExitTest >> testAPlanStillAnswersACleanupsSignal [
	"§19.12.7: a plan ends with no exit. The restart is the cleanup block's, so the block goes on, and then
	the exit does."
	| plan outcome |
	plan := AnswerPlan on: KeyNotFound choose: #use with: #().
	outcome := ([ [ [ ZeroDivide signal ] ensure: [
		ConformanceFailureExitTest note: ([ KeyNotFound signal ] withRestart: #use offering: #() do: [ #answered ]) ] ]
			withRestart: #use offering: #() do: [ #cameBack ] ] futureAnswering: plan) awaitOutcome.
	self assert: { #failed. #ZeroDivide } equals: (self class endOf: outcome).
	self assert: 1 equals: (self arrivalsAt: #answered)
]

{ #category : #'tests - a process' }
ConformanceFailureExitTest >> testACompletionFromBeforeFindsNoHandler [
	"§5.5.5, §5.5.6: the signal has ended with its handler. The error arises at the send; handled there, the
	exit goes on, and unhandled it takes the failure's place."
	#(#return #retry #retryUsing #resume) do: [ :how |
		self assert: { #failed. #CannotReturn } equals: (self endOf: [
			[ Warning signal ] on: Warning do: [ :w |
				[ ZeroDivide signal ] ensure: [ ConformanceFailureExitTest complete: w by: how ] ] ]).
		self assert: { #failed. #ZeroDivide } equals: (self endOf: [
			[ Warning signal ] on: Warning do: [ :w |
				[ ZeroDivide signal ] ensure: [
					ConformanceFailureExitTest note: (ConformanceFailureExitTest faultOf: [
						ConformanceFailureExitTest complete: w by: how ]) ] ] ]) ].
	self assert: 4 equals: (self arrivalsAt: #CannotReturn)
]

{ #category : #'tests - a process' }
ConformanceFailureExitTest >> testANonLocalReturnIsNotPerformed [
	<conforms: 'F-34.3-833'>
	"§5.4: 'the cleanup block ends, the value is discarded, and the exit continues', with the cleanup blocks
	that remain, for ensure: and ifCurtailed: alike, and also while a second failure is leaving."
	{ #ensure -> #ZeroDivide. #ifCurtailed -> #ZeroDivide. #second -> #KeyNotFound } do: [ :row | | how |
		how := row key.
		self assert: { #failed. row value } equals: (self endOf: [
			[ [ ConformanceFailureExitTest returnFrom: how ] ensure: [ ConformanceFailureExitTest note: #inner ] ]
				ifCurtailed: [ ConformanceFailureExitTest note: #outer ] ]) ].
	self assert: 3 equals: (self arrivalsAt: #inner).
	self assert: 3 equals: (self arrivalsAt: #outer)
]

{ #category : #'tests - a process' }
ConformanceFailureExitTest >> testTheSameReturnWhereAHandlerTakesTheFailure [
	<conforms: 'F-34.3-834'>
	"The handler unwinds to its on:do:. The process is not ending, and the return is performed in the
	handler's place."
	#(#ensure #ifCurtailed) do: [ :how |
		self assert: { #value. #returned } equals: (self endOf: [
			[ ConformanceFailureExitTest returnFrom: how ] on: Error do: [ :e | e return: #handled ] ]) ]
]

{ #category : #'tests - a process' }
ConformanceFailureExitTest >> testWhichReturnsLeaveTheCleanup [
	"§5.4, 'whose home activation was entered before the cleanup block began': one that an earlier cleanup
	block of the exit had entered is that too, although it has returned. A return to a method that the
	cleanup block itself has called is performed. A transaction that the cleanup block has entered is its own
	work, which the return commits on its way."
	| cell |
	cell := SharedStorage size: 1 initial: #entry.
	self assert: { #failed. #ZeroDivide } equals: (self endOf: [ | var kept |
		[ [ ZeroDivide signal ] ensure: [ kept := ConformanceFailureExitTest returningBlock ] ]
			ensure: [ kept value. ConformanceFailureExitTest note: #afterTheReturn ] ]).
	self assert: 0 equals: (self arrivalsAt: #afterTheReturn).
	self assert: { #failed. #ZeroDivide } equals: (self endOf: [
		[ ZeroDivide signal ] ensure: [
			ConformanceFailureExitTest note: (ConformanceFailureExitTest found: #within in: #(#other #within)) ] ]).
	self assert: 1 equals: (self arrivalsAt: #within).
	self assert: { #failed. #ZeroDivide } equals: (self endOf: [ ConformanceFailureExitTest commitAndReturn: cell ]).
	self assert: #written equals: (cell at: 1)
]

{ #category : #'tests - a process' }
ConformanceFailureExitTest >> testWhatTheCleanupSetsUpWorks [
	self assert: { #failed. #ZeroDivide } equals: (self endOf: [
		[ ZeroDivide signal ] ensure: [
			ConformanceFailureExitTest note: ([ KeyNotFound signal ] on: KeyNotFound do: [ :e | e return: #handler ]).
			ConformanceFailureExitTest note: ([ [ KeyNotFound signal ] withRestart: #inside do: [ #restart ] ]
				on: KeyNotFound
				do: [ :e | e invokeRestart: #inside ]).
			ConformanceFailureExitTest note: ([ Warning signal ] on: Warning do: [ :w | w resume: #resumed ]) ] ]).
	#(#handler #restart #resumed) do: [ :each | self assert: 1 equals: (self arrivalsAt: each) ]
]

{ #category : #'tests - a process' }
ConformanceFailureExitTest >> testEveryKindOfProcessEndsAlike [
	"§5.4 speaks of the process: a task, a transfer producer, the callbacks of a parallel collection and of a
	reduction, and an actor's turn, which fails its request and leaves the actor alive (§15.7)."
	| receiver reference |
	{ #ifCurtailed -> #ZeroDivide. #handler -> #KeyNotFound } do: [ :row | | how |
		how := row key.
		self assert: { #failed. row value } equals: (self class endOf:
			(Task execute: [ ConformanceFailureExitTest returnFrom: how ]) observation awaitOutcome).
		self assert: row value equals: (self class firstFailureOf: [
			#(1) parallelCollect: [ :i | ConformanceFailureExitTest returnFrom: how ] ]).
		self assert: row value equals: (self class firstFailureOf: [
			#(1 2) parallelReduce: [ :a :b | ConformanceFailureExitTest returnFrom: how ] initial: 0 ]) ].
	receiver := TransferReceiver new.
	[ [ [ ZeroDivide signal ] ensure: [ KeyNotFound signal ] ]
		on: KeyNotFound
		do: [ :e | e return: (TransferResult build: [ Array new: 3 ]) ] ] futureTransferTo: receiver.
	[ receiver isPending ] whileTrue: [ Processor yield ].
	self assert: receiver isFailed.
	reference := (Actor spawn: ConformanceFailingActor) reference.
	self assert: { #failed. #ZeroDivide } equals: (self class endOf: (reference request: #failReturning) awaitOutcome).
	self assert: { #failed. #KeyNotFound } equals: (self class endOf: (reference request: #failTwice) awaitOutcome).
	self assert: #alive equals: (reference request: #alive) value
]

{ #category : #'tests - a task scope' }
ConformanceFailureExitTest >> testTheBodyOfATaskScopeEndsAsFarAsTheScope [
	<conforms: 'F-34.3-831'>
	"§10.8: 'The handlers and restarts that were established in the body before the exit began have ended.
	Those that the owner established outside the scope stay in force.' The scope's failure contains the last
	failure of the body."
	| failure |
	failure := [ [ TaskScope run: [ :scope |
		[ [ [ ZeroDivide signal ] ensure: [
			[ Error signal ] on: Error do: [ :e |
				self class note: ((e hasRestart: #within) ifTrue: [ #seen ] ifFalse: [ #notSeen ]).
				self class note: ((e hasRestart: #around) ifTrue: [ #aroundSeen ] ifFalse: [ #aroundNotSeen ]).
				e return: nil ].
			KeyNotFound signal ] ]
				withRestart: #within do: [ #cameBack ] ]
					on: KeyNotFound
					do: [ :e | self class note: #handlerRan. e return: #cameBack ] ] ]
						withRestart: #around do: [ #around ] ]
							on: ScopeFailure
							do: [ :e | e return: e ].
	self assert: failure class == ScopeFailure.
	self assert: failure cause class == KeyNotFound.
	self assert: 0 equals: (self arrivalsAt: #handlerRan).
	self assert: 1 equals: (self arrivalsAt: #notSeen).
	self assert: 1 equals: (self arrivalsAt: #aroundSeen)
]

{ #category : #'tests - a task scope' }
ConformanceFailureExitTest >> testANonLocalReturnFromAFailingBodyIsNotPerformed [
	<conforms: 'F-34.3-831'>
	"§10.8, the same words for the return. If a handler outside takes the body's exception itself, which it
	can for one that is no Error, the body does not fail, and the return is performed."
	self assert: #scopeFailure equals: ([ self class returnFrom: #scope ]
		on: ScopeFailure
		do: [ :e |
			self assert: 1 equals: (self arrivalsAt: #childSettled).
			e return: #scopeFailure ]).
	self assert: #returned equals: ([ self class returnFrom: #warning ] on: Warning do: [ :w | w return: #handled ])
]

{ #category : #'tests - a task scope' }
ConformanceFailureExitTest >> testWhatAHandlerOutsideTheScopeIsOffered [
	<conforms: 'F-34.3-832'>
	"§10.8, 'Which handlers are asked': an exception that is no Error as it was signalled, so that a
	resumption lets the body go on; an Error only as the failure of the scope."
	| offered run |
	offered := OrderedCollection new.
	run := [ :aBlock |
		[ TaskScope run: [ :scope | aBlock value ] ]
			on: Exception
			do: [ :e |
				offered add: e class name asSymbol.
				(e isKindOf: Warning) ifTrue: [ e resume: #resumed ] ifFalse: [ e return: e cause class name asSymbol ] ] ].
	self assert: #resumed equals: (run value: [ Warning signal ]).
	self assert: #ZeroDivide equals: (run value: [ ZeroDivide signal ]).
	self assert: #(#Warning #ScopeFailure) asArray equals: offered asArray
]

{ #category : #'tests - a task scope' }
ConformanceFailureExitTest >> testACleanupOfTheBodyChoosesARestartOutside [
	"The transfer takes the failure's place and leaves the scope, whose children have settled then. A child
	that has failed makes the scope fail all the same."
	| chosen |
	chosen := [ :child |
		[ [ TaskScope run: [ :scope |
			child ifNotNil: [ scope fork: child. Checkpoint await: #childFailing ].
			[ ZeroDivide signal ] ensure: [
				[ Error signal ] on: Error do: [ :e | e invokeRestart: #around with: #chosen ] ] ] ]
					withRestart: #around do: [ :given | given ] ]
						on: ScopeFailure
						do: [ :e | e return: (e failures collect: [ :each | each className ]) asArray ] ].
	self assert: #chosen equals: (chosen value: nil).
	self assert: #(#KeyNotFound) asArray equals: (chosen value: [
		[ KeyNotFound signal ] ensure: [ Checkpoint reach: #childFailing ] ])
]

{ #category : #'tests - a task scope' }
ConformanceFailureExitTest >> testATransferOutOfAFailingBodyBringsNothingBack [
	<conforms: 'F-34.3-831'>
	"§10.8, 'have ended': what leaves the scope in the failure's place does not undo the exit, for the children
	have been cancelled. In the cleanup blocks that remain no handler and no restart of the body is there, and
	a return is not performed."
	#(#restart #completion #handlerOutside) do: [ :way |
		{ #signal -> #KeyNotFound. #return -> #transferred. #askForTheRestart -> #transferred } do: [ :row |
			self assert: row value equals: ([ self class leaveAScopeBy: way then: row key ]
				on: ScopeFailure
				do: [ :e | e return: e cause class name asSymbol ]) ] ].
	self assert: 9 equals: (self arrivalsAt: #second).
	self assert: 3 equals: (self arrivalsAt: #childSettled).
	self assert: 0 equals: (self arrivalsAt: #handlerRan).
	self assert: 3 equals: (self arrivalsAt: #notSeen).
	self assert: 0 equals: (self arrivalsAt: #seen)
]

{ #category : #'tests - a task scope' }
ConformanceFailureExitTest >> testWhatATransferOutOfTheScopeEndsAndWhatNot [
	"The same transfer does not end what the cleanup block had set up that it leaves (§10.8; F-34.3-904): the handler
	there takes the error of a cleanup block on the way, and the body goes on failing with its first failure. Up to
	0.11.0 it was not asked, by §8.3's 'A cleanup block runs with those that it establishes itself', which is said of
	a failure that leaves the block. Out of a body that has not failed the transfer ends nothing either: there the
	scope goes on (§10.8, 'the body is not failing then')."
	| run |
	run := [ :body |
		[ [ TaskScope run: [ :scope | body value ] ] withRestart: #around do: [ #transferred ] ]
			on: ScopeFailure
			do: [ :e | e return: e cause class name asSymbol ] ].
	self assert: #ZeroDivide equals: (run value: [
		[ ZeroDivide signal ] ensure: [
			[ [ [ Error signal ] on: Error do: [ :e | e invokeRestart: #around ] ] ensure: [ KeyNotFound signal ] ]
				on: KeyNotFound
				do: [ :e | self class note: #handlerRan. e return: nil ] ] ]).
	self assert: 1 equals: (self arrivalsAt: #handlerRan).
	self assert: #wentOn equals: (run value: [
		[ [ [ Error signal ] on: Error do: [ :e | e invokeRestart: #around ] ] ensure: [ KeyNotFound signal ] ]
			on: KeyNotFound
			do: [ :e | e return: #wentOn ] ])
]

{ #category : #fixtures }
ConformanceFailureExitTest class >> leaveBy: aWay from: aBlock handling: aHandlerBlock noting: aLog [
	"The body of a scope fails. Its cleanup block establishes the restart #within around aBlock and, around that, a
	handler for a Notification, a SubscriptOutOfBounds and a CollectionFailure, whose block is aHandlerBlock. aBlock
	gets a block that leaves the body with #left: by a handler outside the scope, or by a restart there. The body
	itself has set up a handler for the same exceptions before it failed. Answers the value, or the class of the scope
	failure's cause."
	| signals leaving |
	signals := Notification , SubscriptOutOfBounds , CollectionFailure.
	leaving := aWay == #handler
		ifTrue: [ [ ConformanceResumableSignal signal ] ]
		ifFalse: [ [ [ Error signal ] on: Error do: [ :e | e invokeRestart: #outside ] ] ].
	^ [ [ [ TaskScope run: [ :scope |
		[ [ KeyNotFound signal ] ensure: [
			[ [ aBlock value: leaving ] withRestart: #within do: [ aLog add: #within ] ] on: signals do: aHandlerBlock.
			aLog add: #cleanupWentOn ] ]
				on: signals
				do: [ :e | aLog add: #ofTheBody. e return: nil ] ] ]
					on: ConformanceResumableSignal
					do: [ :e | e return: #left ] ]
						withRestart: #outside do: [ #left ] ]
							on: ScopeFailure
							do: [ :e | e return: e cause class name asSymbol ]
]

{ #category : #fixtures }
ConformanceFailureExitTest class >> leaveBy: aWay from: aBlock returningAfter: aLog [
	"The same, with a handler that performs a ^ out of the cleanup block and of both scopes."
	^ self
		leaveBy: aWay
		from: aBlock
		handling: [ :e | aLog add: #asked. ^ #late ]
		noting: aLog
]

{ #category : #fixtures }
ConformanceFailureExitTest class >> nested: aBlock inAScope: aBoolean [
	"For leaveBy:from:handling:noting:, a block that leaves the body from within a cleanup block, aBlock."
	^ [ :leaving |
		aBoolean
			ifTrue: [ TaskScope run: [ :own | leaving ensure: aBlock ] ]
			ifFalse: [ leaving ensure: aBlock ] ]
]

{ #category : #fixtures }
ConformanceFailureExitTest class >> collectionThatFailsWhenLeft [
	"For leaveBy:from:handling:noting:, a block that leaves the body in the handler of an offer, which a collection has
	made. The other invocation fails as it is cancelled, and so the collection fails in the place of the transfer."
	^ [ :leaving | | began |
		began := SharedStorage size: 1 initial: 0.
		[ #(0 1) parallelCollectSupervised: [ :each |
			each = 0
				ifTrue: [
					ConformanceFailureExitTest waitForFlag: began.
					[ ZeroDivide signal ] withRestart: #skip offering: { #v -> #completedValue } do: [ :v | v ] ]
				ifFalse: [
					[ began at: 1 put: 1. [ true ] whileTrue: [ Processor yield ] ] ensure: [ KeyNotFound signal ] ] ] ]
			on: RestartOffered
			do: [ :offered | leaving value ] ]
]

{ #category : #'tests - a task scope' }
ConformanceFailureExitTest >> testTheFailureOfACollectionThatSuchATransferLeaves [
	"The exit of an operation follows the same rule as a cleanup block: a failure that it delivers in the place of the
	transfer is offered to the handler of the cleanup block in which the collection runs, and not to that of the body."
	#(#handler #restart) do: [ :way | | var log |
		log := OrderedCollection new.
		self assert: #KeyNotFound equals: (self class
			leaveBy: way
			from: self class collectionThatFailsWhenLeft
			handling: [ :e | log add: e class name asSymbol. e return: nil ]
			noting: log).
		self assert: #(#CollectionFailure #cleanupWentOn) asArray equals: log asArray.
		log := OrderedCollection new.
		self assert: #CollectionFailure equals: (self class
			leaveBy: way
			from: self class collectionThatFailsWhenLeft
			handling: [ :e | log add: e class name asSymbol. e pass ]
			noting: log).
		self assert: #(#CollectionFailure) asArray equals: log asArray ]
]

{ #category : #'tests - a task scope' }
ConformanceFailureExitTest >> testACleanupBlockKeepsItsHandlersWhileATransferLeavesTheBody [
	<conforms: 'F-34.3-904'>
	"§10.8: 'So do those that a cleanup block of the body ... establishes after the exit has begun. A transfer that
	leaves the failing body does not end them when it begins: a cleanup block that it runs within their extent still
	reaches them.' That of the body from before has ended. Whether the handler is in a further scope or not."
	| var log asking resuming |
	asking := [
		log add: Notification signal.
		[ Error signal ] on: Error do: [ :e |
			log add: ((e hasRestart: #within) ifTrue: [ #visible ] ifFalse: [ #notVisible ]).
			e return: nil ] ].
	resuming := [ :e | log add: #asked. e resume: 2 ].
	#(#handler #restart) do: [ :way |
		#(false true) do: [ :inAScope |
			log := OrderedCollection new.
			self assert: #left equals: (self class
				leaveBy: way
				from: (self class nested: asking inAScope: inAScope)
				handling: resuming
				noting: log).
			self assert: #(#asked 2 #visible) asArray equals: log asArray.
			log := OrderedCollection new.
			self assert: #left equals: (self class
				leaveBy: way
				from: (self class nested: asking inAScope: inAScope)
				handling: [ :e | log add: #asked. e pass ]
				noting: log).
			self assert: { #asked. nil. #visible } equals: log asArray ].
		"A failure, in contrast, 'begins the exit anew, and they end with it'."
		log := OrderedCollection new.
		self assert: #InvalidArgument equals: (self class
			leaveBy: way
			from: [ :leaving | [ InvalidArgument signal ] ensure: asking ]
			handling: resuming
			noting: log).
		self assert: { nil. #notVisible } equals: log asArray ]
]

{ #category : #'tests - a task scope' }
ConformanceFailureExitTest >> testAHandlerOfACleanupBlockReplacesTheTransfer [
	<conforms: 'F-34.3-904'>
	"§10.8: 'Where a handler that was established before the transfer began completes other than by resuming, or a
	restart so established is invoked, and control stays within the cleanup block that established it, the transfer
	is replaced, and the exit continues with the failure of the body when that cleanup block completes.' An Error of
	the nested cleanup block goes the same way."
	| var log asking completing |
	asking := [ Notification signal. log add: #afterTheSignal ].
	completing := {
		[ :e | log add: #asked. e return: nil ].
		[ :e | log add: #asked ].
		[ :e | log add: #asked. e retryUsing: [ nil ] ] }.
	#(#handler #restart) do: [ :way |
		#(false true) do: [ :inAScope |
			completing do: [ :each |
				log := OrderedCollection new.
				self assert: #KeyNotFound equals: (self class
					leaveBy: way
					from: (self class nested: asking inAScope: inAScope)
					handling: each
					noting: log).
				self assert: #(#asked #cleanupWentOn) asArray equals: log asArray ].
			log := OrderedCollection new.
			self assert: #KeyNotFound equals: (self class
				leaveBy: way
				from: (self class
					nested: [ [ Error signal ] on: Error do: [ :e | e invokeRestart: #within ] ]
					inAScope: inAScope)
				handling: completing first
				noting: log).
			self assert: #(#within #cleanupWentOn) asArray equals: log asArray ].
		log := OrderedCollection new.
		self assert: #KeyNotFound equals: (self class
			leaveBy: way
			from: (self class nested: [ SubscriptOutOfBounds signal ] inAScope: false)
			handling: completing first
			noting: log).
		self assert: #(#asked #cleanupWentOn) asArray equals: log asArray ]
]

{ #category : #'tests - a task scope' }
ConformanceFailureExitTest >> testAHandlerWithinTheCleanupBlockOfATransferLeavesThatAlone [
	<conforms: 'F-34.3-904'>
	"The last words of the row: a handler that the cleanup block sets up itself, while the transfer runs it, doesn't
	replace the transfer when it completes."
	| var log |
	#(#handler #restart) do: [ :way |
		#(false true) do: [ :inAScope |
			{ Notification. SubscriptOutOfBounds } do: [ :class |
				log := OrderedCollection new.
				self assert: #left equals: (self class
					leaveBy: way
					from: (self class
						nested: [ log add: ([ class new signal. #late ] on: class do: [ :e | e return: #own ]) ]
						inAScope: inAScope)
					handling: [ :e | log add: #asked. e return: nil ]
					noting: log).
				self assert: #(#own) asArray equals: log asArray ] ] ]
]

{ #category : #'tests - a task scope' }
ConformanceFailureExitTest >> testAReturnOfAHandlerOfACleanupBlock [
	"Where such a handler performs a ^ that leaves the cleanup block which has set it up, it is not performed, and the
	transfer goes on (the second paragraph of §10.8). One that stays in there replaces the transfer."
	| var log |
	#(#handler #restart) do: [ :way |
		#(false true) do: [ :inAScope |
			log := OrderedCollection new.
			self assert: #left equals: (self class
				leaveBy: way
				from: (self class nested: [ Notification signal. log add: #afterTheSignal ] inAScope: inAScope)
				returningAfter: log).
			self assert: #(#asked) asArray equals: log asArray.
			log := OrderedCollection new.
			self assert: #KeyNotFound equals: (self class
				leaveBy: way
				from: [ :leaving | log add: (self class
					returnWithin: [ (self class nested: [ Notification signal ] inAScope: inAScope) value: leaving ]
					from: Notification
					noting: log) ]
				handling: [ :e | log add: #asked. e return: nil ]
				noting: log).
			self assert: #(#handler 8 #cleanupWentOn) asArray equals: log asArray ] ]
]

{ #category : #'tests - a task scope' }
ConformanceFailureExitTest >> testAnErrorOfAHandlerOutsideEndsWhatItsBlockHadSetUp [
	<conforms: 'F-34.3-905'>
	"§10.8: 'An Error that a handler outside the scope raises while it handles a signal of the body, and that no handler
	within its block accepts, makes the body fail (§5.5.5). The handlers and restarts that the block of this handler
	has established have then ended as well.' If the block leaves with return: instead, they apply, and an Error that
	it handles itself changes nothing. It is the same whether the signal is the body's or that of a cleanup block of
	its failure: 'So do those that a cleanup block of the body, or the block of a handler outside the scope,
	establishes after the exit has begun.' Where that handler completes, the transfer is replaced."
	#(false true) do: [ :failing | | run |
		run := [ :aBlock :aCompletion | | log answer |
			log := OrderedCollection new.
			answer := [ [ [ TaskScope run: [ :scope |
				failing ifTrue: [ [ KeyNotFound signal ] ensure: [ ConformanceResumableSignal signal ] ].
				ConformanceResumableSignal signal ] ]
				on: ConformanceResumableSignal
				do: [ :e |
					[ [ [ aBlock value: e ] ensure: [
						log add: Notification signal.
						[ Error signal ] on: Error do: [ :other |
							log add: ((other hasRestart: #ofTheBlock) ifTrue: [ #visible ] ifFalse: [ #notVisible ]).
							other return: nil ] ] ]
								withRestart: #ofTheBlock do: [ nil ] ]
									on: Notification
									do: [ :n | log add: #within. aCompletion value: n ].
					#afterwards ] ]
										on: Notification
										do: [ :n | log add: #around. n resume: 3 ] ]
											on: ScopeFailure
											do: [ :e | e return: e cause class name asSymbol ].
			{ answer. log asArray } ].
		self
			assert: { #ZeroDivide. #(#around 3 #notVisible) asArray }
			equals: (run value: [ :e | ZeroDivide signal ] value: [ :n | n resume: 2 ]).
		self
			assert: { #left. #(#within 2 #visible) asArray }
			equals: (run value: [ :e | e return: #left ] value: [ :n | n resume: 2 ]).
		self
			assert: { #left. #(#within 2 #visible) asArray }
			equals: (run
				value: [ :e |
					[ ZeroDivide signal ] on: ZeroDivide do: [ :other | other return: nil ].
					e return: #left ]
				value: [ :n | n resume: 2 ]).
		self
			assert: { #afterwards. #(#within) asArray }
			equals: (run value: [ :e | e return: #left ] value: [ :n | n return: nil ]) ]
]

{ #category : #'tests - a task scope' }
ConformanceFailureExitTest >> testAHandlerOutsideTheScopeLeavesInThreeWays [
	<conforms: 'F-34.3-835'>
	"§10.8: 'A handler that the owner established outside the scope may accept a signal that a cleanup block of
	the body raises.' Its return:, its restart and its ^ replace the failure of the body alike."
	{ #return -> #completed. #restart -> #restarted. #nonLocalReturn -> #returned } do: [ :row |
		self assert: row value equals: (self class answerACleanupBy: row key) ].
	self assert: 0 equals: (self arrivalsAt: #notSeen)
]

{ #category : #'tests - a task scope' }
ConformanceFailureExitTest >> testAHandlerOutsideTheScopeReturns [
	"§10.8: 'A non-local return that this handler performs is a transfer of the handler and not of the cleanup
	block. It is performed as return: and a restart transfer are', whatever in the handler performs it, and
	whether the signal has come to it directly or was forwarded. The other cleanup block of the body runs
	once, and its own ^ is not performed. A second ^ in a cleanup block of the handler does not replace the
	first; up to 0.10.0 it did (testNoReturnReplacesATransferThatLeavesAFailingBody)."
	#(#direct #nested #fromBefore #innerHandler #ownCleanup #ownCleanupSignals #afterItsMethod #inAScope) do: [ :way |
		#(#signal #pass #outer) do: [ :signal |
			#(#nothing #return) do: [ :action |
				self assert: (way == #ownCleanup ifTrue: [ #first ] ifFalse: [ #returned ]) equals: (self class
					returnBy: way
					from: [ self class failWith: #running signalling: signal then: action ]) ] ] ].
	self assert: 48 equals: (self arrivalsAt: #second).
	self assert: 0 equals: (self arrivalsAt: #afterTheSignal)
]

{ #category : #'tests - a task scope' }
ConformanceFailureExitTest >> testSuchAReturnWaitsForTheChildren [
	<conforms: 'F-34.3-837'>
	"§10.8: 'it takes effect after the settlement of the scope, unless a child failure replaces it'. A failure of
	a cleanup block of the body on its way replaces it too, and no handler of the body is asked."
	#(#none #finished #waiting #running #cancelled) do: [ :child |
		self assert: #returned equals: (self class
			returnBy: #direct
			from: [ self class failWith: child signalling: #signal then: #nothing ]) ].
	self assert: { nil. #(#KeyNotFound) asArray } equals: ([ self class
		returnBy: #direct
		from: [ self class failWith: #failing signalling: #signal then: #nothing ] ]
			on: ScopeFailure
			do: [ :e | e return: { e cause. (e failures collect: [ :each | each className ]) asArray } ]).
	self assert: #KeyNotFound equals: ([ self class
		returnBy: #direct
		from: [ self class failWith: #running signalling: #signal then: #signal ] ]
			on: ScopeFailure
			do: [ :e | e return: e cause class name asSymbol ]).
	self assert: 0 equals: (self arrivalsAt: #handlerRan)
]

{ #category : #'tests - a task scope' }
ConformanceFailureExitTest >> testAReturnOfTheCleanupsOwnHandlerIsNotPerformed [
	<conforms: 'F-34.3-835'>
	"The handler was set up inside the cleanup block, so its ^ is the block's, also when a handler outside has
	been asked in between and has resumed. The failure goes on."
	| ended |
	ended := [ [ self class returnByAnInnerHandlerAfterOuter ] on: ConformanceResumableSignal do: [ :e | e resume: #resumed ] ]
		on: ScopeFailure
		do: [ :e | e return: e cause class name asSymbol ].
	self assert: #ZeroDivide equals: ended.
	self assert: 1 equals: (self arrivalsAt: #cameBack)
]

{ #category : #'tests - a task scope' }
ConformanceFailureExitTest >> testTheExceptionSelectorOfAHandlerOutsideReturns [
	<conforms: 'F-34.3-909'>
	"§10.8: 'A non-local return that this handler performs, in its block or while its exception selector decides whether
	it handles the signal, is a transfer of the handler and not of the cleanup block.' So the selector's ^ does what
	that of the block does, whatever in it performs the ^ and on whatever way the question has come to it, isNested
	among them. Up to 0.11.0 it ended the cleanup block, and the scope failed."
	#(#direct #nested #fromBefore #innerHandler #innerSelector #ownCleanup #ownCleanupSignals #afterItsMethod #inAScope)
		do: [ :way |
			#(#signal #pass #outer #defaultAction #inAScope #isNested) do: [ :signal |
				#(#nothing #return) do: [ :action |
					(signal == #isNested ifTrue: [ #(true) ] ifFalse: [ #(true false) ]) do: [ :asked |
						self assert: (way == #ownCleanup ifTrue: [ #first ] ifFalse: [ #returned ]) equals: (self class
							returnBy: way
							from: [ self class failWith: #running signalling: signal then: action ]
							asked: asked) ] ] ] ].
	self assert: 198 equals: (self arrivalsAt: #second).
	self assert: 0 equals: (self arrivalsAt: #afterTheSignal)
]

{ #category : #'tests - a task scope' }
ConformanceFailureExitTest >> testAReturnOfASelectorOfTheCleanupBlockIsNotPerformed [
	<conforms: 'F-34.3-909'>
	"'and where the handler is established within the cleanup block instead, and the return leaves that block: the return
	not performed, and the scope failure signaled'. One that stays in a method which the block has called is performed."
	#(#signal #pass #outer #defaultAction #inAScope #isNested) do: [ :each |
		self assert: #ZeroDivide equals: ([ self class returnBySelectorsOfTheCleanup: each ]
			on: ScopeFailure
			do: [ :e | e return: e cause class name asSymbol ]) ].
	self assert: 6 equals: (self arrivalsAt: #asked).
	self assert: 6 equals: (self arrivalsAt: #second).
	self assert: 0 equals: (self arrivalsAt: #afterwards).
	self assert: #ZeroDivide equals: ([ TaskScope run: [ :scope | [ ZeroDivide signal ] ensure: [
		self class note: (self class returnBy: #direct from: [ self class signalBy: #signal ] asked: true) ] ] ]
			on: ScopeFailure
			do: [ :e | e return: e cause class name asSymbol ]).
	self assert: 1 equals: (self arrivalsAt: #returned)
]

{ #category : #'tests - a task scope' }
ConformanceFailureExitTest >> testTheAnswerOfHandlesIsNoSuchReturn [
	"A ^ in the method handles: answers the question, and so does one in a block of that method. The handler then takes
	the signal, or the next one is asked."
	{ ConformanceResumableSignal -> #completed. Warning -> #next } do: [ :row |
		self assert: row value equals: ([ [ TaskScope run: [ :scope |
			[ ZeroDivide signal ] ensure: [ ConformanceResumableSignal signal. self class note: #afterTheSignal ] ] ]
				on: (ConformanceSelectingBlock selecting: [ :e |
					(self class found: e class in: { row key }) ~~ #missing ])
				do: [ :e | e return: #completed ] ]
					on: ConformanceResumableSignal
					do: [ :e | e return: #next ]) ].
	self assert: 0 equals: (self arrivalsAt: #afterTheSignal)
]

{ #category : #'tests - a task scope' }
ConformanceFailureExitTest >> testAReturnOfASelectorWaitsForTheChildren [
	"As testSuchAReturnWaitsForTheChildren: 'it takes effect after the settlement of the scope, unless a child failure
	replaces it', and so does a failure of another cleanup block of the body."
	#(#none #finished #waiting #running #cancelled) do: [ :child |
		self assert: #returned equals: (self class
			returnBy: #direct
			from: [ self class failWith: child signalling: #signal then: #nothing ]
			asked: true) ].
	self assert: { nil. #(#KeyNotFound) asArray } equals: ([ self class
		returnBy: #direct
		from: [ self class failWith: #failing signalling: #signal then: #nothing ]
		asked: true ]
			on: ScopeFailure
			do: [ :e | e return: { e cause. (e failures collect: [ :each | each className ]) asArray } ]).
	self assert: #KeyNotFound equals: ([ self class
		returnBy: #direct
		from: [ self class failWith: #running signalling: #signal then: #signal ]
		asked: true ]
			on: ScopeFailure
			do: [ :e | e return: e cause class name asSymbol ]).
	self assert: 0 equals: (self arrivalsAt: #handlerRan)
]

{ #category : #'tests - a task scope' }
ConformanceFailureExitTest >> testAReturnOfASelectorAndTransactions [
	"As testSuchAReturnAndTransactions for the block of a handler: the ^ commits a transaction that the selector has
	entered (§18.4). One that the signal has left is lost (§18.2)."
	| cell |
	cell := SharedStorage size: 2 initial: #before.
	self assert: #returned equals: (self class returnBy: #direct from: [
		TaskScope run: [ :scope | [ ZeroDivide signal ] ensure: [ Transaction atomic: [
			cell at: 1 put: #tentative.
			self class signalBy: #pass ] ] ] ] asked: true).
	self assert: #before equals: (cell at: 1).
	self assert: #returned equals: (self class commitIn: cell byAHandlerOf: [
		self class failWith: #running signalling: #signal then: #return ] asked: true).
	self assert: #written equals: (cell at: 2)
]

{ #category : #'tests - a task scope' }
ConformanceFailureExitTest >> testNoSelectorKeepsATransaction [
	"§18.4: nothing that a cleanup block of the abortive exit does keeps the transaction. A handler from before is not
	asked. The ^ of a selector within the cleanup block, also of one around a nested transaction there, is not performed:
	it ends the block, and the transaction is abandoned."
	| cell |
	cell := SharedStorage size: 1 initial: #before.
	{ #fromBefore -> #(0 1). #within -> #(1 1). #aroundALayer -> #(2 1) } do: [ :row |
		self assert: #ZeroDivide equals: ([ Transaction atomic: [
			cell at: 1 put: #tentative.
			self class tryToKeep: [ ZeroDivide signal ] by: row key ] ]
				on: Exception
				do: [ :e | e return: e class name asSymbol ]).
		self assert: #before equals: (cell at: 1).
		self assert: row value asArray equals: { self arrivalsAt: #asked. self arrivalsAt: #wentOn } ].
	self assert: 0 equals: (self arrivalsAt: #askedFromBefore)
]

{ #category : #'tests - a task scope' }
ConformanceFailureExitTest >> testNoSelectorKeepsACancelledProcess [
	"§8.3: the same in the cleanup block of a cancellation."
	{ #fromBefore -> #(0 1). #within -> #(1 1). #aroundAScope -> #(2 1) } do: [ :row | | how began task |
		how := row key.
		began := SharedStorage size: 1 initial: 0.
		task := Task execute: [ ConformanceFailureExitTest
			tryToKeep: [ began at: 1 put: 1. [ true ] whileTrue: [ Processor yield ] ]
			by: how ].
		self class waitForFlag: began.
		task cancel.
		self assert: task observation awaitOutcome isCancelled.
		self assert: row value asArray equals: { self arrivalsAt: #asked. self arrivalsAt: #wentOn } ].
	self assert: 0 equals: (self arrivalsAt: #askedFromBefore)
]

{ #category : #'tests - a process' }
ConformanceFailureExitTest >> testNoHandlerOutsideReturnsWhereTheProcessEnds [
	"§5.4: the handlers from before have ended, so the one outside is not asked for the cleanup block's signal,
	and its ^ does not arise."
	self assert: { #failed. #ZeroDivide } equals: (self endOf: [
		ConformanceFailureExitTest returnBy: #direct from: [
			[ ZeroDivide signal ] ensure: [
				ConformanceResumableSignal signal.
				ConformanceFailureExitTest note: #wentOn ] ] ]).
	self assert: 1 equals: (self arrivalsAt: #wentOn)
]

{ #category : #'tests - a task scope' }
ConformanceFailureExitTest >> testSuchAReturnThroughSeveralScopes [
	"Each failing body decides for itself. Out of a scope around, whose body has not failed, the return is one
	like any other. A handler that a cleanup block of the scope around has set up belongs to that block: its ^
	leaves the inner scope, and ends the block without leaving it."
	self assert: #returned equals: (self class returnBy: #direct from: [
		TaskScope run: [ :outer |
			outer fork: [ 5 ].
			self class failWith: #running signalling: #signal then: #nothing ] ]).
	self assert: #(#returned 5) asArray equals: (TaskScope run: [ :outer | | child |
		child := outer fork: [ 5 ].
		{ self class returnBy: #direct from: [ self class failWith: #running signalling: #signal then: #nothing ].
			child value } ]).
	self assert: #ZeroDivide equals: ([ self class failTheOuterBody ]
		on: ScopeFailure
		do: [ :e | e return: e cause class name asSymbol ]).
	self assert: 1 equals: (self arrivalsAt: #returned).
	self assert: 0 equals: (self arrivalsAt: #afterTheReturn).
	self assert: 1 equals: (self arrivalsAt: #outerSecond)
]

{ #category : #'tests - a task scope' }
ConformanceFailureExitTest >> testSuchAReturnAndTransactions [
	"A signal that leaves a transaction of the cleanup block has left it for good (§18.2), and the handler's ^
	is performed. One out of a transaction that the handler has entered commits it, as every ^ does (§18.4)."
	| cell |
	cell := SharedStorage size: 2 initial: #before.
	self assert: #returned equals: (self class returnBy: #direct from: [
		TaskScope run: [ :scope | [ ZeroDivide signal ] ensure: [ Transaction atomic: [
			cell at: 1 put: #tentative.
			self class signalBy: #pass ] ] ] ]).
	self assert: #before equals: (cell at: 1).
	self assert: #returned equals: (self class commitIn: cell byAHandlerOf: [
		self class failWith: #running signalling: #signal then: #return ]).
	self assert: #written equals: (cell at: 2)
]

{ #category : #'tests - a task scope' }
ConformanceFailureExitTest >> testAHandlerOutsideForwardsAfterItsSignalHasEnded [
	"§5.5.5, §5.5.6: nobody takes the exception, and its default action answers for a signal that the second failure
	has ended. CannotReturn, where the exception is forwarded. Where it has left a transaction on the way, that
	one's expression signals TransactionFailure whatever has become of the signal (§18.2). The body fails with
	that, or goes on failing where the handler takes it."
	{ Notification. ConformanceResumableSignal } do: [ :class |
		#(#pass #outer #outerBefore) do: [ :way |
			#(#nothing #transaction #layer #further) do: [ :nest | | cell run |
				cell := SharedStorage size: 2 initial: #before.
				run := [ :catching | self class forward: class by: way leaving: nest with: cell catching: catching ].
				self assert: #(#failed #ScopeFailure) asArray equals: (self endOf: [
					ConformanceFailureExitTest forward: class by: way leaving: nest with: cell catching: false ]).
				self
					assert: (nest == #nothing ifTrue: [ #CannotReturn ] ifFalse: [ #TransactionFailure ])
					equals: ([ run value: false ] on: ScopeFailure do: [ :e | e return: e cause class name asSymbol ]).
				self
					assert: (nest == #further ifTrue: [ #TransactionFailure ] ifFalse: [ #KeyNotFound ])
					equals: ([ run value: true ] on: ScopeFailure do: [ :e | e return: e cause class name asSymbol ]).
				self
					assert: ((nest == #nothing or: [ nest == #further and: [ way ~~ #outerBefore ] ])
						ifTrue: [ #tentative ]
						ifFalse: [ #before ])
					equals: (cell at: 1).
				self assert: #before equals: (cell at: 2) ] ] ].
	self assert: 72 equals: (self arrivalsAt: #first).
	self assert: 72 equals: (self arrivalsAt: #second).
	"The handler further out takes the first outer as well, and that does not come back out of its transaction."
	self assert: 18 equals: (self arrivalsAt: #cameBack).
	self assert: 18 equals: (self arrivalsAt: #caught).
	self assert: 0 equals: (self arrivalsAt: #wentOn)
]

{ #category : #'tests - a task scope' }
ConformanceFailureExitTest >> testAnEarlierSignalDoesNotStandInForTheOneThatHasEnded [
	"§5.5.5: a resumption and the value of a pass go to 'the signal that the handler handles'. The scope's failure
	has ended that one. An earlier signal of the same exception, which another handler handles, is still active
	outside the scope, and does not take its place: the failure is not lost. After pass the handler has that
	earlier signal, and goes on with it. return: needs no signal. The sixth leaves a transaction (§18.2)."
	| actions |
	actions := {
		[ :e | e pass ].
		[ :e | e outer ].
		[ :e | e resume: #back ].
		[ :e | e invokeRestart: #resume with: #back ].
		[ :e | e restarts ].
		[ :e | Transaction atomic: [ e pass ] ].
		[ :e | Transaction atomic: [ e resume: #back ] ].
		[ :e | e resignalAs: Warning new ] }.
	#(#signal #outer) do: [ :way |
		actions doWithIndex: [ :each :i |
			self
				assert: (i = 6 ifTrue: [ #TransactionFailure ] ifFalse: [ #CannotReturn ])
				equals: ([ self class signalAgainBy: way then: each ]
					on: ScopeFailure
					do: [ :e | e return: e cause class name asSymbol ]) ] ].
	self assert: 0 equals: (self arrivalsAt: #wentOn).
	self assert: #left equals: (self class signalAgainBy: #signal then: [ :e | e return: #left ]).
	self assert: nil equals: (self class signalAgainBy: #pass then: actions first).
	self assert: #TransactionFailure equals: ([ self class signalAgainBy: #pass then: (actions at: 6) ]
		on: ScopeFailure
		do: [ :e | e return: e cause class name asSymbol ]).
	#(3 4 7) do: [ :i | self assert: #back equals: (self class signalAgainBy: #pass then: (actions at: i)) ].
	self assert: 0 equals: (self arrivalsAt: #wentOn)
]

{ #category : #'tests - a task scope' }
ConformanceFailureExitTest >> testTheEarlierSignalIsTheExceptionsAgain [
	"§5.5.5: once the handler of the later signal has ended, however it did, the first handler has its own."
	| fails laters |
	fails := [ :e | self class failAndTry: [ e pass ] ].
	laters := {
		[ :e | e return: 1 ].
		[ :e | e resume: 1 ].
		[ :e | e outer. 1 ].
		[ :e | e retryUsing: [ 1 ] ].
		fails.
		[ :e | [ [ TaskScope run: [ :scope | [ ZeroDivide signal ] ensure: [ e signal ] ] ]
			on: ConformanceResumableSignal
			do: [ :third | self class failAndTry: [ third resume: 1 ] ] ]
				on: ScopeFailure
				do: [ :failure | failure return: 1 ] ] }.
	laters do: [ :each |
		self assert: #first equals: (self class signalAgainIn: each then: [ :e | e resume: #first ]).
		self assert: #first equals: (self class signalAgainIn: each then: [ :e | e return: #first ]).
		self assert: #first equals: (self class signalAgainIn: each then: [ :e | e outer. #first ]).
		self assert: nil equals: (self class signalAgainIn: each then: [ :e | e pass. #late ]) ].
	self assert: 24 equals: (self arrivalsAt: #firstGoesOn).
	self assert: 8 equals: (self arrivalsAt: #cannotReturn)
]

{ #category : #'tests - a task scope' }
ConformanceFailureExitTest >> testACleanupOfTheFirstHandlerHasTheEarlierSignal [
	"The handler of the later signal lies in the body and has ended with it, so that its cleanup block completes
	the first handler (§18.4); or it lies further out and leaves the first one, whose cleanup block then runs."
	#(#return #resume) do: [ :way |
		self assert: #first equals: ([ ConformanceResumableSignal signal ]
			on: ConformanceResumableSignal
			do: [ :e |
				TaskScope run: [ :scope | [ e signal ] on: ConformanceResumableSignal do: [ :later |
					[ KeyNotFound signal ] ifCurtailed: [
						way == #return ifTrue: [ e return: #first ] ifFalse: [ e resume: #first ] ] ] ].
				#late ]) ].
	self assert: #first equals: ([ [ ConformanceResumableSignal signal ]
		on: ConformanceResumableSignal
		do: [ :e |
			[ TaskScope run: [ :scope | [ ZeroDivide signal ] ensure: [ e signal ] ] ] ensure: [ e resume: #first ] ] ]
				on: ConformanceResumableSignal
				do: [ :e | e return: #left ])
]

{ #category : #'tests - a task scope' }
ConformanceFailureExitTest >> testNoReturnReplacesATransferThatLeavesAFailingBody [
	"§10.8: a handler or a restart has decided how to go on. A ^ does not replace that if it leaves a cleanup
	block that the transfer unwinds within the scope, whether the block performs it or a handler that was set
	up within it: in the body's cleanup block, in a scope that this one has opened, in the handler's own block.
	The return of a handler outside is a transfer of that handler, and so is that of one which the handler has
	set up in its own block around the cleanup block, unless it stands in another cleanup block that the transfer
	unwinds. Further out no body is failing any more, and a ^ that stays in a method is the method's. It is the same
	for the ^ of an exception selector as for that of its handler's block, whichever of the two transfers it is."
	| cases |
	cases := {
		#directly -> #first.
		#byAHandlerWithin -> #first.
		#byASelectorWithin -> #first.
		#inAScope -> #first.
		#inAScopeByAHandlerWithin -> #first.
		#byAHandlerAround -> #first.
		#ofTheHandler -> #first.
		#ofTheHandlerByOneWithin -> #first.
		#ofTheHandlerInACleanup -> #first.
		#inATransaction -> #first.
		#inAMethod -> #first.
		#ofTheHandlerByOneAround -> #late.
		#ofTheHandlerByASelectorAround -> #late.
		#ofTheHandlerByOneAroundInABlock -> #late.
		#anotherSignal -> #late.
		#outsideTheScope -> #late.
		#fails -> #KeyNotFound }.
	#(#hat #return #restart #asked) do: [ :way |
		self
			assert: cases asArray
			equals: (cases collect: [ :each | each key ->
				([ self class leaveBy: way past: each key failing: true ]
					on: ScopeFailure
					do: [ :e | e return: e cause class name asSymbol ]) ]) asArray ].
	self assert: 60 equals: (self arrivalsAt: #tried).
	self assert: 4 equals: (self arrivalsAt: #two).
	self assert: 4 equals: (self arrivalsAt: #around)
]

{ #category : #fixtures }
ConformanceFailureExitTest class >> failTheInnerBody: aCase signalling: aClass noting: aLog [
	"The body of a scope fails. Its first cleanup block chooses the restart #out, but not in the case #noRestart. The
	second one signals an aClass, and a third one remains."
	^ TaskScope run: [ :inner |
		[ [ [ KeyNotFound signal ] ensure: [
			aLog add: #innerFirst.
			aCase == #noRestart ifFalse: [
				[ Warning signal ] on: Warning do: [ :e | e invokeRestart: #out ] ] ] ]
					ensure: [ aLog add: #innerSecond. aClass new signal. aLog add: #afterTheSignal ] ]
						ensure: [ aLog add: #innerThird ] ]
]

{ #category : #fixtures }
ConformanceFailureExitTest class >> failTheInnerBodyAgain: aCase signalling: aClass noting: aLog [
	"The first cleanup block of a failing body chooses the restart #out. The second one raises an Error that nothing in
	it handles, so the body fails with that instead of being left. Then an aClass is signaled: by a cleanup block within
	the second one, or by the third one in the case #failsBefore. In the case #failsAtLast the body itself chooses the
	restart, and that Error is its first failure."
	| choosing signalling |
	choosing := [ [ Warning signal ] on: Warning do: [ :e | e invokeRestart: #out ] ].
	signalling := [ aLog add: #signals. aClass new signal. aLog add: #afterTheSignal ].
	^ TaskScope run: [ :inner |
		[ [ [ aCase == #failsAtLast
			ifTrue: choosing
			ifFalse: [ [ KeyNotFound signal ] ensure: [ aLog add: #innerFirst. choosing value ] ] ]
				ensure: [
					aLog add: #innerSecond.
					[ InvalidArgument signal ] ensure: [ aCase == #failsBefore ifFalse: signalling ] ] ]
						ensure: [ aLog add: #innerThird. aCase == #failsBefore ifTrue: signalling ] ]
							ensure: [ aLog add: #innerFourth ] ]
]

{ #category : #fixtures }
ConformanceFailureExitTest class >> returnWithin: aBlock from: aClass noting: aLog [
	"The home of the ^ is this activation."
	aBlock on: aClass do: [ :e | aLog add: #handler. ^ 8 ].
	^ 9
]

{ #category : #fixtures }
ConformanceFailureExitTest class >> failTwoBodies: aCase signalling: aClass noting: aLog [
	"The body of a scope fails, and in its first cleanup block that of an inner one. A handler between the two takes what
	the inner one signals, and returns with ^: out of the outer cleanup block, but in the case #within only to a method
	that this block has called. The restart lies outside both scopes, in the case #targetWithin in that block."
	| restarting failing handling |
	restarting := [ :aBlock | aBlock withRestart: #out do: [ aLog add: #restart. 5 ] ].
	failing := (#(#failsAround #failsBefore #failsAtLast) includes: aCase)
		ifTrue: [ [ self failTheInnerBodyAgain: aCase signalling: aClass noting: aLog ] ]
		ifFalse: [ [ self failTheInnerBody: aCase signalling: aClass noting: aLog ] ].
	handling := [ failing on: aClass do: [ :e | aLog add: #handler. ^ 8 ] ].
	^ restarting value: [ TaskScope run: [ :outer |
		[ [ ZeroDivide signal ] ensure: [
			aLog add: #outerFirst.
			aCase == #within
				ifTrue: [ aLog add: (self returnWithin: failing from: aClass noting: aLog) ]
				ifFalse: [ aCase == #targetWithin ifTrue: [ restarting value: handling ] ifFalse: handling ].
			aLog add: #outerWentOn ] ]
				ensure: [ aLog add: #outerSecond ] ] ]
]

{ #category : #fixtures }
ConformanceFailureExitTest class >> endOfTwoBodies: aCase signalling: aClass [
	"What the expression answers, or the class of the cause of its ScopeFailure, and what has run, in order."
	| log answer |
	log := OrderedCollection new.
	answer := [ self failTwoBodies: aCase signalling: aClass noting: log ]
		on: ScopeFailure
		do: [ :e | e return: e cause class name asSymbol ].
	^ { answer. log asArray }
]

{ #category : #'tests - a task scope' }
ConformanceFailureExitTest >> testARestartLeavesTwoFailingBodiesWithAHandlerBetween [
	<conforms: 'F-34.3-870'>
	"§10.8: the restart leaves both scopes. The handler lies within the cleanup block of the outer body, and its return
	cannot leave that one: it is not performed and does not take the place of the restart. A return to a method that
	this cleanup block has called is performed: the restart has been replaced, and the outer body goes on failing. An
	Error, in contrast, takes the place of the restart before any handler is asked, and the inner scope fails."
	{ Warning. ConformanceSignallingException } do: [ :class |
		self
			assert: { 5. #(#outerFirst #innerFirst #innerSecond #handler #innerThird #outerSecond #restart) asArray }
			equals: (self class endOfTwoBodies: #leaving signalling: class).
		self
			assert: {
				#ZeroDivide.
				#(#outerFirst #innerFirst #innerSecond #handler #innerThird 8 #outerWentOn #outerSecond) asArray }
			equals: (self class endOfTwoBodies: #within signalling: class) ].
	self
		assert: { #ScopeFailure. #(#outerFirst #innerFirst #innerSecond #innerThird #outerSecond) asArray }
		equals: (self class endOfTwoBodies: #leaving signalling: InvalidArgument)
]

{ #category : #'tests - a task scope' }
ConformanceFailureExitTest >> testAFailureReplacesTheRestartBeforeAHandlerBetweenReturns [
	<conforms: 'F-34.3-910'>
	"§10.8: 'Where the failure of a body that the earlier transfer was leaving has replaced that transfer in the
	meantime, the cleanup block that the return leaves ends as a whole instead, and the exit of the failing body to which
	that cleanup block belongs continues with the failure of that body.' Up to 0.11.0 the restart was chosen all the same
	where the cleanup block that signals lies within the one that raised the Error."
	{ Warning. ConformanceSignallingException } do: [ :class |
		self
			assert: {
				#ZeroDivide.
				#(#outerFirst #innerFirst #innerSecond #signals #handler #innerThird #innerFourth #outerSecond) asArray }
			equals: (self class endOfTwoBodies: #failsAround signalling: class).
		self
			assert: {
				#ZeroDivide.
				#(#outerFirst #innerFirst #innerSecond #innerThird #signals #handler #innerFourth #outerSecond) asArray }
			equals: (self class endOfTwoBodies: #failsBefore signalling: class).
		self
			assert: {
				#ZeroDivide.
				#(#outerFirst #innerSecond #signals #handler #innerThird #innerFourth #outerSecond) asArray }
			equals: (self class endOfTwoBodies: #failsAtLast signalling: class) ]
]

{ #category : #fixtures }
ConformanceFailureExitTest class >> takeOverTwice: aWay inAScope: aBoolean leaving: aBlock noting: aLog [
	"A handler outside takes the Warning and leaves. The first cleanup block on its way signals a Notification, and the
	handler here takes over with 5. What the next cleanup block does then: nothing, a ^ of its own, or a signal whose
	handler performs the ^. The home of the ^ 9 is this activation."
	| body |
	body := [ [ Warning signal ] ensure: [
		[ Notification signal ] ensure: [
			aLog add: #cleanup.
			aWay == #returns ifTrue: aBlock.
			aWay == #returnsWithin ifTrue: [ ^ 9 ].
			(aWay beginsWith: 'signals') ifTrue: [ ConformanceSignallingException new signal ].
			aLog add: #cleanupEnded ] ] ].
	^ [ (aBoolean ifTrue: [ [ TaskScope run: [ :scope | body value ] ] ] ifFalse: [ body ])
		on: Notification
		do: [ :e | aLog add: #within. e return: 5 ] ]
			on: ConformanceSignallingException
			do: [ :e | aWay == #signalsWithin ifTrue: [ ^ 9 ]. aBlock value ]
]

{ #category : #fixtures }
ConformanceFailureExitTest class >> takeOverTwice: aWay inAScope: aBoolean noting: aLog [
	"In a cleanup block of a failing body. The home of the ^ 8 lies outside the scope."
	^ [ TaskScope run: [ :outer |
		[ [ ZeroDivide signal ] ensure: [
			aLog add: (self takeOverTwice: aWay inAScope: aBoolean leaving: [ ^ 8 ] noting: aLog).
			aLog add: #wentOn ] ]
				ensure: [ aLog add: #further ] ] ]
		on: Warning
		do: [ :e | aLog add: #outside. e return: #left ]
]

{ #category : #'tests - a task scope' }
ConformanceFailureExitTest >> testATransferThatAHandlerHasReplacedDoesNotComeBack [
	"§10.8: a handler that the cleanup block has established completes, and 'the transfer is replaced, and the exit
	continues with the failure of the body when that cleanup block completes'. So the ^ of a later cleanup block meets the
	transfer of that handler, which does not leave the failing body: it replaces it 'as usual', and it is held only by the
	cleanup block of the failing body, where it leaves that."
	#(true false) do: [ :inAScope |
		{ #nothing -> #(#outside #within #cleanup #cleanupEnded 5 #wentOn #further).
		#returns -> #(#outside #within #cleanup #further).
		#returnsWithin -> #(#outside #within #cleanup 9 #wentOn #further).
		#signals -> #(#outside #within #cleanup #further).
		#signalsWithin -> #(#outside #within #cleanup 9 #wentOn #further) } do: [ :each |
			| log |
			log := OrderedCollection new.
			self assert: #ZeroDivide equals: ([ self class takeOverTwice: each key inAScope: inAScope noting: log ]
				on: ScopeFailure
				do: [ :e | e return: e cause class name asSymbol ]).
			self assert: each value asArray equals: log asArray ] ]
]

{ #category : #'tests - a task scope' }
ConformanceFailureExitTest >> testAReturnBetweenTwoFailingBodiesWithoutARestartOutOfBoth [
	"The limit of the last test: no transfer leaves the outer scope. The restart lies within the cleanup block of the
	outer body, or the inner body only fails. The return leaves the inner scope and ends that cleanup block, and the
	outer body goes on failing."
	#(#targetWithin #noRestart) do: [ :case |
		self
			assert: { #ZeroDivide. #(#outerFirst #innerFirst #innerSecond #handler #innerThird #outerSecond) asArray }
			equals: (self class endOfTwoBodies: case signalling: Warning) ]
]

{ #category : #fixtures }
ConformanceFailureExitTest class >> returnFromACleanup: aCase noting: aLog [
	"A cleanup block with a nested one in it, which signals a Warning. A handler around the nested one returns 8 with ^,
	out of both; the last line of the outer one is still to come. Whose cleanup block it is: in the case #ofTheHandler
	that of a handler outside a failing scope, run by this handler's ^ #first; in the case #begunWithin the same, but
	the ^ #first begins in it; in the case #onlyFailing that of the failing body; in the case #left too, while the
	handler outside leaves the scope with return: #outside."
	| cleaning |
	cleaning := [ :aBlock |
		[ aBlock ensure: [ aLog add: #signals. Warning signal. aLog add: #afterTheSignal ] ]
			on: Warning
			do: [ :e | aLog add: #handler. ^ 8 ].
		aLog add: #restOfTheCleanup ].
	^ [ TaskScope run: [ :scope |
		[ [ ZeroDivide signal ] ensure: [
			aLog add: #body.
			aCase == #onlyFailing ifFalse: [ ConformanceResumableSignal new signal ] ] ]
				ensure: [
					(aCase == #onlyFailing or: [ aCase == #left ]) ifTrue: [
						cleaning value: [ aLog add: #step ] ] ] ] ]
		on: ConformanceResumableSignal
		do: [ :e |
			aCase == #left ifTrue: [ e return: #outside ].
			aCase == #ofTheHandler ifTrue: [
				[ [ ^ #first ] ensure: [ cleaning value: [ aLog add: #step ] ] ] ensure: [ aLog add: #further ] ].
			[ [ aLog add: #own ] ensure: [ cleaning value: [ ^ #first ] ] ] ensure: [ aLog add: #further ] ]
]

{ #category : #fixtures }
ConformanceFailureExitTest class >> endOfACleanup: aCase [
	"As endOfTwoBodies:signalling:."
	| log answer |
	log := OrderedCollection new.
	answer := [ self returnFromACleanup: aCase noting: log ]
		on: ScopeFailure
		do: [ :e | e return: e cause class name asSymbol ].
	^ { answer. log asArray }
]

{ #category : #'tests - a task scope' }
ConformanceFailureExitTest >> testAReturnOutOfTheCleanupBlockOfAHandlerThatLeaves [
	<conforms: 'F-34.3-885'>
	"§10.8: the handler has decided to leave with #first. A return out of its cleanup block, by a handler within that,
	is not performed. The cleanup block ends as a whole, and a further one runs."
	self
		assert: { #first. #(#body #step #signals #handler #further) asArray }
		equals: (self class endOfACleanup: #ofTheHandler)
]

{ #category : #'tests - a task scope' }
ConformanceFailureExitTest >> testAReturnOutOfOtherCleanupBlocks [
	"The limits of the last test. A transfer that begins in the cleanup block doesn't run it, so the return replaces it.
	The cleanup block of the failing body ends as a whole too, whether the body only fails or is being left."
	self
		assert: { 8. #(#body #own #signals #handler #further) asArray }
		equals: (self class endOfACleanup: #begunWithin).
	self
		assert: { #ZeroDivide. #(#body #step #signals #handler) asArray }
		equals: (self class endOfACleanup: #onlyFailing).
	self
		assert: { #outside. #(#body #step #signals #handler) asArray }
		equals: (self class endOfACleanup: #left)
]

{ #category : #'tests - a task scope' }
ConformanceFailureExitTest >> testTheSameForHandlersThatPassTheSignalOn [
	"§10.8: 'It holds for the cleanup blocks of the handler whose transfer it is and of a handler that has passed the
	exception on to it with pass or outer.' And the return of a handler which one of these has established in its own
	block around the cleanup block replaces the transfer, unless it leaves another cleanup block that this unwinds. So
	it is for two handlers and for three, whichever has the cleanup block, and with scopes between them."
	| cases |
	cases := {
		#own -> #first.
		#ownInAScope -> #first.
		#byOneWithin -> #first.
		#byOneAroundAnother -> #first.
		#byOneAround -> #late.
		#byOneAroundAScope -> #late }.
	{ #plain -> #(#hat #return #retry #restart). #between -> #(#hat #return). #inner -> #(#retry #restart) } do: [ :nest |
		nest value do: [ :way |
			#((1 1) (1 2) (2 1) (2 2) (2 3)) do: [ :numbers |
				#(#pass #outer) do: [ :operation |
					self
						assert: cases asArray
						equals: (cases collect: [ :each | each key -> (self class
							leaveBy: way
							after: numbers first
							by: operation
							past: each key
							in: numbers last
							nest: nest key) ]) asArray ] ] ] ]
]

{ #category : #'tests - a task scope' }
ConformanceFailureExitTest >> testHandlersThatPassTheSignalOnWithoutSuchATransfer [
	"Where no body is failing, the later ^ replaces the earlier exit, that of a handler that has passed the signal on
	as well. And where nobody takes the signal, the body fails with it: that is no transfer, and a ^ in the cleanup
	block of such a handler does not bring the owner back."
	#(#pass #outer) do: [ :operation |
		#(1 2) do: [ :number |
			#(#own #byOneWithin #byOneAround) do: [ :each |
				self assert: #late equals: (self class
					leaveBy: #return after: 1 by: operation past: each in: number nest: #noFailure) ].
			{ #own -> #TestFailure. #byOneWithin -> #TestFailure. #byOneAround -> #KeyNotFound } do: [ :each |
				self assert: each value equals: ([ self class
					leaveBy: #nobody after: 1 by: operation past: each key in: number nest: #plain ]
						on: ScopeFailure
						do: [ :e | e return: e cause class name asSymbol ]) ] ] ]
]

{ #category : #'tests - a task scope' }
ConformanceFailureExitTest >> testTheSameReturnsWhereNoBodyFails [
	"The later ^ replaces the earlier exit as usual, but for that of a transaction which is being abandoned
	(§18.4). After a failure of the handler's own block the body fails again, and a ^ is no way out."
	#(#hat #return #restart) do: [ :way |
		#(#directly #byAHandlerWithin #inAScope #byAHandlerAround #ofTheHandler #ofTheHandlerByOneAround #outsideTheScope)
			do: [ :each |
				self assert: #late equals: (self class leaveBy: way past: each failing: false) ].
		self
			assert: (way == #hat ifTrue: [ #late ] ifFalse: [ #first ])
			equals: (self class leaveBy: way past: #inATransaction failing: false).
		#(true false) do: [ :failing |
			self
				assert: (way == #hat ifTrue: [ #KeyNotFound ] ifFalse: [ #first ])
				equals: ([ self class leaveBy: way past: #afterItsFailure failing: failing ]
					on: ScopeFailure
					do: [ :e | e return: e cause class name asSymbol ]) ] ]
]

{ #category : #'tests - a task scope' }
ConformanceFailureExitTest >> testSuchATransferInACleanupOfAnEndingProcess [
	"All of it within a cleanup block, of a failure that ends the process and of a cancellation (§5.4, §8.3): the
	handler belongs to that block, and so do its transfer and the ^ that does not replace it. The process ends
	as it would have. No handler from before is asked there, so no transfer of one can meet such a ^."
	| failed cancelled |
	failed := Task execute: [ [ ZeroDivide signal ] ensure: [
		ConformanceFailureExitTest noteTransfersOfAHandlerOutside ] ].
	self assert: #ZeroDivide equals: failed observation awaitOutcome failureDescription className.
	self assert: 9 equals: (self arrivalsAt: #first).
	cancelled := Task execute: [
		[ ConformanceFailureExitTest note: #spinning. [ true ] whileTrue: [ Processor yield ] ] ensure: [
			ConformanceFailureExitTest noteTransfersOfAHandlerOutside ] ].
	Checkpoint await: #spinning.
	cancelled cancel.
	self assert: cancelled observation awaitOutcome isCancelled.
	self assert: 18 equals: (self arrivalsAt: #first)
]

{ #category : #'tests - a task scope' }
ConformanceFailureExitTest >> testScopesInScopes [
	"Each scope has its own exit. The failure of the inner one is an error of the outer body, whose handlers
	are in force: one takes it, and the outer body goes on. Where none does, the outer body fails, and what it
	had set up ends for its own cleanup block."
	| inner |
	inner := [ TaskScope run: [ :scope |
		[ [ ZeroDivide signal ] ensure: [ KeyNotFound signal ] ]
			on: KeyNotFound
			do: [ :e | self class note: #handlerRan. e return: nil ] ] ].
	self assert: #outerWentOn equals: (TaskScope run: [ :scope |
		inner on: ScopeFailure do: [ :e | e return: nil ].
		#outerWentOn ]).
	self assert: #outerFailed equals: ([ TaskScope run: [ :scope |
		[ inner ensure: [ KeyNotFound signal ] ]
			on: KeyNotFound
			do: [ :e | self class note: #handlerRan. e return: nil ] ] ]
				on: ScopeFailure
				do: [ :e | e return: #outerFailed ]).
	self assert: 0 equals: (self arrivalsAt: #handlerRan)
]

{ #category : #'tests - a task scope' }
ConformanceFailureExitTest >> testAFailureForwardedOutOfAnInnerScope [
	"A handler of the outer body opens a scope and forwards its exception from there. The search for another
	handler ends at the outer scope, and yet it is the inner body that fails: the outer body takes its
	ScopeFailure and goes on, with the child that is running and with a new one. If a scope lies between, its
	body fails as well, by the ScopeFailure of the inner one."
	#(#pass #outer) do: [ :how | #(1 2) do: [ :depth | | go |
		go := SharedStorage size: 1 initial: 0.
		self assert: { #inner. false. 7. 8 } equals: (TaskScope run: [ :outer | | running taken later |
			running := outer fork: [ ConformanceFailureExitTest waitForFlag: go. 7 ].
			taken := [ ZeroDivide signal ] on: ZeroDivide do: [ :e |
				[ self class forward: e by: how outOf: depth ]
					on: ScopeFailure
					do: [ :failure |
						self assert: depth = 1 equals: failure cause == e.
						failure return: #inner ] ].
			go at: 1 put: 1.
			later := outer fork: [ 8 ].
			{ taken. outer isCancelled. running value. later value } ]) ] ].
	self assert: 6 equals: (self arrivalsAt: #cancelled).
	self assert: 0 equals: (self arrivalsAt: #notCancelled)
]

{ #category : #'tests - a task scope' }
ConformanceFailureExitTest >> testTheChildrenAreCancelledBeforeTheBodysCleanup [
	"§10.8, 'A body failure ... requests cancellation of unfinished children', whatever the exception is: as the
	unwinding begins, so that a cleanup block may wait for a child to end. The outer scope is asked when the
	unwinding goes on out of its body."
	#(#error #noError #pass #outer) do: [ :way |
		#(#wait #join #restart) do: [ :action | | outcome |
			outcome := [ ConformanceFailureExitTest failAnInnerBodyBy: way then: action ] future awaitOutcome.
			self
				assert: (action == #restart ifTrue: [ { #value. #transferred } ] ifFalse: [ { #failed. #ScopeFailure } ])
				equals: (self class endOf: outcome) ] ].
	self assert: 12 equals: (self arrivalsAt: #cancelled).
	self assert: 0 equals: (self arrivalsAt: #notCancelled).
	self assert: 12 equals: (self arrivalsAt: #innerAlone).
	self assert: (self arrivalsAt: #outerThen) >= 4
]

{ #category : #'tests - a task scope' }
ConformanceFailureExitTest >> testTheFailureOfABodyCancelsItsScopeAndNotItsOwner [
	<conforms: 'F-34.3-836'>
	<conforms: 'F-34.3-837'>
	"§10.8: 'A failure of the body cancels the scope as its owner would (§10.5). ... without an established
	child failure, the scope records Cancelled by its owner, and no cancelled child delivers cancellation to
	the owner. The failure of the body leaves the scope as the scope failure. Where a transfer replaces that
	failure, the transfer completes after settlement'. So the join returns and the rest of the block runs.
	Which children were unfinished when the body failed makes no difference. The scope's failure retains the
	cancellation of a child, and the owner's of the scope."
	{ ZeroDivide -> #ZeroDivide. TestFailure -> #TestFailure } do: [ :way |
		{ #running -> true. #finished -> false. #none -> false. #cancelled -> true } do: [ :row |
			self
				assert: { way value. #() asArray. row value }
				equals: (self class failABodyBy: way key with: row key then: #join) ].
		self
			assert: { way value. #() asArray }
			equals: ((self class failABodyBy: way key with: #waiting then: #join) copyFrom: 1 to: 2).
		#(#running #waiting #finished #none #cancelled) do: [ :child |
			#(#restart #completion) do: [ :action |
				self assert: #transferred equals: (self class failABodyBy: way key with: child then: action) ] ].
		#(#join #restart #completion) do: [ :action |
			self
				assert: { nil. #(#KeyNotFound) asArray. false }
				equals: (self class failABodyBy: way key with: #failing then: action) ] ].
	self assert: 10 equals: (self arrivalsAt: #cancelledByOwner)
]

{ #category : #'tests - a task scope' }
ConformanceFailureExitTest >> testAFailureThatAJoinDeliversInTheBody [
	"The body fails with what the join delivered; its cleanup block cannot go on from there."
	self assert: #scopeFailure equals: ([ TaskScope run: [ :scope |
		scope fork: [ ZeroDivide signal ].
		[ [ scope join ] ensure: [ KeyNotFound signal ] ]
			on: KeyNotFound
			do: [ :e | self class note: #handlerRan. e return: nil ] ] ]
				on: ScopeFailure
				do: [ :e | e return: #scopeFailure ]).
	self assert: 0 equals: (self arrivalsAt: #handlerRan)
]

{ #category : #'tests - a task scope' }
ConformanceFailureExitTest >> testAFailingBodyInTheCleanupOfACancellation [
	"§8.3, §10.8: the cleanup block takes the scope's failure, and the cancellation goes on. No handler of the
	body is asked, and none from before the cancellation."
	| task outcome |
	task := Task execute: [
		[ [ ConformanceFailureExitTest note: #spinning. [ true ] whileTrue: [ Processor yield ] ] ensure: [
			[ TaskScope run: [ :scope |
				[ [ ZeroDivide signal ] ensure: [ KeyNotFound signal ] ]
					on: KeyNotFound
					do: [ :e | ConformanceFailureExitTest note: #handlerRan. e return: nil ] ] ]
						on: ScopeFailure
						do: [ :e | ConformanceFailureExitTest note: #scopeFailure. e return: nil ] ] ]
							on: Error
							do: [ :e | ConformanceFailureExitTest note: #handlerRan. e return: nil ] ].
	Checkpoint await: #spinning.
	task cancel.
	outcome := task observation awaitOutcome.
	self assert: outcome isCancelled.
	self assert: 1 equals: (self arrivalsAt: #scopeFailure).
	self assert: 0 equals: (self arrivalsAt: #handlerRan)
]
