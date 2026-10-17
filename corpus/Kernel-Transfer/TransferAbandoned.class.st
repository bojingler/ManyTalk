"I am signalled by TransferReceiver >> claim on an endpoint whose result was abandoned (spec
§4.20.2–4.20.3; ADR-011 C.4): the unit went to managed discard — authority revoked forever, no
callbacks, eventual reclamation (§4.20.1) — and nothing can be claimed. An Error with a typed
escape schema."
Class {
	#name : #TransferAbandoned,
	#superclass : #Error,
	#escapeSchema : { #tag : #TransferAbandoned, #delivery : #typed, #fields : { #messageText : #immutableText } },
	#category : 'Kernel-Transfer'
}
