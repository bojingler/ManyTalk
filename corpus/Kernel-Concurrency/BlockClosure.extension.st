Extension { #name : #BlockClosure }

{ #category : #'*Kernel-Concurrency' }
BlockClosure >> future [
	"Run the receiver as an independent child (spec §6.1, §9; ADR-011 C.4) and answer the
	Future observing it. Every capture must be admissible at the boundary: immutable bindings
	are validated and copied, a mutable cell needs a snapshot named in futureSnapshotting:; a
	process-owned object fails with BoundaryViolation. The result the child returns is validated
	for repeated sharing at settlement (§9.4): a process-owned result fails the future."
	^ self futureSnapshotting: #()
]

{ #category : #'*Kernel-Concurrency' }
BlockClosure >> futureSnapshotting: bindingNames [
	"As future, snapshotting the mutable cells named in bindingNames (an Array of Symbols,
	§6.8.3) into the child's private environment. The runtime-internal checkpoint
	#childAccepted follows the acceptance (ADR-011 A.1), reached here so that a hold there can
	never re-execute the creation."
	| future |
	future := self privateSpawnSnapshotting: bindingNames transferTo: nil on: nil controlled: false.
	Checkpoint reach: #childAccepted.
	^ future
]

{ #category : #'*Kernel-Concurrency' }
BlockClosure >> futureTransferTo: aTransferReceiver [
	"Run the receiver as an independent child in transfer-result mode (spec §4.18.1, §9.5;
	ADR-011 C.4, C.6): the block answers a TransferResult (TransferResult root:unit:) whose
	sealed unit the child owns; at the child's settlement the unit is published into escrow
	and aTransferReceiver becomes ready for its one-shot claim. aTransferReceiver must have
	been created by the current process (the recipient) and be bound to no other producer
	(TransferStateError otherwise). Answers the receiver (§8.11.3: transfer-result creation
	returns the designated transfer receiver, not an ordinary result-observation handle)."
	^ self futureSnapshotting: #() transferTo: aTransferReceiver
]

{ #category : #'*Kernel-Concurrency' }
BlockClosure >> futureSnapshotting: bindingNames transferTo: aTransferReceiver [
	"As futureTransferTo:, snapshotting the mutable cells named in bindingNames."
	self privateSpawnSnapshotting: bindingNames transferTo: aTransferReceiver on: nil controlled: false.
	Checkpoint reach: #childAccepted.
	^ aTransferReceiver
]

{ #category : #'*Kernel-Concurrency' }
BlockClosure >> privateSpawnSnapshotting: bindingNames transferTo: aReceiverOrNil on: aPoolOrNil controlled: aBoolean [
	"Independent creation (ADR-011 C.4 childCreate): resolve the capture plan, validate the
	captures, reserve a ledger record, create the child region and Process, build the one-shot
	environment template and accept; answers a Future, or a Task when aBoolean. With a
	TransferReceiver the result mode is transfer and the receiver's endpoint is bound to this
	child (one producer per endpoint, §4.18.1). The primitive signals BoundaryViolation,
	InvalidCapture, ResourceExhausted, TransactionEffectError, OwnershipError (a receiver of
	another process) and TransferStateError (a receiver already bound or terminal) itself; it
	fails for an unknown pool designator (#default is the only pool)."
	<primitive: #childCreate>
	^ InvalidCapture signal: 'the block cannot be spawned with this receiver or pool'
]
