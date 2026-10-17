"I collect the outcome of running test cases: the ones that passed, the ones whose assertion
failed (TestFailure) and the ones that signalled another exception (errors). Each failure or
error is recorded as an Association from the test case to the exception's messageText."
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
