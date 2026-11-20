"TestRunner over TestRunnerFixture: the in-process runner records a pass, a failure and an
error with their messages, and the isolated runner (ADR-018 F.7, ADR-011 H.4) records the same
from the Outcomes of three tests each run as the single fork of a TaskScope of its own — a safe
description per failing test, never the exception. Over TestRunnerScopeFixture: a failed
assertion or a skip inside a scope the test opens is reported as such by both runners (TestCase
>> runCase unwraps the ScopeFailure, §10.8), and a test that ends cancelled is an error of the
isolated run, which goes on (§10.7, §8.8).
testAssertEqualsDescribesOnlyAFailure pins TestCase >> assert:equals:: it prints its operands
only when it fails (AssertionOperandFixture refuses to be printed), with the failure's
description unchanged.
Slice WS-MC2 (ADR-035 E.3) adds the runner's selection (testClassesIn:, casesOf:selector:, sorted
by qualifiedName), its limit — over TestRunnerLimitFixture, a test parked far past it ended as an
error naming it while the run goes on —, its hooks (each test's outcome, message, stack and
time), its hygiene (a script a test left installed uninstalled, one installed before the run
kept), a run cancelled while a test parks leaving no process of the run behind and its hygiene
done, and runSchedule:during:'s skip in a served image (TestCase class >> served:, set and
restored)."
Class {
	#name : #TestRunnerTest,
	#superclass : #TestCase,
	#category : 'Kernel-Tests'
}

{ #category : #running }
TestRunnerTest >> tearDown [
	TestRunnerFixture disarm.
	TestRunnerLimitFixture disarm.
	ScheduleScript isInstalled ifTrue: [ ScheduleScript uninstallInstalled ]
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

{ #category : #'tests - tools' }
TestRunnerTest >> testTheSelectionNamesPackagesClassesAndSelectors [
	"ADR-035 E.3: a package's concrete test classes sorted by name, TestCase itself never among them; a class's tests narrowed to one selector; the cases sorted by qualifiedName, Package.Class>>selector."
	| classes all cases one |
	classes := TestRunner testClassesIn: #(#'Kernel-Tests').
	all := TestRunner testClassesIn: nil.
	self assert: (classes includes: TestRunnerLimitFixture).
	self deny: (classes includes: TestCase).
	self deny: (all includes: TestCase).
	self assert: (classes allSatisfy: [ :each | each package == #'Kernel-Tests' ]).
	self assert: all size > classes size.
	self assert: (classes collect: [ :each | each name asString ]) asArray equals: ((classes collect: [ :each | each name asString ]) asArray sorted: [ :a :b | a <= b ]).
	cases := TestRunner casesOf: (Array with: TestRunnerLimitFixture) selector: nil.
	self assert: #('Kernel-Tests.TestRunnerLimitFixture>>testLeavesAScriptWhenArmed' 'Kernel-Tests.TestRunnerLimitFixture>>testParksWhenArmed' 'Kernel-Tests.TestRunnerLimitFixture>>testParksWithAScriptWhenArmed' 'Kernel-Tests.TestRunnerLimitFixture>>testPasses' 'Kernel-Tests.TestRunnerLimitFixture>>testRunsASchedule') equals: (cases collect: [ :each | each qualifiedName ]) asArray.
	one := TestRunner casesOf: (Array with: TestRunnerLimitFixture with: TestRunnerFixture) selector: 'testPasses'.
	self assert: 1 equals: one size.
	self assert: #testPasses equals: one first selector
]

{ #category : #'tests - tools' }
TestRunnerTest >> testALimitEndsAParkedTestAndTheRunGoesOn [
	"The limit (ADR-035 E.3): a test parked far past 500 ms is cancelled by the watchdog and recorded as an error naming the limit; its process is gone and the next test runs and passes. The limit leaves room for a debug build's slower steps, since under the parallel executor it is real time."
	| runner result |
	TestRunnerLimitFixture arm.
	runner := TestRunner isolated limitMillis: 500 clock: SystemClock.
	result := runner runCases: (Array with: (TestRunnerLimitFixture selector: #testParksWhenArmed) with: (TestRunnerLimitFixture selector: #testPasses)).
	self assert: 1 equals: result errorCount.
	self assert: 1 equals: result passedCount.
	self assert: #testParksWhenArmed equals: result errors first key selector.
	self assert: (result errors first value includesSubstring: 'limit of 500 milliseconds').
	self deny: TestRunnerLimitFixture isParked
]

{ #category : #'tests - tools' }
TestRunnerTest >> testTheHooksTellEachTestsOutcomeStackAndTime [
	"whenStarting: before each test with its index and the count, whenEnded: after it with its outcome, message, stack — the failing test method's frame first, nothing of the signal or the assertion machinery — and milliseconds."
	| started ended runner |
	started := OrderedCollection new.
	ended := OrderedCollection new.
	TestRunnerFixture arm.
	runner := TestRunner isolated clock: SystemClock.
	runner whenStarting: [ :case :index :total | started add: { case selector. index. total } ].
	runner whenEnded: [ :case :outcome :message :stack :millis | ended add: { case selector. outcome. message. stack. millis } ].
	runner runCases: (TestRunner casesOf: (Array with: TestRunnerFixture) selector: nil).
	self assert: #(1 2 3) equals: (started collect: [ :each | each at: 2 ]) asArray.
	self assert: (started allSatisfy: [ :each | (each at: 3) = 3 ]).
	self assert: #(#testAlwaysPasses #testErrsWhenArmed #testFailsWhenArmed) equals: (ended collect: [ :each | each at: 1 ]) asArray.
	self assert: #(#passed #error #failed) equals: (ended collect: [ :each | each at: 2 ]) asArray.
	self assert: nil equals: ((ended at: 1) at: 4).
	self assert: 'armed: the fixture fails on purpose' equals: ((ended at: 3) at: 3).
	self assert: 'TestRunnerFixture >> testFailsWhenArmed' equals: ((ended at: 3) at: 4) first.
	self assert: 'TestRunnerFixture >> testErrsWhenArmed' equals: ((ended at: 2) at: 4) first.
	self assert: (ended allSatisfy: [ :each | (each at: 5) isInteger ])
]

{ #category : #'tests - tools' }
TestRunnerTest >> testTheHygieneUninstallsAScriptATestLeftAndKeepsAnEarlierOne [
	"manytalk test's hygiene in the image (ADR-035 E.3): a script a test left installed is uninstalled after it; one installed before the run is never the test's to lose."
	| earlier |
	TestRunnerLimitFixture arm.
	TestRunner isolated beHygienic runCases: (Array with: (TestRunnerLimitFixture selector: #testLeavesAScriptWhenArmed)).
	self deny: ScheduleScript isInstalled.
	earlier := (ScheduleScript named: #testRunnerHygieneEarlier) checkpoint: #testRunnerHygieneEarlierPoint; install; yourself.
	[ TestRunner isolated beHygienic runCases: (Array with: (TestRunnerLimitFixture selector: #testPasses)).
	  self assert: ScheduleScript isInstalled ]
		ensure: [ earlier uninstall ].
	self deny: ScheduleScript isInstalled.
	self assert: nil equals: ScheduleScript uninstallInstalled.
	self deny: RuntimeFaultInjection clearScope
]

{ #category : #'tests - tools' }
TestRunnerTest >> testACancelledRunLeavesNoProcessBehind [
	"A run cancelled while its test parks (ADR-035 E.3, E.4): the runner's cleanup cancels the test and the watchdog and awaits them, so the parked process is gone once the run's task has ended, and its hygiene has uninstalled the script the test installed."
	| task var tries outcome |
	TestRunnerLimitFixture arm.
	task := Task execute: [
		(TestRunner isolated beHygienic limitMillis: 600000 clock: SystemClock)
			runCases: (TestRunner casesOf: (Array with: TestRunnerLimitFixture) selector: #testParksWithAScriptWhenArmed).
		true ].
	tries := 0.
	[ TestRunnerLimitFixture isParked or: [ tries > 10000 ] ] whileFalse: [
		tries := tries + 1.
		SystemClock sleepMillis: 1 ].
	self assert: TestRunnerLimitFixture isParked.
	self assert: ScheduleScript isInstalled.
	task cancel.
	outcome := task awaitOutcome.
	self assert: outcome isCancelled.
	self deny: TestRunnerLimitFixture isParked.
	self deny: ScheduleScript isInstalled
]

{ #category : #'tests - tools' }
TestRunnerTest >> testAServedImageSkipsScheduleScripts [
	"In an image served by manytalk serve or manytalk mcp (TestCase class >> beServed) runSchedule:during: skips with its reason and installs nothing (ADR-035 E.3); unserved, the same test passes."
	| var served unserved previous |
	previous := TestCase served: true.
	[ served := TestRunner isolated runCases: (Array with: (TestRunnerLimitFixture selector: #testRunsASchedule)) ]
		ensure: [ TestCase served: previous ].
	unserved := TestRunner isolated runCases: (Array with: (TestRunnerLimitFixture selector: #testRunsASchedule)).
	self assert: 1 equals: served skippedCount.
	self assert: TestCase servedScheduleReason equals: served skipped first value.
	self deny: ScheduleScript isInstalled.
	self assert: 1 equals: unserved passedCount
]
