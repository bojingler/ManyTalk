"I run test classes and report on the Transcript: TestRunner runAll runs every concrete TestCase
subclass in the image, TestRunner runClass: aClass one class, and runClasses: a collection of
them. The result is a TestResult; every failure, error and skip (TestCase >> skip:) is listed
with its message, followed by the summary line.

Two modes. In the default mode each case runs in the calling process (TestResult >> runCase:,
which handles TestFailure and Error). TestRunner isolated answers a runner that runs each test as
the single fork of a TaskScope of its own (ADR-018 F.7, spec §10; ADR-011 H.4; ADR-009 P4, P6):
the fork's block constructs the case itself from the test class — a shared object — and the
selector — a value —, its only imports (a TestCase instance would be process-owned and rejected
at the boundary), and the scope settles the test's structured descendants — every scope,
collection and lease the test leaves behind — before its outcome is recorded (§10.5, §10.8). One
scope per test, not one per run: a scope cancels its unfinished children when one fails. The
outcome is the fork's Outcome (ScopedResult >> outcome), recorded through TestResult >>
recordOutcome:for: as data — a safe FailureDescription tagged #TestFailure, #TestSkipped or with
the error's own tag, never the exception —, so a failing test leaves no handler frame in the
runner and cannot leave it with its state.

A Task owns each test's scope (TestRunner class >> outcomeOfCase:selector:) and the runner awaits
the task's outcome as data (§9.8): a scope delivers its child's cancellation to its owner as
outcome-mediated cancellation (§10.7, §8.8), so a test whose fork ends cancelled cancels that
task and is recorded as an error, while the run goes on; a test that observes a cancelled future
with value fails with ProducerCancelled instead (§9.3), an error too. A test that parks forever parks the runner at its awaitOutcome (the reference executor
reports the deadlock).

manytalk test keeps its host-side driver — one process per test under the reference or the
parallel executor, crates/manytalk/src/test.rs — which isolates tests the same way and writes the
results schema of docs/conformance.md; the isolated in-image runner is the corpus-side API with
the same isolation, for a workspace or a tool (TestRunner isolated runAll)."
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
	"A runner that runs each test as the single fork of a TaskScope of its own and records the
	fork's Outcome as data (ADR-018 F.7)."
	^ self new beIsolated
]

{ #category : #running }
TestRunner class >> outcomeOfCase: testClass selector: aSymbol [
	"Run (testClass selector: aSymbol) runCase as the single fork of a TaskScope the calling
	process owns and answer the fork's Outcome once the scope has settled (§10.3, §10.7). The
	fork's block imports testClass, a class (shared), and aSymbol, a value: immutable bindings
	copied after validation (ADR-012); it answers true, not the case, which is process-owned and
	may not cross back to the owner. A failed fork's ScopeFailure is caught at the join, which
	delivers it, so the scope's exit does not signal it again (§10.8); its Outcome carries the safe
	description. A cancelled fork's cancellation is delivered to the calling process."
	^ TaskScope run: [ :scope |
		| case |
		case := scope fork: [ (testClass selector: aSymbol) runCase. true ].
		[ scope join ] on: ScopeFailure do: [ :failure | failure return: scope ].
		case outcome ]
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
	"From now on each case runs as the fork of a TaskScope of its own."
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
		ifTrue: [ self runCaseIsolated: aTestCase ]
		ifFalse: [ result runCase: aTestCase ]
]

{ #category : #running }
TestRunner >> runCaseIsolated: aTestCase [
	"Run a fresh case of aTestCase's class and selector as the single fork of its own TaskScope
	and record the fork's Outcome (§9.8, §10.3; ADR-018 F.7). The task owning the scope answers
	that Outcome; a task that ended cancelled — the fork's cancellation delivered to it — is
	recorded from its own outcome, as an error."
	| outcome |
	outcome := (self spawnCase: aTestCase class selector: aTestCase selector) observation awaitOutcome.
	result
		recordOutcome: (outcome isSucceeded ifTrue: [ outcome result ] ifFalse: [ outcome ])
		for: aTestCase
]

{ #category : #running }
TestRunner >> spawnCase: testClass selector: aSymbol [
	"The Task whose process owns the test's TaskScope (TestRunner class >>
	outcomeOfCase:selector:) and answers the fork's Outcome. The block imports testClass and
	aSymbol, the method's arguments, and references neither self nor any owned object."
	^ Task execute: [ TestRunner outcomeOfCase: testClass selector: aSymbol ]
]

{ #category : #reporting }
TestRunner >> report [
	result failures do: [ :each | Transcript show: 'FAILURE '; print: each key; show: ': '; show: each value; cr ].
	result errors do: [ :each | Transcript show: 'ERROR '; print: each key; show: ': '; show: each value; cr ].
	result skipped do: [ :each | Transcript show: 'SKIPPED '; print: each key; show: ': '; show: each value; cr ].
	Transcript print: result; cr; flush
]
