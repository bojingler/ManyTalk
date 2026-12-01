"I am a consistency fault of a home replica (TESSERA §2.1: 'An unexpected version mismatch is a consistency fault requiring recovery or quarantine'): a committed transition expects a changed object at a version other than the one this replica applied. Signalled inside the transaction that would install the entry, I abort it — nothing half installed —, and the replica quarantines itself (TesseraHome applyThrough:): it applies, leads and serves nothing more until it is rebuilt from its peers. My messageText names the object."
Class {
	#name : #TesseraConsistencyFault,
	#superclass : #Error,
	#escapeSchema : { #tag : #TesseraConsistencyFault, #delivery : #typed, #fields : { #messageText : #immutableText }, #omitting : { #signalContext : nil } },
	#category : 'Tessera-Homes'
}
