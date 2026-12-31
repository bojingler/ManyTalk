"Example 41 of spec §33.6: a handler for a scope failure that runs when a child fails, and that does
not run when a cancellation of the owner was accepted during the join (§8.9).

	[ [ scope join ]
		on: ScopeFailure
		do: [ :failure | self recover ] ]
			ensure: [ self release ]

The example runs one owner twice. Its child fails both times, in a cleanup block and with the same
exception. What differs is why the child came to its cleanup:

- its work ended. No cancellation of the owner is involved: the join signals the ScopeFailure, the
  handler runs, and the owner goes on after it;
- the owner was cancelled while it waited in the join. The join passes the cancellation on to the
  child and waits until the child has settled. The failure of its cleanup then becomes the outcome,
  but the handler does not run: accepting the cancellation ended the owner's handlers (§8.3). The
  owner ends, as a failure that retains the cancellation.

If the handler ran in the second case, it would end a cancellation that no handler can suppress, and
only because a cleanup had failed. What has to happen in both cases belongs in an ensure: block,
which runs both times. See docs/understand/programming-model/41-scope-failure-handler.md."
Class {
	#name : #Example41ScopeFailureHandler,
	#superclass : #TestCase,
	#category : 'Examples-ProgrammingModel'
}

{ #category : #owner }
Example41ScopeFailureHandler class >> superviseUntil: aCheckpoint log: aLog [
	"The owner, the same in both runs. Its child works until aCheckpoint is reached or it is
	cancelled, and its cleanup fails either way."
	Processor activeProcess name: 'owner41'.
	[ TaskScope run: [ :scope |
		scope fork: [
			[ Checkpoint reach: #example41ChildWorks.
			  Checkpoint await: aCheckpoint ]
				ensure: [ Error signal: 'the cleanup failed' ] ].
		[ scope join ]
			on: ScopeFailure
			do: [ :failure |
				aLog at: 1 put: failure failures first messageText.
				failure return: nil ] ].
	aLog at: 2 put: #wentOn ]
		ensure: [ aLog at: 3 put: #released ].
	^ #done
]

{ #category : #examples }
Example41ScopeFailureHandler >> testTheHandlerRunsForAFailedChildAndNotForACancelledOwner [
	<conforms: 'E-33.6-41'>
	| finished owner interrupted script var outcome |
	"The child's work ends and its cleanup fails."
	finished := SharedStorage size: 3 initial: nil.
	owner := Task execute: [ Example41ScopeFailureHandler superviseUntil: #example41WorkEnds log: finished ].
	Checkpoint reach: #example41WorkEnds.
	self assert: #done equals: owner observation value.
	self assert: { 'the cleanup failed'. #wentOn. #released } equals: (ExampleFault cells: finished).
	"The owner is cancelled in its join while the child works, and the same cleanup fails."
	interrupted := SharedStorage size: 3 initial: nil.
	script := ScheduleScript named: #example41CancelledInTheJoin.
	script checkpoint: #example41ChildWorks.
	script checkpoint: #scopeJoinParked for: 'owner41' occurrence: 1.
	script checkpoint: #example41Cancel.
	script order: #example41ChildWorks before: #example41Cancel.
	script order: #scopeJoinParked before: #example41Cancel.
	self runSchedule: script during: [
		| cancelled |
		cancelled := Task execute: [
			Example41ScopeFailureHandler superviseUntil: #example41NeverEnds log: interrupted ].
		Checkpoint reach: #example41Cancel.
		cancelled cancel.
		outcome := cancelled observation awaitOutcome ].
	self assert: { nil. nil. #released } equals: (ExampleFault cells: interrupted).
	self assert: outcome isFailed.
	self assert: #ScopeFailure equals: outcome failureDescription className.
	self assert: outcome failureDescription retainsCancellation
]
