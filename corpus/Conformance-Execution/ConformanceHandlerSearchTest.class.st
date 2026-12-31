"Which handlers a signal reaches that a handler block raises (spec §5.5.5; ADR-040, question 7): those that the
block sets up, then those that enclose the on:do: of the running handler. The handlers between that on:do: and
the signal point have been passed over once and are not asked. The boundary of a task scope or a transaction
that lies between applies before a handler outside it is asked (§10.8, §18.2), and restarts are seen from the
signal point as ever (§5.5.3). What a default action signals is searched from the signal whose default action
it is. What an exception selector signals while it is asked, for a signal or by isNested, goes the way of a handler
block's signal. The last test has the signal that resume: concerns when the exception is in a later one.

A handler that must not be asked answers #between. Of the exceptions, inner is what the handler block takes and
outer what it signals; both are resumable, and nobody taking one is no error."
Class {
	#name : #ConformanceHandlerSearchTest,
	#superclass : #TestCase,
	#category : 'Conformance-Execution'
}

{ #category : #fixtures }
ConformanceHandlerSearchTest class >> inner [
	^ ConformanceAskedException answering: [ true ]
]

{ #category : #fixtures }
ConformanceHandlerSearchTest class >> between: aBlock handling: anotherBlock [
	"aBlock signals the inner exception. A handler for the other one lies between it and the handler that runs
	anotherBlock."
	^ [ aBlock on: Notification do: [ :e | e return: #between ] ] on: ConformanceAskedException do: anotherBlock
]

{ #category : #fixtures }
ConformanceHandlerSearchTest >> handling: aBlock [
	^ self class between: [ self class inner signal ] handling: aBlock
]

{ #category : #tests }
ConformanceHandlerSearchTest >> testTheHandlersBetweenAreNotAsked [
	"Not by a signal of the block, nor by one of a method it calls or of a transaction it has entered."
	self assert: #wentOn equals: (self handling: [ :e | Notification signal. #wentOn ]).
	self assert: #wentOn equals: (self handling: [ :e | #(1) do: [ :each | Notification signal ]. #wentOn ]).
	self assert: #wentOn equals: (self handling: [ :e |
		[ Notification signal ] on: ZeroDivide do: [ :other | other return: nil ].
		#wentOn ]).
	self assert: #outside equals: ([ [ [ self class inner signal ] on: ZeroDivide do: [ :e | e return: #between ] ]
		on: ConformanceAskedException
		do: [ :e | Transaction atomic: [ ZeroDivide signal ] ] ]
			on: ZeroDivide
			do: [ :e | e return: #outside ])
]

{ #category : #tests }
ConformanceHandlerSearchTest >> testTheHandlersOfTheBlockAndThoseAroundAreAsked [
	| log |
	log := OrderedCollection new.
	self assert: #own equals: (self handling: [ :e |
		[ Notification signal ] on: Notification do: [ :own | own return: #own ] ]).
	self assert: #around equals: ([ self handling: [ :e |
		[ Notification signal ] on: Notification do: [ :own | log add: #own. own pass ] ] ]
			on: Notification
			do: [ :around | log add: #around. around return: #around ]).
	self assert: #(#own #around) asArray equals: log asArray
]

{ #category : #tests }
ConformanceHandlerSearchTest >> testAHandlerBlockWithinAnother [
	"The handler for a Notification lies outside and signals in its turn. All handlers up to its on:do: are passed
	over, those that enclose the first running handler among them."
	| run |
	run := [ :outside |
		[ [ [ self class
			between: [ [ self class inner signal ] on: ZeroDivide do: [ :e | e return: #between ] ]
			handling: [ :e | Notification signal. #late ] ]
				on: ZeroDivide do: [ :e | e return: #between ] ]
					on: Notification
					do: [ :e | ZeroDivide signal ] ]
						on: outside
						do: [ :e | e return: #around ] ].
	self assert: #around equals: (run value: ZeroDivide)
]

{ #category : #tests }
ConformanceHandlerSearchTest >> testTheRestartsBetweenStayVisible [
	"§5.5.3: they are seen from the signal point."
	self assert: #restarted equals: ([
		self class
			between: [ [ self class inner signal ] withRestart: #inner do: [ #restarted ] ]
			handling: [ :e | Notification signal. #late ] ]
				on: Notification
				do: [ :e | e invokeRestart: #inner ])
]

{ #category : #tests }
ConformanceHandlerSearchTest >> testTheHandlerThatAForwardedExceptionReaches [
	"With pass and with outer it lies further out, and more handlers lie between."
	#(#pass #outer) do: [ :way |
		self assert: #wentOn equals: ([
			[ self handling: [ :e | way == #pass ifTrue: [ e pass ] ifFalse: [ e outer ] ] ]
				on: Notification do: [ :e | e return: #between ] ]
					on: ConformanceAskedException
					do: [ :e | Notification signal. e return: #wentOn ]) ]
]

{ #category : #tests }
ConformanceHandlerSearchTest >> testWhatIsNotTheHandlerBlockAsksAsBefore [
	"A cleanup block that runs as the handler leaves is not the handler's, nor is the code to which it returns:
	after retry, resume: and resignalAs:. A cleanup block within the handler block is."
	| again |
	self assert: #between equals: (self class
		between: [ [ self class inner signal ] ensure: [ Notification signal ] ]
		handling: [ :e | e return: #left ]).
	self assert: #left equals: (self handling: [ :e | [ e return: #left ] ensure: [ Notification signal ] ]).
	again := SharedStorage size: 1 initial: false.
	self assert: #between equals: (self class
		between: [ (again at: 1) ifTrue: [ Notification signal ] ifFalse: [ self class inner signal ] ]
		handling: [ :e | again at: 1 put: true. e retry ]).
	self assert: #between equals: (self class
		between: [ self class inner signal. Notification signal ]
		handling: [ :e | e resume: nil ]).
	self assert: #between equals: (self handling: [ :e | e resignalAs: Notification new ])
]

{ #category : #tests }
ConformanceHandlerSearchTest >> testABoundaryBetweenStillApplies [
	"§10.8: the handler lies outside a task scope and runs on top of its body, so an Error of its block fails the
	scope, and no handler outside is offered it. What is no Error passes the boundary and asks the handlers that
	enclose the on:do:."
	self assert: #ZeroDivide equals: ([ [ TaskScope run: [ :scope | self class inner signal ] ]
		on: ConformanceAskedException
		do: [ :e | ZeroDivide signal ] ]
			on: ZeroDivide do: [ :e | e return: #tooFar ]
			on: ScopeFailure do: [ :e | e return: e cause class name asSymbol ]).
	self assert: #around equals: ([ self class
		between: [ TaskScope run: [ :scope | self class inner signal ] ]
		handling: [ :e | Notification signal. #late ] ]
			on: Notification
			do: [ :e | e return: #around ])
]

{ #category : #tests }
ConformanceHandlerSearchTest >> testAHandlerThatOutlivesItsSignal [
	"§10.8: the scope fails again in the handler block, which ends the signal and not the handler. What a cleanup
	block of the handler signals still passes over the handlers between."
	| log |
	log := OrderedCollection new.
	self assert: #KeyNotFound equals: ([ self class
		between: [ TaskScope run: [ :scope | [ ZeroDivide signal ] ensure: [ self class inner signal ] ] ]
		handling: [ :e | [ KeyNotFound signal ] ensure: [ Notification signal. log add: #wentOn ] ] ]
			on: ScopeFailure
			do: [ :e | e return: e cause class name asSymbol ]).
	self assert: #(#wentOn) asArray equals: log asArray
]

{ #category : #tests }
ConformanceHandlerSearchTest >> testIsNestedAsksTheSameHandlers [
	"ANSI's isNested: whether a handler would be asked if the exception went on from here."
	| nested |
	nested := [ :e | [ Notification signal ] on: Notification do: [ :own | own return: own isNested ] ].
	self deny: (self handling: nested).
	self assert: ([ self handling: nested ] on: Notification do: [ :e | e return: #around ])
]

{ #category : #tests }
ConformanceHandlerSearchTest >> testTheScopeFailureReachesTheHandlerThatRaisedTheError [
	<conforms: 'F-34.3-843'>
	"§5.5.5, §10.8: the Error of the handler block makes the body fail. The scope failure is a signal of its own,
	where the scope was run, and the block has been unwound: it runs exactly twice, and its second error goes
	further out."
	| seen last |
	seen := OrderedCollection new.
	last := [ [ TaskScope run: [ :scope | Warning signal: 'w' ] ]
		on: Exception
		do: [ :e |
			seen add: e class name asSymbol -> (e class == ScopeFailure ifTrue: [ e cause messageText ]).
			self error: 'x' ] ]
				on: Error
				do: [ :e | e return: e messageText ].
	self assert: { #Warning -> nil. #ScopeFailure -> 'x' } equals: seen asArray.
	self assert: 'x' equals: last
]

{ #category : #tests }
ConformanceHandlerSearchTest >> testAnErrorOfATransactionInTheBlockGoesFurtherOut [
	"§18.2: the handler block has opened the transaction. The search goes on from there, and the running handler
	is not asked again."
	| runs |
	runs := OrderedCollection new.
	self assert: 'x' equals: ([ [ Error signal: 'first' ]
		on: Error
		do: [ :e | runs add: e messageText. Transaction atomic: [ self error: 'x' ] ] ]
			on: Error
			do: [ :e | e return: e messageText ]).
	self assert: #('first') asArray equals: runs asArray
]

{ #category : #fixtures }
ConformanceHandlerSearchTest class >> defaultActionOf: anException forwardedBy: aBlockOrNil between: aBoolean [
	"The default action of anException signals a Notification. With a block, a handler forwards the exception in it,
	and sets up a handler for Notifications around that. If aBoolean, another one lies between."
	| signalling |
	signalling := aBoolean
		ifTrue: [ [ [ anException signal ] on: Notification do: [ :e | e return: #between ] ] ]
		ifFalse: [ [ anException signal ] ].
	^ [ aBlockOrNil isNil
		ifTrue: [ signalling value ]
		ifFalse: [ signalling on: anException class do: [ :e |
			[ aBlockOrNil value: e ] on: Notification do: [ :own | own return: #aroundIt ] ] ] ]
				on: Notification
				do: [ :e | e return: #outside ]
]

{ #category : #tests }
ConformanceHandlerSearchTest >> testWhomTheSignalOfADefaultActionAsks [
	"§5.5.5: pass signals nothing, 'as where no handler accepted the signal', so a handler that only passes on
	changes nothing: one around its pass is not asked, and it is asked itself (the next test). outer of a
	resumable exception is a signal at that expression, in the handler block."
	| exception ask pass outer |
	exception := [ :resumable |
		ConformanceChosenException resumable: resumable defaultAction: [ Notification signal. #nobody ] ].
	ask := [ :resumable :way :between |
		self class defaultActionOf: (exception value: resumable) forwardedBy: way between: between ].
	pass := [ :e | e pass ].
	outer := [ :e | e outer ].
	#(true false) do: [ :resumable |
		{ nil. pass } do: [ :way |
			self assert: #between equals: (ask value: resumable value: way value: true).
			self assert: #outside equals: (ask value: resumable value: way value: false) ] ].
	self assert: #between equals: (ask value: false value: outer value: true).
	self assert: #outside equals: (ask value: false value: outer value: false).
	#(true false) do: [ :between |
		self assert: #aroundIt equals: (ask value: true value: outer value: between) ].
	"A handler further out passes on what this one has passed."
	self assert: #between equals: ([ ask value: true value: pass value: true ]
		on: ConformanceChosenException
		do: [ :e | [ e pass ] on: Notification do: [ :own | own return: #aroundIt ] ])
]

{ #category : #fixtures }
ConformanceHandlerSearchTest class >> signal: aText passedInAScope: aBlock [
	"A ConformanceSignallingException with aText. Its handler runs a task scope with aBlock as the body, which gets the
	exception. A handler for what the default action signals lies between."
	^ [ [ ConformanceSignallingException signal: aText ]
		on: KeyNotFound , Notification
		do: [ :e | e return: #between ] ]
			on: ConformanceSignallingException
			do: [ :e |
				[ TaskScope run: [ :scope | aBlock value: e ] ]
					on: ScopeFailure
					do: [ :failure | failure return: { #scopeFailed. failure cause class name asSymbol. failure cause messageText } ] ]
]

{ #category : #tests }
ConformanceHandlerSearchTest >> testWhomADefaultActionAsksThatRunsInTheBodyOfAScope [
	<conforms: 'F-34.3-886'>
	"§5.5.5, §10.8: the handler has entered the scope and passes the exception there. An Error of the default action
	makes the body fail and asks no handler but the action's own. A Notification asks from the signal point on. Out of
	a transaction in the body, the search begins at the transaction's expression, in the body."
	| failed answering pass passOut |
	failed := { #scopeFailed. #KeyNotFound. 'the default action' }.
	answering := [ :answer :body |
		[ :e | [ body value: e ] on: KeyNotFound , Notification do: [ :own | own return: answer ] ] ].
	pass := [ :e | e pass ].
	passOut := [ :e | Transaction atomic: [ e pass ] ].
	self assert: failed equals: (self class signal: 'error' passedInAScope: (answering value: #within value: pass)).
	self assert: #between equals: (self class signal: 'notification' passedInAScope: (answering value: #within value: pass)).
	self assert: #own equals: (self class signal: 'handled' passedInAScope: (answering value: #within value: pass)).
	self assert: #around equals: (self class signal: 'error' passedInAScope: (answering value: #around value: passOut)).
	"A handler within the transaction is none that the search meets."
	self assert: failed equals: (self class signal: 'error' passedInAScope: [ :e |
		Transaction atomic: [ (answering value: #within value: pass) value: e ] ])
]

{ #category : #fixtures }
ConformanceHandlerSearchTest class >> transactionOfAHandlerOutsideAScope: aBlock [
	"In the body of the scope an exception is signaled that is no Error and has no schema. The handler gets it in
	aBlock, within a transaction."
	^ [ TaskScope run: [ :scope | (ConformanceChosenException resumable: true defaultAction: [ #nobody ]) signal ] ]
		on: ConformanceChosenException
		do: [ :e | Transaction atomic: [ aBlock value: e ] ]
]

{ #category : #tests }
ConformanceHandlerSearchTest >> testAPassedExceptionThatHasBecomeAnError [
	<conforms: 'F-34.3-887'>
	"§5.5.5, §10.8, §18.5: without a schema it leaves the transaction as a TransactionFailure. It is still what the
	handler has passed, so the handlers around that one are asked, and the body of the scope fails where there is
	none. This is seen in a process of its own: the runner has a handler for Errors. An Error that the handler signals
	itself makes the body fail at once."
	self assert: #TransactionFailure equals: ([ self class transactionOfAHandlerOutsideAScope: [ :e | e pass ] ]
		on: Error
		do: [ :e | e return: e class name asSymbol ]).
	self assert: #TransactionFailure equals: [
		[ ConformanceHandlerSearchTest transactionOfAHandlerOutsideAScope: [ :e | e pass ] ]
			on: ScopeFailure
			do: [ :e | e return: e cause class name asSymbol ] ] future value.
	self assert: { #ScopeFailure. #ZeroDivide } equals: ([
		self class transactionOfAHandlerOutsideAScope: [ :e | ZeroDivide signal ] ]
			on: Error
			do: [ :e | e return: { e class name asSymbol. e cause class name asSymbol } ])
]

{ #category : #fixtures }
ConformanceHandlerSearchTest class >> errorHandledBy: aBlock [
	^ [ KeyNotFound signal: 'k' ] on: KeyNotFound do: [ :e | aBlock value: e ]
]

{ #category : #fixtures }
ConformanceHandlerSearchTest class >> passInAScope: anException [
	"A handler for it lies within the body."
	^ TaskScope run: [ :scope | [ anException pass ] on: KeyNotFound do: [ :own | own return: #within ] ]
]

{ #category : #fixtures }
ConformanceHandlerSearchTest class >> scopeThatFailsFirst: aBlock [
	"aBlock runs in the body of a scope and runs another one. #inner: a handler in the outer body has received the
	failure of that one, and the outer scope has not failed."
	^ [ TaskScope run: [ :scope | aBlock on: ScopeFailure do: [ :failure | failure return: #inner ] ] ]
		on: ScopeFailure
		do: [ :failure | failure return: #outer ]
]

{ #category : #tests }
ConformanceHandlerSearchTest >> testAnErrorPassedInAScopeThatTheHandlerHasEntered [
	<conforms: 'F-34.3-887'>
	"§5.5.5, §10.8: the body does not hold it, and a handler within the body is not asked. Where no handler around the
	passing one accepts it, the innermost body fails, with that exception: of two scopes that the handler has
	entered, and where the handler itself stands in the body of the outer one."
	self assert: #enclosing equals: ([ self class errorHandledBy: [ :e | self class passInAScope: e ] ]
		on: KeyNotFound
		do: [ :e | e return: #enclosing ]).
	self assert: #thatVeryOne equals: [ ConformanceHandlerSearchTest errorHandledBy: [ :e |
		[ ConformanceHandlerSearchTest passInAScope: e ]
			on: ScopeFailure
			do: [ :failure | failure return: (failure cause == e ifTrue: [ #thatVeryOne ] ifFalse: [ #another ]) ] ] ] future value.
	self assert: #inner equals: [ ConformanceHandlerSearchTest errorHandledBy: [ :e |
		ConformanceHandlerSearchTest scopeThatFailsFirst: [ ConformanceHandlerSearchTest passInAScope: e ] ] ] future value.
	self assert: #inner equals: [ ConformanceHandlerSearchTest scopeThatFailsFirst: [
		ConformanceHandlerSearchTest errorHandledBy: [ :e | ConformanceHandlerSearchTest passInAScope: e ] ] ] future value
]

{ #category : #tests }
ConformanceHandlerSearchTest >> testTheHandlerThatPassedIsAsked [
	"By what the default action signals, as if it had not accepted the signal. Its block runs then above its first
	one, for another exception, and does with that one what a handler may."
	| log run chosen |
	log := OrderedCollection new.
	chosen := [ ConformanceChosenException resumable: true defaultAction: [ log add: (Notification signal). #late ] ].
	run := [ :aBlock |
		log removeAll: log asArray.
		[ chosen value signal ] on: Exception do: [ :e |
			log add: e class name asSymbol.
			e class == Notification ifTrue: [ aBlock value: e ].
			e pass ] ].
	self assert: #late equals: (run value: [ :e | e pass ]).
	self assert: #(#ConformanceChosenException #Notification nil) asArray equals: log asArray.
	self assert: #late equals: (run value: [ :e | e resume: 3 ]).
	self assert: #(#ConformanceChosenException #Notification 3) asArray equals: log asArray.
	self assert: 4 equals: (run value: [ :e | e return: 4 ]).
	self assert: #(#ConformanceChosenException #Notification) asArray equals: log asArray.
	self assert: 5 equals: (run value: [ :e | e retryUsing: [ 5 ] ]).
	self assert: #(#late #outside) asArray equals: (#(#pass #return) collect: [ :way |
		[ run value: [ :e | e outer. e pass ] ] on: Notification do: [ :e |
			way == #pass ifTrue: [ e pass ] ifFalse: [ e return: #outside ] ] ]) asArray
]

{ #category : #tests }
ConformanceHandlerSearchTest >> testTheHandlerThatPassesDuringASecondSignalIsAsked [
	"It has signalled its exception again. The default action signals a Notification, and the handler that the block
	has set up for that one passes the exception: the first signal (§5.5.5). The default action runs again, for
	that signal. What it signals now asks the handler that has passed, and not the one within its block."
	| log |
	log := OrderedCollection new.
	self assert: 7 equals: ([
		(ConformanceChosenException resumable: true defaultAction: [ log add: (Notification signal). 7 ]) signal ]
			on: Exception
			do: [ :e |
				log add: e class name asSymbol.
				e class == Notification ifTrue: [ e resume: 3 ].
				[ e signal ] on: Notification do: [ :n | log add: #within. e pass ].
				#wentOn ]).
	self assert: #(#ConformanceChosenException #within #Notification 3) asArray equals: log asArray
]

{ #category : #tests }
ConformanceHandlerSearchTest >> testTheHandlerThatPassedGoesOnRunning [
	"A restart within the block that has passed is chosen for what the default action signals. The action is over
	then, and the block goes on: its handler runs, and is not asked for the first exception, which it passes from
	there on behalf of a handler further in. So it is where the handler has chosen the restart itself."
	#(false true) do: [ :itself | | var kept log answer |
		log := OrderedCollection new.
		kept := nil.
		answer := [ [ [ Notification signal ] on: Notification do: [ :first |
			kept := first.
			(ConformanceChosenException resumable: true defaultAction: [ ZeroDivide signal ]) signal.
			#late ] ]
				on: ConformanceChosenException , Notification , (itself ifTrue: [ ZeroDivide ] ifFalse: [ KeyNotFound ])
				do: [ :e |
					log add: e class name asSymbol.
					e class == ZeroDivide ifTrue: [ e invokeRestart: #inTheBlock ].
					e class == Notification ifTrue: [ e return: #askedAgain ].
					[ e pass ] withRestart: #inTheBlock do: [ log add: #restarted ].
					kept pass ] ]
						on: ZeroDivide
						do: [ :e | e invokeRestart: #inTheBlock ].
		self assert: nil equals: answer.
		self
			assert: (itself
				ifTrue: [ #(#ConformanceChosenException #ZeroDivide #restarted) ]
				ifFalse: [ #(#ConformanceChosenException #restarted) ]) asArray
			equals: log asArray ]
]

{ #category : #tests }
ConformanceHandlerSearchTest >> testSeveralHandlersThatPassedAreAsked [
	"The innermost first. Each has passed the signal on; after the default action each runs its first block still."
	| log |
	log := OrderedCollection new.
	self assert: #end equals: ([ [
		(ConformanceChosenException resumable: false defaultAction: [
			Notification signal. Notification signal. #end ]) signal ]
				on: Exception do: [ :e | log add: #inner -> e class name asSymbol. e pass ] ]
				on: Exception do: [ :e | log add: #outer -> e class name asSymbol. e pass ]).
	self
		assert: {
			#inner -> #ConformanceChosenException. #outer -> #ConformanceChosenException.
			#inner -> #Notification. #outer -> #Notification.
			#inner -> #Notification. #outer -> #Notification }
		equals: log asArray
]

{ #category : #tests }
ConformanceHandlerSearchTest >> testAHandlerWhoseBlockRaisedTheExceptionStillRuns [
	"It has not passed that signal, and its block has raised it: neither it nor the handlers between are asked."
	| var log |
	log := OrderedCollection new.
	self assert: #end equals: ([ [ self class
		between: [ self class inner signal ]
		handling: [ :e | (ConformanceChosenException resumable: true defaultAction: [ Notification signal. #end ]) signal ] ]
			on: ConformanceAskedException , Notification
			do: [ :e | log add: #outer. e pass ] ]
				on: ConformanceChosenException
				do: [ :e | e pass ]).
	self assert: #(#outer) asArray equals: log asArray.
	log := OrderedCollection new.
	self assert: #end equals: ([ self class inner signal ] on: Exception do: [ :e |
		log add: e class name asSymbol.
		(ConformanceChosenException resumable: true defaultAction: [ Notification signal. #end ]) signal ]).
	self assert: #(#ConformanceAskedException) asArray equals: log asArray
]

{ #category : #tests }
ConformanceHandlerSearchTest >> testTheDefaultActionAfterACrossing [
	"§18.5: the signal is then the reconstruction, at the entry of the transaction, in the handler block."
	{ [ :e | Transaction atomic: [ e pass ] ]. [ :e | Transaction atomic: [ e outer ] ] } do: [ :way |
		#(true false) do: [ :between |
			self assert: #aroundIt equals: (self class
				defaultActionOf: ConformanceSignallingException new forwardedBy: way between: between) ] ]
]

{ #category : #fixtures }
ConformanceHandlerSearchTest class >> selectorsThatFail [
	"What stands in the place of an exception class in on:do: and cannot tell whether it handles an exception, each with
	the class of its error."
	^ {
		nil -> MessageNotUnderstood.
		(SubscriptOutOfBounds , nil) -> MessageNotUnderstood.
		(ConformanceSelectingBlock selecting: [ :e | ZeroDivide signal ]) -> ZeroDivide }
]

{ #category : #fixtures }
ConformanceHandlerSearchTest class >> signal: aClass past: anInteger [
	"The selector with that number stands in the outer one of two on:do:, that of its error in the inner one."
	| failing |
	failing := self selectorsThatFail at: anInteger.
	^ [ [ aClass new signal ] on: failing value do: [ :e | e return: #between ] ]
		on: failing key
		do: [ :e | e return: #own ]
]

{ #category : #'tests - the exception selector' }
ConformanceHandlerSearchTest >> testTheErrorOfASelectorGoesFurtherOut [
	<conforms: 'F-34.3-907'>
	"§5.5.5: 'The same holds while the exception selector of a handler decides whether it handles a signal. A signal
	that handles: raises, or the error where the selector does not understand it, is offered to the handlers established
	within that evaluation and then to those that enclose the on:do: expression.' Neither the handler itself is asked
	nor one further in, and nobody taking it, the process fails."
	self class selectorsThatFail doWithIndex: [ :each :index |
		{ Warning. KeyNotFound } do: [ :class |
			self assert: each value equals: ([ self class signal: class past: index ]
				on: Error
				do: [ :e | e return: e class ]).
			self
				assert: each value name asSymbol
				equals: [ ConformanceHandlerSearchTest signal: class past: index ] future awaitOutcome
					failureDescription className.
			"What the selector is asked for again is the scope's failure."
			self assert: each value equals: ([ [ TaskScope run: [ :scope | class new signal ] ]
				on: each key
				do: [ :e | e return: #own ] ]
					on: Error
					do: [ :e | e return: e class ]) ].
		self assert: 7 equals: ([ 7 ] on: each key do: [ :e | e return: #own ]) ]
]

{ #category : #'tests - the exception selector' }
ConformanceHandlerSearchTest >> testTheAnswerOfASelectorAfterItsError [
	"The error is a signal like any other: whoever resumes it gives handles: its value, and the search goes on with
	that. A handler within the evaluation takes the error first."
	| run |
	run := [ :aSelector :aValue |
		[ [ [ Warning signal ] on: aSelector do: [ :e | e return: #own ] ]
			on: MessageNotUnderstood , ZeroDivide
			do: [ :e | e resume: aValue ] ]
				on: Warning
				do: [ :e | e return: #furtherOut ] ].
	{ nil. ConformanceSelectingBlock selecting: [ :e | ZeroDivide signal ] } do: [ :each |
		self assert: #own equals: (run value: each value: true).
		self assert: #furtherOut equals: (run value: each value: false).
		self assert: #furtherOut equals: (run value: each value: nil) ].
	self assert: #own equals: (run
		value: (ConformanceSelectingBlock selecting: [ :e |
			[ ZeroDivide signal ] on: ZeroDivide do: [ :inner | inner return: true ] ])
		value: false)
]

{ #category : #'tests - the exception selector' }
ConformanceHandlerSearchTest >> testWhomASelectorsErrorAsksWhileAnExceptionIsForwarded [
	"The search of a pass or an outer, that of what a default action signals, and that for a handler which the selector
	has set up itself. In each the handlers between the on:do: and the signal point are left out."
	| failing |
	failing := ConformanceSelectingBlock selecting: [ :e | ZeroDivide signal ].
	#(#pass #outer) do: [ :operation | | log |
		log := OrderedCollection new.
		self assert: #around equals: ([ [ [ self class inner signal ]
			on: ConformanceAskedException , ZeroDivide
			do: [ :e | log add: e class name asSymbol. e perform: operation ] ]
				on: failing
				do: [ :e | e return: #own ] ]
					on: ZeroDivide
					do: [ :e | e return: #around ]).
		self assert: #(#ConformanceAskedException) asArray equals: log asArray ].
	self assert: #around equals: ([ [ [ (ConformanceChosenException
		resumable: true
		defaultAction: [ Warning signal ]) signal ]
			on: ZeroDivide do: [ :e | e return: #between ] ]
				on: (ConformanceSelectingBlock selecting: [ :e | (e isKindOf: Warning) and: [ ZeroDivide signal ] ])
				do: [ :e | e return: #own ] ]
					on: ZeroDivide
					do: [ :e | e return: #around ])
]

{ #category : #'tests - the exception selector' }
ConformanceHandlerSearchTest >> testASelectorsErrorAndTheBoundariesBetween [
	"§10.8, §18.2: a boundary between the signal point and the on:do: applies before a handler outside it is asked. The
	body of the scope fails with the error of the selector, which is then asked for the ScopeFailure. Out of a transaction
	the exception has crossed when the selector is asked, and the error of one within crosses in its place."
	| var asked selector run |
	asked := OrderedCollection new.
	selector := ConformanceSelectingBlock selecting: [ :e | asked add: e class name asSymbol. ZeroDivide signal ].
	run := [ :aBlock |
		[ [ aBlock on: selector do: [ :e | e return: #own ] ] on: ZeroDivide do: [ :e | e return: #around ] ]
			on: Error
			do: [ :e | e return: e class name asSymbol ] ].
	self assert: #around equals: (run value: [ TaskScope run: [ :scope |
		[ Warning signal ] on: ZeroDivide do: [ :e | e return: #between ] ] ]).
	self assert: #(#Warning #ScopeFailure) asArray equals: asked asArray.
	asked := OrderedCollection new.
	self assert: #around equals: (run value: [ Transaction atomic: [ KeyNotFound signal ] ]).
	self assert: #(#KeyNotFound) asArray equals: asked asArray.
	self assert: #around equals: ([ Transaction atomic: [
		[ [ KeyNotFound signal ] on: ZeroDivide do: [ :e | e return: #between ] ]
			on: (ConformanceSelectingBlock selecting: [ :e | ZeroDivide signal ])
			do: [ :e | e return: #own ] ] ]
				on: ZeroDivide
				do: [ :e | e return: #around ])
]

{ #category : #'tests - the exception selector' }
ConformanceHandlerSearchTest >> testIsNestedInASelector [
	"A handler that a selector sets up asks for the handlers around it: those between the on:do: and the signal point are
	none, nor is the handler that is being asked."
	| run |
	run := [ :aBlock |
		[ [ aBlock value ] on: Notification do: [ :e | e return: #between ] ]
			on: (ConformanceSelectingBlock selecting: [ :e |
				[ Notification signal ] on: Notification do: [ :n | n return: n isNested ] ])
			do: [ :e | e return: #nested ] ].
	self assert: nil equals: (run value: [ Warning signal ]).
	self assert: #nested equals: ([ run value: [ Warning signal ] ]
		on: Notification
		do: [ :e | e return: #around ])
]

{ #category : #fixtures }
ConformanceHandlerSearchTest class >> askNested: aClass past: anInteger [
	"The handler of a signal asks isNested. The selector with that number stands in the outer one of three on:do:, that
	of its error in the one between and within the handler block, around the question."
	| failing |
	failing := self selectorsThatFail at: anInteger.
	^ [ [ [ aClass new signal ]
		on: aClass
		do: [ :e | [ e return: e isNested ] on: failing value do: [ :inner | inner return: #within ] ] ]
			on: failing value
			do: [ :e | e return: #between ] ]
				on: failing key
				do: [ :e | e return: #own ]
]

{ #category : #'tests - the exception selector' }
ConformanceHandlerSearchTest >> testTheErrorOfASelectorThatIsNestedAsks [
	<conforms: 'R-5.5.5-01'>
	"§5.5.5: 'A signal that handles: raises, or the error where the selector does not understand it, is offered to the
	handlers established within that evaluation and then to those that enclose the on:do: expression.' So whoever
	asks: isNested as the search for a handler does. Up to 0.11.0 the handlers around the isNested were asked first,
	and then that of the very on:do:."
	self class selectorsThatFail doWithIndex: [ :each :index |
		{ Warning. KeyNotFound } do: [ :class |
			self assert: each value equals: ([ self class askNested: class past: index ]
				on: Error
				do: [ :e | e return: e class ]).
			self
				assert: each value name asSymbol
				equals: [ ConformanceHandlerSearchTest askNested: class past: index ] future awaitOutcome
					failureDescription className ] ].
	self assert: true equals: ([ [ Warning signal ] on: Warning do: [ :e | e return: e isNested ] ]
		on: (ConformanceSelectingBlock selecting: [ :e |
			[ ZeroDivide signal ] on: ZeroDivide do: [ :inner | inner return: true ] ])
		do: [ :e | e return: #own ])
]

{ #category : #'tests - the exception selector' }
ConformanceHandlerSearchTest >> testTheAnswerOfASelectorToIsNested [
	"Whoever resumes the error of a selector gives handles: its value, and the next handler is asked where that is not
	true. The handler that asked goes on."
	| var asked run |
	run := [ :aValue |
		asked := OrderedCollection new.
		[ [ [ [ Warning signal ] on: Warning do: [ :e | e return: { e isNested. #wentOn } ] ]
			on: (ConformanceSelectingBlock selecting: [ :e | asked add: #first. ZeroDivide signal ])
			do: [ :e | e return: #own ] ]
				on: ZeroDivide
				do: [ :e | e resume: aValue ] ]
					on: (ConformanceSelectingBlock selecting: [ :e | asked add: #second. e class == Notification ])
					do: [ :e | e return: #furtherOut ] ].
	self assert: { true. #wentOn } equals: (run value: true).
	self assert: { #first } equals: asked asArray.
	{ false. nil. 3 } do: [ :each |
		self assert: { false. #wentOn } equals: (run value: each).
		self assert: { #first. #second } equals: asked asArray ]
]

{ #category : #'tests - the exception selector' }
ConformanceHandlerSearchTest >> testIsNestedAndTheBoundariesBetween [
	"§10.8: the boundary of a task scope between the question and the on:do: applies to the error of the selector, and
	the body fails with it. isNested asks no handler beyond the boundary that its exception stops at: a transaction's,
	and a scope's for an Error."
	| var asked selector run |
	asked := OrderedCollection new.
	selector := ConformanceSelectingBlock selecting: [ :e | asked add: e class name asSymbol. ZeroDivide signal ].
	run := [ :aBlock |
		[ [ aBlock on: selector do: [ :e | e return: #own ] ] on: ZeroDivide do: [ :e | e return: #around ] ]
			on: Error
			do: [ :e | e return: e class name asSymbol ] ].
	self assert: #around equals: (run value: [ TaskScope run: [ :scope |
		[ [ Warning signal ] on: Warning do: [ :e | e return: e isNested ] ]
			on: ZeroDivide
			do: [ :e | e return: #between ] ] ]).
	self assert: #(#Warning #ScopeFailure) asArray equals: asked asArray.
	asked := OrderedCollection new.
	self assert: false equals: (run value: [ TaskScope run: [ :scope |
		[ KeyNotFound signal ] on: KeyNotFound do: [ :e | e return: e isNested ] ] ]).
	{ Warning. KeyNotFound } do: [ :class |
		self assert: false equals: (run value: [ Transaction atomic: [
			[ class new signal ] on: class do: [ :e | e return: e isNested ] ] ]) ].
	self assert: asked isEmpty
]

{ #category : #'tests - the exception selector' }
ConformanceHandlerSearchTest >> testWhatASelectorThatIsNestedAsksDoesToTheException [
	"isNested signals nothing: the exception stays in the signal of the handler that asks. What the selector does to it
	concerns that signal and that handler."
	| run |
	run := [ :aBlock |
		[ [ { [ self class inner signal ] value. #resumed } ]
			on: ConformanceAskedException
			do: [ :e | e isNested. #late ] ]
				on: (ConformanceSelectingBlock selecting: aBlock)
				do: [ :e | e return: #own ] ].
	self assert: #ended equals: (run value: [ :e | e return: #ended ]).
	self assert: { 5. #resumed } equals: (run value: [ :e | e resume: 5 ]).
	self assert: { 5. #resumed } equals: (run value: [ :e | e invokeRestart: #resume with: 5 ]).
	self assert: #late equals: (run value: [ :e | e isResumable ])
]

{ #category : #fixtures }
ConformanceHandlerSearchTest class >> askBy: aSelector during: aBlock [
	"A handler asks by aSelector, #outer or #isNested. aBlock stands in the exception selector outside it, which answers
	false when it is asked again."
	| var first |
	first := true.
	^ [ [ [ { #signalled. [ self inner signal ] on: ConformanceAskedException do: [ :e | { #asked. e perform: aSelector } ] } ]
		on: ZeroDivide
		do: [ :e | e return: #between ] ]
			on: (ConformanceSelectingBlock selecting: [ :e | first and: [ first := false. aBlock value: e ] ])
			do: [ :e | e return: #own ] ]
				on: ZeroDivide
				do: [ :e | e return: #around ]
]

{ #category : #'tests - the exception selector' }
ConformanceHandlerSearchTest >> testIsNestedLetsASelectorDoWhatOuterLetsItDo [
	"Each row is what the selector does, then what comes of it: the same for both ways of asking, or #took where it
	takes the exception, or #declined where it does not."
	{
		[ :e | e return: 5 ] -> { #signalled. 5 }.
		[ :e | e retryUsing: [ 6 ] ] -> { #signalled. 6 }.
		[ :e | e retry ] -> #declined.
		[ :e | e pass ] -> { #signalled. nil }.
		[ :e | e resignalAs: Notification new ] -> { #signalled. nil }.
		[ :e | e outer isNil ] -> #took.
		[ :e | e isNested not ] -> #took.
		[ :e | Processor yield. true ] -> #took.
		[ :e | [ true ] future value ] -> #took.
		[ :e | (#(1 2) parallelCollect: [ :each | each ]) size = 2 ] -> #took.
		[ :e | TaskScope run: [ :scope | (scope fork: [ true ]) value ] ] -> #took.
		[ :e | Transaction atomic: [ true ] ] -> #took.
		[ :e | Transaction atomic: [ ZeroDivide signal ] ] -> #around.
		[ :e | [ ZeroDivide signal ] ensure: [ [ Warning signal ] on: Warning do: [ :w | w return: w isNested ] ] ] -> #around
	} doWithIndex: [ :row :index |
		#(#outer #isNested) do: [ :asking | | var expected |
			expected := row value.
			expected == #took ifTrue: [
				expected := asking == #outer ifTrue: [ #own ] ifFalse: [ { #signalled. { #asked. true } } ] ].
			expected == #declined ifTrue: [
				expected := { #signalled. { #asked. asking == #outer ifTrue: [ nil ] ifFalse: [ false ] } } ].
			self
				assert: { index. asking. expected } printString
				equals: { index. asking. self class askBy: asking during: row key } printString ] ]
]

{ #category : #'tests - the exception selector' }
ConformanceHandlerSearchTest >> testACancellationWhileASelectorIsAsked [
	"The cleanup block of the selector runs once, and no handler takes anything."
	#(#outer #isNested) do: [ :asking | | cell task |
		cell := SharedStorage size: 3 initial: 0.
		task := Task execute: [
			ConformanceHandlerSearchTest askBy: asking during: [ :e |
				[ cell at: 1 put: 1. [ true ] whileTrue: [ Processor yield ] ] ensure: [ cell at: 2 put: (cell at: 2) + 1 ] ].
			cell at: 3 put: 1 ].
		[ (cell at: 1) = 1 ] whileFalse: [ Processor yield ].
		task cancel.
		self assert: task awaitOutcome isCancelled.
		self assert: { 1. 1. 0 } equals: { cell at: 1. cell at: 2. cell at: 3 } ]
]

{ #category : #'tests - the exception selector' }
ConformanceHandlerSearchTest >> testAConflictWhileASelectorIsAsked [
	"Transactions whose conflict comes while the selector is asked are recovered, and none of its writes is lost."
	| cell |
	cell := SharedStorage size: 1 initial: 0.
	TaskScope run: [ :scope |
		1 to: 4 do: [ :child |
			scope fork: [
				10 timesRepeat: [
					Transaction atomic: [
						ConformanceHandlerSearchTest askBy: #isNested during: [ :e | | before |
							before := cell at: 1.
							Processor yield.
							cell at: 1 put: before + 1.
							true ] ] ] ] ] ].
	self assert: 40 equals: (cell at: 1)
]

{ #category : #'tests - a later signal' }
ConformanceHandlerSearchTest >> testAResumptionConcernsTheLaterSignal [
	"§5.5.5, of outer: 'while it lasts, it is the signal of the exception. resume:, invokeRestart: #resume with:, and
	restart inspection through the exception concern it'. The block of a handler may resume the exception then: the
	default action of the later signal signals what that handler takes. signal is a signal of its own in the same way.
	return: is relative to the handler of the exception instead, and ends the first signal."
	#(#outer #signal) do: [ :again |
		{ [ :e | e resume: 5 ]. [ :e | e invokeRestart: #resume with: 5 ] } do: [ :resuming |
			self assert: #(#handler 5) asArray equals: (self class signalAgainBy: again then: resuming) ].
		self assert: 5 equals: (self class signalAgainBy: again then: [ :e | e return: 5 ]) ]
]

{ #category : #fixtures }
ConformanceHandlerSearchTest class >> signalAgainBy: aSelector then: aBlock [
	"The handler of an exception signals it again, with outer or signal, and answers the value beside #handler. aBlock gets
	the exception while the default action of the later signal runs, in the block of a handler around that."
	^ [ (ConformanceChosenException resumable: true defaultAction: [ Notification signal. #default ]) signal ]
		on: ConformanceChosenException
		do: [ :e | { #handler. [ e perform: aSelector ] on: Notification do: [ :n | aBlock value: e ] } ]
]
