"TesseraGroupTest's cases, the decisive test of §8 among them, again with voters that send each entry once, as a node's voter does (TesseraWorld sendEntriesOnce; TM7's slice 7p), over the simulated network, which loses messages, exchanges them and tells nobody: what went missing is found by the next heartbeat's refusal."
Class {
	#name : #TesseraGroupOfEntriesSentOnceTest,
	#superclass : #TesseraGroupTest,
	#category : 'Tessera-Simulation-Tests'
}

{ #category : #helpers }
TesseraGroupOfEntriesSentOnceTest >> prepareWorld [
	super prepareWorld.
	self assert: (self ask: #sendEntriesOnce) equals: #set
]
