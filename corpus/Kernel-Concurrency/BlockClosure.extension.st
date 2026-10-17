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
BlockClosure >> privateSpawnSnapshotting: bindingNames transferTo: aReceiverOrNil on: aPoolOrNil controlled: aBoolean [
	"Independent creation (ADR-011 C.4 childCreate): resolve the capture plan, validate the
	captures, reserve a ledger record, create the child region and Process, build the one-shot
	environment template and accept; answers a Future, or a Task when aBoolean. The primitive
	signals BoundaryViolation, InvalidCapture, ResourceExhausted and TransactionEffectError
	itself; it fails for a transfer receiver (the transfer mode arrives with the next slice) or
	an unknown pool designator (#default is the only pool)."
	<primitive: #childCreate>
	^ InvalidCapture signal: 'the block cannot be spawned with this receiver or pool'
]
