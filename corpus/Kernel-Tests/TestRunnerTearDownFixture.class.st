"Fixture of TestRunnerTest: tests whose tearDown fails an assertion, skips or errs after the test itself has ended by an
error or a failed assertion, while TestRunnerFixture is armed. Unarmed, as manytalk test meets them, they pass. The
selector says what the test does, and then what its tearDown does."
Class {
	#name : #TestRunnerTearDownFixture,
	#superclass : #TestCase,
	#category : 'Kernel-Tests'
}

{ #category : #running }
TestRunnerTearDownFixture >> tearDown [
	| name |
	TestRunnerFixture isArmed ifFalse: [ ^ self ].
	name := self selector asString.
	(name includesSubstring: 'ThenAnAssertion') ifTrue: [ self fail: 'the tearDown' ].
	(name includesSubstring: 'ThenASkip') ifTrue: [ self skip: 'the tearDown' ].
	(name includesSubstring: 'ThenAnError') ifTrue: [ Error signal: 'the tearDown' ]
]

{ #category : #tests }
TestRunnerTearDownFixture >> testAnErrorThenASkip [
	TestRunnerFixture isArmed ifTrue: [ Error signal: 'the test' ]
]

{ #category : #tests }
TestRunnerTearDownFixture >> testAnErrorThenAnAssertion [
	TestRunnerFixture isArmed ifTrue: [ Error signal: 'the test' ]
]

{ #category : #tests }
TestRunnerTearDownFixture >> testAnAssertionThenAnAssertion [
	TestRunnerFixture isArmed ifTrue: [ self fail: 'the test' ]
]

{ #category : #tests }
TestRunnerTearDownFixture >> testAnAssertionThenAnError [
	TestRunnerFixture isArmed ifTrue: [ self fail: 'the test' ]
]

{ #category : #tests }
TestRunnerTearDownFixture >> testNothingThenAnAssertion [
	self assert: 3 equals: 1 + 2
]

{ #category : #tests }
TestRunnerTearDownFixture >> testAHandledErrorThenASkip [
	self assert: #handled equals: ([ Error signal: 'handled' ] on: Error do: [ :e | e return: #handled ]).
	Notification signal: 'nobody handles me'
]

{ #category : #tests }
TestRunnerTearDownFixture >> testAnAssertionInAScopeThenASkip [
	TestRunnerFixture isArmed ifTrue: [ TaskScope run: [ :scope | self fail: 'the test' ] ]
]
