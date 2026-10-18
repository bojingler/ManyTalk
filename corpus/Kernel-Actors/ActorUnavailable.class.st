"Signalled by a send to an actor that is no longer accepting — closing or terminated (§15.7,
§15.8; Companion §3.7; ADR-017 B.2 step 1): the pre-acceptance outcome, so nothing is accepted
and nothing transfers. Senders that waited for capacity when the actor began closing learn it
too (C-6-009)."
Class {
	#name : #ActorUnavailable,
	#superclass : #Error,
	#escapeSchema : { #tag : #ActorUnavailable, #delivery : #typed, #fields : { #messageText : #immutableText }, #omitting : { #signalContext : nil } },
	#category : 'Kernel-Actors'
}
