"I am signalled to a home replica whose proposal its log cannot commit for it any more: its node left leadership, or its term ended, before the entry committed (TESSERA §2.5, L1051–1056). The turn answers OutcomeUnknown and holds no term after me; whether the entry commits — with a later leader's own-term entry — or is excluded, the replica learns from the log as every replica does."
Class {
	#name : #TesseraLeadershipLost,
	#superclass : #Error,
	#escapeSchema : { #tag : #TesseraLeadershipLost, #delivery : #typed, #fields : { #messageText : #immutableText }, #omitting : { #signalContext : nil } },
	#category : 'Tessera-Homes'
}
