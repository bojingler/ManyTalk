"Example 5 of spec §33.6: how awaitOutcome handles producer cancellation as data while preserving
observer cancellation (§9.8, §8.8, §9.3).

Observing a future with value delivers control: the result, the producer's safe failure as an
exception, or the producer's cancellation as the cancelled-producer condition, ProducerCancelled,
an ordinary failure of the observer (§9.3 as revised on 2026-10-19). A supervisor that must go on whatever happened to its dependency observes with
awaitOutcome instead (§9.8.1): it waits for the terminal outcome and answers it as data — an
Outcome with exactly one variant, Succeeded, Failed or Cancelled (§9.8.2) — and never signals
the producer's failure nor delivers the producer's cancellation. Reading the variant and the
payload initiates no control transfer, so the supervisor records the cancelled dependency and
uses a fallback. Repeated observation answers fresh wrappers over the same established outcome
(§9.8.4): the producer is neither restarted nor its cleanup repeated.

Producer completion and observer cancellation stay distinct (§9.8.3): the wait is a cancellation
point for the observer, and a cancellation accepted against the observer while it waits is
ordinary cancellation of the observer — its wait ends without data, its ensure: cleanups run,
its own outcome is Cancelled — while the pending producer is untouched. The example shows both
legs with tasks: a dependency cancelled through its control handle, observed as data by its
creator; and an observer task cancelled while parked in awaitOutcome on a producer that never
completes, whose cleanup leaves a checkpoint in the trace and whose producer is still pending
afterwards. Written against Future >> awaitOutcome and Outcome (ADR-011 C.4; WS-F2). See
docs/understand/programming-model/05-await-outcome.md."
Class {
	#name : #Example05AwaitOutcome,
	#superclass : #TestCase,
	#category : 'Examples-ProgrammingModel'
}

{ #category : #fixture }
Example05AwaitOutcome >> isParkedOnAFuture: aName [
	"Whether the process named aName waits on a future (RuntimeDiagnostics processes, §31)."
	^ RuntimeDiagnostics processes anySatisfy: [ :each |
		(each at: 2) = aName and: [ (each at: 4) == #waiting and: [ (each at: 5) == #future ] ] ]
]

{ #category : #examples }
Example05AwaitOutcome >> testProducerCancellationIsDataWhileObserverCancellationIsControl [
	<conforms: 'E-33.6-05'>
	| dependency outcome fallback producer observer |
	"A supervisor awaits a dependency that is cancelled: the outcome is data (§9.8.2) — no
	exception, no cancellation of the supervisor — and a fallback follows."
	dependency := Task execute: [ Checkpoint await: #example05DependencyNever. #unreachable ].
	5 timesRepeat: [ Processor yield ].
	dependency cancel.
	outcome := dependency observation awaitOutcome.
	self assert: outcome isCancelled.
	self deny: outcome isSucceeded.
	self deny: outcome isFailed.
	self assert: outcome cancellationDescription notNil.
	fallback := outcome isCancelled
		ifTrue: [ #fallback ]
		ifFalse: [ outcome isFailed ifTrue: [ outcome failureDescription ] ifFalse: [ outcome result ] ].
	self assert: #fallback equals: fallback.
	"Repeated observation: the same established outcome, a fresh wrapper, the producer not
	restarted (§9.8.4)."
	self assert: dependency observation awaitOutcome isCancelled.
	self assert: outcome cancellationDescription == dependency observation awaitOutcome cancellationDescription.
	self assert: dependency observation isCancelled.
	"Observer cancellation is preserved (§9.8.3): an observer parked in awaitOutcome on a
	pending producer is cancelled as control — its wait ends, its cleanups run, its own outcome
	is Cancelled — and the producer is untouched."
	producer := Task execute: [ Checkpoint await: #example05ProducerNever. #unreachable ].
	observer := [ :pending |
		Task execute: [
			Processor activeProcess name: 'example05Observer'.
			[ pending awaitOutcome ] ensure: [ Checkpoint reach: #example05ObserverCleanup ] ] ]
			value: producer observation.
	"Wait until the observer is parked in awaitOutcome: under the parallel executor a few yields
	of this process do not guarantee that another worker has run it that far (ADR-011 A.2)."
	[ self isParkedOnAFuture: 'example05Observer' ] whileFalse: [ Processor yield ].
	self assert: observer observation isPending.
	self assert: producer observation isPending.
	observer cancel.
	self assert: observer observation awaitOutcome isCancelled.
	self assert: (RuntimeDiagnostics checkpointTrace includes: #example05ObserverCleanup).
	self assert: producer observation isPending.
	"The producer ends only through its own control handle; its outcome is data too."
	producer cancel.
	self assert: producer observation awaitOutcome isCancelled
]
