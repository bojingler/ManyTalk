"Fixture of TestRunnerTest >> testAssertEqualsDescribesOnlyAFailure: an identity object that
refuses to be printed — printOn: signals an Error —, so an assertion that described its operands
while it passes would err (TestCase >> assert:equals: builds its description only on failure)."
Class {
	#name : #AssertionOperandFixture,
	#superclass : #IdentityObject,
	#category : 'Kernel-Tests'
}

{ #category : #printing }
AssertionOperandFixture >> printOn: aStream [
	Error signal: 'a passing assertion printed its operand'
]
