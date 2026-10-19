"Fixture of TestRunnerTest's structured legs (ADR-018 F.7; spec §10.8, §8.8): three tests that
pass when TestRunnerFixture is not armed — which is how manytalk test meets them — and, when
TestRunnerTest arms it, one fails its assertion inside the body of a TaskScope it opens, one
skips there, and one observes a cancelled Task with value, which signals ProducerCancelled in the
test's process (§9.3 as revised on 2026-10-19): an ordinary error, not a cancellation of the
test. The first two reach TaskScope run: as the cause of a ScopeFailure, which TestCase >>
runCase reports as the failure or skip it carries; the third is recorded as an error while the
run goes on."
Class {
	#name : #TestRunnerScopeFixture,
	#superclass : #TestCase,
	#category : 'Kernel-Tests'
}

{ #category : #tests }
TestRunnerScopeFixture >> testFailsInsideAScopeWhenArmed [
	TaskScope run: [ :scope |
		scope fork: [ 3 + 4 ].
		scope join.
		self deny: TestRunnerFixture isArmed description: 'armed: the fixture fails inside a scope' ]
]

{ #category : #tests }
TestRunnerScopeFixture >> testSkipsInsideAScopeWhenArmed [
	TaskScope run: [ :scope |
		TestRunnerFixture isArmed ifTrue: [ self skip: 'armed: the fixture skips inside a scope' ] ]
]

{ #category : #tests }
TestRunnerScopeFixture >> testObservesACancelledTaskWhenArmed [
	| task |
	TestRunnerFixture isArmed ifFalse: [ ^ self ].
	task := Task execute: [ Checkpoint await: #testRunnerScopeFixtureNever. #unreachable ].
	5 timesRepeat: [ Processor yield ].
	task cancel.
	task observation value
]
