"I ask how an evaluation that has met an error goes on (the administrator's decisions D243 and D267; ADR-035, the notes on a waiting evaluation). eval.evaluate with waitAtError makes one of me for the evaluation, in the turn that runs it. Its handler asks me about each error (transferFor:failure:), above the signal, with nothing unwound and in the evaluation's own process: so whoever chooses does so through that process and touches no other's frames.

An error is worth a question when there is something to choose: a restart that code around the signal established, a value where the signal is resumable, the message once more where the receiver's class has no method for it. Else the evaluation ends at once, as it does without me; so it does after waitsLimit waits, and where the process may not wait. What has left a transaction is no more than its reconstruction (§18.3): its work is undone, and the restarts outside the transaction are all there is to choose.

I describe the error to the session's front process through the session's EvaluationWait, wait there for a choice, and answer the block that makes it: resume:, sendAgain or invokeRestart:withArguments:. Nil means that the evaluation gives up. It does so once: a cleanup block that fails on the way out asks nobody any more, and the evaluation ends as it does without me. A choice that does not fit, an unknown restart, a wrong number of arguments, a handle that names nothing, is refused, and the wait goes on, with the time that is left.

The values a person gives are read, never evaluated: a source is the literal of a number or a String (literalIn:), a handle names an object that the workspace holds. So nothing they send can look into the stopped program.

What I do is the evaluator's work and not the program's, so I allocate in the evaluator's own domain, whichever the program has selected: an Array that holds an object of the workspace could not be made in a shared region. The transfer ends that selection and with it mine, and the program goes on in its domain."
Class {
	#name : #EvaluationQuestion,
	#superclass : #IdentityObject,
	#instVars : [ 'session', 'wait', 'key', 'count', 'hasGivenUp' ],
	#category : 'Web-Tools'
}

{ #category : #constants }
EvaluationQuestion class >> waitsLimit [
	"How often one evaluation waits: a program that fails in a loop must end."
	^ 20
]

{ #category : #constants }
EvaluationQuestion class >> restartsLimit [
	"How many restarts a question lists, the innermost first; as many as an offer (OfferDescription). Only these can be chosen."
	^ 32
]

{ #category : #constants }
EvaluationQuestion class >> textLimit [
	"The longest report text of a restart that a question shows, in characters."
	^ 1000
]

{ #category : #'instance creation' }
EvaluationQuestion class >> session: aToolSession wait: anEvaluationWait key: anInteger id: anId [
	"For the evaluation that the front process knows by anInteger and whose request is anId."
	^ self basicNew setSession: aToolSession wait: anEvaluationWait key: anInteger id: anId
]

{ #category : #initialization }
EvaluationQuestion >> setSession: aToolSession wait: anEvaluationWait key: anInteger id: anId [
	session := aToolSession.
	wait := anEvaluationWait.
	key := anInteger.
	count := 0.
	hasGivenUp := false.
	wait begin: key answering: anId
]

{ #category : #accessing }
EvaluationQuestion >> id [
	"The request that my evaluation's reply answers: eval.evaluate's, and after each choice that was put into a wait that of the eval.choose which brought it."
	^ wait answering
]

{ #category : #asking }
EvaluationQuestion >> transferFor: anException failure: anError [
	"Asked in the handler that anException runs, with anError, its evaluationFailed: the block that goes on as somebody chose, or nil when the evaluation is to give up, now and at every later error. An error on the way, of mine or of a program's own exception class, gives up as well."
	| transfer |
	hasGivenUp ifTrue: [ ^ nil ].
	hasGivenUp := true.
	transfer := [ AllocationDomain select: nil during: [ self ask: anException failure: anError ] ]
		on: Error
		do: [ :error | error return: nil ].
	transfer isNil ifTrue: [ ^ nil ].
	^ [ hasGivenUp := false.
	  [ AllocationDomain select: nil during: transfer ]
		on: Error
		do: [ :refusal |
			hasGivenUp := true.
			refusal return: nil ] ]
]

{ #category : #asking }
EvaluationQuestion >> ask: anException failure: anError [
	"The transfer that somebody chose, or nil: when there is nothing to choose, nobody to choose, or nobody chose."
	| all restarts resumable again |
	all := self restartsOf: anException.
	restarts := all first: (all size min: self class restartsLimit).
	resumable := anException isResumable == true.
	again := self canSendAgain: anException.
	(restarts isEmpty and: [ resumable not and: [ again not ] ]) ifTrue: [ ^ nil ].
	count >= self class waitsLimit ifTrue: [
		anError at: 'note' put: 'the evaluation has waited at ', count printString, ' errors, the most that one may: it ended here'.
		^ nil ].
	count := count + 1.
	^ wait watchedDuring: [ | number deadline waiting |
		deadline := SystemClock monotonicMillis + wait limitMillis.
		waiting := Dictionary new
			at: 'text' put: (anError at: 'text');
			at: 'stack' put: (anError at: 'stack');
			at: 'restarts' put: (restarts collect: [ :each | self describe: each ]) asArray;
			at: 'resumable' put: resumable;
			at: 'sendAgain' put: again;
			at: 'borrows' put: RuntimeDiagnostics leasesIssued;
			at: 'deadline' put: deadline;
			yourself.
		all size > restarts size ifTrue: [ waiting at: 'restartsOmitted' put: all size - restarts size ].
		EvaluationWait limitNote ifNotNil: [ :note | waiting at: 'note' put: note ].
		number := wait openWaitOf: key.
		number isNil
			ifTrue: [ nil ]
			ifFalse: [
				[ waiting at: 'number' put: number.
				self post: 'waiting' put: waiting of: number.
				self choiceIn: number until: deadline about: anException restarts: restarts resumable: resumable again: again failure: anError ]
					ensure: [ wait closeTaking: number ] ] ]
]

{ #category : #asking }
EvaluationQuestion >> choiceIn: aNumber until: aMillis about: anException restarts: someRestarts resumable: aBoolean again: againBoolean failure: anError [
	"The transfer of the first choice in the wait aNumber that fits, or nil when the wait ends without one."
	[ | text var choice transfer |
	text := wait awaitChoiceIn: aNumber until: aMillis.
	text isNil ifTrue: [ ^ nil ].
	choice := Json parse: text.
	transfer := [ self transferOf: choice about: anException restarts: someRestarts resumable: aBoolean again: againBoolean ]
		on: InvalidArgument
		do: [ :refusal | refusal return: refusal ].
	(transfer isKindOf: InvalidArgument)
		ifTrue: [
			"Removed before it is told, so that the front process, which hears of it, can put the next one."
			wait refuse: aNumber.
			self post: 'refused' put: transfer messageText of: aNumber ]
		ifFalse: [
			"A cancel that came since the choice has closed the wait, and nothing goes on."
			(wait closeTaking: aNumber) ifFalse: [ ^ nil ].
			session journalChoice: (self textOf: choice) handles: (self handlesOf: choice) size failure: (anError at: 'text').
			^ transfer ] ] repeat
]

{ #category : #asking }
EvaluationQuestion >> transferOf: aChoice about: anException restarts: someRestarts resumable: aBoolean again: againBoolean [
	"The block that goes on as aChoice says, nil for giving up. InvalidArgument, with a text for whoever chose, when it does not fit."
	| kind arguments |
	kind := aChoice at: 'choice'.
	arguments := self argumentsOf: aChoice.
	kind = 'restart' ifTrue: [ | name restart |
		name := aChoice at: 'restart' ifAbsent: [ nil ].
		restart := someRestarts detect: [ :each | (self nameOf: each) = name ] ifNone: [
			^ InvalidArgument signal: 'no restart ', name printString, ' is there to choose' ].
		restart parameterCount = arguments size ifFalse: [
			^ InvalidArgument signal: 'the restart ', name, ' takes ', restart parameterCount printString, ' arguments, and ', arguments size printString, ' were given' ].
		^ [ anException invokeRestart: restart name withArguments: arguments ] ].
	kind = 'value' ifTrue: [
		aBoolean ifFalse: [ ^ InvalidArgument signal: 'the error is not resumable: no value can take the place of what failed' ].
		arguments size = 1 ifFalse: [ ^ InvalidArgument signal: 'one value goes on, and ', arguments size printString, ' were given' ].
		^ [ anException resume: arguments first ] ].
	arguments isEmpty ifFalse: [ ^ InvalidArgument signal: 'the choice ', kind, ' takes no arguments' ].
	kind = 'sendAgain' ifTrue: [
		againBoolean ifFalse: [ ^ InvalidArgument signal: 'there is no message to send again: the error is none of a message that the receiver''s class has no method for' ].
		^ [ anException sendAgain ] ].
	^ nil
]

{ #category : #describing }
EvaluationQuestion >> restartsOf: anException [
	"The restarts around the signal, innermost first, without the signal's own, which a value stands for."
	^ anException restarts reject: [ :each | each isStandard ]
]

{ #category : #describing }
EvaluationQuestion >> canSendAgain: anException [
	"Whether anException is of a message that the receiver's class has no method for now. What a send to super did not find while the class itself has a method is none: sent again it would run that one. The class is read without a message to it, as the tools read every class."
	| message |
	(anException isKindOf: MessageNotUnderstood) ifFalse: [ ^ false ].
	message := anException message.
	(message isMemberOf: Message) ifFalse: [ ^ false ].
	^ (Behavior lookupSelector: message selector in: (Behavior classOf: anException receiver)) isNil
]

{ #category : #describing }
EvaluationQuestion >> describe: aRestartDescription [
	"{ name, text, parameterCount }, the text nil where the restart has none."
	| text |
	text := aRestartDescription reportText.
	^ Dictionary new
		at: 'name' put: (self nameOf: aRestartDescription);
		at: 'text' put: (text isNil ifTrue: [ nil ] ifFalse: [ session cut: (SystemChange plainText: text what: 'the restart''s report') at: self class textLimit ]);
		at: 'parameterCount' put: aRestartDescription parameterCount;
		yourself
]

{ #category : #describing }
EvaluationQuestion >> nameOf: aRestartDescription [
	^ SystemChange plainText: aRestartDescription name what: 'the restart''s name'
]

{ #category : #reading }
EvaluationQuestion >> argumentsOf: aChoice [
	"The values a choice brings, in order: at each place the literal its sources hold or, where they hold null or nothing, the object under the handle that its handles hold there. InvalidArgument where both hold something, or neither."
	| sources handles |
	sources := (aChoice at: 'sources' ifAbsent: [ nil ]) ifNil: [ #() ].
	handles := self handlesAndGapsOf: aChoice.
	^ ((1 to: (sources size max: handles size)) collect: [ :index | | source handle |
		source := index <= sources size ifTrue: [ sources at: index ] ifFalse: [ nil ].
		handle := index <= handles size ifTrue: [ handles at: index ] ifFalse: [ nil ].
		source isNil = handle isNil ifTrue: [
			^ InvalidArgument signal: 'argument ', index printString, ' is a source or a handle, one of the two' ].
		handle isNil
			ifTrue: [ self literalIn: source ]
			ifFalse: [
				session inspectedAt: handle ifAbsent: [
					^ InvalidArgument signal: 'the workspace holds no object under the handle ', handle printString, ': it was released, dropped, or never handed out' ] ] ]) asArray
]

{ #category : #reading }
EvaluationQuestion >> handlesAndGapsOf: aChoice [
	^ (aChoice at: 'handles' ifAbsent: [ nil ]) ifNil: [ #() ]
]

{ #category : #reading }
EvaluationQuestion >> handlesOf: aChoice [
	^ (self handlesAndGapsOf: aChoice) select: [ :each | each notNil ]
]

{ #category : #reading }
EvaluationQuestion >> literalIn: aString [
	"The number or the String whose literal aString is, as the compiler reads it: 42, -1.5, 16rFF, 1.50s2, 'a text'. Read by the scanner; nothing is compiled or evaluated. InvalidArgument for everything else: a name, an expression, two literals."
	| scanner stream number |
	scanner := Scanner on: aString.
	scanner next == #string ifTrue: [ | text |
		text := scanner unquotedFrom: scanner tokenStart to: scanner tokenEnd.
		scanner next == #eof ifTrue: [ ^ text ].
		^ self refuseSource: aString ].
	stream := ReadStream on: aString.
	number := [ Number readFrom: stream ] on: InvalidArgument do: [ :error | error return: nil ].
	[ stream atEnd not and: [ stream peek isSeparator ] ] whileTrue: [ stream next ].
	(number isNil or: [ stream atEnd not ]) ifTrue: [ ^ self refuseSource: aString ].
	^ number
]

{ #category : #reading }
EvaluationQuestion >> refuseSource: aString [
	"The source as it came, with no quotes around it: they would make a text without its own look like what is advised. An agent writes the source into JSON and is shown it there; a person types it."
	| what how |
	what := aString trimmed isEmpty ifTrue: [ 'the source is empty' ] ifFalse: [ 'the source ', (session cut: aString at: 100), ' is neither a number nor a String' ].
	how := session origin isNil
		ifTrue: [ 'Write 42, or ''a text'' with its quotes,' ]
		ifFalse: [ 'Write sources: ["42"], or ["''a text''"] with the String''s own quotes inside,' ].
	^ InvalidArgument signal: what, '. ', how, ' or name an object that the workspace holds by its handle. Nothing is evaluated here'
]

{ #category : #reading }
EvaluationQuestion >> textOf: aChoice [
	"What was chosen, for the change journal: 'restart useValue with 7, handle 3'."
	| kind sources handles |
	kind := aChoice at: 'choice'.
	sources := (aChoice at: 'sources' ifAbsent: [ nil ]) ifNil: [ #() ].
	handles := self handlesAndGapsOf: aChoice.
	^ String streamContents: [ :out |
		out nextPutAll: kind.
		kind = 'restart' ifTrue: [ out space; nextPutAll: (aChoice at: 'restart') ].
		1 to: (sources size max: handles size) do: [ :index | | source |
			out nextPutAll: (index = 1 ifTrue: [ ' with ' ] ifFalse: [ ', ' ]).
			source := index <= sources size ifTrue: [ sources at: index ] ifFalse: [ nil ].
			source isNil
				ifTrue: [ out nextPutAll: 'handle '; print: (handles at: index) ]
				ifFalse: [ out nextPutAll: source ] ] ]
]

{ #category : #private }
EvaluationQuestion >> post: aKey put: anObject of: aNumber [
	"Tell the front process something of my evaluation's wait aNumber, under aKey."
	wait post: (Json render: (Dictionary new at: 'evaluation' put: key; at: 'number' put: aNumber; at: aKey put: anObject; yourself))
]
