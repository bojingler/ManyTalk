"TestRunner over TestRunnerFixture: the in-process runner records a pass, a failure and an
error with their messages, and the isolated runner (ADR-018 F.7, ADR-011 H.4) records the same
from the Outcomes of three tests each run as the single fork of a TaskScope of its own — a safe
description per failing test, never the exception. Over TestRunnerScopeFixture: a failed
assertion or a skip inside a scope the test opens is reported as such by both runners (TestCase
>> runCase unwraps the ScopeFailure, §10.8), and a test that ends cancelled is an error of the
isolated run, which goes on (§10.7, §8.8).
testAssertEqualsDescribesOnlyAFailure pins TestCase >> assert:equals:: it prints its operands
only when it fails (AssertionOperandFixture refuses to be printed), with the failure's
description unchanged."
Class {
	#name : #TestRunnerTest,
	#superclass : #TestCase,
	#category : 'Kernel-Tests'
}

{ #category : #running }
TestRunnerTest >> tearDown [
	TestRunnerFixture disarm
]

{ #category : #private }
TestRunnerTest >> assertFixtureResult: aTestResult [
	self assert: 3 equals: aTestResult runCount.
	self assert: 1 equals: aTestResult passedCount.
	self assert: 1 equals: aTestResult failureCount.
	self assert: 1 equals: aTestResult errorCount.
	self deny: aTestResult hasPassed.
	self assert: #testAlwaysPasses equals: aTestResult passed first selector.
	self assert: #testFailsWhenArmed equals: aTestResult failures first key selector.
	self assert: 'armed: the fixture fails on purpose' equals: aTestResult failures first value.
	self assert: #testErrsWhenArmed equals: aTestResult errors first key selector.
	self assert: 'armed: the fixture errs on purpose' equals: aTestResult errors first value
]

{ #category : #tests }
TestRunnerTest >> testInProcessRunnerRecordsPassFailureAndError [
	| runner |
	TestRunnerFixture arm.
	runner := TestRunner new.
	self deny: runner isIsolated.
	self assertFixtureResult: (runner runSuiteOf: (Array with: TestRunnerFixture)).
	self assert: runner result == (runner runSuiteOf: #())
]

{ #category : #tests }
TestRunnerTest >> testAssertEqualsDescribesOnlyAFailure [
	"TestCase >> assert:equals: builds its description only when it fails: equal operands are
	never printed (the fixture's printOn: signals an Error), and unequal ones still fail with
	'Expected 1 but was 2'."
	| operand failure |
	operand := AssertionOperandFixture new.
	self assert: operand equals: operand.
	failure := [ self assert: 1 equals: 2. #passed ] on: TestFailure do: [ :e | e return: e messageText ].
	self assert: 'Expected 1 but was 2' equals: failure
]

{ #category : #tests }
TestRunnerTest >> testDisarmedFixturePasses [
	| result |
	result := TestRunner new runSuiteOf: (Array with: TestRunnerFixture).
	self assert: result hasPassed.
	self assert: 3 equals: result passedCount.
	self assert: '3 run, 3 passed, 0 failures, 0 errors' equals: result printString
]

{ #category : #tests }
TestRunnerTest >> testIsolatedRunnerRecordsOutcomesAsData [
	"ADR-018 F.7 (ADR-011 H.4): each test runs as the single fork of a TaskScope of its own and
	the fork's Outcome is recorded — the failure's FailureDescription carries the tag #TestFailure
	and the message text, the error's its own tag."
	| runner |
	TestRunnerFixture arm.
	runner := TestRunner isolated.
	self assert: runner isIsolated.
	self assertFixtureResult: (runner runSuiteOf: (Array with: TestRunnerFixture))
]

{ #category : #tests }
TestRunnerTest >> testFailuresAndSkipsInsideAScopeAreReportedAsSuch [
	"An assertion that fails, or a skip, inside the body of a TaskScope the test opens leaves TaskScope
	run: as the cause of a ScopeFailure (spec §10.8); TestCase >> runCase reports it as the failure
	or the skip it carries, with its message — in the calling process and in the isolated runner."
	| inProcess isolated |
	TestRunnerFixture arm.
	inProcess := TestRunner new.
	inProcess runCase: (TestRunnerScopeFixture selector: #testFailsInsideAScopeWhenArmed).
	inProcess runCase: (TestRunnerScopeFixture selector: #testSkipsInsideAScopeWhenArmed).
	isolated := TestRunner isolated.
	isolated runCase: (TestRunnerScopeFixture selector: #testFailsInsideAScopeWhenArmed).
	isolated runCase: (TestRunnerScopeFixture selector: #testSkipsInsideAScopeWhenArmed).
	{ inProcess result. isolated result } do: [ :each |
		self assert: 2 equals: each runCount.
		self assert: 1 equals: each failureCount.
		self assert: 1 equals: each skippedCount.
		self assert: 0 equals: each errorCount.
		self assert: 'armed: the fixture fails inside a scope' equals: each failures first value.
		self assert: 'armed: the fixture skips inside a scope' equals: each skipped first value ]
]

{ #category : #tests }
TestRunnerTest >> testIsolatedRunnerRecordsACancelledObservationAndGoesOn [
	"ADR-018 F.7, spec §10.7, §9.3 as revised on 2026-10-19: the isolated runner gives each test's
	scope a Task of its own and awaits that task's outcome as data; a test that observed a
	cancelled Task with value fails with ProducerCancelled, is recorded as an error, and the
	runner goes on with the next test."
	| runner result |
	TestRunnerFixture arm.
	runner := TestRunner isolated.
	result := runner runSuiteOf: (Array with: TestRunnerScopeFixture).
	self assert: 3 equals: result runCount.
	self assert: 1 equals: result failureCount.
	self assert: 1 equals: result skippedCount.
	self assert: 1 equals: result errorCount.
	self assert: #testObservesACancelledTaskWhenArmed equals: result errors first key selector.
	self assert: 'the producer was cancelled' equals: result errors first value
]

{ #category : #tests }
TestRunnerTest >> testResultRecordsACancelledOutcomeAsAnError [
	"TestResult >> recordOutcome:for: (ADR-011 H.4): a test whose own Task ended cancelled is an
	error saying so; the Outcome is a cancelled task's, as awaitOutcome answers it."
	| task outcome result |
	task := Task execute: [ [ true ] whileTrue: [ Processor yield ] ].
	task cancel.
	outcome := task observation awaitOutcome.
	self assert: outcome isCancelled.
	result := TestResult new.
	result recordOutcome: outcome for: self.
	self assert: 1 equals: result errorCount.
	self assert: 'the test was cancelled' equals: result errors first value
]
