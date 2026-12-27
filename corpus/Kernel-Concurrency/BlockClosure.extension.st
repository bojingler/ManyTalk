Extension { #name : #BlockClosure }

{ #category : #'*Kernel-Concurrency' }
BlockClosure >> future [
	"Run the receiver as an independent child (spec §6.1, §9; ADR-011 C.4) and answer the
	Future observing it. Every capture must be admissible at the boundary: immutable bindings
	are validated and copied, a mutable cell needs a snapshot entry in the plan of futureUnder:;
	a process-owned object fails with BoundaryViolation. The receiver takes no argument: any
	other is InvalidArgument, and there is no child. The result the child returns is
	validated for repeated sharing at settlement (§9.4): a process-owned result fails the
	future. The runtime-internal checkpoint #childAccepted follows the acceptance (ADR-011 A.1),
	reached here so that a hold there can never re-execute the creation."
	<boundaryBlock: 0 kind: #independent>
	| future |
	future := self privateSpawnUnder: #() transferTo: nil on: nil controlled: false.
	Checkpoint reach: #childAccepted.
	^ future
]

{ #category : #'*Kernel-Concurrency' }
BlockClosure >> futureUnder: aPlan [
	"As future, under aPlan (ADR-013: anything that answers asCapturePlan, typically the
	shorthand #(total) naming var cells): the mutable cells it names are snapshotted into the
	child's private environment at boundary setup (§6.8.5–6.8.6). An independent child takes
	snapshot entries only: a plan with borrow or allocation requests is InvalidCapture before
	acceptance (§4.21.2, §6.8.7). An answer plan governs the child (futureAnswering:)."
	<boundaryBlock: 0 kind: #independent>
	| future |
	future := self privateSpawnUnder: aPlan asCapturePlan asIndependentPlan transferTo: nil on: nil controlled: false.
	Checkpoint reach: #childAccepted.
	^ future
]

{ #category : #'*Kernel-Concurrency' }
BlockClosure >> futureAnswering: anAnswerPlan [
	"As future, the child governed by anAnswerPlan (spec §19.12.6; ADR-041 G): where an exception finds
	no handler in the receiver and its default action would fail the child, the first applicable entry of
	the plan is applied and the child goes on. futureUnder: anAnswerPlan is the same, and
	futureUnder: #(total) asCapturePlan , anAnswerPlan snapshots cells too. An argument of the plan that
	may not enter the child is BoundaryViolation, before there is a child."
	<boundaryBlock: 0 kind: #independent>
	^ self futureUnder: (CapturePlan answering: anAnswerPlan)
]

{ #category : #'*Kernel-Concurrency' }
BlockClosure >> futureSupervised [
	"As future, supervised by the current process (§19.12.8): when nobody handles an exception in the
	child and restarts are on offer, the child waits, and an observation here signals RestartOffered,
	whose handler chooses. Whoever creates a supervised child must wait on it, with value, join,
	awaitOutcome or awaitOutcomeOrOffer, since it may wait for them: at every division by zero, for
	one. isPending asks nobody, and no other process's wait does."
	<boundaryBlock: 0 kind: #independent>
	^ self futureUnder: CapturePlan supervised
]

{ #category : #'*Kernel-Concurrency' }
BlockClosure >> futureTransferTo: aTransferReceiver [
	"Run the receiver as an independent child in transfer-result mode (spec §4.18.1, §9.5;
	ADR-011 C.4, C.6): the block answers a TransferResult (TransferResult root:unit:) whose
	sealed unit the child owns; at the child's settlement the unit is published into escrow
	and aTransferReceiver becomes ready for its one-shot claim. aTransferReceiver must have
	been created by the current process (the recipient) and be bound to no other producer
	(TransferStateError otherwise). Answers the receiver (§8.11.3: transfer-result creation
	returns the designated transfer receiver, not an ordinary result-observation handle). The
	transfer receiver is part of the operation, not of the plan (ADR-013 §1)."
	<boundaryBlock: 0 kind: #independent>
	self privateSpawnUnder: #() transferTo: aTransferReceiver on: nil controlled: false.
	Checkpoint reach: #childAccepted.
	^ aTransferReceiver
]

{ #category : #'*Kernel-Concurrency' }
BlockClosure >> futureTransferTo: aTransferReceiver under: aPlan [
	"As futureTransferTo:, under aPlan (see futureUnder:)."
	<boundaryBlock: 0 kind: #independent>
	self privateSpawnUnder: aPlan asCapturePlan asIndependentPlan transferTo: aTransferReceiver on: nil controlled: false.
	Checkpoint reach: #childAccepted.
	^ aTransferReceiver
]

{ #category : #'*Kernel-Concurrency' }
BlockClosure >> privateSpawnUnder: aCapturePlan transferTo: aReceiverOrNil on: aPoolOrNil controlled: aBoolean [
	"Independent creation (ADR-011 C.4 childCreate): resolve aCapturePlan — a CapturePlan, or
	the empty Array of the plain forms — against the capture manifest (D.1), validate the
	captures, reserve a ledger record, create the child region and Process, build the one-shot
	environment template and accept; answers a Future, or a Task when aBoolean. With a
	TransferReceiver the result mode is transfer and the receiver's endpoint is bound to this
	child (one producer per endpoint, §4.18.1). The primitive signals BoundaryViolation,
	InvalidCapture, ResourceExhausted, TransactionEffectError, OwnershipError (a receiver of
	another process) and TransferStateError (a receiver already bound or terminal) itself, and
	InvalidArgument for a receiver that takes arguments, for a pool designator other than #default
	and #secondary or for a secondary pool the VM did not configure (§27.4). aPoolOrNil nil keeps
	the creator's pool (§6.2); the child inherits the creator's base priority."
	<primitive: #childCreate>
	^ InvalidCapture signal: 'the block cannot be spawned with this receiver or pool'
]
