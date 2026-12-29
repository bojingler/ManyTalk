"I am signalled to a caller when no authoritative answer came (TESSERA §1.4, §2.5): no route to the home, a delivery not admitted after the attempts allowed, a malformed or unauthorized request, a read the home could not serve. Nothing is known of the key from me; a caller retries the same key. Where a later delivery may bring an answer I am signalled under the restart #sendAgain, which makes it: e invokeRestart: #sendAgain (TesseraRouter answer:by:repeating:). canSendAgain says whether I was: a handler runs on top of the signal that it handles, so that I may see the restart of another request, for which that one was signalled."
Class {
	#name : #TesseraUnavailable,
	#superclass : #Error,
	#instVars : [ 'offered' ],
	#escapeSchema : { #tag : #TesseraUnavailable, #delivery : #typed, #fields : { #messageText : #immutableText }, #omitting : { #signalContext : nil, #offered : nil } },
	#category : 'Tessera-Requests'
}

{ #category : #'instance creation' }
TesseraUnavailable class >> for: aResponse [
	"One, not signalled yet, that says what a home answered in place of an answer."
	^ self new
		messageText: (aResponse kind = #notAdmitted
			ifTrue: [ 'not admitted: ' , aResponse text ]
			ifFalse: [ 'the home answered ' , aResponse printString ]);
		yourself
]

{ #category : #restarts }
TesseraUnavailable >> offerToSendAgain [
	"I am about to be signalled under the restart #sendAgain of my own request."
	offered := true
]

{ #category : #restarts }
TesseraUnavailable >> canSendAgain [
	"Whether whoever handles me can choose #sendAgain, and the request for which I was signalled is delivered once more. False where the same delivery would not be answered later either, in another process than the one that asked, and once my handler has ended."
	offered == true ifFalse: [ ^ false ].
	^ [ self hasRestart: #sendAgain ] on: CannotReturn do: [ :e | e return: false ]
]
