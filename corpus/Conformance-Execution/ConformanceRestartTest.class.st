"The rows of §34.3 on restarts in one process and on what outer and pass signal (spec §5.5; ADR-040 A,
B, D and E): the choice of a named restart (F-34.3-628, F-34.3-629, F-34.3-642), the standard restart
#resume beside an application's of that name (F-34.3-630 to F-34.3-632), forwarding (F-34.3-633 to
F-34.3-638), a signal raised while another is handled (F-34.3-639, F-34.3-640), and a copy of a signalled
exception, which has neither its signal nor its restarts (§28.2, F-34.3-623). Restarts and other
processes, cancellation and transactions are ConformanceRestartExitTest's.

A test writes the places it passes into a log; resume:by: resumes in the two ways that §5.5.5 calls
equivalent."
Class {
	#name : #ConformanceRestartTest,
	#superclass : #TestCase,
	#category : 'Conformance-Execution'
}

{ #category : #fixtures }
ConformanceRestartTest >> resume: anException with: anObject by: aSymbol [
	aSymbol == #resume
		ifTrue: [ anException resume: anObject ]
		ifFalse: [ anException invokeRestart: #resume with: anObject ]
]

{ #category : #fixtures }
ConformanceRestartTest >> waysToResume [
	^ #(#resume #restart)
]

{ #category : #fixtures }
ConformanceRestartTest >> namesOf: anException [
	"The names of the restarts, innermost first."
	^ (anException restarts collect: [ :each | each name ]) asArray
]

{ #category : #fixtures }
ConformanceRestartTest >> selectionErrorOf: aBlock [
	"The name that a RestartSelectionError of aBlock carries, or #none."
	^ [ aBlock value. #none ] on: RestartSelectionError do: [ :e | e return: e restartName ]
]

{ #category : #fixtures }
ConformanceRestartTest >> faultOf: aBlock [
	"The name of the class of the error that aBlock signals, or #none."
	^ [ aBlock value. #none ] on: Error do: [ :e | e return: e class name asSymbol ]
]

{ #category : #'tests - invocation' }
ConformanceRestartTest >> testAHandlerChoosesANamedRestart [
	<conforms: 'F-34.3-628'>
	"§5.5.4: the handler runs at the signal point; its choice unwinds to the withRestart:do:, the
	ensure: block between running first, and the restart's block gives that expression its value.
	What lies outside the expression goes on."
	| log result |
	log := OrderedCollection new.
	result := [ | value |
			value := [ [ log add: #signalling. Error signal: 'no value'. log add: #late ]
				ensure: [ log add: #ensure ] ]
					withRestart: #useValue
					do: [ :given | log add: #restart. given + 1 ].
			log add: #after.
			value * 2 ]
		on: Error
		do: [ :e | log add: #handler. e invokeRestart: #useValue with: 20. log add: #late ].
	self assert: 42 equals: result.
	self assert: #(#signalling #handler #ensure #restart #after) asArray equals: log asArray
]

{ #category : #'tests - invocation' }
ConformanceRestartTest >> testTheInnermostOfSeveralRestartsWithOneNameIsChosen [
	<conforms: 'F-34.3-629'>
	"§5.5.2, §5.5.3: the inner restart shadows the outer one, for the choice and in the descriptions."
	| var described result |
	result := [ [ [ [ Error signal ] withRestart: #skip report: 'the inner' do: [ #inner ] ]
			withRestart: #other do: [ #other ] ]
				withRestart: #skip report: 'the outer' do: [ #outer ] ]
		on: Error
		do: [ :e |
			described := e restarts collect: [ :each | { each name. each reportText } ].
			e invokeRestart: #skip ].
	self assert: #inner equals: result.
	self assert: 2 equals: described size.
	self assert: { #skip. 'the inner' } equals: (described at: 1).
	self assert: { #other. nil } equals: (described at: 2)
]

{ #category : #'tests - invocation' }
ConformanceRestartTest >> testAChoiceThatIsNotThereUnwindsNothing [
	<conforms: 'F-34.3-642'>
	"§5.5.4: an unknown name, and a wrong number of arguments, signal RestartSelectionError at the
	point of call. The ensure: block has not run, and the handler chooses again."
	| log result |
	log := OrderedCollection new.
	result := [ [ [ Error signal ] ensure: [ log add: #ensure ] ]
			withRestart: #useValue do: [ :given | given ] ]
		on: Error
		do: [ :e |
			log add: (self selectionErrorOf: [ e invokeRestart: #unknown with: 1 ]).
			log add: (self selectionErrorOf: [ e invokeRestart: #useValue ]).
			log add: (self selectionErrorOf: [ e invokeRestart: #useValue withArguments: #(1 2) ]).
			log add: #again.
			e invokeRestart: #useValue with: 7 ].
	self assert: 7 equals: result.
	self assert: #(#unknown #useValue #useValue #again #ensure) asArray equals: log asArray
]

{ #category : #'tests - invocation' }
ConformanceRestartTest >> testARestartTakesAsManyArgumentsAsItsBlock [
	"The arguments are those of the call: a cleanup on the way that changes the Array changes nothing."
	| given |
	given := Array with: 1 with: 2 with: 3 with: 4 with: 5.
	self assert: #(5 4 3 2 1) asArray equals: ([ [ [ Error signal ] ensure: [ given at: 1 put: 9 ] ]
			withRestart: #reversed do: [ :a :b :c :d :e | Array with: e with: d with: c with: b with: a ] ]
		on: Error do: [ :e | e invokeRestart: #reversed withArguments: given ]).
	self assert: 9 equals: (given at: 1).
	self assert: #none equals: ([ [ Error signal ] withRestart: #none do: [ #none ] ]
		on: Error do: [ :e | e invokeRestart: #none ])
]

{ #category : #'tests - invocation' }
ConformanceRestartTest >> testARestartsBlockRunsWhereTheRestartWasEstablished [
	"§5.5.4: with the handlers and restarts of that point. The restart itself is gone, the handler
	that chose it handles the signals of the block, and the block may do the work again under the same
	name."
	| log var work var result |
	log := OrderedCollection new.
	work := nil.
	work := [ :count |
		[ log add: count. count < 3 ifTrue: [ Error signal ] ifFalse: [ #done ] ]
			withRestart: #again do: [ work value: count + 1 ] ].
	result := [ work value: 1 ] on: Error do: [ :e | e invokeRestart: #again ].
	self assert: #done equals: result.
	self assert: #(1 2 3) asArray equals: log asArray.
	result := [ [ Error signal: 'first' ] withRestart: #once do: [ Error signal: 'second' ] ]
		on: Error
		do: [ :e | (e hasRestart: #once)
			ifTrue: [ e invokeRestart: #once ]
			ifFalse: [ e return: e messageText ] ].
	self assert: 'second' equals: result
]

{ #category : #'tests - invocation' }
ConformanceRestartTest >> testARestartIsVisibleWhereverTheHandlerIs [
	"§5.5.3: the restarts are those around the signal point, whether they lie inside or outside the
	handler's protected block. One that the handler establishes is not among them, and one whose
	block has ended is gone."
	| var names |
	[ [ [ [ Warning signal ] withRestart: #inside do: [ 0 ] ]
		on: Warning
		do: [ :w | [ names := self namesOf: w ] withRestart: #ofTheHandler do: [ 0 ]. w return: 0 ] ]
			withRestart: #outside do: [ 0 ] ] value.
	self assert: #(#resume #inside #outside) asArray equals: names.
	[ Warning signal ] on: Warning do: [ :w | names := self namesOf: w. w return: 0 ].
	self assert: #(#resume) asArray equals: names
]

{ #category : #'tests - invocation' }
ConformanceRestartTest >> testAnEstablishmentIsRefusedBeforeTheBlockRuns [
	"§5.5.2."
	| log refused |
	log := OrderedCollection new.
	refused := [ :aBlock | [ aBlock value. #ok ] on: InvalidArgument do: [ :e | e return: #refused ] ].
	self assert: #refused equals: (refused value: [ [ log add: 1 ] withRestart: 'text' do: [ 0 ] ]).
	self assert: #refused equals: (refused value: [ [ log add: 2 ] withRestart: nil do: [ 0 ] ]).
	self assert: #refused equals: (refused value: [ [ log add: 3 ] withRestart: #r do: nil ]).
	self assert: #refused equals: (refused value: [ [ log add: 4 ] withRestart: #r report: 5 do: [ 0 ] ]).
	self assert: log isEmpty.
	self assert: #ok equals: (refused value: [ [ log add: 6 ] withRestart: #r report: 'text' do: [ 0 ] ]).
	self assert: 1 equals: log size
]

{ #category : #'tests - invocation' }
ConformanceRestartTest >> testADescriptionIsAValue [
	"§5.5.3: it carries what a handler needs to choose, and nothing that can be invoked."
	| var standard var local |
	[ [ Warning signal ] withRestart: #use report: 'use both' do: [ :a :b | a -> b ] ]
		on: Warning
		do: [ :w | standard := w restarts at: 1. local := w restarts at: 2. w return: nil ].
	self assert: #resume equals: standard name.
	self assert: standard isStandard.
	self assert: 1 equals: standard parameterCount.
	self assert: #use equals: local name.
	self assert: 'use both' equals: local reportText.
	self assert: 2 equals: local parameterCount.
	self deny: local isStandard.
	self deny: local isOfferable.
	self assert: local parameters isNil.
	self deny: local abandonsTransaction.
	self assert: local isValue.
	self assert: local isCompleted
]

{ #category : #'tests - the standard restart' }
ConformanceRestartTest >> testTheStandardRestartIsResume [
	<conforms: 'F-34.3-630'>
	"§5.5.5: a resumable signal has the restart #resume, which is resume:; another has none."
	self waysToResume do: [ :way |
		self assert: 43 equals: ([ Warning signal + 1 ] on: Warning do: [ :w |
			self assert: (w hasRestart: #resume).
			self assert: (w restarts at: 1) isStandard.
			self resume: w with: 42 by: way ]) ].
	[ Error signal ] on: Error do: [ :e |
		self deny: (e hasRestart: #resume).
		self assert: e restarts isEmpty.
		self assert: #resume equals: (self selectionErrorOf: [ e invokeRestart: #resume with: 1 ]).
		e return: nil ]
]

{ #category : #'tests - the standard restart' }
ConformanceRestartTest >> testAnApplicationsResumeAroundASignalThatIsNotResumable [
	<conforms: 'F-34.3-631'>
	"§5.5.5: names and resumability are two things. The restart is chosen by name and unwinds; the
	signal cannot be resumed."
	| log result |
	log := OrderedCollection new.
	result := [ [ [ Error signal ] ensure: [ log add: #ensure ] ]
			withRestart: #resume do: [ :given | log add: #restart. given ] ]
		on: Error
		do: [ :e |
			self assert: (e hasRestart: #resume).
			self assert: 1 equals: e restarts size.
			self deny: (e restarts at: 1) isStandard.
			self deny: e isResumable.
			log add: ([ e resume: 1. #resumed ] on: Error do: [ :refusal | refusal return: #refused ]).
			e invokeRestart: #resume with: 5 ].
	self assert: 5 equals: result.
	self assert: #(#refused #ensure #restart) asArray equals: log asArray
]

{ #category : #'tests - the standard restart' }
ConformanceRestartTest >> testTheStandardRestartShadowsAnApplicationsResume [
	<conforms: 'F-34.3-632'>
	"§5.5.5: both ways return at the signal point, and the application's restart is not run."
	self waysToResume do: [ :way | | result |
		result := [ [ Warning signal + 1 ] withRestart: #resume do: [ :given | #applications ] ]
			on: Warning
			do: [ :w |
				self assert: #(#resume) asArray equals: (self namesOf: w).
				self assert: (w restarts at: 1) isStandard.
				self resume: w with: 4 by: way ].
		self assert: 5 equals: result ]
]

{ #category : #'tests - forwarding' }
ConformanceRestartTest >> testAResumptionReturnsAtTheOuterExpression [
	<conforms: 'F-34.3-633'>
	"§5.5.5: outer signals again, so that is the signal the enclosing handler resumes. The forwarding
	handler goes on and completes, and the signal expression does not return."
	self waysToResume do: [ :way | | log result |
		log := OrderedCollection new.
		result := [ [ Notification signal. log add: #signalReturned ]
				on: Notification
				do: [ :n | log add: n outer. log add: #innerContinued. #inner ] ]
			on: Notification
			do: [ :n | self resume: n with: 42 by: way ].
		self assert: #inner equals: result.
		self assert: #(42 #innerContinued) asArray equals: log asArray ]
]

{ #category : #'tests - forwarding' }
ConformanceRestartTest >> testAResumptionAfterPassReturnsAtTheSignal [
	<conforms: 'F-34.3-634'>
	"§5.5.5: pass signals nothing. The passing handler does not go on, its cleanup runs, and the
	signal expression has the value."
	self waysToResume do: [ :way | | log result |
		log := OrderedCollection new.
		result := [ [ log add: Notification signal. #signalReturned ]
				on: Notification
				do: [ :n | [ n pass. log add: #late ] ensure: [ log add: #ensure ] ] ]
			on: Notification
			do: [ :n | self resume: n with: 42 by: way ].
		self assert: #signalReturned equals: result.
		self assert: #(#ensure 42) asArray equals: log asArray ]
]

{ #category : #'tests - forwarding' }
ConformanceRestartTest >> testAResumptionAfterOuterHasReturnedIsOfTheFirstSignal [
	<conforms: 'F-34.3-635'>
	"§5.5.5: when the outer expression has returned, the earlier signal is the signal again."
	self waysToResume do: [ :way | | result |
		result := [ [ Notification signal + 1 ]
				on: Notification
				do: [ :n | self resume: n with: n outer * 10 by: way ] ]
			on: Notification
			do: [ :n | n resume: 4 ].
		self assert: 41 equals: result ]
]

{ #category : #'tests - forwarding' }
ConformanceRestartTest >> testOuterOfAnExceptionThatIsNotResumableIsPass [
	<conforms: 'F-34.3-636'>
	"§5.5.5: no standard restart, nothing to resume, and no way back to the forwarding handler. Nobody
	handling the exception, its default action's value is that of the signal expression, for outer as
	for pass."
	#(#outer #pass) do: [ :forward | | var log var result |
		log := OrderedCollection new.
		result := [ [ Error signal: 'e' ] on: Error do: [ :e | e perform: forward. log add: #late ] ]
			on: Error
			do: [ :e |
				self deny: (e hasRestart: #resume).
				log add: ([ e resume: 1. #resumed ] on: Error do: [ :refusal | refusal return: #refused ]).
				log add: (self selectionErrorOf: [ e invokeRestart: #resume with: 1 ]).
				e return: #outside ].
		self assert: #outside equals: result.
		self assert: #(#refused #resume) asArray equals: log asArray.
		log := OrderedCollection new.
		result := [ (ConformanceChosenException resumable: false defaultAction: [ 40 ]) signal + 2 ]
			on: ConformanceChosenException
			do: [ :e | e perform: forward. log add: #late ].
		self assert: 42 equals: result.
		self assert: log isEmpty ]
]

{ #category : #'tests - forwarding' }
ConformanceRestartTest >> testARestartAroundOuterIsVisibleAndOneAroundPassIsNot [
	<conforms: 'F-34.3-637'>
	"§5.5.5: the signal point of outer is its expression, that of a passed exception the first signal.
	Choosing the restart around outer unwinds to the forwarding handler, which goes on."
	| var names result |
	#(#(#outer #(#resume #ofTheHandler)) #(#pass #(#resume))) do: [ :row |
		[ [ Notification signal ] on: Notification do: [ :n |
			[ n perform: (row at: 1) ] withRestart: #ofTheHandler do: [ :given | given ] ] ]
				on: Notification
				do: [ :n | names := self namesOf: n. n return: nil ].
		self assert: (row at: 2) asArray equals: names ].
	result := [ [ Notification signal ] on: Notification do: [ :n |
		([ n outer ] withRestart: #ofTheHandler do: [ :given | given ]) + 1 ] ]
			on: Notification
			do: [ :n | n invokeRestart: #ofTheHandler with: 6 ].
	self assert: 7 equals: result
]

{ #category : #'tests - forwarding' }
ConformanceRestartTest >> testAHandlerAroundAForwardingIsAskedOnlyByASecondSignal [
	<conforms: 'F-34.3-638'>
	"§5.5.5: outer and pass ask the handlers that enclose the forwarding one; signal begins at its
	own expression."
	#(#(#outer #enclosing) #(#pass #enclosing) #(#signal #around)) do: [ :row | | asked |
		asked := OrderedCollection new.
		[ [ Notification signal ] on: Notification do: [ :n |
			[ n perform: (row at: 1) ]
				on: Notification
				do: [ :again | asked add: #around. again return: nil ] ] ]
			on: Notification
			do: [ :n | asked add: #enclosing. n return: nil ].
		self assert: { row at: 2 } equals: asked asArray ]
]

{ #category : #'tests - two signals' }
ConformanceRestartTest >> testASecondSignalDoesNotSeeTheFirstOnesResume [
	<conforms: 'F-34.3-639'>
	"§5.5.5: the first signal's standard restart is bound to it. It neither answers for the name nor
	hides the application's restart outside."
	| result |
	[ Warning signal ] on: Warning do: [ :w |
		[ Error signal ] on: Error do: [ :e |
			self deny: (e hasRestart: #resume).
			self assert: #resume equals: (self selectionErrorOf: [ e invokeRestart: #resume with: 1 ]).
			e return: nil ].
		w return: nil ].
	result := [ [ Warning signal. #late ]
			on: Warning
			do: [ :w | [ Error signal ] on: Error do: [ :e |
				self assert: (e hasRestart: #resume).
				self deny: (e restarts at: 1) isStandard.
				e invokeRestart: #resume with: 8 ] ] ]
		withRestart: #resume do: [ :given | given + 1 ].
	self assert: 9 equals: result
]

{ #category : #'tests - two signals' }
ConformanceRestartTest >> testTheFirstSignalStaysResumableWhileTheSecondIsHandled [
	<conforms: 'F-34.3-640'>
	"§5.5.5: its restarts are found through its own exception. The handling of the second ends, its
	cleanup running."
	self waysToResume do: [ :way | | log result |
		log := OrderedCollection new.
		result := [ Warning signal + 1 ] on: Warning do: [ :w |
			[ Error signal: 'second' ] on: Error do: [ :e |
				[ self assert: (w hasRestart: #resume).
				  self resume: w with: 2 by: way.
				  log add: #late ] ensure: [ log add: #ensure ] ].
			log add: #late ].
		self assert: 3 equals: result.
		self assert: #(#ensure) asArray equals: log asArray ]
]

{ #category : #'tests - two signals' }
ConformanceRestartTest >> testACompletionDuringASecondSignalIsOfTheHandlersOwn [
	"§5.5.5: 'defined relative to the handler that performs them'. The handler signals its exception again. The
	default action of that signal runs and signals a Notification, whose handler sends to the first exception. The
	one handler of it that runs has the first signal: pass and resignalAs: give that one the value, and the handler
	does not go on. resume: and the restart go by the signal that the exception is in, the second: outer says so of
	itself, 'while it lasts, it is the signal of the exception', and it is 'a signal in every respect'."
	#(#signal #outer) do: [ :again |
		{ [ :e | e pass ] -> 7.
		[ :e | e return: 3 ] -> 3.
		[ :e | e retryUsing: [ 4 ] ] -> 4.
		[ :e | e resignalAs: Notification new ] -> nil.
		[ :e | e outer ] -> #wentOn.
		[ :e | self resume: e with: 5 by: #resume ] -> #wentOn.
		[ :e | self resume: e with: 5 by: #restart ] -> #wentOn } do: [ :row |
			self
				assert: row value
				equals: ([ (ConformanceChosenException resumable: true defaultAction: [ Notification signal. 7 ]) signal ]
					on: ConformanceChosenException
					do: [ :e |
						[ e perform: again ] on: Notification do: [ :n | row key value: e ].
						#wentOn ]) ] ]
]

{ #category : #'tests - two signals' }
ConformanceRestartTest >> testAResumptionAfterAPassDuringASecondSignalIsOfTheFirst [
	"§5.5.5: nobody takes what the handler has passed, the first signal, and the default action runs for that one. It
	signals a Notification again. The handler of that resumes the first exception: the signal it is in now is the
	one that was passed, and not the second, which has not ended."
	self waysToResume do: [ :way | | var kept |
		self
			assert: 8 -> #first
			equals: ([ [ (ConformanceChosenException resumable: true defaultAction: [ Notification signal. 7 ]) signal -> #first ]
				on: ConformanceChosenException
				do: [ :e |
					kept := e.
					[ e signal ] on: Notification do: [ :n | e pass ].
					#wentOn ] ]
						on: Notification
						do: [ :n | self resume: kept with: 8 by: way ]) ]
]

{ #category : #'tests - two signals' }
ConformanceRestartTest >> testADefaultActionThatPassesHasItsOwnSignal [
	"The text has no sentence on it. The default action sends pass, itself or in a handler that it has set up, while
	a handler of the first signal runs further out. No code of that handler lies between, and the signal of the
	action, the second, lasts (§5.5.6): it goes on and has the value, and the handler continues with that. Where no
	handler of the exception runs, there is nothing to pass."
	{ [ :e | e pass ]. [ :e | [ Notification signal ] on: Notification do: [ :n | e pass ] ] } do: [ :passing |
		| var runs log exception |
		runs := 0.
		log := OrderedCollection new.
		exception := ConformanceChosenException resumable: true defaultAction: [ :e |
			runs := runs + 1.
			runs = 1 ifTrue: [ passing value: e. log add: #late ].
			7 ].
		self
			assert: #wentOn
			equals: ([ exception signal ] on: ConformanceChosenException do: [ :e | log add: e signal. #wentOn ]).
		self assert: { 2. 7 } equals: { runs. log first }.
		self assert: 1 equals: log size.
		runs := 0.
		self assert: #CannotReturn equals: (self faultOf: [ exception signal ]) ]
]

{ #category : #'tests - two signals' }
ConformanceRestartTest >> testWhichHandlersASignalOfAHandlerBlockReaches [
	"What this version does, and no rule of the text (the open question 7 of ADR-040): the search of a
	signal that a handler block raises also asks the handlers between the first signal point and the
	running handler, which the first search has passed. ANSI evaluates the block in the environment of
	its on:do:, where the Warning would find nobody. A change of this answer is no defect; it is to be
	made on purpose."
	| log result |
	log := OrderedCollection new.
	result := [ [ Error signal: 'first' ] on: Warning do: [ :w | log add: #between. w return: 1 ] ]
		on: Error
		do: [ :e | Warning signal: 'second'. log add: #went. e return: 2 ].
	self assert: 1 equals: result.
	self assert: #(#between) asArray equals: log asArray
]

{ #category : #'tests - the default action' }
ConformanceRestartTest >> testASignalLastsUntilItsDefaultActionHasEnded [
	"§5.5.5, §5.5.6: during it the restarts are there and the signal can be resumed. return: and retry
	need a handler, and there is none. Afterwards, and for an exception never signalled, there is
	nothing to inspect."
	| var kept result fault |
	fault := [ :aBlock | [ aBlock value. #ok ] on: CannotReturn do: [ :e | e return: #cannotReturn ] ].
	result := [ (ConformanceChosenException resumable: true defaultAction: [ :e |
			kept := e.
			self assert: #(#resume #use) asArray equals: (self namesOf: e).
			self assert: #cannotReturn equals: (fault value: [ e return: 1 ]).
			self assert: #cannotReturn equals: (fault value: [ e retry ]).
			e invokeRestart: #use with: 5.
			#late ]) signal ] withRestart: #use do: [ :given | given + 1 ].
	self assert: 6 equals: result.
	self waysToResume do: [ :way |
		self assert: 8 equals: (ConformanceChosenException resumable: true defaultAction: [ :e |
			self resume: e with: 7 by: way. #late ]) signal + 1 ].
	{ kept. Error new } do: [ :each |
		self assert: #cannotReturn equals: (fault value: [ each restarts ]).
		self assert: #cannotReturn equals: (fault value: [ each hasRestart: #use ]).
		self assert: #cannotReturn equals: (fault value: [ each invokeRestart: #use with: 1 ]) ]
]

{ #category : #'tests - the default action' }
ConformanceRestartTest >> testTheDefaultActionAfterOuterAnswersThere [
	"§5.5.5: for a resumable exception the outer expression has the value, for a passed one the signal
	expression."
	#(#(#outer 11 #(#innerContinued)) #(#pass 2 #())) do: [ :row | | log result |
		log := OrderedCollection new.
		result := [ (ConformanceChosenException resumable: true defaultAction: [ 1 ]) signal + 1 ]
			on: ConformanceChosenException
			do: [ :e | | value |
				value := e perform: (row at: 1).
				log add: #innerContinued.
				value + 10 ].
		self assert: (row at: 2) equals: result.
		self assert: (row at: 3) asArray equals: log asArray ]
]

{ #category : #'tests - copies' }
ConformanceRestartTest >> testACopyMadeInAHandlerIsNoSignal [
	<conforms: 'F-34.3-623'>
	"§34.3 'a copy of an exception made inside its handler being an unsignaled exception: resume:,
	return:, and retry sent to the copy failing without effect on the original signal, no restart of
	the original signal visible or invocable through the copy, and the original handler completing
	normally afterwards' (§28.2): each fails with CannotReturn (§5.5.6). Nothing is unwound: the
	ensure: runs when the handler completes, and the protected block has been entered once. The copy
	has the text and no signaller's context; a deep copy is no other. Signalling the copy is a new
	signal, handled by its own handler."
	{ Warning. Error } do: [ :class |
		#(#copy #deepCopy) do: [ :selector | | log result |
			log := OrderedCollection new.
			result := [ [ [ log add: #entered. class signal: 'the original'. log add: #late ] ensure: [ log add: #ensure ] ]
					withRestart: #use
					do: [ :given | log add: #restart. given ] ]
				on: class
				do: [ :e | | copy context |
					context := e signalerContext.
					copy := e perform: selector.
					self deny: copy == e.
					self assert: class equals: copy class.
					self assert: 'the original' equals: copy messageText.
					self assert: copy signalerContext isNil.
					self assert: copy signalContext isNil.
					{ [ copy resume: 1 ]. [ copy return: 1 ]. [ copy retry ]. [ copy restarts ]. [ copy hasRestart: #use ].
					  [ copy invokeRestart: #use with: 1 ]. [ copy invokeRestart: #resume with: 1 ] } do: [ :each |
						self assert: #CannotReturn equals: (self faultOf: each) ].
					self assert: 9 equals: ([ copy signal ] on: class do: [ :again | again return: 9 ]).
					self assert: #(#entered) asArray equals: log asArray.
					self assert: context notNil.
					self assert: e signalerContext == context.
					self assert: (e hasRestart: #use).
					log add: #handled.
					e return: 7 ].
			self assert: 7 equals: result.
			self assert: #(#entered #handled #ensure) asArray equals: log asArray ] ]
]
