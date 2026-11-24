"I am signalled to a caller when no authoritative answer came (TESSERA §1.4, §2.5): no route to the home, a delivery not admitted after the attempts allowed, a malformed or unauthorized request, a read the home could not serve. Nothing is known of the key from me; a caller retries the same key."
Class {
	#name : #TesseraUnavailable,
	#superclass : #Error,
	#escapeSchema : { #tag : #TesseraUnavailable, #delivery : #typed, #fields : { #messageText : #immutableText }, #omitting : { #signalContext : nil } },
	#category : 'Tessera-Requests'
}
