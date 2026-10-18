"The outcome of an accepted request whose turn termination prevented (§15.5, §15.7 step 4;
ADR-017 E.2): closing drained it from the mailbox before it started, so its reply future fails
with me — delivered typed to the requester (value signals me, awaitOutcome answers my
description)."
Class {
	#name : #ActorTerminated,
	#superclass : #Error,
	#escapeSchema : { #tag : #ActorTerminated, #delivery : #typed, #fields : { #messageText : #immutableText }, #omitting : { #signalContext : nil } },
	#category : 'Kernel-Actors'
}
