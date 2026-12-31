"Fixture of FailedChildrenTest (decision D245): tests whose children fail. None of their selectors begins
with test, so no run picks them up; FailedChildrenTest runs each with a runner of its own.
testFailsInAForkWhenArmed is one for the tools, which run a class: it passes unless TestRunnerFixture is
armed.

Where one child must have begun before another fails, it says so at a checkpoint whose name belongs to
this run of the test (at:), since a name that has been arrived at once stays so. What a cancelled child
signals in its cleanup is a failure beside that of its sibling (§10.5). A block that runs in a child
cannot use self, so the tests bind the class, which has the assertions of a fresh instance.

Round is rebound at run time, so it is declared var (ADR-014 §2); its writers are my class-side
initialize and nextRound."
Class {
	#name : #FailedChildrenFixture,
	#superclass : #TestCase,
	#instVars : [ 'round' ],
	#classVars : [ 'var Round' ],
	#category : 'Kernel-Tests'
}

{ #category : #'class initialization' }
FailedChildrenFixture class >> initialize [
	"Boot phase (ADR-009 P1)."
	Round := 0
]

{ #category : #fixture }
FailedChildrenFixture class >> nextRound [
	^ Round := Round + 1
]

{ #category : #fixture }
FailedChildrenFixture class >> fail: aString [
	^ self new fail: aString
]

{ #category : #fixture }
FailedChildrenFixture class >> skip: aString [
	^ self new skip: aString
]

{ #category : #fixture }
FailedChildrenFixture class >> waitAt: aSymbol [
	"Tell that the child has begun, and wait to be cancelled."
	Checkpoint reach: aSymbol.
	[ true ] whileTrue: [ Processor yield ]
]

{ #category : #fixture }
FailedChildrenFixture class >> failedAssertions: aNumber [
	"So many descriptions of failed assertions, each made by the process that failed with it."
	| tests |
	tests := self.
	^ ((1 to: aNumber) collect: [ :each | [ tests fail: 'no. ' , each printString ] future awaitOutcome failureDescription ]) asArray
]

{ #category : #fixture }
FailedChildrenFixture class >> collectionFailure: aNumber omitting: anotherNumber [
	"The failure of a collection as if so many assertions had failed in it and anotherNumber were not kept: how many
	children fail before the first failure cancels the others is a matter of the schedule."
	^ CollectionFailure new
		instVarNamed: 'failures' put: (self failedAssertions: aNumber);
		instVarNamed: 'omitted' put: anotherNumber;
		yourself
]

{ #category : #running }
FailedChildrenFixture >> setUp [
	round := self class nextRound
]

{ #category : #running }
FailedChildrenFixture >> tearDown [
	| tests |
	tests := self class.
	(#(#theTearDownFails #theTestAndItsTearDownFail #theTestErrsAndAChildOfItsTearDownFails) includes: self selector)
		ifTrue: [ #(1) parallelDo: [ :each | tests fail: 'the tearDown' ] ].
	(#(#theTestErrsAndItsTearDownFails #theTestIsCancelledAndItsTearDownFails #theTestSkipsAndItsTearDownFails) includes: self selector)
		ifTrue: [ self fail: 'the tearDown' ].
	self selector == #theTestFailsAndABodyInItsTearDownSkips ifTrue: [ TaskScope run: [ :scope | self skip: 'the tearDown' ] ].
	(#(#theTestErrsAndItsTearDownSkips #theTestFailsAndItsTearDownSkips) includes: self selector) ifTrue: [ self skip: 'the tearDown' ].
	self selector == #theTestFailsAndItsTearDownErrs ifTrue: [ Error signal: 'the tearDown' ]
]

{ #category : #fixture }
FailedChildrenFixture >> at: anInteger [
	"The name of a checkpoint of this run alone."
	^ ('failedChildren' , round printString , 'at' , anInteger printString) asSymbol
]

{ #category : #tests }
FailedChildrenFixture >> testFailsInAForkWhenArmed [
	TestRunnerFixture isArmed ifTrue: [ self aForkFails ]
]

{ #category : #scopes }
FailedChildrenFixture >> aForkFails [
	| tests |
	tests := self class.
	TaskScope run: [ :scope |
		scope fork: [ tests fail: 'the fork' ].
		scope join ]
]

{ #category : #scopes }
FailedChildrenFixture >> aForkFailsAtTheExit [
	| tests |
	tests := self class.
	TaskScope run: [ :scope | scope fork: [ tests fail: 'the fork' ] ]
]

{ #category : #scopes }
FailedChildrenFixture >> aForkFailsBesideACancelledOne [
	| tests begun |
	tests := self class.
	begun := self at: 1.
	TaskScope run: [ :scope |
		scope fork: [ tests waitAt: begun ].
		scope fork: [ Checkpoint await: begun. tests fail: 'the fork' ].
		scope join ]
]

{ #category : #scopes }
FailedChildrenFixture >> aForkFailsBesideAnError [
	| tests begun |
	tests := self class.
	begun := self at: 1.
	TaskScope run: [ :scope |
		scope fork: [ [ tests waitAt: begun ] ensure: [ Error signal: 'the cleanup' ] ].
		scope fork: [ Checkpoint await: begun. tests fail: 'the fork' ].
		scope join ]
]

{ #category : #scopes }
FailedChildrenFixture >> twoForksFail [
	| tests begun |
	tests := self class.
	begun := self at: 1.
	TaskScope run: [ :scope |
		scope fork: [ [ tests waitAt: begun ] ensure: [ tests fail: 'the cleanup' ] ].
		scope fork: [ Checkpoint await: begun. tests fail: 'the fork' ].
		scope join ]
]

{ #category : #scopes }
FailedChildrenFixture >> moreForksFailThanAreKept [
	"Seventeen children fail; the scope keeps sixteen (§27.6.6)."
	| tests begun |
	tests := self class.
	begun := ((1 to: 16) collect: [ :each | self at: each ]) asReadOnlyCopy.
	TaskScope run: [ :scope |
		begun do: [ :name |
			scope fork: [ [ tests waitAt: name ] ensure: [ tests fail: 'the cleanup' ] ] ].
		scope fork: [
			begun do: [ :name | Checkpoint await: name ].
			tests fail: 'the fork' ].
		scope join ]
]

{ #category : #scopes }
FailedChildrenFixture >> aForkOfAForkFails [
	| tests |
	tests := self class.
	TaskScope run: [ :scope |
		scope fork: [ TaskScope run: [ :inner |
			inner fork: [ tests fail: 'the inner fork' ].
			inner join ] ].
		scope join ]
]

{ #category : #scopes }
FailedChildrenFixture >> aForkOfAForkErrs [
	| tests begun |
	tests := self class.
	begun := self at: 1.
	TaskScope run: [ :scope |
		scope fork: [ TaskScope run: [ :inner |
			inner fork: [ [ tests waitAt: begun ] ensure: [ Error signal: 'the cleanup' ] ].
			inner fork: [ Checkpoint await: begun. tests fail: 'the inner fork' ].
			inner join ] ].
		scope join ]
]

{ #category : #scopes }
FailedChildrenFixture >> aCallbackInTheScopeOfAForkFails [
	"The collection's failure is that of the inner scope's body, and so a cause of what the fork leaves (§10.8)."
	| tests |
	tests := self class.
	TaskScope run: [ :scope |
		scope fork: [ TaskScope run: [ :inner |
			#(1 2) parallelCollect: [ :each | each = 2 ifTrue: [ tests fail: 'the callback' ]. each ] ] ].
		scope join ]
]

{ #category : #scopes }
FailedChildrenFixture >> theValueOfAForkFails [
	"The owner asks for the result before the join: NoResult is the failure of the body (§10.3)."
	| tests |
	tests := self class.
	TaskScope run: [ :scope | (scope fork: [ tests fail: 'the fork' ]) value ]
]

{ #category : #scopes }
FailedChildrenFixture >> theValueOfACancelledForkFails [
	| tests begun |
	tests := self class.
	begun := self at: 1.
	TaskScope run: [ :scope | | first |
		first := scope fork: [ tests waitAt: begun ].
		scope fork: [ Checkpoint await: begun. tests fail: 'the fork' ].
		first value ]
]

{ #category : #bodies }
FailedChildrenFixture >> theBodyFails [
	TaskScope run: [ :scope |
		scope fork: [ 3 + 4 ].
		self fail: 'the body' ]
]

{ #category : #bodies }
FailedChildrenFixture >> theBodyFailsBeside: aSymbol [
	"The child fails once the body has. With a runner, whose handler has taken the body's assertion, the scope waits for the
	child, which goes on when the body's cleanup tells it to. Alone the body's failure cancels the child. It fails in its
	cleanup, either way."
	| tests failed begun |
	tests := self class.
	failed := self at: 1.
	begun := self at: 2.
	TaskScope run: [ :scope |
		scope fork: [
			[ Checkpoint reach: begun. Checkpoint await: failed ] ensure: [
				aSymbol == #error
					ifTrue: [ Error signal: 'the child' ]
					ifFalse: [ aSymbol == #skip ifTrue: [ tests skip: 'the child' ] ifFalse: [ tests fail: 'the child' ] ] ] ].
		Checkpoint await: begun.
		[ self fail: 'the body' ] ensure: [ Checkpoint reach: failed ] ]
]

{ #category : #bodies }
FailedChildrenFixture >> theBodyFailsBesideAnError [
	self theBodyFailsBeside: #error
]

{ #category : #bodies }
FailedChildrenFixture >> theBodyFailsBesideAnAssertion [
	self theBodyFailsBeside: #assertion
]

{ #category : #bodies }
FailedChildrenFixture >> theBodyFailsBesideASkip [
	self theBodyFailsBeside: #skip
]

{ #category : #bodies }
FailedChildrenFixture >> theBodySkipsBesideAnAssertion [
	| tests skipped begun |
	tests := self class.
	skipped := self at: 1.
	begun := self at: 2.
	TaskScope run: [ :scope |
		scope fork: [ [ Checkpoint reach: begun. Checkpoint await: skipped ] ensure: [ tests fail: 'the child' ] ].
		Checkpoint await: begun.
		[ self skip: 'the body' ] ensure: [ Checkpoint reach: skipped ] ]
]

{ #category : #bodies }
FailedChildrenFixture >> theBodyErrs [
	TaskScope run: [ :scope | Error signal: 'the body' ]
]

{ #category : #skips }
FailedChildrenFixture >> aForkSkips [
	| tests |
	tests := self class.
	TaskScope run: [ :scope |
		scope fork: [ tests skip: 'not here' ].
		scope join ]
]

{ #category : #skips }
FailedChildrenFixture >> aForkOfAForkSkips [
	| tests |
	tests := self class.
	TaskScope run: [ :scope |
		scope fork: [ TaskScope run: [ :inner |
			inner fork: [ tests skip: 'not here' ].
			inner join ] ].
		scope join ]
]

{ #category : #skips }
FailedChildrenFixture >> aForkSkipsBesideAnAssertion [
	| tests begun |
	tests := self class.
	begun := self at: 1.
	TaskScope run: [ :scope |
		scope fork: [ [ tests waitAt: begun ] ensure: [ tests fail: 'the cleanup' ] ].
		scope fork: [ Checkpoint await: begun. tests skip: 'not here' ].
		scope join ]
]

{ #category : #skips }
FailedChildrenFixture >> aForkSkipsBesideAnError [
	| tests begun |
	tests := self class.
	begun := self at: 1.
	TaskScope run: [ :scope |
		scope fork: [ [ tests waitAt: begun ] ensure: [ Error signal: 'the cleanup' ] ].
		scope fork: [ Checkpoint await: begun. tests skip: 'not here' ].
		scope join ]
]

{ #category : #'other operations' }
FailedChildrenFixture >> aCallbackFails [
	| tests |
	tests := self class.
	#(1 2) parallelCollect: [ :each | each = 2 ifTrue: [ tests fail: 'the callback' ]. each ]
]

{ #category : #'other operations' }
FailedChildrenFixture >> aCallbackErrs [
	#(1 2) parallelDo: [ :each | each = 2 ifTrue: [ Error signal: 'the callback' ] ]
]

{ #category : #'other operations' }
FailedChildrenFixture >> aReductionFails [
	| tests |
	tests := self class.
	#(1 2) parallelReduceFixed: [ :a :b | tests fail: 'the node' ] initial: 0
]

{ #category : #'other operations' }
FailedChildrenFixture >> aFutureFails [
	| tests |
	tests := self class.
	[ tests fail: 'the future' ] future value
]

{ #category : #'other operations' }
FailedChildrenFixture >> aForkInAFutureFails [
	| tests |
	tests := self class.
	[ TaskScope run: [ :scope |
		scope fork: [ tests fail: 'the fork' ].
		scope join ] ] future value
]

{ #category : #'other operations' }
FailedChildrenFixture >> aTransactionFails [
	Transaction atomic: [ self fail: 'the transaction' ]
]

{ #category : #'other operations' }
FailedChildrenFixture >> aCallbackInATransactionFails [
	| tests |
	tests := self class.
	Transaction atomic: [
		Transaction atomicNested: [
			#(1 2) parallelCollect: [ :each | each = 2 ifTrue: [ tests fail: 'the callback' ]. each ] ] ]
]

{ #category : #recognising }
FailedChildrenFixture >> aRefinedAssertionFails [
	"A subclass of TestFailure without an escape schema of its own (§19.11.2)."
	TaskScope run: [ :scope |
		scope fork: [ RefinedTestFailureFixture signal: 'refined' ].
		scope join ]
]

{ #category : #recognising }
FailedChildrenFixture >> anImitatedAssertionFails [
	"An Error whose text and whose tag's name are those of a failed assertion."
	TaskScope run: [ :scope |
		scope fork: [ ImitatedTestFailureFixture signal: 'TestFailure' ].
		scope join ]
]

{ #category : #recognising }
FailedChildrenFixture >> aRefinedAssertionInAFutureFails [
	"The future delivers it as a description (§19.11.7)."
	[ RefinedTestFailureFixture signal: 'refined' ] future value
]

{ #category : #incomplete }
FailedChildrenFixture >> moreCallbacksFailInAFutureThanAreKept [
	| tests |
	tests := self class.
	[ (tests collectionFailure: 1 omitting: 1) signal ] future value
]

{ #category : #incomplete }
FailedChildrenFixture >> aChainWithinTheBoundFails [
	"The failures of the children of a cause are kept beside the exception's own, sixteen altogether (§27.6.6)."
	self chainWith: 6
]

{ #category : #incomplete }
FailedChildrenFixture >> aChainBeyondTheBoundFails [
	self chainWith: 7
]

{ #category : #incomplete }
FailedChildrenFixture >> chainWith: aNumber [
	| tests |
	tests := self class.
	[ (tests collectionFailure: 10 omitting: 0)
		cause: (tests collectionFailure: aNumber omitting: 0);
		signal ] future value
]

{ #category : #incomplete }
FailedChildrenFixture >> theOperationFailsBesideAnAssertion [
	(self class collectionFailure: 1 omitting: 0)
		instVarNamed: 'operationFailures' put: (self class failedAssertions: 1);
		signal
]

{ #category : #incomplete }
FailedChildrenFixture >> theOperationFailsInAFuture [
	| tests |
	tests := self class.
	[ (tests collectionFailure: 1 omitting: 0)
		instVarNamed: 'operationFailures' put: (tests failedAssertions: 1);
		signal ] future value
]

{ #category : #incomplete }
FailedChildrenFixture >> theBodyFailsWithATextThatErrs [
	TaskScope run: [ :scope | UnreadableErrorFixture new signal ]
]

{ #category : #incomplete }
FailedChildrenFixture >> aFailureIsItsOwnCause [
	| failure |
	failure := self class collectionFailure: 1 omitting: 0.
	failure cause: failure.
	failure signal
]

{ #category : #'tear down' }
FailedChildrenFixture >> theTearDownFails [
	^ self
]

{ #category : #'tear down' }
FailedChildrenFixture >> theTestAndItsTearDownFail [
	self fail: 'the test'
]

{ #category : #'tear down' }
FailedChildrenFixture >> theTestErrsAndItsTearDownFails [
	Error signal: 'the test'
]

{ #category : #'tear down' }
FailedChildrenFixture >> theTestErrsAndAChildOfItsTearDownFails [
	Error signal: 'the test'
]

{ #category : #'tear down' }
FailedChildrenFixture >> theTestErrsAndItsTearDownSkips [
	Error signal: 'the test'
]

{ #category : #'tear down' }
FailedChildrenFixture >> theTestFailsAndABodyInItsTearDownSkips [
	self fail: 'the test'
]

{ #category : #'tear down' }
FailedChildrenFixture >> theTestFailsAndItsTearDownErrs [
	self fail: 'the test'
]

{ #category : #'tear down' }
FailedChildrenFixture >> theTestFailsAndItsTearDownSkips [
	self fail: 'the test'
]

{ #category : #'tear down' }
FailedChildrenFixture >> theTestSkipsAndItsTearDownFails [
	self skip: 'the test'
]

{ #category : #'tear down' }
FailedChildrenFixture >> theTestIsCancelledAndItsTearDownFails [
	[ true ] whileTrue: [ Processor yield ]
]

{ #category : #'scopes in scopes' }
FailedChildrenFixture >> theInnerBodyFailsInAFuture [
	"The inner scope's failure is that of the outer body: the description of the outer one has both one behind the
	other."
	| tests |
	tests := self class.
	[ TaskScope run: [ :outer | TaskScope run: [ :inner | tests fail: 'the inner body' ] ] ] future value
]

{ #category : #'scopes in scopes' }
FailedChildrenFixture >> theInnerBodyErrsInAFuture [
	[ TaskScope run: [ :outer | TaskScope run: [ :inner | Error signal: 'the inner body' ] ] ] future value
]

{ #category : #'scopes in scopes' }
FailedChildrenFixture >> theInnerBodySkipsInAFork [
	| tests |
	tests := self class.
	TaskScope run: [ :scope |
		scope fork: [ TaskScope run: [ :outer | TaskScope run: [ :inner | tests skip: 'the inner body' ] ] ].
		scope join ]
]

{ #category : #'scopes in scopes' }
FailedChildrenFixture >> aForkInTheInnermostOfThreeFails [
	| tests |
	tests := self class.
	TaskScope run: [ :scope |
		scope fork: [ TaskScope run: [ :first | TaskScope run: [ :second | TaskScope run: [ :third |
			third fork: [ tests fail: 'the innermost fork' ].
			third join ] ] ] ].
		scope join ]
]

{ #category : #'scopes in scopes' }
FailedChildrenFixture >> aForkFailsBesideOneThatSignalsAScopeFailure [
	"A program can signal an exception of the class ScopeFailure, which tells of no failure below it: an error, that must not be
	taken for a link to the failure behind it."
	| tests begun |
	tests := self class.
	begun := self at: 1.
	TaskScope run: [ :scope |
		scope fork: [ TaskScope run: [ :inner |
			inner fork: [ [ tests waitAt: begun ] ensure: [ ScopeFailure new signal: 'of the program' ] ].
			inner fork: [ Checkpoint await: begun. tests fail: 'the inner fork' ].
			inner join ] ].
		scope join ]
]

{ #category : #'scopes in scopes' }
FailedChildrenFixture >> theBodySignalsAScopeFailureBesideAFork [
	| tests begun |
	tests := self class.
	begun := self at: 1.
	TaskScope run: [ :scope |
		scope fork: [ [ tests waitAt: begun ] ensure: [ tests fail: 'the cleanup' ] ].
		Checkpoint await: begun.
		ScopeFailure new signal: 'of the program' ]
]

{ #category : #handled }
FailedChildrenFixture >> handle: aBlock [
	^ aBlock on: ScopeFailure do: [ :e | e return: nil ]
]

{ #category : #handled }
FailedChildrenFixture >> cancelledFork [
	^ TaskScope run: [ :scope | | child |
		child := scope fork: [ [ true ] whileTrue: [ Processor yield ] ].
		scope cancel.
		scope join.
		child ]
]

{ #category : #handled }
FailedChildrenFixture >> anAssertionIsHandledAndTheTestSkips [
	self handle: [ TaskScope run: [ :scope | self fail: 'handled' ] ].
	self skip: 'later'
]

{ #category : #handled }
FailedChildrenFixture >> aSkipIsHandledAndAForkFails [
	self handle: [ TaskScope run: [ :scope | self skip: 'handled' ] ].
	self aForkFails
]

{ #category : #handled }
FailedChildrenFixture >> anAssertionIsHandledAndACancelledForkIsAsked [
	self handle: [ TaskScope run: [ :scope | self fail: 'handled' ] ].
	self cancelledFork value
]

{ #category : #handled }
FailedChildrenFixture >> anAssertionAndAnErrorAreHandled [
	"The child's error replaces the transfer of a runner's handler, and the test handles it and goes on (§10.8)."
	self handle: [ self theBodyFailsBeside: #error ]
]

{ #category : #handled }
FailedChildrenFixture >> aCancelledForkIsAsked [
	self cancelledFork value
]

{ #category : #handled }
FailedChildrenFixture >> aCancelledForkIsAskedInAScope [
	"No child has failed: nothing excuses the missing value."
	| child |
	child := self cancelledFork.
	TaskScope run: [ :scope | child value ]
]

{ #category : #recognising }
FailedChildrenFixture >> aRefinedAssertionLeavesTheTest [
	RefinedTestFailureFixture signal: 'refined'
]

{ #category : #recognising }
FailedChildrenFixture >> anImitatedAssertionLeavesTheTest [
	ImitatedTestFailureFixture signal: 'imitated'
]

{ #category : #handled }
FailedChildrenFixture >> aForkFailsAndOneOfAnotherScopeIsAsked [
	"The missing value has nothing to do with the failed assertion."
	| tests foreign |
	tests := self class.
	foreign := self cancelledFork.
	TaskScope run: [ :scope | | child |
		child := scope fork: [ tests fail: 'the fork' ].
		[ child value ] on: NoResult do: [ :e | e return: nil ].
		foreign value ]
]

{ #category : #'returns from a cleanup' }
FailedChildrenFixture >> anErrorAndAReturnFromTheCleanup [
	[ Error signal: 'the test' ] ensure: [ ^ self ]
]

{ #category : #'returns from a cleanup' }
FailedChildrenFixture >> anAssertionAndAReturnFromTheCleanup [
	[ self fail: 'the test' ] ensure: [ ^ self ]
]

{ #category : #'returns from a cleanup' }
FailedChildrenFixture >> anErrorAndAnAssertionInTheCleanup [
	[ Error signal: 'the test' ] ensure: [ self fail: 'the cleanup' ]
]
