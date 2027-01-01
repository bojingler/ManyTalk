"Whether an exception can be resumed (spec §5.5.5, §18.3; ADR-040 B): its class is asked once, as the
signal begins, and the answer holds until the signal ends, whatever the handler does to the exception
meanwhile. What an offer makes of the answer is ConformanceRestartOfferTest's.

isResumable is also a message of mine, that of an object which is no exception."
Class {
	#name : #ConformanceResumabilityTest,
	#superclass : #TestCase,
	#instVars : [ 'asked' ],
	#category : 'Conformance-Execution'
}

{ #category : #fixtures }
ConformanceResumabilityTest >> isResumable [
	^ asked := asked + 1
]

{ #category : #fixtures }
ConformanceResumabilityTest >> resuming: anException with: anObject [
	"anObject if anException can be resumed with it, else #refused."
	^ [ anException resume: anObject ] on: Error do: [ :e | e return: #refused ]
]

{ #category : #fixtures }
ConformanceResumabilityTest >> resuming: anException with: anObject by: aSymbol [
	"The same in the ways that go by the record: resume:, the restart #resume, or outer, which gets the
	value from an enclosing handler if it is a signal of its own, and else is pass and does not return."
	aSymbol == #resume ifTrue: [ ^ self resuming: anException with: anObject ].
	aSymbol == #outer ifTrue: [ ^ anException outer ].
	^ [ anException invokeRestart: #resume with: anObject ] on: Error do: [ :e | e return: #refused ]
]

{ #category : #fixtures }
ConformanceResumabilityTest >> install: aString whileDo: aBlock [
	"aBlock with the method of this source in ConformanceChangedException, which has none after it."
	^ [ self install: aString. aBlock value ] ensure: [ self remove ]
]

{ #category : #fixtures }
ConformanceResumabilityTest >> install: aString [
	ConformanceChangedException
		addSelector: #isResumable
		withMethod: (Compiler compile: aString in: ConformanceChangedException classified: #testing)
]

{ #category : #fixtures }
ConformanceResumabilityTest >> remove [
	(ConformanceChangedException includesSelector: #isResumable)
		ifTrue: [ ConformanceChangedException removeSelector: #isResumable ]
]

{ #category : #'tests - the signal asks' }
ConformanceResumabilityTest >> testTheClassIsAskedOnceAsTheSignalBegins [
	"Before the handler is asked to take the exception, and not again by what the handler sends."
	| log exception |
	log := OrderedCollection new.
	exception := ConformanceAskedException answering: [ log add: #asked. true ].
	[ log add: #before. log add: exception signal ]
		on: (ConformanceSelectingBlock selecting: [ :e | log add: #selecting. e == exception ])
		do: [ :e |
			log add: #handling.
			self assert: e isResumable.
			self assert: (e hasRestart: #resume).
			self assert: #(#resume) asArray equals: (e restarts collect: [ :each | each name ]) asArray.
			e resume: 5 ].
	self assert: #(#before #asked #selecting #handling 5) asArray equals: log asArray.
	self assert: 1 equals: exception asked
]

{ #category : #'tests - the signal asks' }
ConformanceResumabilityTest >> testASignalThatNobodyHandlesAsksToo [
	"The default action goes by the answer as a handler does."
	| exception |
	exception := ConformanceAskedException answering: [ true ].
	self assert: exception signal isNil.
	self assert: 1 equals: exception asked
]

{ #category : #'tests - the signal asks' }
ConformanceResumabilityTest >> testWhatTheHandlerChangesComesTooLate [
	"Both ways: what could be resumed as the signal began still can, and what could not cannot."
	#(true false) do: [ :first | | exception |
		exception := ConformanceAskedException answering: [ first ].
		self
			assert: (first ifTrue: [ 5 ] ifFalse: [ #refused ])
			equals: ([ exception signal ]
				on: ConformanceAskedException
				do: [ :e |
					e answer: [ first not ].
					self assert: first equals: e isResumable.
					self assert: first equals: (e hasRestart: #resume).
					e return: (self resuming: e with: 5) ]).
		self assert: 1 equals: exception asked.
		"Outside the signal the method answers."
		self assert: first not equals: exception isResumable ]
]

{ #category : #'tests - the signal asks' }
ConformanceResumabilityTest >> testASecondSignalAsksAgain [
	"signal raises a signal of its own (§5.5.5), with its own answer. The first one's is back when it has ended."
	| exception answers |
	exception := ConformanceAskedException answering: [ true ].
	answers := OrderedCollection new.
	self assert: 5 equals: ([ exception signal ]
		on: ConformanceAskedException
		do: [ :e |
			e answer: [ false ].
			[ e signal ]
				on: ConformanceAskedException
				do: [ :again |
					answers add: again isResumable.
					again return: (answers add: (self resuming: again with: 3)) ].
			answers add: e isResumable.
			e resume: 5 ]).
	self assert: #(false #refused true) asArray equals: answers asArray.
	self assert: 2 equals: exception asked
]

{ #category : #'tests - the signal asks' }
ConformanceResumabilityTest >> testOuterAndPassGoByTheFirstAnswer [
	#(#outer #pass) do: [ :how | | exception |
		exception := ConformanceAskedException answering: [ true ].
		self assert: 5 equals: ([ [ exception signal ]
			on: ConformanceAskedException
			do: [ :e |
				e answer: [ false ].
				e resume: (how == #outer ifTrue: [ e outer ] ifFalse: [ e pass ]) ] ]
					on: ConformanceAskedException
					do: [ :e |
						self assert: e isResumable.
						e resume: 5 ]).
		self assert: 1 equals: exception asked ]
]

{ #category : #'tests - the signal asks' }
ConformanceResumabilityTest >> testOnlyTrueIsAYes [
	{ false. nil. 3. 'true' } do: [ :answer |
		self assert: { false. #refused } equals: ([ (ConformanceAskedException answering: [ answer ]) signal ]
			on: ConformanceAskedException
			do: [ :e | e return: { e isResumable. self resuming: e with: 5 } ]) ]
]

{ #category : #'tests - the method' }
ConformanceResumabilityTest >> testAnErrorOfTheMethodComesAtTheSignal [
	"In the environment of the signal, and before the exception has a handler. Its value is the answer."
	| exception handled |
	handled := OrderedCollection new.
	exception := ConformanceAskedException answering: [ ZeroDivide signal: 'asked' ].
	self assert: #resumed equals: ([ [ exception signal ]
		on: ConformanceAskedException
		do: [ :e | handled add: e class name asSymbol. e resume: #resumed ] ]
			on: ZeroDivide
			do: [ :e | handled add: e class name asSymbol. e resume: true ]).
	self assert: #(#ZeroDivide #ConformanceAskedException) asArray equals: handled asArray.
	self assert: #left equals: ([ [ exception signal ]
		on: ConformanceAskedException
		do: [ :e | handled add: #late. e return: #late ] ]
			on: ZeroDivide
			do: [ :e | e return: #left ]).
	self assert: 2 equals: handled size
]

{ #category : #'tests - the method' }
ConformanceResumabilityTest >> testAMethodThatAsksItselfOrSignalsItself [
	"While the signal is asking there is no answer yet, so that the method runs for every send of the
	selector. A signal raised by the method has an answer of its own."
	| var depth exception handled |
	depth := 0.
	exception := ConformanceAskedException new.
	exception setAnswer: [ depth := depth + 1. depth < 4 and: [ depth = 3 or: [ exception isResumable ] ] ].
	self assert: 5 equals: ([ exception signal ] on: ConformanceAskedException do: [ :e | e resume: 5 ]).
	self assert: 3 equals: exception asked.
	depth := 0.
	handled := OrderedCollection new.
	exception setAnswer: [
		depth := depth + 1.
		depth = 1 ifTrue: [ handled add: exception signal ].
		depth = 1 ].
	self assert: #refused equals: ([ exception signal ]
		on: ConformanceAskedException
		do: [ :e | handled add: e isResumable. e return: (self resuming: e with: 5) ]).
	self assert: 2 equals: exception asked.
	self assert: #(false) asArray equals: handled asArray
]

{ #category : #'tests - the method' }
ConformanceResumabilityTest >> testOutsideASignalTheMethodAnswers [
	"An exception that was not signalled, one whose signal has ended, and the copy that a handler makes,
	which is in no signal (§28.2). So does any object that is no exception."
	| var answer exception |
	answer := true.
	exception := ConformanceAskedException answering: [ answer ].
	self assert: exception isResumable.
	answer := false.
	self deny: exception isResumable.
	[ exception signal ] on: ConformanceAskedException do: [ :e |
		answer := true.
		self deny: e isResumable.
		self assert: e copy isResumable.
		e return: nil ].
	self assert: exception isResumable.
	asked := 0.
	[ exception signal ] on: ConformanceAskedException do: [ :e |
		self assert: 1 equals: self isResumable.
		self assert: 2 equals: (self perform: #isResumable) ].
	self assert: 3 equals: self isResumable
]

{ #category : #'tests - the method' }
ConformanceResumabilityTest >> testWhatNeedsASignalDoesNotAskOutsideOne [
	"§5.5.6: CannotReturn at once, for an exception that was never signalled and for one whose signal has
	ended. The class is not asked, so an error of its method cannot come in the place of CannotReturn."
	| never ended |
	never := ConformanceAskedException answering: [ ZeroDivide signal ].
	ended := ConformanceAskedException answering: [ true ].
	[ ended signal ] on: ConformanceAskedException do: [ :e | e return: nil ].
	ended answer: [ ZeroDivide signal ].
	{ never -> 0. ended -> 1 } do: [ :row |
		{ [ :e | e resume: 5 ] -> 'resume:'.
			[ :e | e resume ] -> 'resume:'.
			[ :e | e outer ] -> 'outer or pass'.
			[ :e | e invokeRestart: #resume with: 5 ] -> 'invokeRestart:' } do: [ :each |
				self assert: each value , ' found no running handler of the exception' equals: ([ each key value: row key ]
					on: Error
					do: [ :e | e return: (e class == CannotReturn ifTrue: [ e messageText ] ifFalse: [ e class name ]) ]) ].
		self assert: row value equals: row key asked ]
]

{ #category : #'tests - the method' }
ConformanceResumabilityTest >> testAMethodThatResumesItsOwnSignal [
	"While the signal is asking nothing has said yes, so the signal cannot be resumed."
	| exception |
	exception := ConformanceAskedException new.
	exception setAnswer: [ (self resuming: exception with: 3) == #refused ].
	self assert: 5 equals: ([ exception signal ] on: ConformanceAskedException do: [ :e | e resume: 5 ]).
	self assert: 1 equals: exception asked
]

{ #category : #'tests - the method' }
ConformanceResumabilityTest >> testEverySendOfTheSelectorHasTheAnswer [
	"In whatever way it is sent, and in code that has run often enough to be compiled: from a handler,
	performed, and to super, whose method is another one. Outside a signal each of them runs its method."
	| exception var wrong asks |
	wrong := 0.
	exception := ConformanceAskedException answering: [ false ].
	asks := [ :signalled | | before |
		before := exception asked.
		1 to: 100 do: [ :i |
			(exception isResumable or: [ exception perform: #isResumable ]) ifTrue: [ wrong := wrong + 1 ].
			exception inheritedAnswer == signalled ifTrue: [ wrong := wrong + 1 ] ].
		exception asked - before ].
	1 to: 40 do: [ :round |
		self assert: 200 equals: (asks value: false).
		self assert: 0 equals: ([ exception signal ]
			on: ConformanceAskedException
			do: [ :e | e return: (asks value: true) ]) ].
	self assert: 0 equals: wrong
]

{ #category : #'tests - the method' }
ConformanceResumabilityTest >> testAMethodInstalledOrRemovedDuringTheSignal [
	"The signal keeps its answer, and the next one has that of the method that is there then."
	| signal |
	signal := [ :aBlock |
		[ ConformanceChangedException new signal ]
			on: ConformanceChangedException
			do: [ :e |
				aBlock value.
				1 to: 10 do: [ :i | self assert: e isResumable equals: (e hasRestart: #resume) ].
				e return: (self resuming: e with: 5) ] ].
	[
		self assert: 5 equals: (signal value: [ self install: 'isResumable ^ false' ]).
		self assert: #refused equals: (signal value: [ self install: 'isResumable ^ state isNil' ]).
		self assert: 5 equals: (signal value: [ self install: 'isResumable ^ false' ]).
		self assert: #refused equals: (signal value: [ self remove ]).
		self assert: 5 equals: (signal value: [ ]) ] ensure: [ self remove ]
]

{ #category : #'tests - the method' }
ConformanceResumabilityTest >> testAMethodWithAPragmaOrAPrimitiveOfItsOwn [
	"A pragma changes nothing. A primitive that the method names itself runs at every send, and the method
	where it fails: such a class answers for itself. What resumes the exception, or looks for its restart,
	goes by what the signal has recorded all the same, both ways."
	| changing |
	changing := [ :first |
		#(#resume #restart #outer) collect: [ :way | | var seen value |
			value := [ [ (ConformanceChangedException new state: first; yourself) signal ]
				on: ConformanceChangedException
				do: [ :e |
					e state: first not.
					seen := { e isResumable. e hasRestart: #resume }.
					e return: (self resuming: e with: 5 by: way) ] ]
						on: ConformanceChangedException
						do: [ :e | e return: (self resuming: e with: 5) ].
			seen , { value } ] ].
	self install: 'isResumable <probe: #any> ^ state' whileDo: [
		self assert: (Array new: 3 withAll: #(true true 5) asArray) equals: (changing value: true) asArray.
		self assert: #(false false #refused) asArray equals: (changing value: false) first ].
	self install: 'isResumable <primitive: #noPrimitiveOfThisName> ^ state' whileDo: [
		self assert: (Array new: 3 withAll: #(false true 5) asArray) equals: (changing value: true) asArray.
		self assert: #(true false #refused) asArray equals: (changing value: false) first ].
	"The constant is not what this one answers: the primitive does, with false."
	self install: 'isResumable <primitive: #objectIsReadOnly> ^ true' whileDo: [
		self assert: #(false false #refused) asArray equals: (changing value: true) first ]
]

{ #category : #'tests - the method' }
ConformanceResumabilityTest >> testAConstantThatIsNotTheAnswer [
	"Only a method that does nothing but answer it is read: here the first constant is thrown away."
	self install: 'isResumable true. ^ false' whileDo: [
		self assert: #(false #refused) asArray equals: ([ ConformanceChangedException new signal ]
			on: ConformanceChangedException
			do: [ :e | e return: { e isResumable. self resuming: e with: 5 } ]) ]
]
