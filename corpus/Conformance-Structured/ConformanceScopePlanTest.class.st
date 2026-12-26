"TaskScope run: … answering: …: the answer plan of the body of a task scope (spec §19.12.4, §19.12.6; ADR-041 E).
The plan is asked when a signal leaves the body without an accepting handler in it, and chooses among the
restarts established there. It governs the body alone, no child.

What was chosen shows who has answered: each plan chooses a restart of its own name."
Class {
	#name : #ConformanceScopePlanTest,
	#superclass : #ConformanceStructuredCase,
	#category : 'Conformance-Structured'
}

{ #category : #fixtures }
ConformanceScopePlanTest class >> asking: aName do: aBlock [
	"aBlock's value, or aName where the restart of that name around it is chosen."
	^ aBlock withRestart: aName offering: #() do: [ aName ]
]

{ #category : #fixtures }
ConformanceScopePlanTest class >> on: aSelector choose: aName [
	^ AnswerPlan on: aSelector choose: aName with: #()
]

{ #category : #fixtures }
ConformanceScopePlanTest class >> run: aBlock answering: aPlanOrNil [
	^ aPlanOrNil isNil
		ifTrue: [ TaskScope run: aBlock ]
		ifFalse: [ TaskScope run: aBlock answering: aPlanOrNil ]
]

{ #category : #fixtures }
ConformanceScopePlanTest class >> spinningIn: aScope log: aLog [
	"A child of aScope that has begun and runs until it is cancelled, or until the body that goes on sets the flag which
	I answer. aLog says #cancelled or #finished."
	| flag begun |
	flag := SharedStorage size: 1 initial: 0.
	begun := SharedStorage size: 1 initial: 0.
	aScope fork: [
		[ begun at: 1 put: 1. self waitForFlag: flag. self logEntry: #finished in: aLog ]
			ifCurtailed: [ self logEntry: #cancelled in: aLog ] ].
	self waitForFlag: begun.
	^ flag
]

{ #category : #fixtures }
ConformanceScopePlanTest class >> failUnder: aPlanOrNil log: aLog [
	"A scope with a child. Its body signals an error under three restarts, #ofTheScope, #ofTheProcess and
	#ofTheSupervisor, and ends the child if it goes on. aLog has what became of the child, and #wentOn."
	^ self
		run: [ :scope |
			| flag chosen |
			flag := self spinningIn: scope log: aLog.
			chosen := self asking: #ofTheScope do: [
				self asking: #ofTheProcess do: [ self asking: #ofTheSupervisor do: [ ZeroDivide signal: 'the body' ] ] ].
			flag at: 1 put: 1.
			chosen ]
		answering: aPlanOrNil
]

{ #category : #tests }
ConformanceScopePlanTest >> testThePlanOfAScopesBodyAnswersForIt [
	<conforms: 'F-34.3-840'>
	"§19.12.4, §19.12.6: 'a task scope whose body signals an Error that no handler within it accepts, under a plan with
	an entry for it: the restart in the body invoked, the body continuing, no child cancelled, and neither the plan of
	the process nor its supervisor asked; and, with no applicable entry, the outcome that the scope has without a plan'."
	| ofTheProcess none |
	ofTheProcess := ConformanceScopePlanTest on: ZeroDivide choose: #ofTheProcess.
	{ [ :body | (Task execute: body answering: ofTheProcess) awaitOutcome ].
		[ :body | (Task executeSupervised: body) awaitOutcomeOrOffer ] } do: [ :endOf |
			| log outcome |
			log := self newLog.
			outcome := endOf value: [
				ConformanceScopePlanTest
					failUnder: (ConformanceScopePlanTest on: ZeroDivide choose: #ofTheScope)
					log: log ].
			self deny: (outcome isKindOf: LiveOffer).
			self assert: #ofTheScope equals: outcome value.
			self assert: #(#finished) asArray equals: (self entriesOf: log) ].
	none := {
		[ ConformanceScopePlanTest on: KeyNotFound choose: #ofTheScope ].
		[ ConformanceScopePlanTest on: ZeroDivide choose: #nowhere ].
		[ AnswerPlan on: ZeroDivide choose: #ofTheScope with: { 1 } ].
		[ nil ] }.
	none do: [ :plan | | log |
		log := self newLog.
		self
			assert: #ScopeFailure -> 'the body'
			equals: ([ ConformanceScopePlanTest failUnder: plan value log: log ]
				on: Error
				do: [ :e | e return: e class name asSymbol -> e cause messageText ]).
		self assert: #(#cancelled) asArray equals: (self entriesOf: log) ]
]

{ #category : #'tests - nested scopes' }
ConformanceScopePlanTest class >> nestedUnder: anArray log: aLog [
	"A scope in a scope, each under the plan that anArray names for it, #inner and #outer, where it is not nil. The body
	of the inner one signals an error under a restart for each plan, and has a child."
	| plan |
	plan := [ :aName | aName isNil ifTrue: [ nil ] ifFalse: [ self on: ZeroDivide choose: aName ] ].
	^ self
		run: [ :outer |
			self
				run: [ :inner |
					| flag chosen |
					flag := self spinningIn: inner log: aLog.
					chosen := self asking: #inner do: [
						self asking: #outer do: [ self asking: #process do: [ ZeroDivide signal ] ] ].
					flag at: 1 put: 1.
					#wentOnWith -> chosen ]
				answering: (plan value: (anArray at: 1)) ]
		answering: (plan value: (anArray at: 2))
]

{ #category : #'tests - nested scopes' }
ConformanceScopePlanTest class >> signalBetween: aClass [
	"An exception in the inner body of two scopes. The plan of the outer one has an entry for it, and a handler lies
	between the two."
	^ TaskScope
		run: [ :outer |
			[ TaskScope run: [ :inner | self asking: #outer do: [ aClass new signal ] ] ]
				on: aClass
				do: [ :e | e return: #handled ] ]
		answering: (self on: aClass choose: #outer)
]

{ #category : #'tests - nested scopes' }
ConformanceScopePlanTest >> testThePlansOfNestedScopes [
	<conforms: 'F-34.3-841'>
	"§19.12.4: 'nested task scopes in a process that is governed by a plan as well, with an Error in the inner body that no
	handler within that body accepts, and a restart in the inner body for each of the three plans to choose: the restart
	of the inner scope's plan invoked when all three have an applicable entry, that of the outer scope's plan when the
	inner one has none, and that of the process's plan when neither scope's plan has one, each time with the inner body
	continuing and no child cancelled; and, for an exception that is not an Error, a handler between the two scopes
	running although the plan of the outer one has an applicable entry'."
	{ { #inner. #outer } -> #inner. { nil. #outer } -> #outer. { #nowhere. #outer } -> #outer.
		{ #nowhere. #nowhere } -> #process. { nil. nil } -> #process } do: [ :row | | log names |
			log := self newLog.
			names := row key asReadOnlyCopy.
			self
				assert: #wentOnWith -> row value
				equals: (Task
					execute: [ ConformanceScopePlanTest nestedUnder: names log: log ]
					answering: (ConformanceScopePlanTest on: ZeroDivide choose: #process)) value.
			self assert: #(#finished) asArray equals: (self entriesOf: log) ].
	self assert: #handled equals: (ConformanceScopePlanTest signalBetween: TestFailure).
	self assert: #outer equals: (ConformanceScopePlanTest signalBetween: ZeroDivide)
]

{ #category : #'tests - nested scopes' }
ConformanceScopePlanTest >> testThePlanChoosesInItsBodyAlone [
	"§19.12.4: 'Each plan chooses only among the restarts established in the body that it governs, the bodies nested in it
	included.' The scope failure of the inner body is a signal of the outer one, whose plan is asked for it too."
	| nested |
	self
		assert: #ScopeFailure
		equals: ([ ConformanceScopePlanTest asking: #around do: [
				TaskScope
					run: [ :scope | ZeroDivide signal ]
					answering: (ConformanceScopePlanTest on: ZeroDivide choose: #around) ] ]
			on: ScopeFailure
			do: [ :e | e return: e class name asSymbol ]).
	nested := [ :outerPlan :innerPlan |
		TaskScope
			run: [ :outer |
				ConformanceScopePlanTest asking: #between do: [
					TaskScope run: [ :inner | ZeroDivide signal ] answering: innerPlan ] ]
			answering: outerPlan ].
	{ ZeroDivide. ScopeFailure } do: [ :class |
		self
			assert: #between
			equals: (nested
				value: (ConformanceScopePlanTest on: class choose: #between)
				value: (ConformanceScopePlanTest on: Error choose: #between)) ]
]

{ #category : #'tests - cleanup blocks' }
ConformanceScopePlanTest class >> cleanUpUnder: aPlan log: aLog [
	"The body fails, and its cleanup block signals under #inTheBlock, with #inTheBody around the whole. aLog says how the
	cleanup block ends. The answer is the text of the failure that the scope failure contains."
	^ [ TaskScope
		run: [ :scope |
			self asking: #inTheBody do: [
				[ ZeroDivide signal: 'the body' ] ensure: [
					self logEntry: (self asking: #inTheBlock do: [ KeyNotFound signal: 'the cleanup' ]) in: aLog.
					self logEntry: #completed in: aLog ] ] ]
		answering: aPlan ]
			on: ScopeFailure
			do: [ :e | e return: e cause messageText ]
]

{ #category : #'tests - cleanup blocks' }
ConformanceScopePlanTest >> testThePlanInACleanupBlockOfTheFailingBody [
	<conforms: 'F-34.3-842'>
	"§19.12.6: 'a cleanup block of a failing scope body that signals an Error which no handler within the block accepts,
	under a plan of that body: with an entry that names a restart established within the cleanup block, that restart
	invoked, the cleanup block completing, and the scope failure containing the original failure; and with an entry that
	names only a restart established in the body outside the cleanup block, that restart not invoked, and the scope
	failure containing the Error of the cleanup block'. This process has no plan and no supervisor."
	{ #inTheBlock -> 'the body' -> #(#inTheBlock #completed). #inTheBody -> 'the cleanup' -> #() } do: [ :row | | log |
		log := self newLog.
		self
			assert: row key value
			equals: (ConformanceScopePlanTest
				cleanUpUnder: (ConformanceScopePlanTest on: KeyNotFound choose: row key key)
				log: log).
		self assert: row value asArray equals: (self entriesOf: log) ]
]

{ #category : #'tests - which signals' }
ConformanceScopePlanTest class >> signal: aClass under: aPlanOrNil [
	"A handler outside the scope takes aClass."
	^ [ self
		run: [ :scope | self asking: #ofTheScope do: [ aClass new signal. #wentOn ] ]
		answering: aPlanOrNil ]
			on: aClass
			do: [ :e | e return: #handled ]
]

{ #category : #'tests - which signals' }
ConformanceScopePlanTest >> testThePlanComesBeforeAHandlerOutside [
	"§19.12.4: for an exception that is no Error a handler outside the scope is asked after the plan. A Warning or a
	Notification goes to that handler first: 'the plan of a scope body is asked only when no handler accepts it and its
	default action would end the process.'"
	| plan |
	plan := ConformanceScopePlanTest on: Exception choose: #ofTheScope.
	{ TestFailure -> #ofTheScope. Exception -> #ofTheScope. Warning -> #handled. Notification -> #handled } do: [ :row |
		self assert: row value equals: (ConformanceScopePlanTest signal: row key under: plan).
		self assert: #handled equals: (ConformanceScopePlanTest signal: row key under: nil) ]
]

{ #category : #'tests - which signals' }
ConformanceScopePlanTest class >> warnInScopes: aClass [
	"No handler takes the exception, which is signalled in a scope in a scope, each with a plan."
	^ TaskScope
		run: [ :outer |
			TaskScope
				run: [ :inner |
					self asking: #outer do: [ self asking: #inner do: [ aClass new signal. #wentOn ] ] ]
				answering: (self on: KeyNotFound choose: #inner) ]
		answering: (self on: Exception choose: #outer)
]

{ #category : #'tests - which signals' }
ConformanceScopePlanTest >> testAWarningIsAskedAboutWhereItWouldEndTheProcess [
	"See testThePlanComesBeforeAHandlerOutside. The plans of nested scopes are asked in their order there, and that of the
	process after them."
	| plan |
	plan := ConformanceScopePlanTest on: Exception choose: #inner.
	{ Warning -> #wentOn. ConformanceEndingWarning -> #outer } do: [ :row | | class |
		class := row key.
		self
			assert: row value
			equals: (Task execute: [ ConformanceScopePlanTest warnInScopes: class ] answering: plan) value ]
]

{ #category : #'tests - which signals' }
ConformanceScopePlanTest class >> forward: how from: aSymbol [
	"A handler forwards an error with #near on offer around that. aSymbol: #inside, it lies in the scope's body, or
	#entered, it has opened the scope with the plan itself."
	| hand plan |
	hand := [ :e | self asking: #near do: [
		how == #pass ifTrue: [ e pass ] ifFalse: [ how == #outer ifTrue: [ e outer ] ifFalse: [ e signal ] ] ] ].
	plan := AnswerPlan on: ZeroDivide choose: #near with: #().
	^ [ aSymbol == #inside
		ifTrue: [ TaskScope
			run: [ :scope | [ ZeroDivide signal ] on: ZeroDivide do: [ :e | e return: (hand value: e) ] ]
			answering: plan ]
		ifFalse: [ [ ZeroDivide signal ]
			on: ZeroDivide
			do: [ :e | e return: (TaskScope run: [ :scope | hand value: e ] answering: plan) ] ] ]
				on: ScopeFailure , ZeroDivide
				do: [ :e | e return: #left ]
]

{ #category : #'tests - which signals' }
ConformanceScopePlanTest >> testAForwardedErrorUnderAPlan [
	"§19.12.4, the table: after pass the signal is the one that the handler was handling, which does not see #near, and
	which lies outside a scope that the handler has entered. outer and signal signal where they stand."
	#(#inside #entered) do: [ :place |
		{ #pass -> #left. #outer -> #near. #signal -> #near } do: [ :row |
			self assert: row value equals: (ConformanceScopePlanTest forward: row key from: place) ] ]
]

{ #category : #'tests - children' }
ConformanceScopePlanTest >> testNoChildIsGoverned [
	"§19.12.6: a plan is not inherited. A child's error is no signal of the body; the scope failure that join signals is
	one."
	| joining |
	joining := [ :aClass |
		[ TaskScope
			run: [ :scope |
				scope fork: [ ConformanceScopePlanTest asking: #skip do: [ ZeroDivide signal ] ].
				ConformanceScopePlanTest asking: #skip do: [ scope join. #joined ] ]
			answering: (ConformanceScopePlanTest on: aClass choose: #skip) ]
				on: ScopeFailure
				do: [ :e | e return: #failed ] ].
	self assert: #failed equals: (joining value: ZeroDivide).
	self assert: #skip equals: (joining value: ScopeFailure)
]

{ #category : #'tests - evaluations' }
ConformanceScopePlanTest class >> skip: anInteger times: aBound [
	"How many of anInteger errors the plan has answered, as the body goes on, or #left."
	^ [ TaskScope
		run: [ :scope |
			((1 to: anInteger) collect: [ :each | self asking: #skip do: [ ZeroDivide signal ] ]) asArray size ]
		answering: (AnswerPlan on: ZeroDivide choose: #skip with: #() times: aBound) ]
			on: ScopeFailure
			do: [ :e | e return: #left ]
]

{ #category : #'tests - evaluations' }
ConformanceScopePlanTest >> testABoundIsForOneEvaluation [
	"§19.12.6. retry evaluates the scope again, and the entry is unused then."
	| var rounds plan |
	self assert: 3 equals: (ConformanceScopePlanTest skip: 3 times: 3).
	self assert: #left equals: (ConformanceScopePlanTest skip: 4 times: 3).
	rounds := 0.
	plan := ConformanceScopePlanTest on: ZeroDivide choose: #skip.
	self
		assert: #skip
		equals: ([ TaskScope
			run: [ :scope |
				rounds := rounds + 1.
				ConformanceScopePlanTest asking: #skip do: [ ZeroDivide signal ].
				rounds < 3 ifTrue: [ ZeroDivide signal ].
				ConformanceScopePlanTest asking: #skip do: [ #skip ] ]
			answering: plan ]
				on: ScopeFailure
				do: [ :e | e retry ]).
	self assert: 3 equals: rounds
]

{ #category : #'tests - evaluations' }
ConformanceScopePlanTest >> testTheWorkIsDoneAgainUnderAPlanOfTheLapsedOffer [
	"§19.12.11: the handler outside runs the body again in the same process, under a choice that it had on offer."
	| log |
	log := self newLog.
	self
		assert: #ofTheProcess
		equals: ([ ConformanceScopePlanTest failUnder: nil log: log ]
			on: ScopeFailure
			do: [ :e |
				e return: (ConformanceScopePlanTest
					failUnder: (e cause lapsedOffer planChoosing: #ofTheProcess)
					log: log) ]).
	self assert: #(#cancelled #finished) asArray equals: (self entriesOf: log)
]

{ #category : #'tests - evaluations' }
ConformanceScopePlanTest >> testWhatTheScopeDoesNotTake [
	"InvalidArgument before anything has begun; in a transaction the refusal of run: itself."
	| before plan |
	before := self ledgerFootprint.
	plan := ConformanceScopePlanTest on: ZeroDivide choose: #skip.
	{ [ TaskScope run: [ #none ] answering: plan ].
		[ TaskScope run: [ :one :two | #none ] answering: plan ].
		[ TaskScope run: #body answering: plan ].
		[ TaskScope run: [ :scope | #none ] answering: nil ].
		[ TaskScope run: [ :scope | #none ] answering: AnswerPlan basicNew ].
		[ TaskScope run: [ :scope | #none ] answering: CapturePlan supervised ] } do: [ :each |
			self assert: #InvalidArgument equals: (ConformanceStructuredCase faultOf: each) ].
	self assert: 0 equals: (self scopesOf: before).
	self assert: 7 equals: (TaskScope run: [ :scope | (scope fork: [ 7 ]) value ] answering: plan).
	self
		assert: #TransactionEffectError
		equals: (ConformanceStructuredCase faultOf: [
			Transaction atomic: [ TaskScope run: [ :scope | #none ] answering: plan ] ])
]
