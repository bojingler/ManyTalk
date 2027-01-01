"What a runner reports of a test whose children fail (decision D245; TestCase >> runCase, CombinedFailureReader):
over FailedChildrenFixture, by a runner in the calling process, by the isolated one, and alone: in a process where
nobody handles what leaves the test, as manytalk test runs it (recordedAlone:). The rule is the
administrator's: a failed assertion says the same thing whether it runs in the test itself or in a child. A test
has failed when every entry is a failed assertion, skips beside it allowed; it is skipped when every entry
is a skip; and it is an error when at least one is something else, a failed settlement or cleanup
included. Cancelled siblings don't count. manytalk test itself has a test of its own
(crates/manytalk/tests/test_cmd.rs)."
Class {
	#name : #FailedChildrenTest,
	#superclass : #TestCase,
	#category : 'Kernel-Tests'
}

{ #category : #running }
FailedChildrenTest >> tearDown [
	TestRunnerFixture disarm
]

{ #category : #private }
FailedChildrenTest >> recordedIn: aTestResult [
	"What aTestResult, of one test, has recorded: { its outcome. its message }."
	self assert: 1 equals: aTestResult runCount.
	aTestResult passed do: [ :each | ^ { #passed. nil } ].
	aTestResult failures do: [ :each | ^ { #failed. each value } ].
	aTestResult skipped do: [ :each | ^ { #skipped. each value } ].
	^ { #error. aTestResult errors first value }
]

{ #category : #private }
FailedChildrenTest >> recordedAlone: aSelector [
	"What manytalk test sees of the fixture's test aSelector: the exception that ends its process, by its class, and
	its message."
	| outcome |
	outcome := [ (FailedChildrenFixture selector: aSelector) runCase. true ] future awaitOutcome.
	outcome isSucceeded ifTrue: [ ^ { #passed. nil } ].
	^ { TestResult outcomeOf: outcome failureDescription. outcome failureDescription messageText }
]

{ #category : #private }
FailedChildrenTest >> assert: aSelector ends: anOutcome with: aString [
	"The fixture's test aSelector has this outcome and this message, whoever runs it."
	self assert: aSelector ends: anOutcome with: aString alone: anOutcome with: aString
]

{ #category : #private }
FailedChildrenTest >> assert: aSelector ends: anOutcome with: aString alone: anotherOutcome with: anotherString [
	"With either runner the first outcome and message, and alone the other."
	{ TestRunner new. TestRunner isolated } do: [ :runner |
		runner runCases: { FailedChildrenFixture selector: aSelector }.
		self
			assert: { aSelector. runner isIsolated. anOutcome. aString }
			equals: { aSelector. runner isIsolated } , (self recordedIn: runner result) ].
	self
		assert: { aSelector. #alone. anotherOutcome. anotherString }
		equals: { aSelector. #alone } , (self recordedAlone: aSelector)
]

{ #category : #private }
FailedChildrenTest >> assert: aSelector ends: anOutcome telling: someParts [
	"The fixture's test aSelector has this outcome, whoever runs it, and its message has these parts."
	| run |
	run := [ :runner |
		runner runCases: { FailedChildrenFixture selector: aSelector }.
		self recordedIn: runner result ].
	{ run value: TestRunner new. run value: TestRunner isolated. self recordedAlone: aSelector } do: [ :recorded |
		self assert: { aSelector. anOutcome } equals: { aSelector. recorded first }.
		someParts do: [ :each |
			self
				assert: ((recorded at: 2) includesSubstring: each)
				description: aSelector , ' does not tell "' , each , '": ' , (recorded at: 2) ] ]
]

{ #category : #tests }
FailedChildrenTest >> testAFailedAssertionInAChildIsAFailure [
	"The administrator's cases: one child with a failed assertion; a cancelled sibling beside it; a nested scope. Its
	text names the child by the position of its fork."
	self assert: #aForkFails ends: #failed with: 'in child 1: the fork'.
	self assert: #aForkFailsAtTheExit ends: #failed with: 'in child 1: the fork'.
	self assert: #aForkFailsBesideACancelledOne ends: #failed with: 'in child 2: the fork'.
	self assert: #twoForksFail ends: #failed with: 'in child 1: the cleanup; in child 2: the fork'.
	self assert: #aForkOfAForkFails ends: #failed with: 'in child 1, in its task scope: the inner fork'.
	self
		assert: #aCallbackInTheScopeOfAForkFails
		ends: #failed
		with: 'in child 1, in its task scope, in its parallel collection: the callback'
]

{ #category : #tests }
FailedChildrenTest >> testAnErrorIsNotHiddenBehindAnAssertion [
	"One child fails an assertion, and another signals an Error in its cleanup when it is cancelled, so that
	both are established. The same one scope further in."
	self
		assert: #aForkFailsBesideAnError
		ends: #error
		with: 'the task scope failed: 2 child failure(s), 0 operation failure(s); in child 1: Error: the cleanup; in child 2: failed assertion: the fork'.
	self
		assert: #aForkOfAForkErrs
		ends: #error
		with: 'the task scope failed: 1 child failure(s), 0 operation failure(s); in child 1, in its task scope: Error: the cleanup; in child 1, in its task scope: failed assertion: the inner fork'.
	self
		assert: #aCallbackErrs
		ends: #error
		with: 'the parallel collection failed: 1 child failure(s), 0 operation failure(s); in child 2 of the parallel collection: Error: the callback'
]

{ #category : #tests }
FailedChildrenTest >> testTheAssertionOfABody [
	"A failed assertion in the body of a scope leaves the test before the scope has settled, since a TestFailure is
	no Error (§10.8). What the children do then is read with it, and the test is recorded once."
	| failed |
	failed := 'the task scope failed: 1 child failure(s), 0 operation failure(s); in child 1: Error: the child; failed assertion: the body'.
	self assert: #theBodyFails ends: #failed with: 'the body'.
	self
		assert: #theBodyFailsBesideAnError
		ends: #error
		with: failed
		alone: #error
		with: 'the task scope failed: TestFailure; in child 1: Error: the child; failed assertion: the body'.
	self
		assert: #theBodyFailsBesideAnAssertion
		ends: #failed
		with: 'the body; in child 1: the child'
		alone: #failed
		with: 'in child 1: the child; the body'.
	self
		assert: #theBodyFailsBesideASkip
		ends: #failed
		with: 'the body; in child 1: skipped: the child'
		alone: #failed
		with: 'the body; in child 1: skipped: the child'.
	self
		assert: #theBodySkipsBesideAnAssertion
		ends: #failed
		with: 'in child 1: the child; skipped: the body'
		alone: #failed
		with: 'in child 1: the child; skipped: the body'.
	self assert: #theBodyErrs ends: #error with: 'the task scope failed: Error; in the body: Error: the body'
]

{ #category : #tests }
FailedChildrenTest >> testASkipInAChildSkipsTheTest [
	"Every entry a skip: skipped, with the reason. An assertion beside it: a failure. An Error beside it: an error."
	self assert: #aForkSkips ends: #skipped with: 'in child 1: not here'.
	self assert: #aForkOfAForkSkips ends: #skipped with: 'in child 1, in its task scope: not here'.
	self assert: #aForkSkipsBesideAnAssertion ends: #failed with: 'in child 1: the cleanup; in child 2: skipped: not here'.
	self
		assert: #aForkSkipsBesideAnError
		ends: #error
		with: 'the task scope failed: 2 child failure(s), 0 operation failure(s); in child 1: Error: the cleanup; in child 2: skipped: not here'
]

{ #category : #tests }
FailedChildrenTest >> testTheOtherOperations [
	"The rule covers parallel collections and reductions, and what a future or a transaction delivers, by
	itself or as a combined failure without a schema of its own (§9.5, §19.8)."
	self assert: #aCallbackFails ends: #failed with: 'in child 2 of the parallel collection: the callback'.
	self assert: #aReductionFails ends: #failed with: 'in child 1 of the parallel reduction: the node'.
	self assert: #aFutureFails ends: #failed with: 'the future'.
	self assert: #aTransactionFails ends: #failed with: 'the transaction'.
	self assert: #aForkInAFutureFails ends: #failed with: 'in a task scope: the fork'.
	self assert: #aCallbackInATransactionFails ends: #failed with: 'in a parallel collection: the callback'
]

{ #category : #tests }
FailedChildrenTest >> testTheResultOfAFailedChildIsNoFurtherFailure [
	"§10.3: NoResult tells the owner of a scope what has become of a child, 'never a new child failure'. Of a
	cancelled child it says nothing that counts."
	self assert: #theValueOfAForkFails ends: #failed with: 'in child 1: the fork'.
	self assert: #theValueOfACancelledForkFails ends: #failed with: 'in child 2: the fork'
]

{ #category : #tests }
FailedChildrenTest >> testAnAssertionIsKnownByItsClassAndNotByItsText [
	"§19.11.2, §19.11.7: by the class, or the schema that is the protected type tag. Another schema with the same
	name is another tag."
	self assert: #aRefinedAssertionFails ends: #failed with: 'in child 1: refined'.
	self assert: #aRefinedAssertionInAFutureFails ends: #failed with: 'refined'.
	self
		assert: #anImitatedAssertionFails
		ends: #error
		with: 'the task scope failed: 1 child failure(s), 0 operation failure(s); in child 1: ImitatedTestFailureFixture: TestFailure'
]

{ #category : #tests }
FailedChildrenTest >> testWhatIsNotKeptIsNoAssertion [
	"§27.6.6: a failure keeps sixteen of its children's and counts the others, and a chain of failures that
	crosses a boundary keeps sixteen altogether. What is not kept can't be shown to be an assertion, nor can what the
	operation itself had to report (§10.5)."
	| more |
	more := 'further failures that it has not kept'.
	self assert: #aChainWithinTheBoundFails ends: #failed telling: #('in a parallel collection: no. 10' 'in a parallel collection, in its parallel collection: no. 6').
	self assert: #aChainBeyondTheBoundFails ends: #error telling: { 'in a parallel collection, in its parallel collection: ' , more. 'in a parallel collection: failed assertion: no. 1' }.
	self assert: #moreCallbacksFailInAFutureThanAreKept ends: #error telling: { 'in a parallel collection: ' , more. 'in a parallel collection: failed assertion: no. 1' }.
	self assert: #theOperationFailsInAFuture ends: #error telling: { 'in a parallel collection: ' , more. 'in a parallel collection: failed assertion: no. 1' }.
	self assert: #theOperationFailsBesideAnAssertion ends: #error telling: #('in the operation itself: a failure without a description' 'in child 1 of the parallel collection: failed assertion: no. 1').
	self
		assert: #moreForksFailThanAreKept
		ends: #error
		telling: #('the task scope failed: 17 child failure(s), 0 operation failure(s); 1 further failure(s) that it has not kept' 'in child 1: failed assertion: the cleanup' 'and 1 more')
]

{ #category : #tests }
FailedChildrenTest >> testAFailureThatCannotBeReadIsAnError [
	self
		assert: #theBodyFailsWithATextThatErrs
		ends: #error
		with: 'the task scope failed: UnreadableErrorFixture; a part of the failure cannot be read (KeyNotFound)'.
	self assert: #aFailureIsItsOwnCause ends: #failed with: 'in child 1 of the parallel collection: no. 1'
]

{ #category : #tests }
FailedChildrenTest >> testScopesInScopesOfAChild [
	"The failure of a scope in the body of another crosses a boundary as a cause of the other's, with what failed in it
	behind it. A ScopeFailure of the program's own tells of nothing below it and is an error, wherever it stands."
	self assert: #theInnerBodyFailsInAFuture ends: #failed with: 'in a task scope, in its task scope: the inner body'.
	self assert: #theInnerBodySkipsInAFork ends: #skipped with: 'in child 1, in its task scope, in its task scope: the inner body'.
	self
		assert: #aForkInTheInnermostOfThreeFails
		ends: #failed
		with: 'in child 1, in its task scope, in its task scope, in its task scope: the innermost fork'.
	self assert: #theInnerBodyErrsInAFuture ends: #error telling: #('in a task scope, in its task scope: Error: the inner body').
	self
		assert: #aForkFailsBesideOneThatSignalsAScopeFailure
		ends: #error
		telling: #('in child 1, in its task scope, in its task scope: nothing is kept of what failed there' 'in child 1, in its task scope: failed assertion: the inner fork').
	self
		assert: #theBodySignalsAScopeFailureBesideAFork
		ends: #error
		telling: #('in the body: nothing is kept of what failed there' 'in child 1: failed assertion: the cleanup')
]

{ #category : #tests }
FailedChildrenTest >> testWhatTheTestHasHandledDoesNotCount [
	"A test can handle the failure of a scope whose body has failed an assertion, and go on. What ends the test later counts
	then, alone. A runner's handler takes the assertion before the scope fails, and records it (§10.8)."
	self assert: #anAssertionIsHandledAndTheTestSkips ends: #failed with: 'handled' alone: #skipped with: 'later'.
	self assert: #aSkipIsHandledAndAForkFails ends: #skipped with: 'handled' alone: #failed with: 'in child 1: the fork'.
	self
		assert: #anAssertionIsHandledAndACancelledForkIsAsked
		ends: #failed
		with: 'handled'
		alone: #error
		with: 'the child was cancelled: it has no result'.
	self assert: #anAssertionAndAnErrorAreHandled ends: #failed with: 'the body' alone: #passed with: nil.
	self assert: #aCancelledForkIsAsked ends: #error with: 'the child was cancelled: it has no result'.
	self assert: #aCancelledForkIsAskedInAScope ends: #error telling: #('in the body: NoResult: the child was cancelled').
	self
		assert: #aForkFailsAndOneOfAnotherScopeIsAsked
		ends: #error
		telling: #('in the body: NoResult: the child was cancelled' 'in child 1: failed assertion: the fork')
]

{ #category : #tests }
FailedChildrenTest >> testACleanupHidesNothingFromARunner [
	"A cleanup block of the test returns from it, or fails an assertion, while an error is on its way. A runner has
	recorded the error. A process that ends by an exception performs no such return (§5.4); but of a failure that the one of a
	cleanup block replaces nothing is left there, and manytalk test sees the assertion alone."
	self assert: #anErrorAndAReturnFromTheCleanup ends: #error with: 'the test'.
	self assert: #anAssertionAndAReturnFromTheCleanup ends: #failed with: 'the test'.
	self assert: #anErrorAndAnAssertionInTheCleanup ends: #error with: 'the test' alone: #failed with: 'the cleanup'
]

{ #category : #tests }
FailedChildrenTest >> testAnAssertionOfTheTestItselfIsKnownByItsClass [
	"§19.11.7: the runners go by the class, and by the schema where they have a description, and not by the
	name of its tag."
	self assert: #aRefinedAssertionLeavesTheTest ends: #failed with: 'refined'.
	self assert: #anImitatedAssertionLeavesTheTest ends: #error with: 'imitated'
]

{ #category : #tests }
FailedChildrenTest >> testAChildWhoseDescriptionIsLostIsAnError [
	"§27.6.4: the child's failed assertion could not be described. Nothing shows that it was one."
	(RuntimeFaultInjection failAt: #duringFailureEncoding class: #reporting operation: #failureEncode nth: 1 during: [ nil ]) == #notAvailable
		ifTrue: [ self skip: 'needs feature fault-injection' ].
	{ TestRunner new. TestRunner isolated } do: [ :runner | | recorded |
		self assert: (RuntimeFaultInjection
			failAt: #duringFailureEncoding
			class: #reporting
			operation: #failureEncode
			nth: 1
			during: [ runner runCases: { FailedChildrenFixture selector: #aForkFails } ]).
		recorded := self recordedIn: runner result.
		self assert: #error equals: recorded first.
		self
			assert: ((recorded at: 2) endsWith: 'in child 1: a failure without a description (encodingExhaustion)')
			description: (recorded at: 2) ]
]

{ #category : #tests }
FailedChildrenTest >> testTheTearDownIsReadAlike [
	"tearDown belongs to the test: what fails in it is read together with what has ended the test."
	self assert: #theTearDownFails ends: #failed with: 'in child 1 of the parallel collection: the tearDown'.
	self assert: #theTestAndItsTearDownFail ends: #failed with: 'the test; in child 1 of the parallel collection: the tearDown'.
	self assert: #theTestFailsAndItsTearDownSkips ends: #failed with: 'the test; skipped: the tearDown'.
	self assert: #theTestFailsAndABodyInItsTearDownSkips ends: #failed with: 'the test; skipped: the tearDown'.
	self assert: #theTestSkipsAndItsTearDownFails ends: #failed with: 'the tearDown; skipped: the test'.
	self assert: #theTestFailsAndItsTearDownErrs ends: #error with: 'the tearDown'
]

{ #category : #tests }
FailedChildrenTest >> testTheTearDownHidesNoError [
	"The test has ended by an error or a cancellation, and tearDown fails an assertion or skips: an error, which names both."
	| task outcome |
	self assert: #theTestErrsAndItsTearDownFails ends: #error with: 'Error: the test; in tearDown: failed assertion: the tearDown'.
	self assert: #theTestErrsAndItsTearDownSkips ends: #error with: 'Error: the test; in tearDown: skipped: the tearDown'.
	self
		assert: #theTestErrsAndAChildOfItsTearDownFails
		ends: #error
		with: 'Error: the test; in tearDown, in child 1 of the parallel collection: failed assertion: the tearDown'.
	task := Task execute: [ (FailedChildrenFixture selector: #theTestIsCancelledAndItsTearDownFails) runCase ].
	5 timesRepeat: [ Processor yield ].
	task cancel.
	outcome := task observation awaitOutcome.
	outcome isCancelled ifFalse: [
		self assert: #error equals: (TestResult outcomeOf: outcome failureDescription).
		self
			assert: 'the test did not reach its end; in tearDown: failed assertion: the tearDown'
			equals: outcome failureDescription messageText ]
]

{ #category : #tests }
FailedChildrenTest >> testTheHooksTellTheStackOfTheError [
	"The stack stays that of the test's error when tearDown fails after it."
	| ended runner |
	ended := OrderedCollection new.
	runner := TestRunner isolated.
	runner whenEnded: [ :case :outcome :message :stack :millis | ended add: { outcome. stack } ].
	runner runCases: { FailedChildrenFixture selector: #theTestErrsAndItsTearDownFails }.
	self
		assert: { #error. { 'FailedChildrenFixture >> theTestErrsAndItsTearDownFails' } }
		equals: ended first
]

{ #category : #tests }
FailedChildrenTest >> testInTheProgramItStaysAScopeFailure [
	"Only the runner looks inside (D245): a handler for TestFailure around the scope is not asked, and should:raise:
	doesn't take the scope's failure for one."
	| scope var handled |
	scope := [ FailedChildrenFixture new setUp; aForkFails ].
	handled := [ [ scope value ] on: TestFailure do: [ :e | e return: #taken ] ] on: ScopeFailure do: [ :e | e return: e ].
	self assert: ScopeFailure equals: handled class.
	self assert: 'the task scope failed: 1 child failure(s), 0 operation failure(s)' equals: handled outline.
	self assert: handled messageText equals: handled outline , '; in child 1: TestFailure: the fork'.
	handled := [ self should: scope raise: TestFailure. #taken ] on: ScopeFailure do: [ :e | e return: e ].
	self assert: ScopeFailure equals: handled class.
	handled := [ self shouldnt: scope raise: TestFailure. #passed ] on: ScopeFailure do: [ :e | e return: e ].
	self assert: ScopeFailure equals: handled class
]

{ #category : #tests }
FailedChildrenTest >> testTheHooksTellWhereTheScopeFailed [
	"The stack of a failed assertion in a child is that of the scope in the test: the child's own is gone. That of the
	body's assertion begins at the assertion, as ever."
	| ended runner |
	ended := OrderedCollection new.
	runner := TestRunner isolated.
	runner whenEnded: [ :case :outcome :message :stack :millis | ended add: { outcome. message. stack } ].
	runner runCases: { FailedChildrenFixture selector: #aForkFails. FailedChildrenFixture selector: #theBodyFails }.
	self
		assert: {
			{ #failed. 'in child 1: the fork'. { 'TaskScope class >> run:'. 'FailedChildrenFixture >> aForkFails' } }.
			{ #failed. 'the body'.
				{ '[] in FailedChildrenFixture >> theBodyFails'. 'TaskScope class >> run:'. 'FailedChildrenFixture >> theBodyFails' } } }
		equals: ended asArray
]
