"I am signalled when a node's store refuses a write before effect: a writer that is not the one attached (a second process acting as the same voter, outside the fault budget, TESSERA §2.1), or a write past the store's quota (§2.4). My messageText says which."
Class {
	#name : #TesseraStoreRefused,
	#superclass : #Error,
	#escapeSchema : { #tag : #TesseraStoreRefused, #delivery : #typed, #fields : { #messageText : #immutableText }, #omitting : { #signalContext : nil } },
	#category : 'Tessera-Simulation'
}
