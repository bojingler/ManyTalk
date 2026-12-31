"Example 21 of spec §33.6: observation-handle sharing without delegation of cancellation
authority (§8.11, §9.2, §9.6).

Possession of a lifecycle observation handle does not imply authority over the observed activity
(§8.11.1). Task execute: answers the creator an owner-bound control handle (§8.11.3); its
observation answers the attenuated observation handle, a Future: state, value, join, exception,
awaitOutcome — and nothing that controls the task (§8.11.2). The observation handle is repeatedly
shareable under its protected protocol, so handing it to another process is the ordinary way to
let that process wait for the result; the control handle is owner-bound and never crosses as
ordinary shared data (§8.11.5, F-34.3-132), so sharing the observation handle can never silently
share cancellation or scheduling authority.

In the example a helper future receives the task's observation handle as an immutable binding (a
binding block's argument, imported by copy), joins the
result (42) and tries to cancel: the handle has no cancellation protocol, the attempt fails, the
task completes. The creator's attempt to send the control handle itself into a child is rejected
before acceptance, and no reflective or protocol path upgrades the observation handle into a
control handle or a cancellation capability (§8.11.5, §8.11.8, F-34.3-131): reflection on the
runtime-protected handle sees no slot to read. Cancellation authority travels only as an explicit
capability — example 22. See docs/understand/programming-model/21-observation-handle.md."
Class {
	#name : #Example21ObservationHandle,
	#superclass : #TestCase,
	#category : 'Examples-ProgrammingModel'
}

{ #category : #examples }
Example21ObservationHandle >> testObservationHandleSharingDoesNotDelegateCancellation [
	<conforms: 'E-33.6-21'>
	| task observation helper report |
	task := Task execute: [ Checkpoint reach: #example21Producing. 6 * 7 ].
	observation := task observation.
	"Sharing the observation handle: it crosses as a repeatedly shareable protocol object
	(§8.11.2; ADR-011 C.5). The helper joins the result and tries to cancel, and reports both as
	a value (an Association: the result and whether cancellation was refused)."
	helper := [ :handle |
		[ handle value -> ([ handle cancel. false ] on: Error do: [ :e | e return: true ]) ] future ] value: observation.
	report := helper value.
	self assert: 42 equals: report key.
	self assert: report value description: 'the observation handle refused cancellation'.
	self assert: observation isCompleted.
	self assert: 42 equals: task observation value.
	"The control handle itself does not travel (§8.11.5, F-34.3-132): rejected before
	acceptance, even as an immutable binding."
	[ :control | self should: [ [ control cancel ] future ] raise: BoundaryViolation ] value: task.
	"Nothing upgrades an observation handle (§8.11.5, §8.11.8, F-34.3-131): no cancel, no
	capability, no reflective access to a protected slot."
	self should: [ observation cancel ] raise: Error.
	self should: [ observation cancellation ] raise: Error.
	self should: [ observation instVarAt: 1 ] raise: Error.
	self assert: observation isCompleted.
	self assert: (RuntimeDiagnostics checkpointTrace includes: #example21Producing)
]
