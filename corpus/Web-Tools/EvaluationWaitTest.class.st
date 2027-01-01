"An evaluation that waits at its error until somebody chooses how it goes on (the administrator's decisions D243 and D267; ADR-035): EvaluationWait, where a choice, the end of the time and a cancel meet; EvaluationQuestion, which asks and reads what was chosen; and a durable ToolSession around them, driven by the test as ToolSessionTest drives one. The pairs of what can end a wait are tried in both orders: at the cells, where each order is a sequence of messages, and in a session."
Class {
	#name : #EvaluationWaitTest,
	#superclass : #TestCase,
	#instVars : [ 'connection', 'session', 'lastId', 'handles', 'recorder', 'received', 'sentOn' ],
	#category : 'Web-Tools'
}

{ #category : #fixtures }
EvaluationWaitTest class >> kept: aSharedReference [
	"A program that keeps its work: a handler inside the transaction gives the division its value."
	| var value |
	value := nil.
	Transaction atomic: [
		aSharedReference at: 1 put: 10.
		value := [ 1 / 0 ] on: ZeroDivide do: [ :error | error resume: 5 ] ].
	^ { aSharedReference at: 1. value }
]

{ #category : #fixtures }
EvaluationWaitTest class >> askedOutside: aSharedReference [
	"A program whose handler stands around its transaction: { what the cell holds when it is asked. whether it could resume }."
	^ [ Transaction atomic: [
		aSharedReference at: 1 put: 10.
		1 / 0 ] ]
		on: ZeroDivide
		do: [ :error | error return: { aSharedReference at: 1. error isResumable } ]
]

{ #category : #fixtures }
EvaluationWaitTest class >> undone: aSharedReference [
	"A program whose transaction nobody inside saves; #skip is around it, #inside within it."
	^ [ Transaction atomic: [
		aSharedReference at: 1 put: 10.
		[ 1 / 0 ] withRestart: #inside do: [ 1 ] ] ] withRestart: #skip report: 'Go on without the transaction' do: [ aSharedReference at: 1 ]
]

{ #category : #fixtures }
EvaluationWaitTest class >> lendingWhileItFails [
	"Two invocations wait for an answer with a slot lent to each, and the handler that is to give it fails. Before it
	fails for the second, the first has ended and returned its slot."
	| slots var answered |
	answered := 0.
	slots := (SharedStorage managedSize: 2 initial: 0) registerDisjointRanges: #( #(1 1) #(2 1) ).
	^ [ #(1 2)
		parallelDo: [ :index | [ Error signal: 'in an invocation' ] withRestart: #skip offering: #() do: [ 0 ] ]
		under: (BorrowRequest exclusiveEach: slots) , CapturePlan supervised.
	#done ]
		on: RestartOffered
		do: [ :offered |
			[ RuntimeDiagnostics leasesIssued > (2 - answered) ] whileTrue: [ Processor yield ].
			1 / 0.
			answered := answered + 1.
			offered answer: #skip ]
]

{ #category : #running }
EvaluationWaitTest >> setUp [
	lastId := 0.
	handles := Dictionary new.
	received := OrderedCollection new.
	recorder := ChangeJournal recorder.
	connection := RecordingConnection new keepOpen; yourself.
	session := ToolSession on: connection.
	session graceMillis: 60000; connections: self; cancelGraceMillis: 120000.
	session
		serveAs: 800000 + (self identityHash \\ 99991)
		token: (SessionToken withText: 'evaluationWaitTestId')
		queue: (SharedQueue new: 16)
		control: (SharedStorage size: 3 initial: nil).
	session announce: false
]

{ #category : #running }
EvaluationWaitTest >> tearDown [
	session finish.
	ChangeJournal install: recorder
]

{ #category : #support }
EvaluationWaitTest >> connectionFor: aHandle [
	"What the session builds for a handle that the test handed it (ToolSession >> connections:)."
	^ handles at: aHandle
]

{ #category : #support }
EvaluationWaitTest >> serveUntil: aBlock [
	1 to: 400000 do: [ :i |
		aBlock value ifTrue: [ ^ self ].
		session serveSlice ifFalse: [ aBlock value ifTrue: [ ^ self ]. ^ self fail: 'the session retired' ].
		Processor yield ].
	self fail: 'the awaited condition never held'
]

{ #category : #support }
EvaluationWaitTest >> sleepServingUntil: aBlock [
	"serveUntil: with a sleep in each round, in which the reference executor's clock moves."
	[ aBlock value ] whileFalse: [
		session serveSlice.
		SystemClock sleepMillis: 1 ]
]

{ #category : #support }
EvaluationWaitTest >> send: anOperation args: someArguments [
	"Queue a request, its arguments given in pairs, and answer its id."
	| args |
	args := Dictionary new.
	someArguments pairsDo: [ :key :value | args at: key put: value ].
	lastId := lastId + 1.
	connection queue: (Json render: (Dictionary new at: 'id' put: lastId; at: 'op' put: anOperation; at: 'args' put: args; yourself)).
	^ lastId
]

{ #category : #support }
EvaluationWaitTest >> received [
	"What the attached connection was sent, parsed once."
	[ received size < connection sent size ] whileTrue: [ received add: (Json parse: (connection sent at: received size + 1)) ].
	^ received
]

{ #category : #support }
EvaluationWaitTest >> replyTo: anId [
	^ self received detect: [ :each | (each at: 'id' ifAbsent: [ nil ]) = anId ] ifNone: [ nil ]
]

{ #category : #support }
EvaluationWaitTest >> repliesTo: anId [
	^ (self received select: [ :each | (each at: 'id' ifAbsent: [ nil ]) = anId ]) size
]

{ #category : #support }
EvaluationWaitTest >> events: aName [
	^ ((self received select: [ :each | (each at: 'event' ifAbsent: [ nil ]) = aName ]) collect: [ :each | each at: 'data' ]) asArray
]

{ #category : #support }
EvaluationWaitTest >> ask: anOperation args: someArguments [
	"The reply to a request."
	| id |
	id := self send: anOperation args: someArguments.
	self serveUntil: [ (self replyTo: id) notNil ].
	^ self replyTo: id
]

{ #category : #support }
EvaluationWaitTest >> evaluate: aSource [
	^ self ask: 'eval.evaluate' args: { 'source'. aSource. 'waitAtError'. true }
]

{ #category : #support }
EvaluationWaitTest >> waiting: aReply [
	"What aReply tells of a wait."
	self assert: (aReply includesKey: 'result') description: (Json render: aReply).
	^ (aReply at: 'result') at: 'waiting' ifAbsent: [ self fail: 'the evaluation does not wait: ', (Json render: aReply) ]
]

{ #category : #support }
EvaluationWaitTest >> waitingForMillis: anInteger purpose: aString [
	"What is told of a wait of anInteger milliseconds, or of one ten times as long, and so on, where the machine was so slow that the time was up before the session looked."
	| var limit var reply |
	self evaluate: '3 + 4'.
	limit := anInteger.
	[ session evaluationWait limitMillis: limit.
	reply := self ask: 'eval.evaluate' args: { 'source'. '1 / 0'. 'waitAtError'. true. 'purpose'. aString }.
	limit := limit * 10.
	(reply includesKey: 'result') or: [ limit > 1000000 ] ] whileFalse.
	^ self waiting: reply
]

{ #category : #support }
EvaluationWaitTest >> choose: aChoice in: aWaiting args: someArguments [
	^ self ask: 'eval.choose' args: { 'number'. aWaiting at: 'number'. 'choice'. aChoice } , someArguments
]

{ #category : #support }
EvaluationWaitTest >> printed: aReply [
	self assert: (aReply includesKey: 'result') description: (Json render: aReply).
	^ (aReply at: 'result') at: 'printString' ifAbsent: [ self fail: 'no value: ', (Json render: aReply) ]
]

{ #category : #support }
EvaluationWaitTest >> tagOf: aReply [
	self assert: (aReply includesKey: 'error') description: (Json render: aReply).
	^ (aReply at: 'error') at: 'tag'
]

{ #category : #support }
EvaluationWaitTest >> reload [
	"The page's connection ends, and a newer one that presents the session's id takes its place. Answers session.attached's data."
	connection endInput.
	self serveUntil: [ session isAttached not ].
	^ self reattach
]

{ #category : #support }
EvaluationWaitTest >> reattach [
	| next |
	next := RecordingConnection new keepOpen; yourself.
	handles at: handles size + 1 put: next.
	(SharedQueue on: session requestQueue reference) nextPut: (SessionRequest attach: handles size).
	connection := next.
	received := OrderedCollection new.
	self serveUntil: [ (self events: 'session.attached') notEmpty ].
	^ (self events: 'session.attached') first
]

{ #category : #support }
EvaluationWaitTest >> limitGlobal: anObject during: aBlock [
	"aBlock with the image's limit bound to anObject."
	| kept |
	kept := Smalltalk at: EvaluationWait limitName.
	Smalltalk at: EvaluationWait limitName put: anObject.
	^ aBlock ensure: [ Smalltalk at: EvaluationWait limitName put: kept ]
]

{ #category : #support }
EvaluationWaitTest >> unservedUntil: aBlock [
	"Wait until aBlock is true while the session is not served: what its evaluator does meanwhile the session finds afterwards, all of it. By sleeping, in which the reference executor's clock moves."
	1 to: 20000 do: [ :i |
		aBlock value ifTrue: [ ^ self ].
		SystemClock sleepMillis: 1 ].
	self fail: 'the awaited condition never held'
]

{ #category : #support }
EvaluationWaitTest >> running [
	"The session's first request that is not answered to its client."
	^ (session instVarNamed: 'answers') first
]

{ #category : #'tests - the cells' }
EvaluationWaitTest >> testOneOfAChoiceTheTimeAndACancelEndsAWait [
	"Each pair in both orders, at the cells themselves, which the front process and the evaluation change in transactions of their own: whichever comes second finds the wait as the first left it. The request to answer changes with the choice that is put, and only then."
	| front turn var number |
	front := EvaluationWait new.
	turn := EvaluationWait on: front reference.
	turn begin: 1 answering: 10.
	self assert: 10 equals: turn answering.
	"The choice, then the time: the choice counts."
	number := turn openWaitOf: 1.
	self assert: (front choose: 'a' in: number answering: 11).
	self assert: 11 equals: turn answering.
	self deny: (turn closeUnlessChosen: number).
	self assert: 'a' equals: (turn choiceIn: number).
	self assert: (turn closeTaking: number).
	"The time, then the choice."
	number := turn openWaitOf: 1.
	self assert: (turn closeUnlessChosen: number).
	self deny: (front choose: 'b' in: number answering: 12).
	self assert: (turn choiceIn: number) isNil.
	self assert: 11 equals: turn answering.
	"Two choices; the first is refused, and the second counts."
	number := turn openWaitOf: 1.
	self assert: (front choose: 'f' in: number answering: 13).
	self deny: (front choose: 'g' in: number answering: 14).
	self assert: 13 equals: turn answering.
	turn refuse: number.
	self assert: (front choose: 'g' in: number answering: 15).
	self assert: 'g' equals: (turn choiceIn: number).
	"An old number reaches no later wait."
	self assert: (turn openWaitOf: 1) > number.
	self deny: (front choose: 'h' in: number answering: 16).
	self assert: 15 equals: turn answering.
	"The choice, then the cancel: the choice is not taken, and the evaluation waits nowhere again."
	number := turn openNumber.
	self assert: (front choose: 'c' in: number answering: 17).
	front endThrough: 1.
	self assert: (turn choiceIn: number) isNil.
	self deny: (turn closeTaking: number).
	self assert: (turn openWaitOf: 1) isNil.
	self assert: 17 equals: turn answering
]

{ #category : #'tests - the cells' }
EvaluationWaitTest >> testWhoseWaitsAreOver [
	"endThrough: is for one evaluation and those before it: a cancel that comes late, for an evaluation that has ended, leaves the wait of the next one. After endAll there is none."
	| front turn var number |
	front := EvaluationWait new.
	turn := EvaluationWait on: front reference.
	"The choice taken, then the cancel, which finds no wait; the cancel, then the choice; the cancel, then the time."
	turn begin: 1 answering: 1.
	number := turn openWaitOf: 1.
	self assert: (front choose: 'd' in: number answering: 2).
	self assert: (turn closeTaking: number).
	front endThrough: 1.
	turn begin: 2 answering: 3.
	number := turn openWaitOf: 2.
	front endThrough: 1.
	self assert: number equals: front openNumber.
	front endThrough: 2.
	self assert: front openNumber isNil.
	self deny: (front choose: 'e' in: number answering: 4).
	self deny: (turn closeUnlessChosen: number).
	"The time, then the cancel."
	turn begin: 3 answering: 5.
	number := turn openWaitOf: 3.
	self assert: (turn closeUnlessChosen: number).
	front endThrough: 3.
	self assert: (turn openWaitOf: 3) isNil.
	turn begin: 4 answering: 6.
	self assert: (turn openWaitOf: 4) notNil.
	front endAll.
	self assert: front openNumber isNil.
	turn begin: 5 answering: 7.
	self assert: (turn openWaitOf: 5) isNil
]

{ #category : #'tests - the cells' }
EvaluationWaitTest >> testTheTimeDoesNotEndAHeldWait [
	"While the front process tells of a wait and refuses what is queued behind it, the time waits, so that nothing behind has begun; a cancel does not. A wait that is over cannot be held."
	| front turn var number |
	front := EvaluationWait new.
	turn := EvaluationWait on: front reference.
	turn begin: 1 answering: 1.
	number := turn openWaitOf: 1.
	self assert: (front hold: number).
	self deny: (turn closeUnlessChosen: number).
	front release.
	self assert: (turn closeUnlessChosen: number).
	self deny: (front hold: number).
	number := turn openWaitOf: 1.
	self assert: (front hold: number).
	front endThrough: 1.
	self assert: front openNumber isNil.
	front release
]

{ #category : #'tests - the cells' }
EvaluationWaitTest >> testAChoiceThatACancelOvertakesIsNotMade [
	"The cancel closes the wait after the evaluation has read the choice and before it goes on by it (ChosenWaitFixture): the evaluation gives up. Without the cancel the same choice goes on. Either way the choice was put, and its request is the one to answer."
	#(false true) do: [ :cancelled | | question value failure |
		question := EvaluationQuestion
			session: session
			wait: (ChosenWaitFixture choosing: '{"id": 8, "choice": "value", "sources": ["5"]}' cancelled: cancelled)
			key: 1
			id: 7.
		failure := Dictionary new at: 'text' put: 'division by zero'; at: 'stack' put: #(); yourself.
		value := [ 1 / 0 ] on: ZeroDivide do: [ :error |
			(question transferFor: error failure: failure) ifNotNil: [ :transfer | transfer value ].
			error return: #gaveUp ].
		self assert: (cancelled ifTrue: [ #gaveUp ] ifFalse: [ 5 ]) equals: value.
		self assert: 8 equals: question id ]
]

{ #category : #'tests - the cells' }
EvaluationWaitTest >> testTheLimitIsAGlobalOfTheImage [
	"Bound to 600 in a fresh image, where a person reads it by its name; Smalltalk at:put: binds another value. A whole number from 1 to 86400 counts, anything else does not, and the wait says so."
	self assert: '600' equals: (self printed: (self ask: 'eval.evaluate' args: #('source' 'EvaluationWaitSeconds'))).
	self assert: 600 equals: EvaluationWait seconds.
	self assert: EvaluationWait limitNote isNil.
	{ 1. 1800. 86400 } do: [ :each |
		self limitGlobal: each during: [
			self assert: each equals: EvaluationWait seconds.
			self assert: EvaluationWait limitNote isNil ] ].
	{ 0. -5. 86401. 1.5. 3 / 2. 'soon'. #soon. 1 bitShift: 90. true. nil } do: [ :each |
		self limitGlobal: each during: [
			self assert: 600 equals: EvaluationWait seconds.
			self assert: (EvaluationWait limitNote includesSubstring: 'EvaluationWaitSeconds') ] ]
]

{ #category : #'tests - the cells' }
EvaluationWaitTest >> testARunningWaitKeepsItsLimit [
	"The limit is read when a wait begins; a limit that does not count is told with the wait."
	| first var second |
	first := self limitGlobal: 1800 during: [ self waiting: (self evaluate: '1 / 0. 3 weWaitNever') ].
	self assert: ((first at: 'secondsLeft') between: 1700 and: 1800).
	self deny: (first includesKey: 'note').
	self limitGlobal: 'soon' during: [
		self assert: ((self reload at: 'waiting') at: 'secondsLeft') > 1600.
		second := self waiting: (self choose: 'value' in: first args: #('sources' #('1'))) ].
	self assert: ((second at: 'secondsLeft') between: 500 and: 600).
	self assert: ((second at: 'note') includesSubstring: 'EvaluationWaitSeconds')
]

{ #category : #'tests - choices' }
EvaluationWaitTest >> testAValueGoesOn [
	"A division by zero is resumable: the wait describes the error as evaluationFailed would, and a number typed in becomes the division's value."
	| waiting |
	waiting := self waiting: (self evaluate: '#(7) collect: [ :each | each / 0 ]').
	self assert: 'division by zero' equals: (waiting at: 'text').
	self assert: (waiting at: 'number') isInteger.
	self assert: ((waiting at: 'stack') anySatisfy: [ :each | (each at: 'selector') = 'collect:' ]).
	self assert: (waiting at: 'resumable').
	self deny: (waiting at: 'sendAgain').
	self assert: (waiting at: 'restarts') isEmpty.
	self assert: 0 equals: (waiting at: 'borrows').
	self assert: ((waiting at: 'secondsLeft') between: 1 and: 600).
	self deny: (waiting includesKey: 'deadline').
	self assert: '#(42)' equals: (self printed: (self choose: 'value' in: waiting args: #('sources' #('42')))).
	self assert: '7' equals: (self printed: (self ask: 'eval.evaluate' args: #('source' '3 + 4')))
]

{ #category : #'tests - choices' }
EvaluationWaitTest >> testAUnitIsHandedOverAfterAWait [
	"A handler of the program sends a unit while the failing activation still runs, and passes the error on. The wait shows the stack, and the value that is chosen goes on with every variable as it was; nothing that the evaluation still uses was cleared (section 4.17.4)."
	| waiting names |
	waiting := self waiting: (self evaluate: '| region root receiver kept sum sent |
		region := OwnedRegion create.
		root := region allocateDuring: [ Array with: #root ].
		receiver := (Actor spawn: RecordingConnection with: (ActorSpec named: ''unitReceiver'')) reference.
		kept := OrderedCollection with: 40.
		sent := OrderedCollection new.
		sum := [ | part | part := [ :each | kept first + each ]. (part value: 1) + (1 / 0) ]
			on: ZeroDivide
			do: [ :e | sent add: ([ receiver send: #keepOpen: with: (TransferArgument root: root unit: (TransferUnit define: region)). #accepted ] on: Error do: [ :x | x return: x class name ]). e pass ].
		{ sum. sent first. kept first }').
	names := (waiting at: 'stack') collect: [ :each | each at: 'selector' ].
	self assert: (names includes: 'on:do:').
	self assert: '#(44 #accepted 40)' equals: (self printed: (self choose: 'value' in: waiting args: #('sources' #('3'))))
]

{ #category : #'tests - choices' }
EvaluationWaitTest >> testARestartGoesOn [
	"The restarts are listed innermost first, each with its text and the number of its arguments; the one that is chosen takes literals and objects of the workspace, in their order."
	| var waiting handle names reply |
	handle := ((self ask: 'eval.evaluate' args: #('source' 'OrderedCollection with: 8')) at: 'result') at: 'object'.
	waiting := self waiting: (self evaluate: '[ [ Error signal: ''no rate'' ] withRestart: #use do: [ :a :b :c | { a. b. c } ] ] withRestart: #skip report: ''Leave it out'' do: [ #left ]').
	names := (waiting at: 'restarts') collect: [ :each | { each at: 'name'. each at: 'text'. each at: 'parameterCount' } ].
	self assert: { { 'use'. nil. 3 }. { 'skip'. 'Leave it out'. 0 } } equals: names asArray.
	self deny: (waiting at: 'resumable').
	reply := self choose: 'restart' in: waiting args: { 'restart'. 'use'. 'sources'. { '''it''''s''' . nil. '-1.5' }. 'handles'. { nil. handle } }.
	self assert: ((self printed: reply) includesSubstring: 'it''').
	self assert: ((self printed: reply) includesSubstring: 'an OrderedCollection(8)').
	self assert: ((self printed: reply) includesSubstring: '-1.5').
	waiting := self waiting: (self evaluate: '[ Error signal: ''no rate'' ] withRestart: #skip do: [ #left ]').
	self assert: '#left' equals: (self printed: (self choose: 'restart' in: waiting args: #('restart' 'skip')))
]

{ #category : #'tests - choices' }
EvaluationWaitTest >> testTheMessageIsSentAgain [
	"The method is defined while the evaluation waits, by the same tab, which goes on browsing and saving; then the message is sent again. While the method is missing the message only fails again, and the evaluation waits anew."
	| var first var second var saved |
	[ first := self waiting: (self evaluate: 'ToolSessionEditFixture new weWaitTwice: 21').
	self assert: (first at: 'sendAgain').
	self assert: (first at: 'resumable').
	second := self waiting: (self choose: 'sendAgain' in: first args: #()).
	self assert: (second at: 'number') > (first at: 'number').
	saved := self ask: 'code.save' args: #('class' 'ToolSessionEditFixture' 'side' 'instance' 'source' 'weWaitTwice: n ^ n * 2' 'category' 'fixtures').
	self assert: 'weWaitTwice:' equals: ((saved at: 'result') at: 'selector').
	self assert: '42' equals: (self printed: (self choose: 'sendAgain' in: second args: #())) ]
		ensure: [
			(ToolSessionEditFixture includesSelector: #weWaitTwice:) ifTrue: [ ToolSessionEditFixture removeSelector: #weWaitTwice: ] ]
]

{ #category : #'tests - choices' }
EvaluationWaitTest >> testAMessageToSuperIsNotOfferedAgain [
	"The receiver's class has a method for the message that super did not find: sent again, that one would run. A value may still go on."
	| var waiting |
	[ ToolSessionEditFixture addSelector: #weWaitSuper withMethod: (Compiler compile: 'weWaitSuper ^ super weWaitSuper' in: ToolSessionEditFixture classified: #fixtures).
	waiting := self waiting: (self evaluate: 'ToolSessionEditFixture new weWaitSuper').
	self deny: (waiting at: 'sendAgain').
	self assert: 'badRequest' equals: (self tagOf: (self choose: 'sendAgain' in: waiting args: #())).
	self assert: '3' equals: (self printed: (self choose: 'value' in: waiting args: #('sources' #('3')))) ]
		ensure: [ ToolSessionEditFixture removeSelector: #weWaitSuper ]
]

{ #category : #'tests - choices' }
EvaluationWaitTest >> testGivingUpIsTheFailureOfToday [
	"The reply is the one of the same evaluation without waitAtError, but for its id."
	| waiting plain given |
	plain := self ask: 'eval.evaluate' args: #('source' '#(7) do: [ :each | each / 0 ]').
	waiting := self waiting: (self evaluate: '#(7) do: [ :each | each / 0 ]').
	given := self choose: 'giveUp' in: waiting args: #().
	self assert: 'evaluationFailed' equals: (self tagOf: given).
	self assert: (Json render: (plain at: 'error')) equals: (Json render: (given at: 'error'))
]

{ #category : #'tests - choices' }
EvaluationWaitTest >> testNothingToChooseEndsAtOnce [
	"An error that is not resumable and lies in no restart, and a source that does not compile."
	#('Error signal: ''no''' '3 +') do: [ :source |
		self assert: 'evaluationFailed' equals: (self tagOf: (self evaluate: source)) ].
	self assert: '7' equals: (self printed: (self evaluate: '3 + 4'))
]

{ #category : #'tests - choices' }
EvaluationWaitTest >> testAChoiceThatDoesNotFitLeavesTheWait [
	"An unknown restart, a wrong number of arguments, a value for an error that takes none, a handle that names nothing: badRequest, which tells of the wait once more, and the wait is as it was, under its number."
	| waiting |
	waiting := self waiting: (self evaluate: '[ Error signal: ''no rate'' ] withRestart: #use do: [ :rate | rate ]').
	{ { 'restart'. { 'restart'. 'other' } }.
	{ 'restart'. { 'restart'. 'use' } }.
	{ 'restart'. { 'restart'. 'use'. 'sources'. { '1'. '2' } } }.
	{ 'restart'. { 'restart'. 'use'. 'handles'. { 4711 } } }.
	{ 'restart'. { 'restart'. 'use'. 'sources'. { '1' }. 'handles'. { 1 } } }.
	{ 'restart'. { 'restart'. 'use'. 'sources'. { nil } } }.
	{ 'restart'. { 'sources'. { '1' } } }.
	{ 'restart'. { 'restart'. 'use'. 'sources'. { 1 } } }.
	{ 'value'. { 'sources'. { '1' } } }.
	{ 'sendAgain'. {} }.
	{ 'giveUp'. { 'sources'. { '1' } } }.
	{ 'retry'. {} } } do: [ :each | | reply |
		reply := self choose: each first in: waiting args: each last.
		self assert: 'badRequest' equals: (self tagOf: reply).
		self assert: (Json render: (waiting at: 'restarts')) equals: (Json render: (((reply at: 'error') at: 'waiting') at: 'restarts')) ].
	self assert: 'badRequest' equals: (self tagOf: (self ask: 'eval.choose' args: #('choice' 'giveUp'))).
	self assert: '9' equals: (self printed: (self choose: 'restart' in: waiting args: #('restart' 'use' 'sources' #('9'))))
]

{ #category : #'tests - choices' }
EvaluationWaitTest >> testOnlyLiteralsAreRead [
	"The literal of a number or of a String, and nothing else: no name, so no variable of the stopped program; no expression, no array, no two literals. Nothing is evaluated."
	| waiting |
	EvaluationWaitTest removeSideEffect.
	waiting := self waiting: (self evaluate: '| secret | secret := 77. secret / 0').
	#('secret' '3 + 4' '#(1 2)' '#symbol' 'nil' '$a' '3 4' '''a'' ''b''' '' '   ' '-' '''open' 'EvaluationWaitTest makeSideEffect' '3/4' 'thisContext') do: [ :source |
		self assert: 'badRequest' equals: (self tagOf: (self choose: 'value' in: waiting args: { 'sources'. { source } })) ].
	self deny: EvaluationWaitTest hasSideEffect.
	{ 'a text'. 'the source a text is neither a number nor a String. Write 42, or ''a text'' with its quotes,'. '  '. 'the source is empty. Write 42,' } pairsDo: [ :source :text |
		self assert: ((((self choose: 'value' in: waiting args: { 'sources'. { source } }) at: 'error') at: 'text') beginsWith: text) description: source ].
	self assert: '''it''''s ü''' equals: (self printed: (self choose: 'value' in: waiting args: { 'sources'. { ' ''it''''s ü'' ' } })).
	{ '16rFF'. '255'. '-1.5'. '-1.5'. ' 1.50s2 '. '1.50s2'. '100000000000000000000'. '100000000000000000000' } pairsDo: [ :source :shown |
		self assert: shown equals: (self printed: (self choose: 'value' in: (self waiting: (self evaluate: '1 / 0')) args: { 'sources'. { source } })) ]
]

{ #category : #fixtures }
EvaluationWaitTest class >> makeSideEffect [
	Smalltalk at: #EvaluationWaitTestEffect put: true.
	^ 1
]

{ #category : #fixtures }
EvaluationWaitTest class >> hasSideEffect [
	^ Smalltalk includesKey: #EvaluationWaitTestEffect
]

{ #category : #fixtures }
EvaluationWaitTest class >> removeSideEffect [
	self hasSideEffect ifTrue: [ Smalltalk removeKey: #EvaluationWaitTestEffect ]
]

{ #category : #'tests - replies' }
EvaluationWaitTest >> testWhatRanBeforeTheWaitIsAnswered [
	"Requests sent together: what the evaluator has run before the evaluation that waits is answered with what it came to, and first; what stands behind is refused. The session looks only when all of it has happened."
	| before failing inspected waits behind order |
	self evaluate: 'OrderedCollection with: 3'.
	before := self send: 'eval.evaluate' args: #('source' '100 factorial printString size').
	failing := self send: 'eval.evaluate' args: #('source' 'Error signal: ''no''').
	inspected := self send: 'inspect.object' args: #('ref' 1).
	waits := self send: 'eval.evaluate' args: { 'source'. '1 / 0'. 'waitAtError'. true }.
	behind := self send: 'eval.evaluate' args: #('source' '3 + 4').
	5 timesRepeat: [ session step ].
	self unservedUntil: [ session evaluationWait posts isEmpty not ].
	self serveUntil: [ (self replyTo: behind) notNil ].
	self assert: '158' equals: (self printed: (self replyTo: before)).
	self assert: 'evaluationFailed' equals: (self tagOf: (self replyTo: failing)).
	self assert: 'OrderedCollection' equals: (((self replyTo: inspected) at: 'result') at: 'className').
	self assert: 'evaluationWaiting' equals: (self tagOf: (self replyTo: behind)).
	order := (self received collect: [ :each | each at: 'id' ifAbsent: [ nil ] ]) select: [ :each | each notNil and: [ each >= before ] ].
	self assert: { before. failing. inspected. waits. behind } equals: order asArray.
	self assert: '5' equals: (self printed: (self choose: 'value' in: (self waiting: (self replyTo: waits)) args: #('sources' #('5'))))
]

{ #category : #'tests - replies' }
EvaluationWaitTest >> testAWaitThatIsOverIsToldToNobody [
	"The time is up before the session looks: the evaluation's end is the one reply to eval.evaluate, and what was queued behind it has run and is answered with its value."
	| first behind |
	self evaluate: '3 + 4'.
	session evaluationWait limitMillis: 5.
	first := self send: 'eval.evaluate' args: { 'source'. '1 / 0'. 'waitAtError'. true }.
	behind := self send: 'eval.evaluate' args: #('source' '3 + 4').
	2 timesRepeat: [ session step ].
	self unservedUntil: [ (session instVarNamed: 'answers') allSatisfy: [ :each | each isAnswered ] ].
	self serveUntil: [ (self replyTo: behind) notNil ].
	self assert: 'evaluationFailed' equals: (self tagOf: (self replyTo: first)).
	self assert: '7' equals: (self printed: (self replyTo: behind)).
	self assert: 1 equals: (self repliesTo: first).
	self assert: (self events: 'eval.completed') isEmpty
]

{ #category : #'tests - replies' }
EvaluationWaitTest >> testAnEndRightAfterARefusalAnswersTheChoice [
	"A choice is refused, and the wait ends, before the session looks: the evaluation's end is the reply to eval.choose, and eval.evaluate, answered when the wait began, gets no second one. endThrough: stands for the time here, which it ends as the time would, at a moment that the test knows."
	| first waiting id |
	first := self send: 'eval.evaluate' args: { 'source'. '1 / 0'. 'waitAtError'. true }.
	self serveUntil: [ (self replyTo: first) notNil ].
	waiting := self waiting: (self replyTo: first).
	id := self send: 'eval.choose' args: { 'number'. waiting at: 'number'. 'choice'. 'value'. 'sources'. { 'x' } }.
	session step.
	self unservedUntil: [ session evaluationWait posts isEmpty not ].
	session evaluationWait endThrough: 1.
	self unservedUntil: [ self running isAnswered ].
	self serveUntil: [ session isEvaluating not ].
	10 timesRepeat: [ session serveSlice ].
	self assert: 'evaluationFailed' equals: (self tagOf: (self replyTo: id)).
	self assert: 1 equals: (self repliesTo: id).
	self assert: 1 equals: (self repliesTo: first).
	self assert: (self events: 'eval.completed') isEmpty
]

{ #category : #'tests - replies' }
EvaluationWaitTest >> testAChoiceThatIsNeverReadIsAnswered [
	"The wait ends after the choice was put and before the evaluation has read it. In whichever order the evaluator comes to it, eval.choose has one reply and eval.evaluate no second one."
	| first waiting id |
	first := self send: 'eval.evaluate' args: { 'source'. '1 / 0'. 'waitAtError'. true }.
	self serveUntil: [ (self replyTo: first) notNil ].
	waiting := self waiting: (self replyTo: first).
	id := self send: 'eval.choose' args: { 'number'. waiting at: 'number'. 'choice'. 'value'. 'sources'. { '5' } }.
	session step.
	session evaluationWait endThrough: 1.
	self serveUntil: [ session isEvaluating not ].
	10 timesRepeat: [ session serveSlice ].
	self assert: 1 equals: (self repliesTo: id).
	self assert: 1 equals: (self repliesTo: first).
	self assert: (self events: 'eval.completed') isEmpty
]

{ #category : #'tests - replies' }
EvaluationWaitTest >> testGivingUpAsksNoMore [
	"A cleanup block that fails on the way out asks nobody: not after the time, whose end is one eval.completed; nor after giveUp, whose reply is what the same evaluation answers without waitAtError; nor where the first error had nothing to choose."
	| plain first |
	#('[ 1 / 0 ] ensure: [ 3 weWaitNever ]' '[ [ 1 / 0 ] ensure: [ 2 / 0 ] ] ensure: [ 3 weWaitNever ]') do: [ :source |
		self assert: (Json render: ((self ask: 'eval.evaluate' args: { 'source'. source }) at: 'error'))
			equals: (Json render: ((self choose: 'giveUp' in: (self waiting: (self evaluate: source)) args: #()) at: 'error')) ].
	plain := self ask: 'eval.evaluate' args: #('source' '[ Error signal: ''first'' ] ensure: [ 1 / 0 ]').
	self assert: (Json render: (plain at: 'error')) equals: (Json render: ((self evaluate: '[ Error signal: ''first'' ] ensure: [ 1 / 0 ]') at: 'error')).
	first := self send: 'eval.evaluate' args: { 'source'. '[ 1 / 0 ] ensure: [ 3 weWaitNever ]'. 'waitAtError'. true }.
	self serveUntil: [ (self replyTo: first) notNil ].
	self assert: (session evaluationWait closeUnlessChosen: ((self waiting: (self replyTo: first)) at: 'number')).
	self serveUntil: [ session isEvaluating not ].
	10 timesRepeat: [ session serveSlice ].
	self assert: 1 equals: (self repliesTo: first).
	self assert: (self events: 'eval.waiting') isEmpty.
	self assert: 1 equals: (self events: 'eval.completed') size
]

{ #category : #'tests - replies' }
EvaluationWaitTest >> testAChoiceInARegionThatTheProgramSelected [
	"The program allocates into a shared region, or into an owned one, when it fails: an object of the workspace and a text go on there as arguments of a restart and as the value. What the program then does with them is its own affair."
	| handle |
	handle := ((self ask: 'eval.evaluate' args: #('source' 'OrderedCollection with: 8')) at: 'result') at: 'object'.
	#('SharedRegion' 'OwnedRegion') do: [ :region |
		self assert: '1' equals: (self printed: (self
			choose: 'value'
			in: (self waiting: (self evaluate: region , ' create allocateDuring: [ (1 / 0) size ]'))
			args: { 'handles'. { handle } })).
		self assert: '#(1 6)' equals: (self printed: (self
			choose: 'restart'
			in: (self waiting: (self evaluate: '| sizes | sizes := ' , region , ' create allocateDuring: [ [ Error signal ] withRestart: #use do: [ :a :b | (a size * 10) + b size ] ]. { sizes // 10. sizes \\ 10 }'))
			args: { 'restart'. 'use'. 'handles'. { handle }. 'sources'. { nil. '''a text''' } })) ]
]

{ #category : #'tests - waits' }
EvaluationWaitTest >> testOnlyAListedRestartCanBeChosen [
	"Forty restarts around the error: the 32 innermost are listed, the other eight counted, and one of those is refused."
	| waiting |
	waiting := self waiting: (self evaluate: '| var block | block := [ Error signal: ''deep'' ]. 1 to: 40 do: [ :index | | inner | inner := block. block := [ inner withRestart: (''r'' , index printString) asSymbol do: [ index ] ] ]. block value').
	self assert: 32 equals: (waiting at: 'restarts') size.
	self assert: 8 equals: (waiting at: 'restartsOmitted').
	self assert: 'badRequest' equals: (self tagOf: (self choose: 'restart' in: waiting args: #('restart' 'r33'))).
	self assert: '32' equals: (self printed: (self choose: 'restart' in: waiting args: #('restart' 'r32')))
]

{ #category : #'tests - waits' }
EvaluationWaitTest >> testTwoWaitsInOneEvaluation [
	"Each error has a wait and a number of its own, also one in a cleanup that a chosen restart runs on its way, and the last reply is the evaluation's value. The first number is over by then."
	| var first var second |
	first := self waiting: (self evaluate: '| sum | sum := (1 / 0) + (2 / 0). sum').
	second := self waiting: (self choose: 'value' in: first args: #('sources' #('10'))).
	self assert: 'evaluationNotWaiting' equals: (self tagOf: (self choose: 'value' in: first args: #('sources' #('10')))).
	self assert: '30' equals: (self printed: (self choose: 'value' in: second args: #('sources' #('20')))).
	first := self waiting: (self evaluate: '[ [ 1 / 0 ] ensure: [ 3 weWaitNever ] ] withRestart: #skip do: [ #skipped ]').
	second := self waiting: (self choose: 'restart' in: first args: #('restart' 'skip')).
	self assert: ((second at: 'text') includesSubstring: 'weWaitNever').
	self assert: '#skipped' equals: (self printed: (self choose: 'value' in: second args: #('sources' #('1'))))
]

{ #category : #'tests - waits' }
EvaluationWaitTest >> testAnEvaluationWaitsTwentyTimesAtMost [
	| var reply |
	reply := self evaluate: '[ 1 / 0 ] repeat'.
	EvaluationQuestion waitsLimit timesRepeat: [ reply := self choose: 'value' in: (self waiting: reply) args: #('sources' #('1')) ].
	self assert: 'evaluationFailed' equals: (self tagOf: reply).
	self assert: (((reply at: 'error') at: 'note') includesSubstring: '20')
]

{ #category : #'tests - waits' }
EvaluationWaitTest >> testInsideATransactionTheProgramsHandlerIsAskedAsAlways [
	"Section 18.1: a handler inside the transaction resumes, the work is kept, and nobody is asked. What no handler inside takes leaves the transaction (section 18.2), and its work is undone before anybody outside is asked: the program's own handler there, and then nobody else; or the workspace, for which the exception is a reconstruction, no value takes the place of what failed, and the restarts outside the transaction are there, not those within."
	| var waiting |
	self assert: '#(10 5)' equals: (self printed: (self evaluate: 'EvaluationWaitTest kept: (SharedStorage size: 1 initial: 0)')).
	self assert: '#(0 false)' equals: (self printed: (self evaluate: 'EvaluationWaitTest askedOutside: (SharedStorage size: 1 initial: 0)')).
	waiting := self waiting: (self evaluate: 'EvaluationWaitTest undone: (SharedStorage size: 1 initial: 0)').
	self assert: 'division by zero' equals: (waiting at: 'text').
	self deny: (waiting at: 'resumable').
	self assert: #('skip') asArray equals: ((waiting at: 'restarts') collect: [ :each | each at: 'name' ]) asArray.
	self assert: '0' equals: (self printed: (self choose: 'restart' in: waiting args: #('restart' 'skip'))).
	waiting := self waiting: (self evaluate: '[ Transaction atomic: [ 3 weWaitNever ] ] withRestart: #skip do: [ 1 ]').
	self deny: (waiting at: 'sendAgain').
	self assert: 'evaluationFailed' equals: (self tagOf: (self choose: 'giveUp' in: waiting args: #()))
]

{ #category : #'tests - waits' }
EvaluationWaitTest >> testInTheRuleOfABinding [
	"A rule that computes a write-once binding's value fails: nobody waits for the rule, so that it may wait, and the value that goes on is bound."
	| waiting |
	waiting := self waiting: (self evaluate: '| once | once := WriteOnce rule: [ (1 / 0) + 1 ]. once value. once value').
	self assert: '6' equals: (self printed: (self choose: 'value' in: waiting args: #('sources' #('5'))))
]

{ #category : #'tests - waits' }
EvaluationWaitTest >> testABorrowHeldMeanwhileIsCounted [
	"Two invocations hold a slot each while the handler that was to answer them waits: they keep it, and whoever chooses is told."
	| var waiting |
	waiting := self waiting: (self evaluate: 'EvaluationWaitTest lendingWhileItFails').
	self assert: 2 equals: (waiting at: 'borrows').
	waiting := self waiting: (self choose: 'value' in: waiting args: #('sources' #('1'))).
	self assert: 1 equals: (waiting at: 'borrows').
	self assert: '#done' equals: (self printed: (self choose: 'value' in: waiting args: #('sources' #('1'))))
]

{ #category : #'tests - waits' }
EvaluationWaitTest >> testWhatNeedsTheEvaluatorIsRefusedMeanwhile [
	"evaluationWaiting for what the evaluator answers, queued before the wait or sent during it, with waiting, so that whoever asked can choose; everything else is answered. Afterwards the evaluator answers again."
	| waiting evaluation queued |
	evaluation := self send: 'eval.evaluate' args: { 'source'. '1 / 0'. 'waitAtError'. true }.
	queued := self send: 'eval.evaluate' args: #('source' '3 + 4').
	self serveUntil: [ (self replyTo: queued) notNil ].
	self assert: 'evaluationWaiting' equals: (self tagOf: (self replyTo: queued)).
	waiting := self waiting: (self replyTo: evaluation).
	#('eval.evaluate' 'test.run' 'inspect.object' 'lifecycle.regions') do: [ :each | | reply |
		reply := self ask: each args: #('source' '1' 'ref' 1).
		self assert: 'evaluationWaiting' equals: (self tagOf: reply).
		self assert: (waiting at: 'number') equals: (((reply at: 'error') at: 'waiting') at: 'number') ].
	self assert: 'pong' equals: ((self ask: 'session.ping' args: #()) at: 'result').
	self assert: 'Fraction' equals: (((self ask: 'code.class' args: #('name' 'Fraction')) at: 'result') at: 'name').
	self assert: '1' equals: (self printed: (self choose: 'value' in: waiting args: #('sources' #('1')))).
	self assert: '7' equals: (self printed: (self ask: 'eval.evaluate' args: #('source' '3 + 4')))
]

{ #category : #'tests - waits' }
EvaluationWaitTest >> testAnotherSessionCannotChoose [
	"Another tab's session has no evaluation under the number, whatever it asks; the wait is untouched."
	| waiting own other reply |
	waiting := self waiting: (self evaluate: '1 / 0').
	own := session.
	other := RecordingConnection new keepOpen; yourself.
	reply := [ session := ToolSession on: other.
	session cancelGraceMillis: 120000.
	session
		serveAs: 700000 + (self identityHash \\ 99991)
		token: (SessionToken withText: 'anotherTabsId')
		queue: (SharedQueue new: 16)
		control: (SharedStorage size: 3 initial: nil).
	other queue: '{"id": 1, "op": "eval.choose", "args": {"number": ', (waiting at: 'number') printString, ', "choice": "giveUp"}}'.
	self serveUntil: [ other sent notEmpty ].
	other sentObjects first ]
		ensure: [
			session finish.
			session := own ].
	self assert: 'evaluationNotWaiting' equals: (self tagOf: reply).
	self assert: '5' equals: (self printed: (self choose: 'value' in: waiting args: #('sources' #('5'))))
]

{ #category : #'tests - ends' }
EvaluationWaitTest >> testTheTimeGivesUp [
	"Nobody chooses in time: the evaluation ends as one that failed. Its last call has its reply, that it waits, so that the end comes as eval.completed. A choice that comes then is too late."
	| waiting completed |
	waiting := self waitingForMillis: 20 purpose: 'print'.
	self sleepServingUntil: [ (self events: 'eval.completed') notEmpty ].
	completed := (self events: 'eval.completed') first.
	self assert: 'evaluationFailed' equals: ((completed at: 'error') at: 'tag').
	self assert: 'print' equals: (completed at: 'purpose').
	self assert: 'evaluationNotWaiting' equals: (self tagOf: (self choose: 'value' in: waiting args: #('sources' #('5')))).
	self assert: '7' equals: (self printed: (self ask: 'eval.evaluate' args: #('source' '3 + 4')))
]

{ #category : #'tests - ends' }
EvaluationWaitTest >> testAChoiceAndTheTimeAtOneMoment [
	"The choice is sent when 0 to 7 ms of a wait of 4 ms have passed, so that some rounds end one way and some the other. In every round the evaluation has exactly one end, and the choice exactly one reply: the value, or evaluationNotWaiting with the failure in eval.completed."
	self evaluate: '3 + 4'.
	session evaluationWait limitMillis: 4.
	1 to: 32 do: [ :round | | var id var waiting var reply var ended before |
		before := (self events: 'eval.completed') size.
		id := self send: 'eval.evaluate' args: { 'source'. '1 / 0'. 'waitAtError'. true }.
		self serveUntil: [ (self replyTo: id) notNil ].
		((self replyTo: id) includesKey: 'result') ifTrue: [
			waiting := self waiting: (self replyTo: id).
			SystemClock sleepMillis: round \\ 8.
			id := self send: 'eval.choose' args: { 'number'. waiting at: 'number'. 'choice'. 'value'. 'sources'. { '5' } }.
			self sleepServingUntil: [ (self replyTo: id) notNil and: [ session isEvaluating not ] ].
			reply := self replyTo: id.
			ended := (self events: 'eval.completed') size - before.
			self assert: 1 equals: (self repliesTo: id).
			(reply includesKey: 'result')
				ifTrue: [
					self assert: '5' equals: (self printed: reply).
					self assert: 0 equals: ended ]
				ifFalse: [
					self assert: 'evaluationNotWaiting' equals: (self tagOf: reply).
					self assert: 1 equals: ended ] ] ].
	self assert: '7' equals: (self printed: (self ask: 'eval.evaluate' args: #('source' '3 + 4')))
]

{ #category : #'tests - ends' }
EvaluationWaitTest >> testACancelEndsTheWait [
	"At the error itself, and in a cleanup, where a cancellation is masked (section 8.3) and the wait is ended by itself: the evaluation is cancelled at once, its end comes as eval.completed, and a choice is too late."
	#('1 / 0' '[ 3 ] ensure: [ 1 / 0 ]' '[ [ Notification signal ] ensure: [ 1 / 0 ] ] on: Notification do: [ :each | each return: 1 ]') doWithIndex: [ :source :index | | waiting reply |
		waiting := self waiting: (self evaluate: source).
		reply := self ask: 'server.cancelEvaluation' args: { 'pid'. session evaluationPid }.
		self assert: true equals: (reply at: 'result').
		self assert: 'evaluationNotWaiting' equals: (self tagOf: (self choose: 'value' in: waiting args: #('sources' #('5')))).
		self serveUntil: [ (self events: 'eval.completed') size = index ].
		self assert: 'evaluationCancelled' equals: (((self events: 'eval.completed') last at: 'error') at: 'tag') ].
	self assert: '7' equals: (self printed: (self ask: 'eval.evaluate' args: #('source' '3 + 4')))
]

{ #category : #'tests - ends' }
EvaluationWaitTest >> testACancelledWaitWhoseCleanupDoesNotEnd [
	"The session answers itself once the grace of a cancelled turn has passed: the choice that is on its way, or, where no call is open, by eval.completed; once, with stillRunning. When the cleanup ends at last nothing more is told, and the session evaluates again."
	#(true false) do: [ :chosen | | var waiting var id var told |
		self tearDown.
		self setUp.
		self evaluate: '3 + 4'.
		LastingCleanupFixture hold: #waiting.
		[ waiting := self waiting: (self evaluate: '[ 1 / 0 ] ensure: [ LastingCleanupFixture cleanUp ]').
		session cancelGraceMillis: 20.
		chosen ifTrue: [
			id := self send: 'eval.choose' args: { 'number'. waiting at: 'number'. 'choice'. 'value'. 'sources'. { '5' } }.
			self serveUntil: [ LastingCleanupFixture hasBegun ] ].
		self assert: (session cancelEvaluationIn: session evaluationPid).
		self sleepServingUntil: [ session isEvaluating not ].
		told := chosen ifTrue: [ self replyTo: id ] ifFalse: [ (self events: 'eval.completed') first ].
		self assert: 'evaluationCancelled' equals: (self tagOf: told).
		self assert: 1 equals: ((told at: 'error') at: 'stillRunning') size ]
			ensure: [ LastingCleanupFixture release ].
		self sleepServingUntil: [ session isLingering not ].
		self assert: '7' equals: (self printed: (self ask: 'eval.evaluate' args: #('source' '3 + 4'))).
		chosen ifTrue: [ self assert: 1 equals: (self repliesTo: id) ].
		self assert: (chosen ifTrue: [ 0 ] ifFalse: [ 1 ]) equals: (self events: 'eval.completed') size ]
]

{ #category : #'tests - ends' }
EvaluationWaitTest >> testACancelBeforeTheWaitIsKnown [
	"The evaluation is cancelled in a cleanup that comes to its error only then: nobody is asked, and it is answered as cancelled."
	| var id |
	self assert: '7' equals: (self printed: (self evaluate: '3 + 4')).
	LastingCleanupFixture hold: #waiting.
	[ id := self send: 'eval.evaluate' args: { 'source'. '[ 3 ] ensure: [ LastingCleanupFixture cleanUp. 1 / 0 ]'. 'waitAtError'. true }.
	self serveUntil: [ LastingCleanupFixture hasBegun ].
	self assert: (session cancelEvaluationIn: session evaluationPid).
	LastingCleanupFixture release.
	self serveUntil: [ (self replyTo: id) notNil ] ]
		ensure: [ LastingCleanupFixture release ].
	self assert: 'evaluationCancelled' equals: (self tagOf: (self replyTo: id)).
	self assert: 1 equals: (self repliesTo: id)
]

{ #category : #'tests - ends' }
EvaluationWaitTest >> testAChoiceAndACancelAtOneMoment [
	"The choice first and the cancel 0 to 4095 slices later, so that some rounds are cancelled and in others the evaluation has gone on to its end. One reply to the choice, whichever way; and the journal has one entry for each evaluation."
	| journal var ends |
	journal := SharedQueue new: 512 producers: #many consumers: #one.
	ChangeJournal install: journal reference.
	1 to: 24 do: [ :round | | waiting var id pid |
		waiting := self waiting: (self evaluate: '1 / 0').
		pid := session evaluationPid.
		id := self send: 'eval.choose' args: { 'number'. waiting at: 'number'. 'choice'. 'value'. 'sources'. { '5' } }.
		session serveSlice.
		(1 bitShift: round // 2) - 1 timesRepeat: [
			session serveSlice.
			Processor yield ].
		session cancelEvaluationIn: pid.
		self serveUntil: [ (self replyTo: id) notNil and: [ session isEvaluating not ] ].
		self assert: 1 equals: (self repliesTo: id).
		((self replyTo: id) includesKey: 'result')
			ifTrue: [ self assert: '5' equals: (self printed: (self replyTo: id)) ]
			ifFalse: [ self assert: 'evaluationCancelled' equals: (self tagOf: (self replyTo: id)) ] ].
	ends := 0.
	[ journal isEmpty ] whileFalse: [ journal next kind == #evaluation ifTrue: [ ends := ends + 1 ] ].
	self assert: 24 equals: ends.
	self assert: (self events: 'eval.completed') isEmpty
]

{ #category : #'tests - ends' }
EvaluationWaitTest >> testAReloadShowsTheWait [
	"The page reloads while the evaluation waits: session.attached carries the wait, with the time that is left and what the page wanted with the value (its purpose), and the new connection chooses. A second tab with the session's id takes it over in the same way."
	| waiting var data |
	waiting := self waiting: (self ask: 'eval.evaluate' args: { 'source'. '1 / 0'. 'waitAtError'. true. 'purpose'. 'inspect' }).
	data := self reload.
	self assert: (data at: 'evaluating').
	self assert: 'inspect' equals: (data at: 'purpose').
	self assert: (waiting at: 'number') equals: ((data at: 'waiting') at: 'number').
	self assert: (waiting at: 'text') equals: ((data at: 'waiting') at: 'text').
	data := self reattach.
	self assert: 'inspect' equals: (data at: 'purpose').
	self assert: (waiting at: 'number') equals: ((data at: 'waiting') at: 'number').
	self assert: '5' equals: (self printed: (self choose: 'value' in: (data at: 'waiting') args: #('sources' #('5')))).
	data := self reload.
	#('waiting' 'purpose') do: [ :key | self deny: (data includesKey: key) ]
]

{ #category : #'tests - ends' }
EvaluationWaitTest >> testAChoiceThenAReload [
	"The choice counts, and what it leads to reaches the new connection: the value as eval.completed, a further wait as eval.waiting or with session.attached."
	| var waiting first var data |
	waiting := self waiting: (self evaluate: 'LastingCleanupFixture hold: #waiting. (1 / 0) + ([ 1 ] ensure: [ LastingCleanupFixture cleanUp ]) + (2 / 0)').
	first := connection.
	[ self send: 'eval.choose' args: { 'number'. waiting at: 'number'. 'choice'. 'value'. 'sources'. { '5' } }.
	self serveUntil: [ LastingCleanupFixture hasBegun ].
	data := self reload.
	self assert: (data at: 'evaluating').
	self deny: (data includesKey: 'waiting') ]
		ensure: [ LastingCleanupFixture release ].
	self serveUntil: [ (self events: 'eval.waiting') notEmpty ].
	waiting := (self events: 'eval.waiting') first at: 'waiting'.
	self send: 'eval.choose' args: { 'number'. waiting at: 'number'. 'choice'. 'value'. 'sources'. { '6' } }.
	connection endInput.
	self serveUntil: [ session isAttached not ].
	self serveUntil: [ session isEvaluating not ].
	(self replyTo: lastId) isNil
		ifTrue: [
			self reattach.
			self serveUntil: [ (self events: 'eval.completed') notEmpty ].
			self assert: '12' equals: (((self events: 'eval.completed') first at: 'result') at: 'printString') ]
		ifFalse: [ self assert: '12' equals: (self printed: (self replyTo: lastId)) ].
	self assert: (first sentObjects noneSatisfy: [ :each | (each at: 'event' ifAbsent: [ nil ]) = 'eval.completed' ])
]

{ #category : #'tests - ends' }
EvaluationWaitTest >> testTheTimeOrACancelWhileNobodyIsAttached [
	"The end comes while the page is away: the next connection gets the outcome as eval.completed and no wait. Where the machine was so slow that the time was up before the page had gone, the old connection got the outcome, and a wait ten times as long is tried."
	| var data var limit var before var told |
	self evaluate: '3 + 4'.
	#(#time #cancel) do: [ :how |
		limit := how == #time ifTrue: [ 30 ] ifFalse: [ 60000 ].
		[ before := (self events: 'eval.completed') size.
		self waitingForMillis: limit purpose: nil.
		connection endInput.
		self serveUntil: [ session isAttached not ].
		told := (self events: 'eval.completed') size > before.
		told and: [ limit < 1000000 ] ] whileTrue: [
			self reattach.
			limit := limit * 10 ].
		self deny: told.
		how == #cancel ifTrue: [ session take: (SessionRequest cancelEvaluation: session evaluationPid) ].
		self sleepServingUntil: [ session isEvaluating not ].
		data := self reattach.
		self deny: (data includesKey: 'waiting').
		self deny: (data at: 'evaluating').
		self serveUntil: [ (self events: 'eval.completed') notEmpty ].
		self assert: (how == #time ifTrue: [ 'evaluationFailed' ] ifFalse: [ 'evaluationCancelled' ])
			equals: (((self events: 'eval.completed') first at: 'error') at: 'tag') ]
]

{ #category : #'tests - ends' }
EvaluationWaitTest >> testAPageThatDoesNotComeBack [
	"A session without a connection ends the wait once its grace period has passed, so that a forgotten wait holds nothing for longer; the grace starts again at the evaluation's end, and then the session retires."
	session graceMillis: 20.
	self waiting: (self evaluate: '1 / 0').
	connection endInput.
	self serveUntil: [ session isAttached not ].
	self sleepServingUntil: [ session isEvaluating not ].
	self deny: session isRetired.
	self deny: (self reattach includesKey: 'waiting').
	self serveUntil: [ (self events: 'eval.completed') notEmpty ].
	self assert: 'evaluationFailed' equals: (((self events: 'eval.completed') first at: 'error') at: 'tag').
	connection endInput.
	[ session serveSlice ] whileTrue: [ SystemClock sleepMillis: 1 ].
	self assert: session isRetired
]

{ #category : #'tests - ends' }
EvaluationWaitTest >> testTheEndOfTheSessionEndsEveryWait [
	"The server stops while the evaluation waits in a cleanup, with another cleanup to fail behind it; and while a cleanup runs that comes to its first error only then. Nobody is left to choose: the evaluator's turn ends by itself, and the actor with it."
	#(false true) do: [ :before | | var pid |
		before ifTrue: [
			self tearDown.
			self setUp ].
		self assert: '7' equals: (self printed: (self evaluate: '3 + 4')).
		LastingCleanupFixture hold: #waiting.
		[ before
			ifTrue: [
				self send: 'eval.evaluate' args: { 'source'. '[ 3 ] ensure: [ LastingCleanupFixture cleanUp. 1 / 0 ]'. 'waitAtError'. true }.
				self serveUntil: [ LastingCleanupFixture hasBegun ] ]
			ifFalse: [ self waiting: (self evaluate: '[ [ 3 ] ensure: [ 1 / 0 ] ] ensure: [ 2 / 0 ]') ].
		pid := session evaluationPid.
		session finish ]
			ensure: [ LastingCleanupFixture release ].
		self unservedUntil: [ session evaluatorReference isTerminated ].
		"The actor has ended a moment before its turn's process is off the list."
		self unservedUntil: [ RuntimeDiagnostics processes noneSatisfy: [ :row | (row at: 1) = pid ] ] ]
]

{ #category : #'tests - journal' }
EvaluationWaitTest >> testEveryChoiceIsJournaled [
	"One entry for a choice that is taken, with what was chosen and the error's text, before the evaluation's own; none for one that is refused."
	| journal var waiting entries |
	journal := SharedQueue new: 64 producers: #many consumers: #one.
	ChangeJournal install: journal reference.
	waiting := self waiting: (self evaluate: '[ 1 / 0 ] withRestart: #use do: [ :a | a / 0 ]').
	self choose: 'restart' in: waiting args: #('restart' 'other').
	waiting := self waiting: (self choose: 'restart' in: waiting args: #('restart' 'use' 'sources' #('7'))).
	self choose: 'giveUp' in: waiting args: #().
	entries := OrderedCollection new.
	[ journal isEmpty ] whileFalse: [ entries add: journal next ].
	self assert: #(#choice #choice #evaluation) asArray equals: (entries collect: [ :each | each kind ]) asArray.
	self assert: 'restart use with 7' equals: entries first source.
	self assert: 'division by zero' equals: entries first printed.
	self assert: 'browser session ', session number printString equals: entries first writer.
	self assert: 'giveUp' equals: (entries at: 2) source.
	self assert: #failed equals: entries last outcome
]

{ #category : #'tests - without it' }
EvaluationWaitTest >> testWithoutWaitAtErrorNothingIsDifferent [
	"The texts of the replies, byte for byte, of evaluations with waitAtError false or absent; no EvaluationWait is made, session.attached is as it was, and a session that evaluates by itself refuses the wait."
	| alone |
	#('3 + 4' '1 / 0' '3 weWaitNever' '[ Error signal: ''x'' ] withRestart: #skip do: [ 1 ]' '3 +') do: [ :source | | texts |
		texts := { {}. { 'waitAtError'. false } } collect: [ :more |
			lastId := 0.
			connection forgetSent.
			received := OrderedCollection new.
			self ask: 'eval.evaluate' args: { 'source'. source } , more.
			connection sent first ].
		self assert: (texts at: 1) equals: (texts at: 2).
		(self received first includesKey: 'error') ifTrue: [
			self assert: #('stack' 'tag' 'text') asArray equals: (self received first at: 'error') keys asSortedCollection asArray ] ].
	self assert: session evaluationWait isNil.
	self deny: (self reload includesKey: 'waiting').
	self assert: 'badRequest' equals: (self tagOf: (self ask: 'eval.evaluate' args: #('source' '1' 'waitAtError' 'yes'))).
	self assert: 'evaluationNotWaiting' equals: (self tagOf: (self ask: 'eval.choose' args: #('number' 1 'choice' 'giveUp'))).
	alone := RecordingConnection new.
	alone queue: '{"id": 1, "op": "eval.evaluate", "args": {"source": "1 / 0", "waitAtError": true}}'.
	(ToolSession on: alone) run.
	self assert: 'unavailable' equals: ((alone sentObjects first at: 'error') at: 'tag')
]

{ #category : #'support - pairs' }
EvaluationWaitTest >> track: anId [
	"Remember the connection on which the request anId was sent."
	sentOn at: anId put: connection.
	^ anId
]

{ #category : #'support - pairs' }
EvaluationWaitTest >> perform: aStep on: aWaiting [
	"One of the things that can happen to an evaluation that waits, or has waited. The time is up when the test says so, by the message with which the evaluation ends its wait. A page that is away sends nothing."
	aStep == #time ifTrue: [ ^ session evaluationWait closeUnlessChosen: (aWaiting at: 'number') ].
	aStep == #cancel ifTrue: [ ^ session cancelEvaluationIn: session evaluationPid ].
	aStep == #finish ifTrue: [ ^ session finish ].
	aStep == #reload ifTrue: [ ^ self reattach ].
	session isAttached ifFalse: [ ^ self ].
	aStep == #detach ifTrue: [
		connection endInput.
		^ self serveUntil: [ session isAttached not ] ].
	aStep == #choice ifTrue: [ self track: (self send: 'eval.choose' args: { 'number'. aWaiting at: 'number'. 'choice'. 'value'. 'sources'. { '5' } }) ].
	aStep == #misfit ifTrue: [ self track: (self send: 'eval.choose' args: { 'number'. aWaiting at: 'number'. 'choice'. 'sendAgain' }) ].
	aStep == #request ifTrue: [ self track: (self send: 'eval.evaluate' args: #('source' '6 * 7' 'purpose' 'other')) ].
	session step
]

{ #category : #'support - pairs' }
EvaluationWaitTest >> try: aStep then: anotherStep slices: anInteger [
	"An evaluation waits; aStep, anInteger slices, anotherStep. Then the session is served to the evaluation's end, given up if it still waits. Every request on a connection that is still attached has exactly one reply, one on a connection that has gone at most one; and the evaluation has exactly one end, as a reply or as eval.completed."
	| first waiting var ends name |
	name := aStep , ' ' , anotherStep , ' ' , anInteger printString.
	sentOn := Dictionary new.
	first := self track: (self send: 'eval.evaluate' args: { 'source'. '(1 / 0) + (2 / 0)'. 'waitAtError'. true. 'purpose'. 'this' }).
	self serveUntil: [ (self replyTo: first) notNil ].
	waiting := self waiting: (self replyTo: first).
	self perform: aStep on: waiting.
	anInteger timesRepeat: [
		session serveSlice.
		Processor yield ].
	aStep == #finish ifFalse: [ self perform: anotherStep on: waiting ].
	session isRetired ifTrue: [ ^ self unservedUntil: [ session evaluatorReference isTerminated ] ].
	session isAttached ifFalse: [ self reattach ].
	self serveUntil: [ session isEvaluating not or: [ session isWaitingForChoice ] ].
	session isWaitingForChoice ifTrue: [
		self track: (self send: 'eval.choose' args: { 'number'. session evaluationWait openNumber ifNil: [ 0 ]. 'choice'. 'giveUp' }).
		self serveUntil: [ session isEvaluating not ] ].
	self assert: '7' equals: (self printed: (self ask: 'eval.evaluate' args: #('source' '3 + 4'))).
	ends := 0.
	(Set withAll: sentOn values , handles values) do: [ :each | | texts |
		texts := each sentObjects.
		sentOn keysAndValuesDo: [ :id :on | on == each ifTrue: [ | replies |
			replies := texts select: [ :text | (text at: 'id' ifAbsent: [ nil ]) = id ].
			self assert: (each == connection ifTrue: [ replies size = 1 ] ifFalse: [ replies size <= 1 ])
				description: name , ': ' , replies size printString , ' replies to ' , id printString.
			replies do: [ :reply | (self isEnd: reply) ifTrue: [ ends := ends + 1 ] ] ] ].
		texts do: [ :text | ((text at: 'event' ifAbsent: [ nil ]) = 'eval.completed' and: [ ((text at: 'data') at: 'purpose') = 'this' ]) ifTrue: [ ends := ends + 1 ] ] ].
	self assert: ends = 1 description: name , ': the evaluation has ' , ends printString , ' ends'
]

{ #category : #'support - pairs' }
EvaluationWaitTest >> isEnd: aReply [
	"Whether aReply tells the end of the evaluation: its value, that it failed or that it was cancelled. The other request's value is 42."
	(aReply includesKey: 'result') ifTrue: [ | result |
		result := aReply at: 'result'.
		^ (result includesKey: 'waiting') not and: [ (result at: 'printString') ~= '42' ] ].
	^ #('evaluationFailed' 'evaluationCancelled') includes: ((aReply at: 'error') at: 'tag')
]

{ #category : #'support - pairs' }
EvaluationWaitTest >> tryPairsBeginningWith: aStep [
	#(#choice #misfit #time #cancel #finish #reload #detach #request) do: [ :another |
		#(0 1 40) do: [ :slices |
			self tearDown.
			self setUp.
			self try: aStep then: another slices: slices ] ]
]

{ #category : #'tests - pairs' }
EvaluationWaitTest >> testPairsAfterAChoice [
	self tryPairsBeginningWith: #choice
]

{ #category : #'tests - pairs' }
EvaluationWaitTest >> testPairsAfterAMisfit [
	self tryPairsBeginningWith: #misfit
]

{ #category : #'tests - pairs' }
EvaluationWaitTest >> testPairsAfterTheTime [
	self tryPairsBeginningWith: #time
]

{ #category : #'tests - pairs' }
EvaluationWaitTest >> testPairsAfterACancel [
	self tryPairsBeginningWith: #cancel
]

{ #category : #'tests - pairs' }
EvaluationWaitTest >> testPairsAfterAReload [
	self tryPairsBeginningWith: #reload
]

{ #category : #'tests - pairs' }
EvaluationWaitTest >> testPairsAfterADetach [
	self tryPairsBeginningWith: #detach
]

{ #category : #'tests - pairs' }
EvaluationWaitTest >> testPairsAfterARequest [
	self tryPairsBeginningWith: #request
]

{ #category : #'tests - ends' }
EvaluationWaitTest >> testACancelOfALaterRequestLeavesTheWait [
	"A workspace's endpoint cancels a call by the ids of its requests, first and last (SessionRequest cancelEvaluation:from:through:). An evaluation that waits is no part of a later call: neither of a request that was refused meanwhile, nor of a choice that was not read before its cancel came, which is told so, nor of one that was refused. It is part of the call that made it go on, and of a cancel that names no first request."
	| var waiting var id |
	waiting := self waiting: (self evaluate: '(1 / 0) + (2 / 0)').
	id := self send: 'eval.evaluate' args: #('source' '1').
	session take: (SessionRequest cancelEvaluation: nil from: id through: id).
	self serveUntil: [ (self replyTo: id) notNil ].
	self assert: session isWaitingForChoice.
	id := self send: 'eval.choose' args: { 'number'. waiting at: 'number'. 'choice'. 'value'. 'sources'. { '5' } }.
	session take: (SessionRequest cancelEvaluation: nil from: id through: id).
	self serveUntil: [ (self replyTo: id) notNil ].
	self assert: 'evaluationCancelled' equals: (self tagOf: (self replyTo: id)).
	self assert: (waiting at: 'number') equals: ((((self replyTo: id) at: 'error') at: 'waiting') at: 'number').
	self assert: 'badRequest' equals: (self tagOf: (self choose: 'sendAgain' in: waiting args: #())).
	session take: (SessionRequest cancelEvaluation: nil from: lastId through: lastId).
	self assert: session isWaitingForChoice.
	waiting := self waiting: (self choose: 'value' in: waiting args: #('sources' #('5'))).
	session take: (SessionRequest cancelEvaluation: nil from: lastId through: lastId).
	self serveUntil: [ session isEvaluating not ].
	self assert: 'evaluationCancelled' equals: (((self events: 'eval.completed') last at: 'error') at: 'tag').
	self waiting: (self evaluate: '1 / 0').
	session take: (SessionRequest cancelEvaluation: nil through: lastId).
	self serveUntil: [ session isEvaluating not ].
	self assert: 2 equals: (self events: 'eval.completed') size.
	self assert: '7' equals: (self printed: (self ask: 'eval.evaluate' args: #('source' '3 + 4')))
]

{ #category : #'tests - ends' }
EvaluationWaitTest >> testAWaitWhoseTimeIsUpHoldsNoRequest [
	"The time is up, and a cleanup on the way out does not end: the evaluation waits no more, so a request is not refused evaluationWaiting for it, though it has to wait behind it. The cancel of that request reaches the turn that holds it, as it does without a wait, and the answer names the process."
	| waiting var id |
	waiting := self waiting: (self evaluate: '[ 1 / 0 ] ensure: [ LastingCleanupFixture cleanUp ]').
	session cancelGraceMillis: 20.
	LastingCleanupFixture hold: #waiting.
	[ self assert: (session evaluationWait closeUnlessChosen: (waiting at: 'number')).
	self serveUntil: [ LastingCleanupFixture hasBegun ].
	self deny: session isWaitingForChoice.
	id := self send: 'eval.evaluate' args: #('source' '3 + 4').
	10 timesRepeat: [ session serveSlice ].
	self assert: (self replyTo: id) isNil.
	session take: (SessionRequest cancelEvaluation: nil from: id through: id).
	self sleepServingUntil: [ (self replyTo: id) notNil ].
	self assert: 'evaluatorBusy' equals: (self tagOf: (self replyTo: id)).
	self assert: 1 equals: (((self replyTo: id) at: 'error') at: 'stillRunning') size ]
		ensure: [ LastingCleanupFixture release ].
	self sleepServingUntil: [ session isLingering not ].
	self assert: '7' equals: (self printed: (self ask: 'eval.evaluate' args: #('source' '3 + 4')))
]
