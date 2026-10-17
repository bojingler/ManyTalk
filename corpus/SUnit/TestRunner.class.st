"I run test classes and report on the Transcript: TestRunner runAll runs every concrete TestCase
subclass in the image, TestRunner runClass: aClass one class, and runClasses: a collection of
them. The result is a TestResult; every failure, error and skip (TestCase >> skip:) is listed
with its message, followed by the summary line.

Two modes. In the default mode each case runs in the calling process (TestResult >> runCase:,
which handles TestFailure and Error). TestRunner isolated answers a runner that runs each test
in its own Task (ADR-011 H.4; ADR-009 P4, P6): Task execute: [ (testClass selector: selector)
runCase ] with the test class — a shared object — and the selector — a value — as the block's only
imports, so the task constructs the case itself (a TestCase instance would be process-owned and
rejected at the boundary); the result is recorded from the task's Outcome through awaitOutcome
(TestResult >> recordOutcome:for:), a safe description and never the exception, so a failing test
leaves no handler frame in the runner and cannot leave the runner's process with its state; a
skipped test is read from its description's tag #TestSkipped the same way. A test that parks
forever would park the runner at its awaitOutcome (the reference executor reports the deadlock);
the independent tasks of M2 become a TaskScope in M4.

manytalk test keeps its host-side driver — one process per test under the reference or the
parallel executor, crates/manytalk/src/test.rs — which already isolates tests this way and writes the results schema
of docs/conformance.md; the isolated in-image runner is the corpus-side API with the same
isolation, for a workspace or a tool (TestRunner isolated runAll). Future >> awaitOutcome lands
with WS-F2; until then the isolated mode fails with MessageNotUnderstood at the first case."
Class {
	#name : #TestRunner,
	#superclass : #IdentityObject,
	#instVars : [ 'result', 'isolated' ],
	#category : 'SUnit'
}

{ #category : #running }
TestRunner class >> runAll [
	"Run every concrete TestCase subclass in the calling process; answer the TestResult."
	^ self new runAll
]

{ #category : #running }
TestRunner class >> runClass: aTestCaseClass [
	^ self new runClass: aTestCaseClass
]

{ #category : #'instance creation' }
TestRunner class >> isolated [
	"A runner that runs each test in its own Task and records outcomes as data (ADR-011 H.4)."
	^ self new beIsolated
]

{ #category : #initialization }
TestRunner >> initialize [
	result := TestResult new.
	isolated := false
]

{ #category : #accessing }
TestRunner >> result [
	^ result
]

{ #category : #accessing }
TestRunner >> beIsolated [
	"From now on each case runs in its own Task."
	isolated := true
]

{ #category : #testing }
TestRunner >> isIsolated [
	^ isolated
]

{ #category : #running }
TestRunner >> runAll [
	^ self runClasses: (TestCase allSubclasses reject: [ :each | each isAbstract ])
]

{ #category : #running }
TestRunner >> runClass: aTestCaseClass [
	^ self runClasses: (Array with: aTestCaseClass)
]

{ #category : #running }
TestRunner >> runClasses: testCaseClasses [
	"Run every test of the classes, report on the Transcript and answer the result."
	self runSuiteOf: testCaseClasses.
	self report.
	^ result
]

{ #category : #running }
TestRunner >> runSuiteOf: testCaseClasses [
	"Run every test of the classes in the mode of the receiver without reporting; answer the
	result."
	testCaseClasses do: [ :each | each buildSuite do: [ :testCase | self runCase: testCase ] ].
	^ result
]

{ #category : #running }
TestRunner >> runCase: aTestCase [
	"Run one case in the mode of the receiver and record it in the result."
	isolated
		ifTrue: [ self runCaseInTask: aTestCase ]
		ifFalse: [ result runCase: aTestCase ]
]

{ #category : #running }
TestRunner >> runCaseInTask: aTestCase [
	"Run a fresh case of aTestCase's class and selector in its own Task and record its Outcome
	(§9.8): the case never crosses, the task builds it; the outcome is data (ADR-011 H.4).
	Future >> awaitOutcome lands with WS-F2."
	result
		recordOutcome: (self spawnCase: aTestCase class selector: aTestCase selector) observation awaitOutcome
		for: aTestCase
]

{ #category : #running }
TestRunner >> spawnCase: testClass selector: aSymbol [
	"The Task running (testClass selector: aSymbol) runCase. The block imports testClass (a
	class, a shared object) and aSymbol (a value) — the method's arguments, immutable bindings
	copied after validation — and references neither self nor any owned object. It answers true,
	not the case: the case is process-owned and may not cross back as the result (§9.4), and a
	passed test has nothing to publish but its success."
	^ Task execute: [ (testClass selector: aSymbol) runCase. true ]
]

{ #category : #reporting }
TestRunner >> report [
	result failures do: [ :each | Transcript show: 'FAILURE '; print: each key; show: ': '; show: each value; cr ].
	result errors do: [ :each | Transcript show: 'ERROR '; print: each key; show: ': '; show: each value; cr ].
	result skipped do: [ :each | Transcript show: 'SKIPPED '; print: each key; show: ': '; show: each value; cr ].
	Transcript print: result; cr; flush
]
