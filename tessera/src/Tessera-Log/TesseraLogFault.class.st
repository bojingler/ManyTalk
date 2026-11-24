"I am signalled when a log replica cannot serve (TESSERA §2.1): an entry whose checksum does not verify, after which the replica stops voting and serving from that storage and is treated as a lost failure domain, or a request to a replica that has stopped. My message names the entry."
Class {
	#name : #TesseraLogFault,
	#superclass : #Error,
	#escapeSchema : { #tag : #TesseraLogFault, #delivery : #typed, #fields : { #messageText : #immutableText }, #omitting : { #signalContext : nil } },
	#category : 'Tessera-Log'
}
