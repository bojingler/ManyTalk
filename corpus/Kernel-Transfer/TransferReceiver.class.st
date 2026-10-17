"I am the single-recipient endpoint through which an exclusive result moves (spec §4.18–4.20;
ADR-011 C.2, C.5, C.6): created by the recipient — TransferReceiver class >> new is the
transferReceiverCreate primitive — and bound to the creating process's domain (§4.18.1), then
bound to one producer by BlockClosure >> futureTransferTo: or futureSnapshotting:transferTo: (a
second binding fails with TransferStateError). My runtime-protected slots
(mt_core::layout::transfer_receiver) hold the endpoint record index while the record lives, the
recipient pid, the state (#pending #ready #claimed #abandoned #failed #cancelled) and, after
settlement, the result.

state is an ordinary lifecycle observation open to any holder (§4.18.4). claim is one-shot:
pending → it parks (a managed wait and cancellation point); ready → claim acceptance moves the
unit into my domain and answers the root; claimed → AlreadyClaimed; abandoned →
TransferAbandoned; failed → the producer's safe failure; cancelled → cancellation. abandon sends
a ready unit to managed discard and cancels a pending producer (§4.20.2–4.20.3); on a claimed
endpoint it is a TransferStateError. Both check that the active process is the recipient and
fail with OwnershipError before inspecting anything (§8.11.8). A reference to me passes a
boundary as a non-authorising reference, like a Process reference; the recipient's termination
abandons every endpoint bound to it (Companion §1.5). The protocol (new state isPending isReady
claim abandon) arrives with the M2 corpus stream (ADR-011 H.3)."
Class {
	#name : #TransferReceiver,
	#superclass : #IdentityObject,
	#category : 'Kernel-Transfer'
}
