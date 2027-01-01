"Example 42 of spec §33.6: an actor that is terminated directly after its creation by construction (§15.12.3).

Actor createWith:arguments: answers once the actor exists. Its initializer runs in the actor's first turn, and may not have begun when the
creator terminates the actor. Which of the two comes first isn't decided by the program:

- the termination ends the initialization, whether or not the initializer has begun: the handle is cancelled;
- the initializer returns first: the handle completes with the actor's reference.

Either way the actor ends, and no message reaches it: its receiver, if there is one, never runs a turn. The handle doesn't fail,
since nothing has gone wrong. So a creator that may terminate an actor early asks the outcome, and doesn't take value for granted.
See docs/understand/programming-model/42-terminated-while-it-starts.md."
Class {
	#name : #Example42TerminatedWhileItStarts,
	#superclass : #TestCase,
	#category : 'Examples-ProgrammingModel'
}

{ #category : #support }
Example42TerminatedWhileItStarts >> outcomeAfterTerminating: anInitializer [
	"Create an actor and terminate it at once."
	| creation served outcome |
	served := SharedStorage size: 1 initial: false.
	creation := Actor createWith: anInitializer arguments: { served }.
	creation control terminate.
	outcome := creation initialization awaitOutcome.
	self should: [ creation reference send: #at:put: with: 1 with: true ] raise: ActorUnavailable.
	self deny: (served at: 1).
	outcome isCompleted ifTrue: [ self assert: creation initialization value == creation reference ].
	^ outcome
]

{ #category : #examples }
Example42TerminatedWhileItStarts >> testAnInitializerThatReturns [
	<conforms: 'E-33.6-42'>
	"Cancelled or complete, as the run has it."
	| outcome |
	outcome := self outcomeAfterTerminating: [ :served | served ] asSafeCallable.
	self assert: (outcome isCancelled or: [ outcome isCompleted ])
]

{ #category : #examples }
Example42TerminatedWhileItStarts >> testAnInitializerThatWaits [
	<conforms: 'E-33.6-42'>
	"It would wait for an hour. The termination ends it there, or keeps it from beginning."
	| outcome |
	outcome := self outcomeAfterTerminating: [ :served | SystemClock sleepMillis: 3600000. served ] asSafeCallable.
	self assert: outcome isCancelled
]
