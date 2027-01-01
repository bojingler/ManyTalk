"I am the single-recipient endpoint through which an exclusive result moves (spec §4.18–4.20;
ADR-011 C.2, C.5, C.6): created by the recipient — TransferReceiver class >> new is the
transferReceiverCreate primitive — and bound to the creating process's domain (§4.18.1), then
bound to one producer by BlockClosure >> futureTransferTo:, futureTransferTo:under: or
Task class >> execute:transferTo: and execute:transferTo:under: (the transfer receiver is part
of the operation, not of its plan, ADR-013; a second binding fails with TransferStateError, and
only the recipient binds). My runtime-protected slots (mt_core::layout::transfer_receiver) hold the
endpoint record index while the record lives, the recipient pid, the state (#pending #ready
#claimed #abandoned #failed #cancelled) and, once the producer has failed or was cancelled, its
FailureDescription or its CancellationDescription. I hold the root of a unit until its claim and no
longer (§4.12.4).

state is an ordinary lifecycle observation open to any holder (§4.18.4); every transition
writes it. claim is one-shot (§4.19): pending → it parks (a managed wait and cancellation
point; cancelling the wait neither cancels the producer nor abandons the endpoint, §4.19.1);
ready → claim acceptance moves the unit out of escrow into my recipient's domain, still sealed
until the new owner unseals it (§4.17.3), and answers the root; claimed → AlreadyClaimed;
abandoned → TransferAbandoned; failed → the producer's safe failure as Future >> value delivers
it; cancelled → ProducerCancelled signalled to the claimer (§4.19.3 as revised on 2026-10-19),
or the claimer's own pending cancellation. abandon (§4.20.2–4.20.3) sends a ready
unit to managed discard — authority revoked forever, counted in RuntimeDiagnostics ledgerCounts
— and requests the cancellation of a pending producer, whose later result goes straight to
discard; it is idempotent, a no-op on a failed or cancelled endpoint and TransferStateError on a
claimed one. region answers the region of the claimed unit. A producer that I create with an offer channel (futureTransferTo:under: CapturePlan supervised)
waits where a failure of it is unhandled and restarts are on offer (§19.12.12): claim signals
RestartOffered there, whose handler answers or declines, and awaitOutcomeOrOffer answers the
LiveOffer or an EndpointOutcome as data and claims nothing. abandon ends its offer with the
endpoint. The process that creates such a producer must be my recipient, and no turn of an actor.
Both check that the active process is the recipient and fail with OwnershipError
before inspecting anything (§8.11.8); both are forbidden in a transaction. The runtime-internal
checkpoints #claimBeforeAcceptance, #claimAccepted and #abandonBeforeAcceptance (ADR-011 A.1)
let a ScheduleScript order a claim against the producer's publication
(#escrowPublishBeforeAcceptance, #escrowPublished). A reference to me passes a boundary as a
non-authorising reference, like a Process reference; the recipient's termination abandons
every unclaimed endpoint bound to it, as abandon does: a ready unit is discarded, a pending producer
is asked to cancel (§4.20.4, Companion §1.5). A receiver that a turn of an actor creates ends with
that turn."
Class {
	#name : #TransferReceiver,
	#superclass : #IdentityObject,
	#category : 'Kernel-Transfer'
}

{ #category : #'instance creation' }
TransferReceiver class >> new [
	"A pending endpoint bound to the current process's ownership domain (§4.18.1). The
	admission ledger holds its record until the endpoint is terminal and the producer has
	settled (§4.20.4). Forbidden in a transaction."
	<primitive: #transferReceiverCreate>
	^ ResourceExhausted signal: 'the admission ledger has no endpoint record left'
]

{ #category : #accessing }
TransferReceiver >> state [
	"#pending, #ready, #claimed, #abandoned, #failed or #cancelled (§4.18.4); a Level 0
	barrier open to any holder."
	<primitive: #transferState>
	self primitiveFailed
]

{ #category : #testing }
TransferReceiver >> isPending [
	^ self state == #pending
]

{ #category : #testing }
TransferReceiver >> isReady [
	^ self state == #ready
]

{ #category : #testing }
TransferReceiver >> isClaimed [
	^ self state == #claimed
]

{ #category : #testing }
TransferReceiver >> isAbandoned [
	^ self state == #abandoned
]

{ #category : #testing }
TransferReceiver >> isFailed [
	^ self state == #failed
]

{ #category : #testing }
TransferReceiver >> isCancelled [
	^ self state == #cancelled
]

{ #category : #testing }
TransferReceiver >> isTerminal [
	"Whether no claim can follow (§4.18.4: claimed, abandoned, failed and cancelled are terminal)."
	^ #(claimed abandoned failed cancelled) includes: self state
]

{ #category : #claiming }
TransferReceiver >> claim [
	"The one-shot claim of §4.19: park while pending, then move the unit into my recipient's
	domain and answer its root; AlreadyClaimed, TransferAbandoned, the producer's safe failure
	or its cancellation on a terminal endpoint (§4.19.3). Recipient only. The runtime-internal
	checkpoint #claimAccepted follows the acceptance (ADR-011 A.1), reached here so that a hold
	there can never re-execute the claim. While I am pending the offers of a supervised producer are
	signalled here (RestartOffered, §19.12.12)."
	| root |
	root := self privateClaim.
	Checkpoint reach: #claimAccepted.
	^ root
]

{ #category : #claiming }
TransferReceiver >> privateClaim [
	"The claim primitive (ADR-011 C.4 transferClaim); claim adds the after-acceptance
	checkpoint. The primitive signals AlreadyClaimed, TransferAbandoned, the safe failure and
	TransferStateError itself; it fails for a non-recipient and inside a transaction, and where it
	would wait for a producer whose offers its caller answers."
	<primitive: #transferClaim>
	| var offer |
	[ (offer := self privateAwaitOffer: false) isNil ] whileFalse: [ offer privateDeliver ].
	^ self privateClaim
]

{ #category : #claiming }
TransferReceiver >> region [
	"The region of the unit that has been claimed, for its receiving domain as long as it owns the unit
	(§4.19.2). It doesn't depend on the result, which may be a value that shows nothing of its unit. Claims
	nothing, and can be sent again:

		list := receiver claim.
		receiver region unit unseal

	TransferStateError before the claim, and where there is nothing to claim any more. OwnershipError once
	the unit has been handed on, and for everybody else."
	<primitive: #transferRegion>
	^ OwnershipError signal: 'only who has claimed the unit and owns it still gets its region'
]

{ #category : #claiming }
TransferReceiver >> awaitOutcomeOrOffer [
	"Wait until my supervised producer offers restarts or I have left the pending state, whichever is
	first, and answer the LiveOffer or an EndpointOutcome as data (§19.12.12). Signals no failure and
	no RestartOffered, and claims nothing: a ready result stays in escrow until claim. For my recipient
	alone; every other process gets OwnershipError, and so does everyone for a producer created
	without supervision."
	| step |
	step := self privateAwaitOffer: true.
	(step isKindOf: LiveOffer) ifTrue: [ ^ step ].
	^ EndpointOutcome state: self state description: step
]

{ #category : #claiming }
TransferReceiver >> privateAwaitOffer: aBoolean [
	"Wait for an offer of my producer or until I am no longer pending, and answer the LiveOffer or nil.
	With aBoolean also an offer that is being handled further down, and for a failed or cancelled
	producer its description. OwnershipError for a process that is not my recipient, and where nobody
	supervises my producer."
	<primitive: #endpointAwaitOffer>
	^ self primitiveFailed
]

{ #category : #claiming }
TransferReceiver >> abandon [
	"Abandon the endpoint (§4.20.2): a ready unit goes to managed discard, a pending producer
	is asked to cancel and a result it still publishes is discarded; idempotent; a no-op when
	failed or cancelled; TransferStateError when claimed. Recipient only; forbidden in a
	transaction. The runtime-internal checkpoint #abandonBeforeAcceptance precedes the
	acceptance (ADR-011 A.1)."
	<primitive: #transferAbandon>
	^ OwnershipError signal: 'only the recipient of a transfer receiver may abandon it'
]

{ #category : #printing }
TransferReceiver >> printOn: aStream [
	aStream nextPutAll: 'a TransferReceiver('; print: self state; nextPut: $)
]
