"I am the owner-bound control handle of an independent child (spec §8.11.3, §8.11.5–8.11.6;
ADR-011 C.2, C.5): my slots — the child's ledger index, the controlling principal, the Future I
observe through, the permission bits and the priority range (mt_core::layout::task_object) —
are runtime-protected and reached by the task* primitives, each of which checks that the active
process is my principal and fails with OwnershipError otherwise (F-34.3-132), before inspecting
anything (§8.11.8).

Task class >> execute:, execute:under: (one CapturePlan per operation, ADR-013) and the
transferTo: variants create the child (childCreate with controlled: true) and answer me.
observation answers the attenuated Future (§8.11.5: attenuation, never delegation); cancel
records a cancellation request and wakes the target (§8.1, ADR-011 B.4); cancellation issues a
bearer CancellationCapability (a lifecycle-authority operation of the principal, forbidden in a
transaction, §8.11.5); join, value, exception and awaitOutcome forward to observation. Being
owner-bound I never cross a boundary (rejected by the boundary engine, ADR-011 C.5).

Scheduling (§6.6, §8.11.6, §27.2). priority answers my child's base priority, a scheduler band
— 0 low, 1 normal, 2 high —, inherited from the creator (§6.2); priority: changes it within the
range I record (the three bands), which is the one scheduling permission I carry: the ledger
record and the scheduler change together, so a queued child moves into its new band at once, a
waiting one is queued there when woken, a running one when it next yields or parks. Base
priority affects latency only — every band keeps being served (§27.2) — and a terminal task
keeps the priority it ran with. Outside the range priority: signals InvalidPriority; in a
transaction TransactionEffectError; in any process but my principal OwnershipError.
execute:on: and execute:on:under: name the pool the child is eligible for (§6.6): #default, or
#secondary when the VM was started with a secondary pool (manytalk --secondary-pool N; ADR-011
H.1); without on: the child keeps its creator's pool. A pool without workers is refused with
InvalidArgument before anything is created (§27.4). A Pool class with a creation protocol waits
for the task scopes of M4."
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
	"Run aBlock, which takes no argument (InvalidArgument otherwise, and there is no child), as an
	independent child controlled by the current process; answers the Task.
	Every capture must be an admissible immutable binding (a mutable cell needs a snapshot
	entry in the plan of execute:under:). The runtime-internal checkpoint #childAccepted follows
	the acceptance (ADR-011 A.1)."
	<boundaryBlock: 1 kind: #independent>
	| task |
	task := aBlock privateSpawnUnder: #() transferTo: nil on: nil controlled: true.
	Checkpoint reach: #childAccepted.
	^ task
]

{ #category : #'instance creation' }
Task class >> execute: aBlock under: aPlan [
	"As execute:, under aPlan (ADR-013: anything that answers asCapturePlan, typically the
	shorthand #(total) naming var cells, snapshotted at boundary setup, §6.8.5–6.8.6). An
	independent task takes snapshot entries only: a plan with borrow or allocation requests is
	InvalidCapture before acceptance (§4.21.2, §6.8.7)."
	<boundaryBlock: 1 kind: #independent>
	| task |
	task := aBlock privateSpawnUnder: aPlan asCapturePlan asIndependentPlan transferTo: nil on: nil controlled: true.
	Checkpoint reach: #childAccepted.
	^ task
]

{ #category : #'instance creation' }
Task class >> execute: aBlock answering: anAnswerPlan [
	"As execute:, the child governed by anAnswerPlan (spec §19.12.6; BlockClosure >> futureAnswering:)."
	<boundaryBlock: 1 kind: #independent>
	^ self execute: aBlock under: (CapturePlan answering: anAnswerPlan)
]

{ #category : #'instance creation' }
Task class >> executeSupervised: aBlock [
	"As execute:, supervised by the current process (§19.12.8): when nobody handles an exception in the
	child and restarts are on offer, the child waits, and my observations here signal RestartOffered.
	Whoever creates it must wait on it (BlockClosure >> futureSupervised)."
	<boundaryBlock: 1 kind: #independent>
	^ self execute: aBlock under: CapturePlan supervised
]

{ #category : #'instance creation' }
Task class >> execute: aBlock on: aPoolDesignator [
	"As execute:, with the child eligible for the pool aPoolDesignator only (§6.6): #default, or
	#secondary when the VM configures that pool (ADR-011 H.1); anything else, or a pool without
	workers, is InvalidArgument before acceptance (§27.4). Scheduling placement is a parameter of
	the operation, not of the plan (ADR-013 §1)."
	<boundaryBlock: 1 kind: #independent>
	| task |
	task := aBlock privateSpawnUnder: #() transferTo: nil on: aPoolDesignator controlled: true.
	Checkpoint reach: #childAccepted.
	^ task
]

{ #category : #'instance creation' }
Task class >> execute: aBlock on: aPoolDesignator under: aPlan [
	"As execute:on:, under aPlan (see execute:under:)."
	<boundaryBlock: 1 kind: #independent>
	| task |
	task := aBlock privateSpawnUnder: aPlan asCapturePlan asIndependentPlan transferTo: nil on: aPoolDesignator controlled: true.
	Checkpoint reach: #childAccepted.
	^ task
]

{ #category : #'instance creation' }
Task class >> execute: aBlock transferTo: aTransferReceiver [
	"Run aBlock as a controlled child in transfer-result mode (§4.18.1): its TransferResult is
	published into escrow for aTransferReceiver, which the current process created and which
	is bound to no other producer. Answers the Task (the control handle, §8.11.3); the result
	moves through the receiver's one-shot claim, and the observation Future completes with nil.
	The transfer receiver is part of the operation, not of the plan (ADR-013 §1)."
	<boundaryBlock: 1 kind: #independent>
	| task |
	task := aBlock privateSpawnUnder: #() transferTo: aTransferReceiver on: nil controlled: true.
	Checkpoint reach: #childAccepted.
	^ task
]

{ #category : #'instance creation' }
Task class >> execute: aBlock transferTo: aTransferReceiver under: aPlan [
	"As execute:transferTo:, under aPlan (see execute:under:)."
	<boundaryBlock: 1 kind: #independent>
	| task |
	task := aBlock privateSpawnUnder: aPlan asCapturePlan asIndependentPlan transferTo: aTransferReceiver on: nil controlled: true.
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

{ #category : #scheduling }
Task >> priority [
	"My child's base priority (§8.11.6): a band, 0 low, 1 normal, 2 high. Principal only."
	<primitive: #taskPriority>
	^ OwnershipError signal: 'only the principal of a task may read its priority'
]

{ #category : #scheduling }
Task >> priority: aBand [
	"Change my child's base priority to aBand within my priority range (§8.11.6; the primitive
	signals InvalidPriority, TransactionEffectError and OwnershipError itself, before any
	effect). Base priority affects latency only (§27.2). A terminal task is left as it ran."
	<primitive: #taskSetPriority>
	^ OwnershipError signal: 'only the principal of a task may change its priority'
]

{ #category : #controlling }
Task >> cancellation [
	"Issue a bearer CancellationCapability for my child (§8.11.4–8.11.5): whoever receives it
	may request the cancellation, and nothing else. Principal only; forbidden in a transaction;
	a failure establishes no partially initialised capability."
	<primitive: #taskCancellation>
	^ OwnershipError signal: 'only the principal of a task may issue a cancellation capability'
]

{ #category : #observing }
Task >> join [
	"The child's result through the observation handle (§9.6): the result, the failure as
	control, or ProducerCancelled for a cancelled child (§9.3)."
	^ self observation value
]

{ #category : #observing }
Task >> value [
	^ self observation value
]

{ #category : #observing }
Task >> exception [
	^ self observation exception
]

{ #category : #observing }
Task >> awaitOutcome [
	"The terminal outcome as data (§9.8), through the observation handle."
	^ self observation awaitOutcome
]

{ #category : #observing }
Task >> awaitOutcomeOrOffer [
	"The Outcome or a LiveOffer of my supervised child as data, whichever comes first (§19.12.9)."
	^ self observation awaitOutcomeOrOffer
]

{ #category : #printing }
Task >> printOn: aStream [
	aStream nextPutAll: 'a Task'
]
