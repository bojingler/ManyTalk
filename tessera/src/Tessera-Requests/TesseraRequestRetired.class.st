"I am signalled when a request ID's completion was retired (TESSERA §1.4, RetiredRequest(id, disposition); §1.5): the request ran once, and committed or was rejected as my message says (WasCommitted, WasRejected), but its result is discarded and no retry can bring it back; it will never run again under that ID."
Class {
	#name : #TesseraRequestRetired,
	#superclass : #Error,
	#escapeSchema : { #tag : #TesseraRequestRetired, #delivery : #typed, #fields : { #messageText : #immutableText }, #omitting : { #signalContext : nil } },
	#category : 'Tessera-Requests'
}
