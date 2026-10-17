"I collect the outcome of running test cases: the ones that passed, the ones whose assertion
failed (TestFailure) and the ones that signalled another exception (errors). Each failure or
error is recorded as an Association from the test case to a message text, never to an exception
object (ADR-009 P6). Two ways of recording: runCase: runs the case in the calling process and
handles TestFailure and Error; recordOutcome:for: takes the Outcome of a case that ran in its own
Task (TestRunner isolated, ADR-011 H.4) — a succeeded outcome passes, a failed one is a failure
when its safe FailureDescription carries the tag #TestFailure and an error otherwise (the text is
the description's messageText), a cancelled one is an error."
Class {
	#name : #TestResult,
	#superclass : #IdentityObject,
	#instVars : [ 'passed', 'failures', 'errors' ],
	#category : 'SUnit'
}

{ #category : #initialization }
TestResult >> initialize [
	passed := OrderedCollection new.
	failures := OrderedCollection new.
	errors := OrderedCollection new
]

{ #category : #running }
TestResult >> runCase: aTestCase [
	[ [ aTestCase runCase.
	    passed add: aTestCase ]
		on: TestFailure
		do: [ :failure | failures add: aTestCase -> failure messageText. failure return ] ]
		on: Error
		do: [ :error | errors add: aTestCase -> error messageText. error return ]
]

{ #category : #running }
TestResult >> recordOutcome: anOutcome for: aTestCase [
	"Record the terminal Outcome of aTestCase's run in its own Task (ADR-011 H.4; spec §9.8):
	the outcome is data — a safe FailureDescription, never the exception (ADR-009 P6). A
	description tagged #TestFailure is a failure, any other failure an error, a cancelled test an
	error; a SmallInteger-encoded minimal failure (§27.6.4) is an error naming its code."
	anOutcome isSucceeded ifTrue: [ passed add: aTestCase. ^ self ].
	anOutcome isCancelled ifTrue: [ errors add: aTestCase -> 'the test was cancelled'. ^ self ].
	[ :description |
		(description isInteger not and: [ description tag == #TestFailure ])
			ifTrue: [ failures add: aTestCase -> (self textOf: description) ]
			ifFalse: [ errors add: aTestCase -> (self textOf: description) ] ]
		value: anOutcome failureDescription
]

{ #category : #private }
TestResult >> textOf: aDescription [
	"The message of a safe FailureDescription, or a note for a SmallInteger minimal failure."
	aDescription isInteger ifTrue: [ ^ 'minimal failure ', aDescription printString ].
	^ aDescription messageText ifNil: [ aDescription tag printString ]
]

{ #category : #accessing }
TestResult >> passed [
	^ passed
]

{ #category : #accessing }
TestResult >> failures [
	^ failures
]

{ #category : #accessing }
TestResult >> errors [
	^ errors
]

{ #category : #accessing }
TestResult >> runCount [
	^ passed size + failures size + errors size
]

{ #category : #accessing }
TestResult >> passedCount [
	^ passed size
]

{ #category : #accessing }
TestResult >> failureCount [
	^ failures size
]

{ #category : #accessing }
TestResult >> errorCount [
	^ errors size
]

{ #category : #testing }
TestResult >> hasPassed [
	^ failures isEmpty and: [ errors isEmpty ]
]

{ #category : #printing }
TestResult >> printOn: aStream [
	aStream
		print: self runCount; nextPutAll: ' run, ';
		print: self passedCount; nextPutAll: ' passed, ';
		print: self failureCount; nextPutAll: ' failures, ';
		print: self errorCount; nextPutAll: ' errors'
]
