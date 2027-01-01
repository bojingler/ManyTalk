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
restored). Slice WS-LIM adds a test, and a cancelled run's, whose cleanup never ends, left running
and named, and one whose cleanup ends within the grace (LastingCleanupFixture). Slice WS-RG adds
tests that end inside allocateDuring: with a region that admits no allocation, whose own outcomes
both runners and the runner's hooks keep (TestRunnerRegionFixture)."
Class {
	#name : #TestRunnerTest,
	#superclass : #TestCase,
	#instVars : [ 'found' ],
	#category : 'Kernel-Tests'
}

{ #category : #running }
TestRunnerTest >> setUp [
	"The schedule script installed when the test begins, by its serial number, or nil."
	found := ScheduleScript installedSerial
]

{ #category : #running }
TestRunnerTest >> tearDown [
	"The fixtures disarmed; a script the test left installed uninstalled — never the one it found, which stays (ADR-035 E.3)."
	TestRunnerFixture disarm.
	TestRunnerLimitFixture disarm.
	(ScheduleScript installedSerial notNil and: [ ScheduleScript installedSerial ~= found ]) ifTrue: [ ScheduleScript uninstallInstalled ]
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
TestRunnerTest >> testAFailureTellsAnArrayLiteralFromAnArray [
	"ADR-042 F.2 (§1.11): the two print alike and are never equal, so the text names the classes,
	of the two sides or of the element that tells them apart."
	| textOf |
	textOf := [ :expected :actual |
		[ self assert: expected equals: actual. 'no failure' ] on: TestFailure do: [ :e | e return: e messageText ] ].
	self assert: 'Expected #(1 2) (LiteralArray) but was #(1 2) (Array)' equals: (textOf value: #(1 2) value: { 1. 2 }).
	self
		assert: 'Expected #(1 #(2)) but was #(1 #(2)): element 2 is #(2) (Array), not #(2) (LiteralArray)'
		equals: (textOf value: { 1. #(2) } value: { 1. { 2 } }).
	self
		assert: 'Expected #(#(#a #(2))) but was #(#(#a #(2))): in element 1, element 2 is #(2) (LiteralArray), not #(2) (Array)'
		equals: (textOf value: { { #a. { 2 } } } value: { { #a. #(2) } }).
	self assert: 'Expected #(1 2) but was #(1 3)' equals: (textOf value: #(1 2) value: { 1. 3 })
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
	self assert: #('testLeavesAScriptWhenArmed' 'testParksWhenArmed' 'testParksWithAScriptWhenArmed' 'testPasses' 'testReplacesTheJournalWhenArmed' 'testRunsASchedule' 'testUninstallsTheJournalWhenArmed' 'testWaitsForAScriptWhenArmed') asArray equals: (cases collect: [ :each | each selector asString ]) asArray.
	self assert: 'Kernel-Tests.TestRunnerLimitFixture>>testPasses' equals: (cases at: 4) qualifiedName.
	one := TestRunner casesOf: (Array with: TestRunnerLimitFixture with: TestRunnerFixture) selector: 'testPasses'.
	self assert: 1 equals: one size.
	self assert: #testPasses equals: one first selector
]

{ #category : #'tests - tools' }
TestRunnerTest >> testASuiteRunsItsTestsInTheOrderOfTheirSelectors [
	"A person reads the suite's report: its order is the selectors' own, not the order of the Set
	they are gathered in (slice WS-K100)."
	| selectors |
	selectors := HashedWalkTest testSelectors.
	self assert: selectors size > 10.
	self assert: selectors equals: selectors sorted.
	self assert: (HashedWalkTest buildSuite collect: [ :each | each selector ]) asArray equals: selectors
]

{ #category : #'tests - tools' }
TestRunnerTest >> testALimitEndsAParkedTestAndTheRunGoesOn [
	"The limit (ADR-035 E.3): a test parked far past 500 ms is cancelled by the watchdog and recorded as an error naming the limit; its process is gone and the next test runs and passes, and no watchdog outlives the run — the one that fired and the one the passing test's end cancelled. The limit leaves room for a debug build's slower steps, since under the parallel executor it is real time."
	| runner result |
	TestRunnerLimitFixture arm.
	runner := TestRunner isolated limitMillis: 500 clock: SystemClock; graceMillis: self longGrace; yourself.
	result := runner runCases: (Array with: (TestRunnerLimitFixture selector: #testParksWhenArmed) with: (TestRunnerLimitFixture selector: #testPasses)).
	self assert: 1 equals: result errorCount.
	self assert: 1 equals: result passedCount.
	self assert: #testParksWhenArmed equals: result errors first key selector.
	self assert: (result errors first value includesSubstring: 'limit of 500 milliseconds').
	self deny: TestRunnerLimitFixture isParked.
	self deny: (RuntimeDiagnostics processes anySatisfy: [ :row | (row at: 2) = runner watchdogName ])
]

{ #category : #private }
TestRunnerTest >> regionFixtureOutcomes [
	"Selector, outcome and message of each test of TestRunnerRegionFixture when it is armed."
	^ {
		{ #testAssertsInASealedRegionWhenArmed. #failed. 'the assertion''s text' }.
		{ #testComparesInARegionHandedOverWhenArmed. #failed. 'Expected 3 but was 4' }.
		{ #testComparesInASealedRegionWhenArmed. #failed. 'Expected 3 but was 4' }.
		{ #testErrsInARegionHandedOverWhenArmed. #error. 'subscript out of bounds: 7' }.
		{ #testErrsInASealedRegionWhenArmed. #error. 'subscript out of bounds: 7' }.
		{ #testExpectsInASealedRegionWhenArmed. #failed. 'Expected ZeroDivide to be signalled' }.
		{ #testSignalsTheErrorItWasGiven. #passed. nil }.
		{ #testSkipsInASealedRegionWhenArmed. #skipped. 'the skip''s text' } }
]

{ #category : #private }
TestRunnerTest >> tearDownFixtureOutcomes [
	"Selector, outcome and message of each test of TestRunnerTearDownFixture when it is armed."
	^ {
		{ #testAHandledErrorThenASkip. #skipped. 'the tearDown' }.
		{ #testAnAssertionInAScopeThenASkip. #failed. 'failed assertion: the test; in tearDown: skipped: the tearDown' }.
		{ #testAnAssertionThenAnAssertion. #failed. 'the tearDown' }.
		{ #testAnAssertionThenAnError. #error. 'the tearDown' }.
		{ #testAnErrorThenASkip. #error. 'Error: the test; in tearDown: skipped: the tearDown' }.
		{ #testAnErrorThenAnAssertion. #error. 'Error: the test; in tearDown: failed assertion: the tearDown' }.
		{ #testNothingThenAnAssertion. #failed. 'the tearDown' } }
]

{ #category : #tests }
TestRunnerTest >> testTearDownHidesNoErrorAndATestCountsOnce [
	"What fails in tearDown, or is skipped there, does not turn an error of the test into a failure, nor either into a skip,
	and a test whose body and tearDown both fail is one test: in the calling process, in the isolated runner, and
	in the isolated runner that records a failure in its handler, as one with a limit or hooks does."
	| runners |
	TestRunnerFixture arm.
	runners := {
		TestRunner new.
		TestRunner isolated.
		TestRunner isolated limitMillis: 60000 clock: SystemClock; yourself }.
	runners doWithIndex: [ :runner :index | | result recorded |
		result := runner runCases: (TestRunner casesOf: (Array with: TestRunnerTearDownFixture) selector: nil).
		recorded := OrderedCollection new.
		result failures do: [ :each | recorded add: { each key selector. #failed. each value } ].
		result errors do: [ :each | recorded add: { each key selector. #error. each value } ].
		result skipped do: [ :each | recorded add: { each key selector. #skipped. each value } ].
		result passed do: [ :each | recorded add: { each selector. #passed. nil } ].
		self
			assert: { index. self tearDownFixtureOutcomes }
			equals: { index. (recorded sorted: [ :a :b | (a at: 1) <= (b at: 1) ]) asArray }.
		self assert: 7 equals: result runCount ]
]

{ #category : #tests }
TestRunnerTest >> testAnOutcomeInsideARefusingRegionIsRecorded [
	"§4.12.2: a test that ends inside allocateDuring: with a region it sealed or handed over is
	recorded as it ended, with its message, though the handler that records it runs under that
	selection; the runner goes on with the next test, and the caller's own selection is untouched."
	| result expected recorded |
	TestRunnerFixture arm.
	result := TestResult new.
	expected := self regionFixtureOutcomes.
	expected do: [ :each | result runCase: (TestRunnerRegionFixture selector: (each at: 1)) ].
	recorded := OrderedCollection new.
	result failures do: [ :each | recorded add: { each key selector. #failed. each value } ].
	result errors do: [ :each | recorded add: { each key selector. #error. each value } ].
	result skipped do: [ :each | recorded add: { each key selector. #skipped. each value } ].
	result passed do: [ :each | recorded add: { each selector. #passed. nil } ].
	self assert: expected equals: (recorded sorted: [ :a :b | (a at: 1) <= (b at: 1) ]) asArray.
	self assert: AllocationDomain current isNil
]

{ #category : #tests }
TestRunnerTest >> testAPassIsRecordedUnderARefusingSelectionOfTheRunner [
	"The runner itself may run inside allocateDuring: with a sealed region: what it records is made
	in the default domain."
	| region result |
	result := TestResult new.
	region := OwnedRegion create.
	region allocateDuring: [ | case |
		case := TestRunnerFixture selector: #testAlwaysPasses.
		TransferUnit define: region.
		10 timesRepeat: [ result runCase: case ] ].
	self assert: 10 equals: result passedCount.
	self assert: 10 equals: result runCount
]

{ #category : #'tests - tools' }
TestRunnerTest >> testTheHooksKeepAnOutcomeInsideARefusingRegion [
	"The same through the isolated runner with its hooks, which record a failing test's stack and
	description in the handler: the messages are the tests' own — the safe description of an error
	of the kernel's carries no text of its own, so its tag stands for it, as outside a region — and
	each stack names the test method."
	| ended runner expected |
	expected := self regionFixtureOutcomes collect: [ :each |
		(each at: 2) = #error
			ifTrue: [ { each at: 1. #error. '#SubscriptOutOfBounds' } ]
			ifFalse: [ each ] ].
	ended := OrderedCollection new.
	TestRunnerFixture arm.
	runner := TestRunner isolated clock: SystemClock.
	runner whenEnded: [ :case :outcome :message :stack :millis |
		ended add: { case selector. outcome. message. stack } ].
	runner runCases: (TestRunner casesOf: (Array with: TestRunnerRegionFixture) selector: nil).
	self
		assert: expected
		equals: (ended collect: [ :each | each copyFrom: 1 to: 3 ]) asArray.
	ended do: [ :each |
		(#(#skipped #passed) includes: (each at: 2)) ifFalse: [
			self assert: ((each at: 4) anySatisfy: [ :line |
				line includesSubstring: 'TestRunnerRegionFixture >> ' , (each at: 1) ]) ] ]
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
	self assert: #(1 2 3) asArray equals: (started collect: [ :each | each at: 2 ]) asArray.
	self assert: (started allSatisfy: [ :each | (each at: 3) = 3 ]).
	self assert: #(#testAlwaysPasses #testErrsWhenArmed #testFailsWhenArmed) asArray equals: (ended collect: [ :each | each at: 1 ]) asArray.
	self assert: #(#passed #error #failed) asArray equals: (ended collect: [ :each | each at: 2 ]) asArray.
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
	found isNil ifFalse: [ ^ self skip: 'a schedule script is installed: this test installs its own' ].
	TestRunnerLimitFixture arm.
	TestRunner isolated beHygienic runCases: (Array with: (TestRunnerLimitFixture selector: #testLeavesAScriptWhenArmed)).
	self deny: ScheduleScript isInstalled.
	earlier := (ScheduleScript named: #testRunnerHygieneEarlier) checkpoint: #testRunnerHygieneEarlierPoint; install; yourself.
	[ TestRunner isolated beHygienic runCases: (Array with: (TestRunnerLimitFixture selector: #testPasses)).
	  self assert: ScheduleScript isInstalled ]
		ensure: [ earlier uninstall ].
	self assert: found equals: ScheduleScript installedSerial
]

{ #category : #'tests - tools' }
TestRunnerTest >> testACancelledRunLeavesNoProcessBehind [
	"A run cancelled while its test parks (ADR-035 E.3, E.4): the runner's cleanup cancels the test and the watchdog and awaits them, so the parked process is gone once the run's task has ended, and its hygiene has uninstalled the script the test installed."
	| task var tries var parked outcome |
	found isNil ifFalse: [ ^ self skip: 'a schedule script is installed: this test installs its own' ].
	TestRunnerLimitFixture arm.
	task := Task execute: [
		(TestRunner isolated beHygienic limitMillis: 600000 clock: SystemClock; graceMillis: 120000; yourself)
			runCases: (TestRunner casesOf: (Array with: TestRunnerLimitFixture) selector: #testParksWithAScriptWhenArmed).
		true ].
	tries := 0.
	[ (parked := TestRunnerLimitFixture isParked) or: [ tries > 10000 ] ] whileFalse: [
		tries := tries + 1.
		SystemClock sleepMillis: 1 ].
	self assert: parked.
	self assert: ScheduleScript isInstalled.
	task cancel.
	outcome := task awaitOutcome.
	self assert: outcome isCancelled.
	self deny: TestRunnerLimitFixture isParked.
	self deny: ScheduleScript isInstalled
]

{ #category : #'support - cleanups' }
TestRunnerTest >> longGrace [
	"A grace no cancelled test passes that can end, however busy the machine is (slice WS-LIM)."
	^ 120000
]

{ #category : #'support - cleanups' }
TestRunnerTest >> cleanupRunner: aGrace [
	"A hygienic runner over LastingCleanupFixture's clock, whose limit passes when the held test is where it is to find it, with aGrace milliseconds of grace."
	^ TestRunner isolated beHygienic
		limitMillis: LastingCleanupFixture parkMillis clock: LastingCleanupFixture;
		graceMillis: aGrace;
		yourself
]

{ #category : #'support - cleanups' }
TestRunnerTest >> awaitNoLastingCleanup [
	"Every process of a released cleanup ends."
	[ LastingCleanupFixture isRunning ] whileTrue: [ SystemClock sleepMillis: 1 ]
]

{ #category : #'tests - tools' }
TestRunnerTest >> testATestWhoseCleanupNeverEndsIsLeftAndTheRunGoesOn [
	"Slice WS-LIM (ADR-035 E.3; section 8.3): a test cancelled at its limit whose cleanup never ends, waiting and computing alike. After the grace the runner leaves it: an error naming the limit and the process that still runs — with the failure the test had before, when it had one —, listed in stillRunning by the test's name, the pid and the process's name; the tests after it run and pass; the process is still among the diagnostics', cut off by nothing, and ends once the cleanup does; nothing of the runner's own is left."
	LastingCleanupFixture kinds do: [ :kind |
		self checkATestLeft: #testParksAndCleansUpWhenHeld kind: kind.
		self assert: ((self checkATestLeft: #testFailsAndCleansUpWhenHeld kind: kind) includesSubstring: 'had failed before: the fixture fails on purpose') ]
]

{ #category : #'support - cleanups' }
TestRunnerTest >> checkATestLeft: aSelector kind: aKind [
	"Run the fixture's test aSelector, held in a cleanup of aKind, between its two passing ones, and check what the runner says and leaves; the message it recorded."
	| runner var result var lives item message |
	runner := self cleanupRunner: 20.
	LastingCleanupFixture hold: aKind.
	[ result := runner runCases: (#(#testAPassesBefore) , { aSelector } , #(#testZPassesAfterwards) collect: [ :each | LastingCleanupFixture selector: each ]) asArray.
	lives := RuntimeDiagnostics processes anySatisfy: [ :row | (row at: 1) = (runner stillRunning first at: 2) ] ]
		ensure: [ LastingCleanupFixture release ].
	self assert: 2 equals: result passedCount.
	self assert: 1 equals: result errorCount.
	self assert: 0 equals: result failureCount.
	message := result errors first value.
	self assert: 1 equals: runner stillRunning size.
	item := runner stillRunning first.
	self assert: 'Web-Tools.LastingCleanupFixture>>', aSelector asString equals: (item at: 1).
	self assert: lives.
	self assert: LastingCleanupFixture processName equals: (item at: 3).
	self assert: (message includesSubstring: 'limit of ', LastingCleanupFixture parkMillis printString, ' milliseconds').
	self assert: (message includesSubstring: 'still running 20 milliseconds later as process ', (item at: 2) printString, ' (', (item at: 3), ')').
	self awaitNoLastingCleanup.
	self deny: (RuntimeDiagnostics processes anySatisfy: [ :row | (row at: 2) = runner watchdogName ]).
	^ message
]

{ #category : #'tests - tools' }
TestRunnerTest >> testATestWhoseCleanupEndsWithinTheGraceIsNotLeft [
	"Slice WS-LIM: a test cancelled at its limit whose cleanup takes a while and ends within the grace is recorded as before, an error naming the limit; nothing still runs."
	| runner var releaser var result |
	runner := self cleanupRunner: self longGrace.
	LastingCleanupFixture hold: #waiting.
	[ releaser := Task execute: [
		[ LastingCleanupFixture hasBegun ] whileFalse: [ Processor yield ].
		LastingCleanupFixture release.
		true ].
	result := runner runCases: { LastingCleanupFixture selector: #testParksAndCleansUpWhenHeld } ]
		ensure: [ LastingCleanupFixture release ].
	releaser awaitOutcome.
	self assert: 1 equals: result errorCount.
	self assert: 'the test passed its limit of ', LastingCleanupFixture parkMillis printString, ' milliseconds and was cancelled' equals: result errors first value.
	self assert: runner stillRunning isEmpty.
	self deny: LastingCleanupFixture isRunning
]

{ #category : #'tests - tools' }
TestRunnerTest >> testACancelledRunLeavesATestWhoseCleanupNeverEnds [
	"Slice WS-LIM: a run cancelled while its test parks, whose cleanup then never ends, ends after the grace — cancelled, with the test in stillRunning —, where it waited for the test for ever."
	LastingCleanupFixture kinds do: [ :kind | | ended var task var outcome |
		outcome := nil.
		ended := SharedStorage size: 1 initial: nil.
		LastingCleanupFixture hold: kind.
		[ task := Task execute: [ | runner |
			runner := TestRunner isolated beHygienic limitMillis: LastingCleanupFixture parkMillis * 2 clock: SystemClock; graceMillis: 0; yourself.
			[ runner runCases: { LastingCleanupFixture selector: #testParksAndCleansUpWhenHeld } ]
				ensure: [ ended at: 1 put: runner stillRunning size ].
			true ].
		[ LastingCleanupFixture bodyRuns ] whileFalse: [ Processor yield ].
		task cancel.
		outcome := task awaitOutcome.
		self assert: LastingCleanupFixture isRunning ]
			ensure: [ LastingCleanupFixture release ].
		self assert: outcome isCancelled.
		self assert: 1 equals: (ended at: 1).
		self awaitNoLastingCleanup ]
]

{ #category : #'tests - tools' }
TestRunnerTest >> testACancelBetweenTheSpawnAndItsAnswerLosesNoTest [
	"A run cancelled when its test runs already and the runner does not hold the test's task yet (a scheduling safe point, §8.2): the cancel waits until it does, so the run ends with the test cancelled and, its cleanup held, in stillRunning, where the test went on unknown to the run."
	| gate ended var task var outcome |
	gate := SharedStorage size: 2 initial: nil.
	ended := SharedStorage size: 1 initial: nil.
	outcome := nil.
	LastingCleanupFixture hold: #waiting.
	[ task := Task execute: [ | runner |
		runner := TestRunnerSpawnProbe isolated beHygienic limitMillis: LastingCleanupFixture parkMillis * 2 clock: SystemClock; graceMillis: 0; gate: gate; yourself.
		[ runner runCases: { LastingCleanupFixture selector: #testParksAndCleansUpWhenHeld } ]
			ensure: [ ended at: 1 put: runner stillRunning size ].
		true ].
	[ (gate at: 1) notNil and: [ LastingCleanupFixture bodyRuns ] ] whileFalse: [ Processor yield ].
	task cancel.
	gate at: 2 put: true.
	outcome := task awaitOutcome ]
		ensure: [
			"The runner looks for it in a cleanup, which nothing else ends."
			gate at: 2 put: true.
			LastingCleanupFixture release ].
	self assert: outcome isCancelled.
	self assert: 1 equals: (ended at: 1).
	self awaitNoLastingCleanup
]

{ #category : #'tests - tools' }
TestRunnerTest >> testATestWithoutANameIsLeftOnceItsProcessIsShown [
	"Slice WS-LIM: a test the runner leaves whose process has no name, as most have none, waiting and computing alike: the first look that shows the process ends the looks — a missing name used to read as a process not shown, for all thousand of them —, and stillRunning lists its pid under its owner's name."
	LastingCleanupFixture kinds do: [ :kind | | runner var result item |
		runner := TestRunnerLooksProbe isolated beHygienic
			limitMillis: LastingCleanupFixture parkMillis clock: LastingCleanupFixture;
			graceMillis: 20;
			yourself.
		LastingCleanupFixture hold: kind; holdUnnamed.
		[ result := runner runCases: { LastingCleanupFixture selector: #testParksAndCleansUpWhenHeld } ]
			ensure: [ LastingCleanupFixture release ].
		self assert: 1 equals: result errorCount.
		self assert: 1 equals: runner stillRunning size.
		item := runner stillRunning first.
		self assert: (item at: 2) isInteger.
		self assert: (runner processNameFor: 'Web-Tools.LastingCleanupFixture>>testParksAndCleansUpWhenHeld') equals: (item at: 3).
		self assert: runner looks < 100.
		[ RuntimeDiagnostics processes anySatisfy: [ :row | (row at: 1) = (item at: 2) ] ] whileTrue: [ SystemClock sleepMillis: 1 ] ]
]

{ #category : #'tests - tools' }
TestRunnerTest >> testTheLooksForATestLeftEndWithTheTime [
	"Slice WS-LIM: looks that show nothing — no process owns such a test — end after lookMillis on the runner's clock, however few they were: beside many computing processes each takes long, and a cancelled run must answer within its session's grace. The test is listed without a pid."
	| runner var task var item |
	runner := TestRunnerLooksProbe isolated.
	runner limitMillis: 1 clock: runner.
	LastingCleanupFixture hold: #waiting.
	[ task := Task execute: [ LastingCleanupFixture cleanUpAfter42 ].
	item := runner noteStillRunning: 'No.Such>>test' of: task observation ]
		ensure: [ LastingCleanupFixture release ].
	self assert: { 'No.Such>>test'. nil. runner processNameFor: 'No.Such>>test' } equals: item.
	self assert: (runner looks between: 1 and: TestRunner lookMillis // 100).
	self assert: 42 equals: task observation awaitOutcome result
]

{ #category : #'tests - tools' }
TestRunnerTest >> testAServedImageSkipsScheduleScripts [
	"In an image served by manytalk serve or manytalk mcp (TestCase class >> beServed) runSchedule:during: skips with its reason and installs nothing (ADR-035 E.3); unserved, the same test passes — checked only where the image is not served and no script is installed: the test never clears the flag, which in a served image would let a schedule script steer it meanwhile, so that it passes in a served image too (run_tests with kernel true)."
	| var served var unserved previous |
	unserved := nil.
	previous := TestCase served: true.
	[ served := TestRunner isolated runCases: (Array with: (TestRunnerLimitFixture selector: #testRunsASchedule)) ]
		ensure: [ TestCase served: previous ].
	(previous or: [ found notNil ]) ifFalse: [
		unserved := TestRunner isolated runCases: (Array with: (TestRunnerLimitFixture selector: #testRunsASchedule)) ].
	self assert: 1 equals: served skippedCount.
	self assert: TestCase servedScheduleReason equals: served skipped first value.
	self assert: found equals: ScheduleScript installedSerial.
	unserved isNil ifFalse: [ self assert: 1 equals: unserved passedCount ]
]

{ #category : #'tests - tools' }
TestRunnerTest >> testTheHygieneRestoresTheJournalsRecorder [
	"M1 of the review (ADR-035 E.3, J.9): a test that uninstalls the change journal's recorder, and one that installs its own, leave the recorder the run found in place."
	| journal previous |
	journal := SharedQueue new: 16 producers: #many consumers: #one.
	previous := ChangeJournal install: journal reference.
	[ TestRunnerLimitFixture arm.
	  TestRunner isolated beHygienic runCases: (Array
		with: (TestRunnerLimitFixture selector: #testUninstallsTheJournalWhenArmed)
		with: (TestRunnerLimitFixture selector: #testReplacesTheJournalWhenArmed)).
	  self assert: ChangeJournal recorder == journal reference ]
		ensure: [ ChangeJournal install: previous ]
]

{ #category : #'tests - tools' }
TestRunnerTest >> testTheHygieneKeepsAScriptAnotherProcessInstalledMeanwhile [
	"m1 of the review: a script installed while a test runs, by a process the test did not create, is not the test's — the hygiene knows the test's by the token its install ran under — and stays."
	| task var tries var parked var outcome script |
	found isNil ifFalse: [ ^ self skip: 'a schedule script is installed: this test installs its own' ].
	TestRunnerLimitFixture arm.
	task := Task execute: [
		(TestRunner isolated beHygienic limitMillis: 600000 clock: SystemClock; graceMillis: 120000; yourself)
			runCases: (TestRunner casesOf: (Array with: TestRunnerLimitFixture) selector: #testWaitsForAScriptWhenArmed).
		true ].
	tries := 0.
	[ (parked := TestRunnerLimitFixture isParked) or: [ tries > 10000 ] ] whileFalse: [
		tries := tries + 1.
		SystemClock sleepMillis: 1 ].
	self assert: parked.
	script := (ScheduleScript named: #testRunnerAnotherProcess) checkpoint: #testRunnerAnotherProcessPoint; install; yourself.
	[ outcome := task awaitOutcome.
	  self assert: outcome isSucceeded.
	  self assert: ScheduleScript isInstalled ]
		ensure: [ script uninstall ]
]

{ #category : #'tests - tools' }
TestRunnerTest >> testTheHygieneResetsLevelZeroAndClearsTheFaultScopeForEachTest [
	"m5 of the review: a hygienic runner resets Level 0's predictor before each test and clears the fault-injection scope after it (TestRunnerHygieneProbe counts both); one that is not hygienic does neither."
	| probe plain cases |
	cases := TestRunner casesOf: (Array with: TestRunnerLimitFixture) selector: #testPasses.
	probe := TestRunnerHygieneProbe isolated beHygienic; yourself.
	probe runCases: cases.
	probe runCases: cases.
	plain := TestRunnerHygieneProbe isolated.
	plain runCases: cases.
	self assert: #(2 2) asArray equals: { probe resets. probe clears }.
	self assert: #(0 0) asArray equals: { plain resets. plain clears }
]
