"I note what ends a test, for the test case that runs it (TestCase >> runCase), so that no assertion and no skip of its
tearDown hides an error.

I am the exception selector of the handler around setUp and the test. So the search for a handler asks me about every
exception that nothing in the test has taken (handles:), and I note the last one. What I take myself is a ScopeFailure,
which may carry a failed assertion or a skip (TestCase >> unwrapScopeFailure:).

tearDown runs after the test. When the test has finished or was skipped, what fails in tearDown leaves as it is. When
the test has ended by an error or a cancellation, a failed assertion or a skip of tearDown becomes an error, and when it
has ended by a failed assertion, a skip becomes a failure. The text names both then."
Class {
	#name : #TestEnding,
	#superclass : #IdentityObject,
	#instVars : [ 'asked', 'finished' ],
	#category : 'SUnit'
}

{ #category : #initialization }
TestEnding >> initialize [
	finished := false
]

{ #category : #'handler selection' }
TestEnding >> handles: anException [
	"A Notification that nobody handles ends nothing."
	(anException isKindOf: Notification) ifFalse: [ asked := anException ].
	^ anException isKindOf: ScopeFailure
]

{ #category : #running }
TestEnding >> finish [
	"The test has come to its end."
	finished := true
]

{ #category : #running }
TestEnding >> tearDown: aBlock [
	"Evaluate aBlock, the test's tearDown. The handler is one of the cleanup's own: in a process that ends by an
	exception, as under manytalk test, those outside have ended by now (§5.4)."
	| cause |
	cause := (asked isKindOf: ScopeFailure) ifTrue: [ asked cause ] ifFalse: [ asked ].
	(finished or: [ cause isKindOf: TestSkipped ]) ifTrue: [ ^ aBlock value ].
	(cause isKindOf: TestFailure) ifTrue: [
		^ aBlock on: TestSkipped do: [ :skip | self signal: TestFailure of: cause with: skip ] ].
	^ aBlock on: TestFailure, TestSkipped do: [ :exception | self signal: Error of: asked with: exception ]
]

{ #category : #private }
TestEnding >> signal: aClass of: anEndingOrNil with: anException [
	"Signal an exception of aClass that tells what has ended the test and what tearDown says: nothing has told of it
	where the test was cancelled before anything was asked. The handler runs under the allocation domain that the test
	selected (AllocationDomain reporting:)."
	| text |
	text := AllocationDomain reporting: [
		(anEndingOrNil isNil ifTrue: [ 'the test did not reach its end' ] ifFalse: [ self textOf: anEndingOrNil ]) ,
			'; in tearDown: ' , (self textOf: anException) ].
	^ aClass new cause: (anEndingOrNil ifNil: [ anException ]); signal: text
]

{ #category : #private }
TestEnding >> textOf: anException [
	"What it is, and its text behind a colon; that alone without a text, or where its class's own method for it fails."
	| text kind |
	text := [ anException messageText ] on: Error do: [ :error | error return: nil ].
	kind := (anException isKindOf: TestSkipped)
		ifTrue: [ 'skipped' ]
		ifFalse: [
			(anException isKindOf: TestFailure) ifTrue: [ 'failed assertion' ] ifFalse: [ anException class name asString ] ].
	^ (text isKindOf: String) ifTrue: [ kind , ': ' , text ] ifFalse: [ kind ]
]
