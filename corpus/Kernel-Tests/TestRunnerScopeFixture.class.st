"Fixture of TestRunnerTest's structured legs (ADR-018 F.7; spec §10.8, §8.8): three tests that
pass when TestRunnerFixture is not armed — which is how manytalk test meets them — and, when
TestRunnerTest arms it, one fails its assertion inside the body of a TaskScope it opens, one
skips there, and one ends cancelled: it observes a cancelled Task with value, which delivers
the task's cancellation to the test's process as outcome-mediated cancellation (§8.8). The first
two reach TaskScope run: as the cause of a ScopeFailure, which TestCase >> runCase reports as
the failure or skip it carries; the third, run by TestRunner isolated, cancels the task that owns
its scope and is recorded as an error while the run goes on. Only the isolated runner runs the
third armed: in the calling process it would cancel the caller."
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
TestRunnerScopeFixture >> testEndsCancelledWhenArmed [
	| task |
	TestRunnerFixture isArmed ifFalse: [ ^ self ].
	task := Task execute: [ Checkpoint await: #testRunnerScopeFixtureNever. #unreachable ].
	5 timesRepeat: [ Processor yield ].
	task cancel.
	task observation value
]
