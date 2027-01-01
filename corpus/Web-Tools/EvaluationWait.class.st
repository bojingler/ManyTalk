"I am where a session's front process and the evaluation that waits at its error meet (the administrator's decisions D243 and D267; ADR-035, the notes on a waiting evaluation). Each side has a facade of its own over one SharedReference: the front process makes me (new) and hands my reference to its evaluator, whose turns use on:. A session has one of me, and one evaluation of it at a time can wait.

An evaluation has a key, which the front process counts up. It says with begin:answering: which request it answers; from then on every step reads and writes my cells in one transaction, so that whichever process runs first, both see the same.

A wait has a number, counted up in the session and never used again, so that a choice for one that is over reaches no other. openWaitOf: opens it, and it is closed once, by whoever comes first:

- the evaluation, when it takes a choice (closeTaking:) or its time is up (closeUnlessChosen:);
- the front process, when nobody can choose any more (endThrough:), because the evaluation is cancelled, the session ends or its page does not come back. No later wait of that evaluation opens then, wherever it stands: in a cleanup a cancellation is masked (§8.3), and an error there would wait for nobody.

choose:in:answering: puts a choice into an open wait that has none, and with it the request that the evaluation answers next (answering). Both or neither: so the front process, which knows from the answer whether the choice was put, and the evaluation always mean the same request, whether the choice is taken, refused or never read. A choice closes nothing, since the evaluation looks at it first and may refuse it (refuse:), after which the wait is open as before. While a choice lies there the time cannot end the wait, but endThrough: can.

The front process tells its client of a wait only while it holds it (hold:, release): the time cannot end a held wait, so that the evaluation still runs and nothing queued behind it has begun when the front process refuses that. A wait that is over by then is told to nobody, and the evaluation's end is the reply.

What the evaluation tells the front process, that it waits or that it refuses a choice, goes through my posts, a SharedQueue of JSON texts with the evaluation's turns as its one producer (post:) and the front process, which makes it, as its one consumer: so it is the quick SharedQueue. The evaluation waits without polling: it watches my cells and parks (awaitChoiceIn:until:).

My cells: the number of the open wait or nil; the choice's text or nil; the number of the last wait; the reference of the posts; a limit in milliseconds in place of the image's, for tests; the key of the evaluation that opened the last wait; the last key that opens no wait any more; the request to answer; the number of the wait that is held or nil."
Class {
	#name : #EvaluationWait,
	#superclass : #IdentityObject,
	#instVars : [ 'cells', 'posts' ],
	#category : 'Web-Tools'
}

{ #category : #'class initialization' }
EvaluationWait class >> initialize [
	"Boot phase: the image's limit, a global that the package's manifest declares, so that a person finds it by its name and reads it. This assignment is the only one: the boot phase then seals the global like every other (ADR-014), Smalltalk at: #EvaluationWaitSeconds put: 60 binds another value, and an assignment signals ImmutableError."
	EvaluationWaitSeconds := self defaultSeconds
]

{ #category : #constants }
EvaluationWait class >> limitName [
	"The global of the image that says how many seconds an evaluation waits: Smalltalk at: #EvaluationWaitSeconds put: 1800."
	^ #EvaluationWaitSeconds
]

{ #category : #constants }
EvaluationWait class >> defaultSeconds [
	"What the global says in a fresh image, and what counts when it says nothing usable."
	^ 600
]

{ #category : #constants }
EvaluationWait class >> maximumSeconds [
	"A day."
	^ 86400
]

{ #category : #accessing }
EvaluationWait class >> seconds [
	"How long a wait that begins now lasts: what the global limitName says, when that is a whole number from 1 to maximumSeconds, else defaultSeconds."
	| value |
	value := self limitValue.
	^ (self isLimit: value) ifTrue: [ value ] ifFalse: [ self defaultSeconds ]
]

{ #category : #accessing }
EvaluationWait class >> limitNote [
	"What to tell a person whose global limitName does not count, or nil."
	(self isLimit: self limitValue) ifTrue: [ ^ nil ].
	^ self limitName asString, ' is not a whole number of seconds from 1 to ', self maximumSeconds printString, ': the wait lasts ', self defaultSeconds printString, ' seconds'
]

{ #category : #private }
EvaluationWait class >> limitValue [
	^ Smalltalk at: self limitName ifAbsent: [ nil ]
]

{ #category : #private }
EvaluationWait class >> isLimit: anObject [
	"Told by its class: a program may have bound anything there."
	^ (Behavior classOf: anObject) == SmallInteger and: [ anObject between: 1 and: self maximumSeconds ]
]

{ #category : #'instance creation' }
EvaluationWait class >> new [
	"The front process's side, over fresh cells and a fresh queue."
	| cells posts |
	cells := SharedStorage size: 9 initial: nil.
	posts := SharedQueue new: 16 producers: #one consumers: #one.
	cells at: 3 put: 0.
	cells at: 4 put: posts reference.
	cells at: 6 put: 0.
	cells at: 7 put: 0.
	^ self basicNew setCells: cells posts: posts
]

{ #category : #'instance creation' }
EvaluationWait class >> on: aSharedReference [
	"The evaluation's side, over the reference the front process handed on."
	^ self basicNew setCells: aSharedReference posts: (SharedQueue on: (aSharedReference at: 4))
]

{ #category : #initialization }
EvaluationWait >> setCells: aSharedReference posts: aSharedQueue [
	cells := aSharedReference.
	posts := aSharedQueue
]

{ #category : #accessing }
EvaluationWait >> reference [
	^ cells
]

{ #category : #accessing }
EvaluationWait >> posts [
	^ posts
]

{ #category : #accessing }
EvaluationWait >> openNumber [
	"The number of the open wait, or nil."
	^ cells at: 1
]

{ #category : #accessing }
EvaluationWait >> answering [
	"The request that the evaluation answers next: its own, or that of the last choice that was put into a wait of it."
	^ cells at: 8
]

{ #category : #accessing }
EvaluationWait >> limitMillis [
	"How long a wait that begins now lasts, in milliseconds."
	^ (cells at: 5) ifNil: [ self class seconds * 1000 ]
]

{ #category : #accessing }
EvaluationWait >> limitMillis: anIntegerOrNil [
	"For tests: a limit in place of the image's."
	cells at: 5 put: anIntegerOrNil
]

{ #category : #'front process' }
EvaluationWait >> choose: aText in: aNumber answering: anId [
	"Put the choice aText into the wait aNumber, whose evaluation answers the request anId next. Answers whether it was put: false for a wait that is over, and for one that has a choice already; the request to answer is then as it was."
	^ Transaction atomic: [
		((cells at: 1) = aNumber and: [ (cells at: 2) isNil ]) and: [
			cells at: 2 put: aText.
			cells at: 8 put: anId.
			true ] ]
]

{ #category : #'front process' }
EvaluationWait >> hold: aNumber [
	"Keep the time from ending the wait aNumber until release. Answers false when the wait is over."
	^ Transaction atomic: [
		(cells at: 1) = aNumber and: [
			cells at: 9 put: aNumber.
			true ] ]
]

{ #category : #'front process' }
EvaluationWait >> release [
	"The time may end the wait again."
	cells at: 9 put: nil
]

{ #category : #'front process' }
EvaluationWait >> endThrough: aKey [
	"Nobody will choose for the evaluation aKey, nor for one before it: close the wait of theirs that is open, a choice that lies in it with it, and let them open none any more."
	Transaction atomic: [
		(cells at: 7) < aKey ifTrue: [ cells at: 7 put: aKey ].
		((cells at: 1) notNil and: [ (cells at: 6) <= aKey ]) ifTrue: [ self clear ] ]
]

{ #category : #'front process' }
EvaluationWait >> endAll [
	"The session ends: endThrough: for every evaluation there will be."
	self endThrough: SmallInteger maxVal
]

{ #category : #evaluation }
EvaluationWait >> begin: aKey answering: anId [
	"The evaluation aKey begins, and answers the request anId."
	Transaction atomic: [
		cells at: 6 put: aKey.
		cells at: 8 put: anId ]
]

{ #category : #evaluation }
EvaluationWait >> openWaitOf: aKey [
	"Open the next wait, of the evaluation aKey, and answer its number, or nil when nobody would choose (endThrough:)."
	^ Transaction atomic: [
		(cells at: 7) >= aKey
			ifTrue: [ nil ]
			ifFalse: [ | number |
				number := (cells at: 3) + 1.
				cells at: 3 put: number.
				cells at: 1 put: number.
				cells at: 2 put: nil.
				number ] ]
]

{ #category : #evaluation }
EvaluationWait >> post: aText [
	posts nextPut: aText
]

{ #category : #evaluation }
EvaluationWait >> choiceIn: aNumber [
	"The choice that lies in the wait aNumber, or nil."
	^ Transaction atomic: [ (cells at: 1) = aNumber ifTrue: [ cells at: 2 ] ifFalse: [ nil ] ]
]

{ #category : #evaluation }
EvaluationWait >> watchedDuring: aBlock [
	"The value of aBlock, in which awaitChoiceIn:until: is woken by every change of a wait. Where the process may not wait the registration is refused before aBlock tells anybody anything."
	^ [ cells watchAt: 1; watchAt: 2; watchAt: 9.
	  aBlock value ] ensure: [ cells unwatchAt: 1; unwatchAt: 2; unwatchAt: 9 ]
]

{ #category : #evaluation }
EvaluationWait >> awaitChoiceIn: aNumber until: aMillis [
	"Wait until a choice lies in the wait aNumber, and answer it; or answer nil once the wait is closed, by the front process or by me when aMillis has come on the monotonic clock. Parks; a cancellation point, except in a cleanup. Within watchedDuring:."
	[ | count choice left |
	count := Processor eventCount.
	choice := self choiceIn: aNumber.
	choice isNil ifFalse: [ ^ choice ].
	self openNumber = aNumber ifFalse: [ ^ nil ].
	left := aMillis - SystemClock monotonicMillis.
	(left <= 0 and: [ self closeUnlessChosen: aNumber ]) ifTrue: [ ^ nil ].
	"With no time left the wait has been chosen for, ended or held since I looked, and each change of that is an event."
	Processor awaitEventAfter: count forMillis: (left > 0 ifTrue: [ left ] ifFalse: [ 100 ]) ] repeat
]

{ #category : #evaluation }
EvaluationWait >> closeUnlessChosen: aNumber [
	"The time of the wait aNumber is up: close it, unless a choice lies in it or the front process holds it. Answers whether this closed it."
	^ Transaction atomic: [
		((cells at: 1) = aNumber and: [ (cells at: 2) isNil and: [ (cells at: 9) isNil ] ]) and: [
			self clear.
			true ] ]
]

{ #category : #evaluation }
EvaluationWait >> closeTaking: aNumber [
	"The evaluation goes on as the choice in the wait aNumber says: close the wait. Answers false when the front process closed it before, and the choice does not count."
	^ Transaction atomic: [
		(cells at: 1) = aNumber and: [
			self clear.
			true ] ]
]

{ #category : #evaluation }
EvaluationWait >> refuse: aNumber [
	"The choice in the wait aNumber cannot be taken: remove it, so that the wait goes on without one."
	Transaction atomic: [ (cells at: 1) = aNumber ifTrue: [ cells at: 2 put: nil ] ]
]

{ #category : #private }
EvaluationWait >> clear [
	cells at: 1 put: nil.
	cells at: 2 put: nil
]
