"I am signalled to a caller when no authoritative answer came (TESSERA §1.4, §2.5): no route to the home, a delivery not admitted after the attempts allowed, a malformed or unauthorized request, a read the home could not serve. Nothing is known of the key from me; a caller retries the same key. Where a later delivery may bring an answer I am signalled under the restart #sendAgain, which makes it: e invokeRestart: #sendAgain (TesseraRouter answer:by:)."
Class {
	#name : #TesseraUnavailable,
	#superclass : #Error,
	#escapeSchema : { #tag : #TesseraUnavailable, #delivery : #typed, #fields : { #messageText : #immutableText }, #omitting : { #signalContext : nil } },
	#category : 'Tessera-Requests'
}

{ #category : #restarts }
TesseraUnavailable >> canSendAgain [
	"Whether whoever handles me can choose #sendAgain: I was signalled where the same delivery may be answered later."
	^ self restarts anySatisfy: [ :each | each name == #sendAgain ]
]
