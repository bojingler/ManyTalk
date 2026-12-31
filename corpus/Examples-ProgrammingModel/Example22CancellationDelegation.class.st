"Example 22 of spec §33.6: explicit cancellation-capability delegation (§8.11.4–8.11.5, §9.8).

Cancellation authority is never implied by observation (example 21); it is delegated by passing
a cancellation capability. The minimum task control handle issues one for its task through an
explicit operation — Task >> cancellation — that only the handle's principal may perform, a
lifecycle-authority operation and Level 0 barrier, forbidden in a transaction (§8.11.5). The
capability is a bearer capability (§8.11.4): it identifies one target, it permits exactly cancel,
and passing it delegates exactly that; it grants no access to the target's storage, context,
result or scheduling, and its own status (isActive) is the only lifecycle fact it observes.

In the example a helper future receives the capability as an immutable binding (a binding
block's argument, imported by copy) and cancels the task through
it; the creator observes the task's outcome as data — awaitOutcome answers a Cancelled outcome
(§9.8.2) — and the capability reports that its authority has ended with the target's lifecycle. A
second request against the terminal target is a no-op (§8.11.4). The observation handle could not
have done any of it: it has no cancel and cannot issue a capability (§8.11.5). Written against
Task >> cancellation, CancellationCapability >> cancel and isActive and Future >> awaitOutcome
(ADR-011 C.4; WS-F2). See docs/understand/programming-model/22-cancellation-delegation.md."
Class {
	#name : #Example22CancellationDelegation,
	#superclass : #TestCase,
	#category : 'Examples-ProgrammingModel'
}

{ #category : #examples }
Example22CancellationDelegation >> testExplicitCancellationCapabilityDelegation [
	<conforms: 'E-33.6-22'>
	| task capability helper outcome |
	task := Task execute: [ Checkpoint await: #example22NeverArrives. #unreachable ].
	"Issuing the capability is the principal's explicit lifecycle-authority operation
	(§8.11.5); the fresh capability is active while its target is not terminal."
	capability := task cancellation.
	self assert: capability isActive.
	"The capability is a bearer capability (§8.11.4): the helper receives it as an immutable
	binding and cancels the task with it — the stated permission and nothing else."
	helper := [ :cap | [ cap cancel. #delegated ] future ] value: capability.
	self assert: #delegated equals: helper value.
	"The creator observes the outcome as data (§9.8.2): Cancelled, no exception, no
	cancellation of the creator; the capability's authority ended with the target."
	outcome := task observation awaitOutcome.
	self assert: outcome isCancelled.
	self deny: outcome isSucceeded.
	self deny: capability isActive.
	self assert: task observation isCancelled.
	"A second request against the terminal target is a no-op (§8.11.4)."
	capability cancel.
	self assert: task observation isCancelled.
	"The observation handle could not have done it (§8.11.5): no cancel, no capability."
	self should: [ task observation cancel ] raise: Error.
	self should: [ task observation cancellation ] raise: Error.
	"Delegation is explicit: a capability for another task does not reach this one, and
	possession grants no result (§8.11.4)."
	self should: [ capability value ] raise: Error.
	self should: [ capability observation ] raise: Error
]
