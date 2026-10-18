"Signalled by a send to an actor whose mailbox rejects admission when it is full (Companion
§3.1–3.2; ADR-017 B.2 step 3): the mailbox's capacity counts accepted messages whose turns have
not started. Nothing is accepted and nothing transfers: the sender keeps every authority it had
(§15.2, Companion §3.5; C-6-007)."
Class {
	#name : #MailboxFull,
	#superclass : #Error,
	#escapeSchema : { #tag : #MailboxFull, #delivery : #typed, #fields : { #messageText : #immutableText }, #omitting : { #signalContext : nil } },
	#category : 'Kernel-Actors'
}
