"I am the owner-bound control handle of an independent child (spec §8.11.3, §8.11.5–8.11.6;
ADR-011 C.2, C.5): my slots — the child's ledger index, the controlling principal, the Future I
observe through, the permission bits and the priority range (mt_core::layout::task_object) —
are runtime-protected and reached by the task* primitives, each of which checks that the active
process is my principal and fails with OwnershipError otherwise (F-34.3-132).

Task class >> execute:, execute:on:, execute:snapshotting: and execute:snapshotting:on: create
the child (childCreate with controlled: true) and answer me; on: takes a pool designator,
#default or #secondary (the latter only when the VM flag configures a second pool; a Pool class
waits for M4). observation answers the attenuated Future; cancel records a cancellation request
and wakes the target (§8.1, ADR-011 B.4); cancellation issues a bearer CancellationCapability;
priority: moves the base band within my range (InvalidPriority outside it). join, value and
awaitOutcome forward to observation. Being owner-bound I never cross a boundary (rejected by the
boundary engine, ADR-011 C.5).

M2 slice 1 provides execute:, execute:snapshotting:, observation and cancel; execute:on:,
cancellation, priority and priority: arrive with the M2 corpus stream (ADR-011 H.1)."
Class {
	#name : #Task,
	#superclass : #IdentityObject,
	#category : 'Kernel-Concurrency'
}

{ #category : #'instance creation' }
Task class >> new [
	"Tasks are created by Task class >> execute: and its variants (the childCreate primitive), never directly."
	^ self shouldNotImplement
]

{ #category : #'instance creation' }
Task class >> execute: aBlock [
	"Run aBlock as an independent child controlled by the current process; answers the Task."
	^ self execute: aBlock snapshotting: #()
]

{ #category : #'instance creation' }
Task class >> execute: aBlock snapshotting: bindingNames [
	"As execute:, snapshotting the mutable cells named in bindingNames. The runtime-internal
	checkpoint #childAccepted follows the acceptance (ADR-011 A.1)."
	| task |
	task := aBlock privateSpawnSnapshotting: bindingNames transferTo: nil on: nil controlled: true.
	Checkpoint reach: #childAccepted.
	^ task
]

{ #category : #accessing }
Task >> observation [
	"The attenuated Future (§8.11.5); principal only."
	<primitive: #taskObservation>
	^ OwnershipError signal: 'only the principal of a task may observe it through the task'
]

{ #category : #controlling }
Task >> cancel [
	"Record a cancellation request and wake the target (§8.1, ADR-011 B.4): a waiting child
	runs its cleanups and settles as cancelled; a terminal target is a no-op. Principal only."
	<primitive: #taskCancel>
	^ OwnershipError signal: 'only the principal of a task may cancel it'
]

{ #category : #printing }
Task >> printOn: aStream [
	aStream nextPutAll: 'a Task'
]
