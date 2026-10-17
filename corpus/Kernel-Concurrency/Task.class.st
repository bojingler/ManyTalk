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
boundary engine, ADR-011 C.5). Creation is a primitive; the protocol arrives with the M2 corpus
stream (ADR-011 H.1)."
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
