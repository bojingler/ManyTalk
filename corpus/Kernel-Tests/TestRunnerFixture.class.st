"Fixture of TestRunnerTest: three tests that pass when the fixture is not armed — which is how
manytalk test meets them — and, when TestRunnerTest arms the class (a class-side Boolean, an
immediate, so the store into shared class-side storage is admissible and every process, the
isolated test tasks included, sees it), one passes, one fails its assertion and one signals an
Error. TestRunnerTest disarms the fixture on every exit."
Class {
	#name : #TestRunnerFixture,
	#superclass : #TestCase,
	#classVars : [ 'Armed' ],
	#category : 'Kernel-Tests'
}

{ #category : #'class initialization' }
TestRunnerFixture class >> initialize [
	"Boot: disarmed (ADR-009 P1)."
	Armed := false
]

{ #category : #arming }
TestRunnerFixture class >> arm [
	Armed := true
]

{ #category : #arming }
TestRunnerFixture class >> disarm [
	Armed := false
]

{ #category : #arming }
TestRunnerFixture class >> isArmed [
	^ Armed == true
]

{ #category : #tests }
TestRunnerFixture >> testAlwaysPasses [
	self assert: 2 + 2 = 4
]

{ #category : #tests }
TestRunnerFixture >> testFailsWhenArmed [
	self deny: self class isArmed description: 'armed: the fixture fails on purpose'
]

{ #category : #tests }
TestRunnerFixture >> testErrsWhenArmed [
	self class isArmed ifTrue: [ Error signal: 'armed: the fixture errs on purpose' ]
]
