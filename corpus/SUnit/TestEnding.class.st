"I note what ends a test, for the test case that runs it (TestCase >> runCase), and tell what leaves the test
for what it says of the test (CombinedFailureReader; the administrator's decision D245).

I am the exception selector of the handler around setUp and the test. So the search for a handler asks me about
every exception that nothing in the test has taken (handles:). I note the last one, and take those that a
CombinedFailureReader reads.

A failed assertion or a skip of the test's own passes on, by itself: what the test has signalled before
and handled since says nothing of its end. A combined failure is read. What it says is signalled
afresh, or it passes on as an error, with what failed in the children added to its text. One case needs the
assertion before it. A runner's handler takes the assertion of a scope's body while the children still run,
since a TestFailure is no Error (§10.8), and the failure of a child replaces it when the scope settles.
isTaken says that there is such a handler. Under manytalk test there is none, and the scope's failure has the
assertion as its cause.

tearDown runs after the test, and what fails in it is read together with what has ended the test: an assertion
or a skip (ending), nothing when the test has finished, or else an error or a cancellation. In that last
case it is an error, whatever tearDown says, with a text that names both: no assertion and no skip may
hide an error."
Class {
	#name : #TestEnding,
	#superclass : #IdentityObject,
	#instVars : [ 'asked', 'ending', 'isTaken', 'finished' ],
	#category : 'SUnit'
}

{ #category : #initialization }
TestEnding >> initialize [
	isTaken := false.
	finished := false
]

{ #category : #'handler selection' }
TestEnding >> handles: anException [
	asked := anException.
	^ CombinedFailureReader exceptions handles: anException
]

{ #category : #running }
TestEnding >> run: aBlock [
	"Evaluate aBlock, setUp and the test."
	aBlock on: self do: [ :exception |
		(self isPlain: exception)
			ifTrue: [
				ending := exception.
				isTaken := AllocationDomain reporting: [ exception isNested ].
				exception pass ]
			ifFalse: [ self tell: exception after: (isTaken ifTrue: [ ending ] ifFalse: [ nil ]) ] ].
	ending := nil.
	finished := true
]

{ #category : #running }
TestEnding >> tearDown: aBlock [
	"Evaluate aBlock, the test's tearDown. The handler is one of the cleanup's own: in a process that ends by an
	exception, as under manytalk test, those outside have ended by now (§5.4)."
	aBlock on: CombinedFailureReader exceptions do: [ :exception |
		(finished or: [ ending notNil ])
			ifFalse: [ self tellAfterAnError: exception ]
			ifTrue: [
				(ending isNil and: [ self isPlain: exception ])
					ifTrue: [ exception pass ]
					ifFalse: [ self tell: exception after: ending ] ] ]
]

{ #category : #private }
TestEnding >> outlineOf: anException [
	"The text before that of the reader, which tells of every child: a combined failure's own tells of the first."
	^ (anException isKindOf: StructuredFailure) ifTrue: [ anException outline ] ifFalse: [ anException messageText ]
]

{ #category : #private }
TestEnding >> isPlain: anException [
	^ (anException isKindOf: TestFailure) or: [ anException isKindOf: TestSkipped ]
]

{ #category : #private }
TestEnding >> tell: anException after: earlierOrNil [
	"The handler runs on the test's stack, under the allocation domain the test selected
	(AllocationDomain reporting:)."
	| reader text |
	reader := AllocationDomain reporting: [ CombinedFailureReader of: anException in: nil after: earlierOrNil ].
	text := AllocationDomain reporting: [ reader text ].
	(reader isSkip or: [ reader isFailure ]) ifTrue: [
		ending := (reader isSkip ifTrue: [ TestSkipped ] ifFalse: [ TestFailure ]) new cause: anException; yourself.
		isTaken := AllocationDomain reporting: [ anException isNested ].
		^ ending signal: text ].
	ending := nil.
	isTaken := false.
	(reader isCombined or: [ earlierOrNil notNil ]) ifTrue: [
		"One that lies in storage the process may not write any more keeps the text it has."
		AllocationDomain reporting: [
			[ anException messageText: (self outlineOf: anException) , '; ' , text ]
				on: Error
				do: [ :error | error return: nil ] ] ].
	^ anException pass
]

{ #category : #private }
TestEnding >> tellAfterAnError: anException [
	"asked is the error, and nil where the test was cancelled before anything was asked."
	| text |
	text := AllocationDomain reporting: [ | reader |
		reader := CombinedFailureReader of: anException in: 'in tearDown' after: asked.
		(asked isNil or: [ reader isError not ]) ifTrue: [ reader noteOther: 'the test did not reach its end' in: nil ].
		reader text ].
	^ Error new cause: (asked ifNil: [ anException ]); signal: text
]
