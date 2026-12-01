"I am the crash of a home replica's process at a crash point a simulated run armed (the TESSERA session's TM2 world design; TESSERA §2.2's required crash case, §7.3): signalled where the home checks the point, inside the transaction that installs an entry or elsewhere, I abort what the transaction did — nothing half installed — and end the turn without a reply; the replica's process is gone, and its node recovers by replay from what its store acknowledged. My messageText names the point."
Class {
	#name : #TesseraCrash,
	#superclass : #Error,
	#escapeSchema : { #tag : #TesseraCrash, #delivery : #typed, #fields : { #messageText : #immutableText }, #omitting : { #signalContext : nil } },
	#category : 'Tessera-Homes'
}
