"Fixture of TestRunnerTest: three tests that pass when the fixture is not armed — which is how
manytalk test meets them — and, when TestRunnerTest arms the class, one passes, one fails its
assertion and one signals an Error. TestRunnerTest disarms the fixture on every exit.

Armed is rebound at run time, so it is declared var (ADR-014 §2) and never sealed. Its writers
are the class-side initialize (the boot phase) and arm and disarm, which TestRunnerTest sends; the value is a Boolean, an immediate, so the store
into shared class-side storage is admissible (ADR-011 E.3) and every process, the isolated test
tasks included, sees it."
Class {
	#name : #TestRunnerFixture,
	#superclass : #TestCase,
	#classVars : [ 'var Armed' ],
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
