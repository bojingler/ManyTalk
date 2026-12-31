"I collect the outcome of running test cases: the ones that passed, the ones whose assertion
failed (TestFailure), the ones that signalled another exception (errors) and the ones that
declared themselves skipped (TestSkipped, through TestCase >> skip:). Each failure, error or skip
is recorded as an Association from the test case to a message text, never to an exception object
(ADR-009 P6), and a test once: what fails in a child of it is TestCase >> runCase's to tell. Two ways of
recording: runCase: runs the case in the calling process and handles
TestSkipped, TestFailure and Error; recordOutcome:for: takes the Outcome of a case that ran in its
own Task (TestRunner isolated, ADR-011 H.4) — a succeeded outcome passes, a failed one is a skip
when its safe FailureDescription carries the tag #TestSkipped, a failure when it carries
#TestFailure and an error otherwise (the text is the description's messageText), a cancelled one
is an error; recordError:for: records an error with its message, a test TestRunner ended at its
time limit among them. A skip is neither a pass nor a failure: hasPassed ignores skips, runCount
counts them."
Class {
	#name : #TestResult,
	#superclass : #IdentityObject,
	#instVars : [ 'passed', 'failures', 'errors', 'skipped' ],
	#category : 'SUnit'
}

{ #category : #outcomes }
TestResult class >> outcomeOf: aDescription [
	"What the safe description of a test's failure says of the test: #skipped, #failed or #error. A
	SmallInteger-encoded minimal failure is an error."
	aDescription isInteger ifTrue: [ ^ #error ].
	(CombinedFailureReader does: aDescription describe: TestSkipped) ifTrue: [ ^ #skipped ].
	^ (CombinedFailureReader does: aDescription describe: TestFailure) ifTrue: [ #failed ] ifFalse: [ #error ]
]

{ #category : #initialization }
TestResult >> initialize [
	passed := OrderedCollection new.
	failures := OrderedCollection new.
	errors := OrderedCollection new.
	skipped := OrderedCollection new
]

{ #category : #running }
TestResult >> runCase: aTestCase [
	"Run aTestCase in the calling process and record it. A handler runs on the test's stack, under the allocation domain the test selected, and a region the test sealed or handed over refuses every allocation (§4.12.2): AllocationDomain reporting: makes the record in the process's default domain then, so that the test's own failure is recorded, and under the test's selection otherwise."
	| before |
	before := self runCount.
	[ [ [ aTestCase runCase.
	      AllocationDomain reporting: [ self record: aTestCase of: aTestCase in: passed since: before ] ]
		on: TestSkipped
		do: [ :skip | AllocationDomain reporting: [ self record: aTestCase -> skip messageText of: aTestCase in: skipped since: before ]. skip return ] ]
		on: TestFailure
		do: [ :failure | AllocationDomain reporting: [ self record: aTestCase -> failure messageText of: aTestCase in: failures since: before ]. failure return ] ]
		on: Error
		do: [ :error | AllocationDomain reporting: [ self record: aTestCase -> error messageText of: aTestCase in: errors since: before ]. error return ]
]

{ #category : #private }
TestResult >> record: anObject of: aTestCase in: aCollection since: anInteger [
	"Add the outcome of aTestCase, which began when I had anInteger, once for each test. A handler of mine can take
	a failure and something else follow it, while the stack unwinds: another failure, from tearDown or from a
	child of a scope that the first one leaves (TestEnding), and the last tells how the test has ended; but no
	assertion and no skip replaces an error. Or a cleanup block returns from the test, and the test ends as if
	nothing had been: the failure stays."
	self runCount > anInteger ifTrue: [
		aCollection == passed ifTrue: [ ^ self ].
		(aCollection ~~ errors and: [ errors notEmpty and: [ errors last key == aTestCase ] ]) ifTrue: [ ^ self ].
		{ failures. errors. skipped } do: [ :each |
			(each notEmpty and: [ each last key == aTestCase ]) ifTrue: [ each removeLast ] ] ].
	aCollection add: anObject
]

{ #category : #running }
TestResult >> recordOutcome: anOutcome for: aTestCase [
	"Record the terminal Outcome of aTestCase's run in its own Task (ADR-011 H.4; spec §9.8):
	the outcome is data — a safe FailureDescription, never the exception (ADR-009 P6). A
	description tagged #TestSkipped is a skip, one tagged #TestFailure a failure, any other
	failure an error, a cancelled test an error; a SmallInteger-encoded minimal failure (§27.6.4)
	is an error naming its code."
	anOutcome isSucceeded ifTrue: [ passed add: aTestCase. ^ self ].
	anOutcome isCancelled ifTrue: [ errors add: aTestCase -> 'the test was cancelled'. ^ self ].
	self recordDescription: anOutcome failureDescription for: aTestCase
]

{ #category : #running }
TestResult >> recordDescription: aDescription for: aTestCase [
	"Record aTestCase from the safe description of its failure (a FailureDescription, or a SmallInteger-encoded minimal failure, §27.6.4): a skip for the tag #TestSkipped, a failure for #TestFailure, an error otherwise — as recordOutcome:for: records a failed Outcome, and as TestRunner records the description its isolated test's handler made (slice WS-MC2)."
	| outcome |
	outcome := self class outcomeOf: aDescription.
	(outcome == #skipped ifTrue: [ skipped ] ifFalse: [ outcome == #failed ifTrue: [ failures ] ifFalse: [ errors ] ])
		add: aTestCase -> (self textOf: aDescription)
]

{ #category : #running }
TestResult >> recordError: aString for: aTestCase [
	"Record aTestCase as an error with aString as its message: what TestRunner records for a test it ended at its time limit (ADR-035 E.3)."
	errors add: aTestCase -> aString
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
TestResult >> skipped [
	"The Associations test case -> reason of the tests that declared themselves skipped."
	^ skipped
]

{ #category : #accessing }
TestResult >> runCount [
	^ passed size + failures size + errors size + skipped size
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

{ #category : #accessing }
TestResult >> skippedCount [
	^ skipped size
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
		print: self errorCount; nextPutAll: ' errors'.
	self skippedCount = 0 ifFalse: [ aStream nextPutAll: ', '; print: self skippedCount; nextPutAll: ' skipped' ]
]
