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
runner and cannot leave it with its state. What the failures of a test's own children say of it has
been decided by then (TestCase >> runCase, CombinedFailureReader; D245).

A Task owns each test's scope (TestRunner class >> outcomeOfCase:selector:stackInto:) and the
runner awaits the task's outcome as data (§9.8): a scope delivers its child's cancellation to its
owner as outcome-mediated cancellation (§10.7, §8.8), so a test whose fork ends cancelled cancels
that task and is recorded as an error, while the run goes on; a test that observes a cancelled
future with value fails with ProducerCancelled instead (§9.3), an error too. Since slice WS-MC2
the fork's handler records a skip, a failure or an error as data in a shared cell the runner made
— its safe FailureDescription, which the trusted encoder makes as a settlement would
(FailureDescription of:), and for a failure or an error the logical stack it was signalled from,
as text: the frames from the signal outward to the test's performTest, the signal's and the
assertion machinery's leading frames left out, at most stackLimit — and the case returns, its
tearDown run on the way, so that the outcome is recorded as before (TestResult >>
recordDescription:for:, as recordOutcome:for: records a failed outcome) without the report of an
unhandled exception (§8.3), which in a served image would reach the Transcript of every session
for every failing or skipped test.

What a tool needs (ADR-035 E.3; slice WS-MC2, for ToolSession's test.run):
- The selection: TestRunner class >> testClassesIn: the concrete test classes of the packages
  named (every package for nil), each bound to its name, and casesOf:selector: their tests,
  narrowed to one selector, sorted by TestCase >> qualifiedName, Package.Class>>selector, as
  manytalk test sorts them; runCases: runs such a list. Since slice WS-K64 manytalk test selects
  alike: it sends isAbstract and testSelectors to each class whose class side overrides them,
  selectors or withAllSuperclasses, and reads the defaults' answers for the others, so that both
  runners honour an override; each runs a selector testSelectors answers twice once.
- The limit (limitMillis:clock:): the runner waits for each isolated test at most limitMillis on
  aClock's sleepMillis: — SystemClock, which SUnit cannot name (Web-Server requires SUnit), so the
  caller hands it in —, then cancels it, and the test is recorded as an error naming the limit
  while the run goes on (hasSettled:within:: one Task waits for the test, a second, the watchdog,
  sleeps and cancels the first, holding only its CancellationCapability). Without a limit a test
  that parks forever parks the runner at its awaitOutcome (the reference executor reports the
  deadlock). The limit is measured on the scheduler's clock, real time in a served image, virtual
  under manytalk test's reference executor; aClock's monotonicMillis also times each test.
- The grace (graceMillis:, 2 s by default; slice WS-LIM). A cleanup of ensure: that has begun is
  never cut off (§8.3; ADR-003's amendment of slice WS-EN), so a cancelled test whose cleanup never
  ends never ends either. Once the
  runner cancelled a test — past its limit, or because the run itself is cancelled — it waits
  graceMillis for it, then leaves it: the test is recorded as an error naming the process that
  still runs, stillRunning lists it, and the run goes on beside it.
  Nothing is ended inside a cleanup. A later test of the run may fail because of what a left one
  still does; stillRunning names the test and the process, so that such a failure can be told.
- The hygiene (beHygienic), manytalk test's between tests (crates/manytalk/src/test.rs) in the
  image: before each test Level 0's predictor starts afresh (RuntimeDiagnostics
  resetLevelZeroPredictor, for every worker: every workspace's predictor); after each, a
  schedule script the test installed is uninstalled — known by identity, its install having run
  under a token of the test's (ScheduleScript class >> installer:during:, isInstalledBy:), so
  that a script installed before the test or by another process meanwhile stays —, the
  fault-injection scope cleared (RuntimeFaultInjection class >> clearScope, whoever installed it),
  the change journal's recorder the test found put back if the test replaced or removed it, and
  the Transcript service drained (Transcript flush). Both run on every exit, so a run cancelled while a test runs
  restores the same: the test's task and the watchdog are cancelled and awaited first — no
  process of the run is left behind but one still running after the grace, above — and then the
  hygiene runs, all before the runner's own process ends.
- The hooks: whenStarting: aBlock is valued with the case, its index and the number of cases
  before each test, whenEnded: aBlock with the case, its outcome (#passed, #failed, #error,
  #skipped), its message, its stack (an Array of Strings, or nil) and its milliseconds (nil
  without a clock) after each — how a tool reports progress and lists each test's outcome.

manytalk test keeps its host-side driver — one process per test under the reference or the
parallel executor, crates/manytalk/src/test.rs — which isolates tests the same way and writes the
results schema of docs/maintain/conformance.md; the isolated in-image runner is the corpus-side API with
the same isolation, for a workspace or a tool (TestRunner isolated runAll)."
Class {
	#name : #TestRunner,
	#superclass : #IdentityObject,
	#instVars : [ 'result', 'isolated', 'limitMillis', 'clock', 'hygienic', 'starting', 'ended', 'graceMillis', 'stillRunning' ],
	#category : 'SUnit'
}

{ #category : #constants }
TestRunner class >> stackLimit [
	"The most frames a failure's stack lists."
	^ 20
]

{ #category : #constants }
TestRunner class >> graceMillis [
	"How long a cancelled test has to end before the runner leaves it (graceMillis:): below the grace a tool session gives a cancelled run (ToolSession class >> cancelGraceMillis), so that a cancelled run whose test does not end answers within it."
	^ 2000
]

{ #category : #constants }
TestRunner class >> lookMillis [
	"How long the runner looks at most for the process of a test it leaves (noteStillRunning:of:), on its clock: with the grace well below what a tool session gives a cancelled run (graceMillis)."
	^ 500
]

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

{ #category : #selecting }
TestRunner class >> testClassesIn: somePackageNamesOrNil [
	"The concrete TestCase subclasses of the packages somePackageNamesOrNil names — Symbols or
	Strings —, of every package for nil, sorted by name (ADR-035 E.3): each the class its name is
	bound to, so that a retired version is never run beside its successor."
	| names |
	names := somePackageNamesOrNil isNil
		ifTrue: [ nil ]
		ifFalse: [ (somePackageNamesOrNil collect: [ :each | each asSymbol ]) asArray ].
	^ ((TestCase allSubclasses select: [ :each |
		each isAbstract not
			and: [ (Smalltalk at: each name ifAbsent: [ nil ]) == each
			and: [ names isNil or: [ each package notNil and: [ names includes: each package asSymbol ] ] ] ] ])
		asArray) sorted: [ :a :b | a name asString <= b name asString ]
]

{ #category : #selecting }
TestRunner class >> casesOf: someTestClasses selector: aSelectorOrNil [
	"A fresh case of every test of someTestClasses — only those whose selector is aSelectorOrNil
	when one is given —, sorted by qualifiedName as manytalk test sorts them (ADR-035 E.3). A
	selector that a class's testSelectors answers twice is one case, as manytalk test runs it
	once (slice WS-K64)."
	| selector cases |
	selector := aSelectorOrNil isNil ifTrue: [ nil ] ifFalse: [ aSelectorOrNil asSymbol ].
	cases := OrderedCollection new.
	someTestClasses do: [ :class | | seen |
		seen := Set new.
		class testSelectors do: [ :each |
			((selector isNil or: [ each == selector ]) and: [ (seen includes: each) not ]) ifTrue: [
				seen add: each.
				cases add: (class selector: each) ] ] ].
	^ cases asArray sorted: [ :a :b | a qualifiedName <= b qualifiedName ]
]

{ #category : #running }
TestRunner class >> outcomeOfCase: testClass selector: aSymbol [
	"Run (testClass selector: aSymbol) runCase as the single fork of a TaskScope the calling
	process owns and answer the fork's Outcome once the scope has settled (§10.3, §10.7)."
	^ self outcomeOfCase: testClass selector: aSymbol stackInto: nil
]

{ #category : #running }
TestRunner class >> outcomeOfCase: testClass selector: aSymbol stackInto: aCellOrNil [
	"Run (testClass selector: aSymbol) runCase as the single fork of a TaskScope the calling
	process owns and answer the fork's Outcome once the scope has settled (§10.3, §10.7). The
	fork's block imports testClass, a class (shared), aSymbol, a value, and aCellOrNil, a shared
	storage into whose first cell the fork writes a failure's stack as text: immutable bindings
	copied after validation (ADR-012); it answers true, not the case, which is process-owned and
	may not cross back to the owner. A failed fork's ScopeFailure is caught at the join, which
	delivers it, so the scope's exit does not signal it again (§10.8); its Outcome carries the safe
	description. A cancelled fork's cancellation is delivered to the calling process."
	^ TaskScope run: [ :scope |
		| case |
		case := scope fork: [ TestRunner runCase: testClass selector: aSymbol stackInto: aCellOrNil. true ].
		[ scope join ] on: ScopeFailure do: [ :failure | failure return: scope ].
		case outcome ]
]

{ #category : #running }
TestRunner class >> runCase: testClass selector: aSymbol stackInto: aCellOrNil [
	"The fork's body: (testClass selector: aSymbol) runCase. With aCellOrNil a TestSkipped, a
	TestFailure or an Error that leaves it is recorded as data in the cell — its safe description
	in the third cell (FailureDescription of:, the encoder a settlement runs), a failure's or an
	error's logical stack in the first, as text — and the case returns, its tearDown run on the
	way: the fork ends as it would have, its failure recorded the same, without the report of an
	unhandled exception (§8.3), which a served image writes on the Transcript of every session. What fails
	while the stack unwinds, tearDown or a child of a scope that the failure leaves (TestEnding), replaces
	the record, but no assertion and no skip that of an error (TestResult >> record:of:in:since:).
	Without a cell the exception stays unhandled and the fork fails with it. The handler runs on
	the test's stack, under the region the test selected; where that refuses every allocation
	(§4.12.2), the record is made in the fork's default domain (AllocationDomain reporting:)."
	| case |
	case := testClass selector: aSymbol.
	aCellOrNil isNil ifTrue: [ ^ case runCase ].
	^ [ case runCase ]
		on: TestSkipped, TestFailure, Error
		do: [ :exception |
			AllocationDomain reporting: [ self record: exception of: case in: aCellOrNil ].
			exception return: nil ]
]

{ #category : #running }
TestRunner class >> record: anException of: aTestCase in: aCell [
	| earlier isError |
	earlier := aCell at: 3.
	isError := ((anException isKindOf: TestFailure) or: [ anException isKindOf: TestSkipped ]) not.
	(earlier isNil or: [ isError or: [ (TestResult outcomeOf: earlier) ~= #error ] ]) ifFalse: [ ^ self ].
	aCell at: 1 put: ((anException isKindOf: TestSkipped)
		ifTrue: [ nil ]
		ifFalse: [ (self isOfTearDown: anException after: earlier) ifTrue: [ aCell at: 1 ] ifFalse: [ self stackTextOf: anException in: aTestCase ] ]).
	aCell at: 3 put: (FailureDescription of: anException)
]

{ #category : #running }
TestRunner class >> isOfTearDown: anException after: earlierOrNil [
	"Whether anException names the error that has ended the test and what tearDown said then (TestEnding >>
	tellAfterAnError:): the stack is that of the error, which is recorded."
	^ earlierOrNil notNil and: [ anException class == Error and: [ anException cause notNil ] ]
]

{ #category : #stacks }
TestRunner class >> stackTextOf: anException in: aTestCase [
	"The logical stack anException was signalled from, one frame a line — 'Class >> selector', a
	block's '[] in Class >> selector' —, from the signal outward to aTestCase's performTest or
	runCase, the leading frames of the signal and of TestCase's assertion machinery left out, at most
	stackLimit: logical reflection of the test's own process (§28.1), no values. Of an assertion that failed in a
	child the test's process has the place where the scope's failure reached it, which is the cause of the one
	signalled here (TestEnding)."
	| signalled var context lines var leading |
	lines := OrderedCollection new.
	leading := true.
	signalled := ((anException isKindOf: TestFailure) and: [ CombinedFailureReader exceptions handles: anException cause ])
		ifTrue: [ anException cause ]
		ifFalse: [ anException ].
	"The cause of another exception has been handled, and its activation may have ended: then it has no stack to show (§28.1)."
	context := [ signalled signalerContext ifNotNil: [ :signaler | signaler isLive ifTrue: [ signaler ] ifFalse: [ nil ] ] ]
		on: Error
		do: [ :error | error return: nil ].
	[ context notNil and: [ lines size < self stackLimit and: [ (self isRunnerFrame: context of: aTestCase) not ] ] ] whileTrue: [
		(leading and: [ self isSignalFrame: context of: signalled ])
			ifFalse: [
				leading := false.
				lines add: (self lineOfFrame: context) ].
		context := context sender ].
	^ lines inject: '' into: [ :text :each | text isEmpty ifTrue: [ each ] ifFalse: [ text, '
', each ] ]
]

{ #category : #stacks }
TestRunner class >> isRunnerFrame: aContext of: aTestCase [
	"Whether aContext is the case's performTest or runCase, or the perform: performTest sends — the runner's frames, where a stack ends."
	| selector |
	aContext receiver == aTestCase ifFalse: [ ^ false ].
	selector := (self homeMethodOf: aContext) selector.
	(#(#performTest #runCase) includes: selector) ifTrue: [ ^ true ].
	^ selector == #perform: and: [ aContext sender notNil and: [ (self homeMethodOf: aContext sender) selector == #performTest ] ]
]

{ #category : #stacks }
TestRunner class >> isSignalFrame: aContext of: anException [
	"Whether aContext is one of the frames a stack leaves out at its top: the exception's own signalling (its signal:, its class's signal:) and TestCase's assertion machinery (assert:, deny:, signalFailure:, ...)."
	aContext receiver == anException ifTrue: [ ^ true ].
	aContext receiver == anException class ifTrue: [ ^ true ].
	^ (self homeMethodOf: aContext) methodClass == TestCase
]

{ #category : #stacks }
TestRunner class >> homeMethodOf: aContext [
	"The method an activation runs, its home method for a block."
	| code |
	code := aContext method.
	^ (code isKindOf: CompiledBlock) ifTrue: [ code method ] ifFalse: [ code ]
]

{ #category : #stacks }
TestRunner class >> lineOfFrame: aContext [
	"One frame as text: the class of its receiver and its method's selector."
	| text |
	text := aContext receiver class name asString, ' >> ', (self homeMethodOf: aContext) selector asString.
	^ (aContext method isKindOf: CompiledBlock) ifTrue: [ '[] in ', text ] ifFalse: [ text ]
]

{ #category : #stacks }
TestRunner class >> stackLinesOf: aTextOrNil [
	"The lines of a stack's text, an Array of Strings, or nil."
	aTextOrNil isNil ifTrue: [ ^ nil ].
	^ (aTextOrNil substrings: '
') asArray
]

{ #category : #limits }
TestRunner class >> awaitSettlementOf: aFuture [
	"A Task that ends once aFuture has settled, however it did (§9.8: the outcome is data); cancelled, it ends at once, and aFuture's producer goes on."
	^ Task execute: [
		aFuture awaitOutcome.
		true ]
]

{ #category : #limits }
TestRunner class >> cancel: aCancellationCapability after: milliseconds on: aClockOrNil named: aName [
	"The watchdog, a Task whose process is named aName: it sleeps milliseconds on aClockOrNil — on the scheduler's clock without one —, then cancels through aCancellationCapability (a bearer capability, which passes every boundary). The block imports the arguments alone."
	^ Task execute: [
		Processor activeProcess name: aName.
		aClockOrNil isNil
			ifTrue: [ [ Processor awaitEventAfter: Processor eventCount forMillis: milliseconds ] whileTrue ]
			ifFalse: [ aClockOrNil sleepMillis: milliseconds ].
		aCancellationCapability cancel.
		true ]
]

{ #category : #initialization }
TestRunner >> initialize [
	result := TestResult new.
	isolated := false.
	hygienic := false.
	graceMillis := self class graceMillis.
	stillRunning := OrderedCollection new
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

{ #category : #configuring }
TestRunner >> limitMillis: anInteger clock: aClock [
	"End each isolated test after anInteger milliseconds on aClock — an object answering
	sleepMillis: and monotonicMillis, SystemClock in the image — and record it as an error naming
	the limit (ADR-035 E.3); aClock also times each test."
	limitMillis := anInteger.
	clock := aClock
]

{ #category : #configuring }
TestRunner >> graceMillis: anInteger [
	"How long a test I cancelled has to end, on my clock, before I leave it still running (graceMillis by default); the tests set their own."
	graceMillis := anInteger
]

{ #category : #accessing }
TestRunner >> stillRunning [
	"The tests I cancelled that had not ended after graceMillis, in the order I left them, each { the test's qualifiedName. the pid of its process. the process's name }: what they still do goes on beside the run and after it (slice WS-LIM)."
	^ stillRunning asArray
]

{ #category : #configuring }
TestRunner >> clock: aClock [
	"Time each test on aClock (monotonicMillis), with no limit."
	clock := aClock
]

{ #category : #accessing }
TestRunner >> limitMillis [
	"The time limit of each isolated test in milliseconds, or nil for none."
	^ limitMillis
]

{ #category : #configuring }
TestRunner >> beHygienic [
	"Keep manytalk test's hygiene between tests (ADR-035 E.3): Level 0's predictor started afresh
	before each, and after each a schedule script it left installed uninstalled, the
	fault-injection scope cleared and the Transcript service drained."
	hygienic := true
]

{ #category : #testing }
TestRunner >> isHygienic [
	^ hygienic
]

{ #category : #configuring }
TestRunner >> whenStarting: aBlock [
	"Value aBlock with the case, its index and the number of cases before each test runCases: runs."
	starting := aBlock
]

{ #category : #configuring }
TestRunner >> whenEnded: aBlock [
	"Value aBlock with the case, its outcome (#passed, #failed, #error, #skipped), its message, its stack (an Array of Strings, or nil) and its milliseconds (nil without a clock) after each test."
	ended := aBlock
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
	| cases |
	cases := OrderedCollection new.
	testCaseClasses do: [ :each | cases addAll: each buildSuite ].
	^ self runCases: cases
]

{ #category : #running }
TestRunner >> runCases: someCases [
	"Run each of someCases in order in the mode of the receiver, whenStarting: told before each,
	without reporting; answer the result."
	| total |
	total := someCases size.
	someCases doWithIndex: [ :each :index |
		starting isNil ifFalse: [ starting value: each value: index value: total ].
		self runCase: each ].
	^ result
]

{ #category : #running }
TestRunner >> runCase: aTestCase [
	"Run one case in the mode of the receiver and record it in the result, with the hygiene around
	it when hygienic — after the test on every exit, a cancelled run's among them —, and tell
	whenEnded: its outcome. A script the test installs is known by a token of its own, bound as
	the installer while the test's processes are created (ScheduleScript class >>
	installer:during:), and the change journal's recorder installed when it began is saved."
	| counts name token recorder started var stack |
	counts := self counts.
	name := aTestCase qualifiedName.
	token := name, ' run by ', self identityHash printString, ' at ', result runCount printString.
	recorder := ChangeJournal recorder.
	hygienic ifTrue: [ self resetLevelZeroPredictor ].
	started := clock isNil ifTrue: [ nil ] ifFalse: [ clock monotonicMillis ].
	stack := nil.
	[ ScheduleScript installer: token during: [
		isolated
			ifTrue: [ stack := self runCaseIsolated: aTestCase named: name ]
			ifFalse: [ result runCase: aTestCase ] ] ]
		ensure: [ hygienic ifTrue: [ self cleanUpAfterTest: token recorder: recorder ] ].
	ended isNil ifFalse: [ self tell: aTestCase since: counts stack: stack started: started ]
]

{ #category : #running }
TestRunner >> runCaseIsolated: aTestCase named: aQualifiedName [
	"Run a fresh case of aTestCase's class and selector as the single fork of its own TaskScope
	and record the fork's Outcome (§9.8, §10.3; ADR-018 F.7) — or the safe description of the
	failure the fork's handler recorded in the shared cell, as data too —; answer the lines of the
	stack its failure was signalled from, or nil. The task owning the scope answers that Outcome; a
	task that ended cancelled — the fork's cancellation delivered to it — is recorded from its own
	outcome, as an error, and one I cancelled at the limit as an error naming the limit. Whatever
	ends the wait — the limit, or a cancel of the runner's own process, from the spawn on —, the
	test's task is cancelled if still running and given graceMillis to end, so that it does not
	outlive the runner; one that has not ended by then, perhaps in a cleanup, which nothing may cut
	off (§8.3), is left, listed in stillRunning and recorded as an error naming its process (slice
	WS-LIM)."
	| cell var task var outcome var passedLimit var left ended |
	cell := SharedStorage size: 3 initial: nil.
	task := nil.
	outcome := nil.
	passedLimit := false.
	left := nil.
	[ "In a cleanup, where a cancel waits (§8.4): one delivered between the spawn and the assignment, a scheduling safe point (§8.2), would lose the running test."
	  [] ensure: [ task := self spawnCase: aTestCase class selector: aTestCase selector stackInto: cell named: (self processNameFor: aQualifiedName) ].
	  passedLimit := limitMillis notNil and: [ clock notNil and: [ (self hasSettled: task observation within: limitMillis) not ] ].
	  passedLimit ifFalse: [ outcome := task observation awaitOutcome ] ]
		ensure: [
			(outcome isNil and: [ task notNil ]) ifTrue: [
				task cancel.
				(self hasSettled: task observation within: graceMillis)
					ifTrue: [ outcome := task observation awaitOutcome ]
					ifFalse: [
						left := self noteStillRunning: aQualifiedName of: task observation.
						left isNil ifTrue: [ outcome := task observation awaitOutcome ] ] ] ].
	left isNil ifFalse: [
		result recordError: (self textOfTestLeft: left failure: (cell at: 3)) for: aTestCase.
		^ TestRunner stackLinesOf: (cell at: 1) ].
	(passedLimit and: [ self wasCancelled: outcome ]) ifTrue: [
		result recordError: 'the test passed its limit of ', limitMillis printString, ' milliseconds and was cancelled' for: aTestCase.
		^ TestRunner stackLinesOf: (cell at: 1) ].
	ended := outcome isSucceeded ifTrue: [ outcome result ] ifFalse: [ outcome ].
	"A fork that has failed has done so after what its handler recorded, by an exception that the handler does not take."
	((cell at: 3) isNil or: [ ended isFailed ])
		ifTrue: [ result recordOutcome: ended for: aTestCase ]
		ifFalse: [ result recordDescription: (cell at: 3) for: aTestCase ].
	^ TestRunner stackLinesOf: (cell at: 1)
]

{ #category : #limits }
TestRunner >> wasCancelled: anOutcome [
	"Whether the test that ended with anOutcome had been cancelled: it ended as cancelled, or as the
	failure of a cleanup of the cancellation (§8.3, §8.9)."
	| description |
	anOutcome isCancelled ifTrue: [ ^ true ].
	anOutcome isFailed ifFalse: [ ^ false ].
	description := anOutcome failureDescription.
	^ (description isKindOf: FailureDescription) and: [ description retainsCancellation ]
]

{ #category : #running }
TestRunner >> spawnCase: testClass selector: aSymbol stackInto: aCellOrNil named: aName [
	"The Task whose process, named aName, owns the test's TaskScope (TestRunner class >>
	outcomeOfCase:selector:stackInto:) and answers the fork's Outcome; the test's own process, the
	fork, keeps whatever name the test gives it. The block imports the method's arguments, and
	references neither self nor any owned object."
	^ Task execute: [
		Processor activeProcess name: aName.
		TestRunner outcomeOfCase: testClass selector: aSymbol stackInto: aCellOrNil ]
]

{ #category : #limits }
TestRunner >> hasSettled: aFuture within: milliseconds [
	"Wait until aFuture has settled, at most milliseconds on my clock (the scheduler's without one); answer whether it has (slice WS-LIM). I wait for a Task that waits for aFuture, and a watchdog Task cancels that one once the time passed: a Task may be cancelled while my own process may not, in a cleanup of mine, where the wait is no cancellation point (§8.4). Both have ended when I answer."
	| var waiter var watchdog |
	aFuture isPending ifFalse: [ ^ true ].
	waiter := nil.
	watchdog := nil.
	[ "Spawned in a cleanup, so that no cancel comes between a spawn and its assignment (runCaseIsolated:named:)."
	  [] ensure: [
		waiter := TestRunner awaitSettlementOf: aFuture.
		watchdog := TestRunner cancel: waiter cancellation after: milliseconds on: clock named: self watchdogName ].
	  waiter observation awaitOutcome ]
		ensure: [
			waiter isNil ifFalse: [
				waiter cancel.
				waiter observation awaitOutcome ].
			watchdog isNil ifFalse: [
				watchdog cancel.
				watchdog observation awaitOutcome ] ].
	^ aFuture isPending not
]

{ #category : #limits }
TestRunner >> noteStillRunning: aQualifiedName of: aFuture [
	"Keep, and answer, what stillRunning lists for the test aQualifiedName I leave, whose task's observation is aFuture: the fork that runs the test, under the name the test gave its process or else its owner's. nil, and nothing kept, when the task has settled meanwhile. A process woken for nothing is for a moment without its name and its wait in the diagnostics (section 31; ADR-011 B.2), so the look is repeated until it shows the fork, named or not, at most a thousand times and for lookMillis on my clock — other processes may take their turns between two looks —; what it showed by then is taken, the pid nil when it never showed one."
	| name end var tries var seen |
	name := self processNameFor: aQualifiedName.
	end := clock isNil ifTrue: [ nil ] ifFalse: [ clock monotonicMillis + self class lookMillis ].
	seen := { nil. nil. false }.
	tries := 0.
	[ (seen at: 3) not and: [ tries < 1000 and: [ tries = 0 or: [ end isNil or: [ clock monotonicMillis < end ] ] ] ] ] whileTrue: [
		aFuture isPending ifFalse: [ ^ nil ].
		tries > 0 ifTrue: [ Processor yield ].
		tries := tries + 1.
		seen := self lookAtTestOwnedBy: name after: seen ].
	seen := { aQualifiedName. seen at: 1. (seen at: 2) ifNil: [ name ] }.
	stillRunning add: seen.
	^ seen
]

{ #category : #limits }
TestRunner >> lookAtTestOwnedBy: aName after: anEarlierLook [
	"One look at the fork whose scope's owner is the process named aName: { its pid. its name. whether it was shown }, the pid of anEarlierLook kept, the pid nil when the diagnostics do not show it at this moment. The fork is what the owner waits for, the first edge of its wait chain (section 31). Its name is nil when the test gave it none, and also while the process is on its way between a queue and a worker; its row has no steps then, which a process that has run otherwise has (ADR-011 B.2): that tells the two apart."
	| rows var pid row |
	rows := RuntimeDiagnostics processes.
	pid := anEarlierLook at: 1.
	pid isNil ifTrue: [ | owner chain |
		owner := rows detect: [ :each | (each at: 2) = aName ] ifNone: [ ^ { nil. nil. false } ].
		chain := RuntimeDiagnostics waitChains detect: [ :each | (((each at: 1) at: 1) at: 1) = (owner at: 1) ] ifNone: [ ^ { nil. nil. false } ].
		pid := ((chain at: 1) at: 1) at: 6 ].
	row := rows detect: [ :each | (each at: 1) = pid ] ifNone: [ nil ].
	row isNil ifTrue: [ ^ { pid. nil. false } ].
	^ { pid. row at: 2. (row at: 2) notNil or: [ (row at: 6) > 0 ] }
]

{ #category : #limits }
TestRunner >> textOfTestLeft: anItem failure: aDescriptionOrNil [
	"The message of a test left still running, anItem as stillRunning lists it; a failure the test had before its cleanup, with it."
	| text |
	text := 'the test passed its limit of ', limitMillis printString, ' milliseconds and was asked to stop, but was still running ', graceMillis printString, ' milliseconds later as process ', (anItem at: 2) printString, ' (', (anItem at: 3), '), perhaps in a cleanup (ensure:), which nothing cuts off; the run goes on beside it'.
	aDescriptionOrNil isNil ifTrue: [ ^ text ].
	^ text, '. The test had failed before: ', (result textOf: aDescriptionOrNil)
]

{ #category : #limits }
TestRunner >> processNameFor: aQualifiedName [
	"The name of the process that owns the scope of the test aQualifiedName, as RuntimeDiagnostics processes shows it: mine apart from another runner's of the same test."
	^ 'test ', aQualifiedName, ' (TestRunner ', self identityHash printString, ')'
]

{ #category : #hygiene }
TestRunner >> cleanUpAfterTest: aToken recorder: aRecorderOrNil [
	"manytalk test's hygiene after a test (ADR-035 E.3): a schedule script the test installed — the
	installed one, if its install ran under the test's token, never one installed before it began
	or by another process meanwhile — uninstalled, the fault-injection scope cleared, the change
	journal's recorder the test found put back if the test replaced or removed it, and the
	Transcript service drained."
	(ScheduleScript isInstalledBy: aToken) ifTrue: [ ScheduleScript uninstallInstalled ].
	self clearFaultScope.
	ChangeJournal recorder == aRecorderOrNil ifFalse: [ ChangeJournal install: aRecorderOrNil ].
	Transcript flush
]

{ #category : #limits }
TestRunner >> watchdogName [
	"The name of my watchdogs' processes, as RuntimeDiagnostics processes shows them: mine apart from another runner's."
	^ 'TestRunner watchdog ', self identityHash printString
]

{ #category : #hygiene }
TestRunner >> resetLevelZeroPredictor [
	"Before each test: Level 0's predictor started afresh, for every worker of the runtime."
	RuntimeDiagnostics resetLevelZeroPredictor
]

{ #category : #hygiene }
TestRunner >> clearFaultScope [
	"After each test: the fault-injection scope cleared, whoever installed it."
	RuntimeFaultInjection clearScope
]

{ #category : #private }
TestRunner >> counts [
	"{ passed. failed. errors. skipped } so far."
	^ Array
		with: result passedCount
		with: result failureCount
		with: result errorCount
		with: result skippedCount
]

{ #category : #private }
TestRunner >> tell: aTestCase since: someCounts stack: aStackOrNil started: aStartOrNil [
	"Value whenEnded: with what the test just recorded: the collection that grew tells its outcome, its association's value its message."
	| millis var outcome var message |
	millis := aStartOrNil isNil ifTrue: [ nil ] ifFalse: [ clock monotonicMillis - aStartOrNil ].
	outcome := #passed.
	message := nil.
	result failureCount > (someCounts at: 2) ifTrue: [ outcome := #failed. message := result failures last value ].
	result errorCount > (someCounts at: 3) ifTrue: [ outcome := #error. message := result errors last value ].
	result skippedCount > (someCounts at: 4) ifTrue: [ outcome := #skipped. message := result skipped last value ].
	ended valueWithArguments: (Array
		with: aTestCase
		with: outcome
		with: message
		with: ((outcome == #passed or: [ outcome == #skipped ]) ifTrue: [ nil ] ifFalse: [ aStackOrNil ])
		with: millis)
]

{ #category : #reporting }
TestRunner >> report [
	result failures do: [ :each | Transcript show: 'FAILURE '; print: each key; show: ': '; show: each value; cr ].
	result errors do: [ :each | Transcript show: 'ERROR '; print: each key; show: ': '; show: each value; cr ].
	result skipped do: [ :each | Transcript show: 'SKIPPED '; print: each key; show: ': '; show: each value; cr ].
	Transcript print: result; cr; flush
]
