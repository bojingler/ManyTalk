"I am what a machine knows of a secure channel once both proofs have verified (TESSERA §6.5.4): the context the two sides agreed on (TesseraChannelContext), the records of the two credentials that opened the channel, this machine's own and its peer's (TesseraCredentialRecord), and this machine's side, 0 the initiator and 1 the responder. The channel stays bound to these two credentials: a rekey changes nothing of me, and a renewed credential opens a channel of its own. isRefusedBy: answers whether a floor just installed ends the channel, by either credential. The peer speaks on the channel in the one role the context names for it (peerRole), whatever others its credential lists. The connection itself is its loop's."
Class {
	#name : #TesseraChannel,
	#superclass : #ValueObject,
	#kind : #value,
	#fields : [ #context, #own, #peer, #side ],
	#equalityKey : [ #context, #own, #peer, #side ],
	#category : 'Tessera-Trust'
}

{ #category : #'instance creation' }
TesseraChannel class >> context: aContext side: aSide own: aRecord peer: anotherRecord [
	^ self basicNew setContext: aContext side: aSide own: aRecord peer: anotherRecord; complete
]

{ #category : #accessing }
TesseraChannel >> context [
	^ context
]

{ #category : #testing }
TesseraChannel >> isRefusedBy: aFloor [
	"Whether aFloor refuses either credential that opened me, on which the machine closes the channel at once and acts on nothing more that came on it (§6.5.4, 'Ending')."
	^ (aFloor refusesCredentialRecord: peer) or: [ aFloor refusesCredentialRecord: own ]
]

{ #category : #testing }
TesseraChannel >> isWithCaller [
	"Whether the peer acts as a caller on this channel, which decides the pool it is counted in (§6.5.4, 'Open channels')."
	^ self peerRole first = 7
]

{ #category : #accessing }
TesseraChannel >> own [
	"The record of the credential under which this machine opened the channel."
	^ own
]

{ #category : #accessing }
TesseraChannel >> ownRole [
	"[role, scope] in which this machine speaks on this channel."
	^ side = 0 ifTrue: [ context initiatorRole ] ifFalse: [ context responderRole ]
]

{ #category : #accessing }
TesseraChannel >> peer [
	"The record of the credential that the peer proved."
	^ peer
]

{ #category : #accessing }
TesseraChannel >> peerRole [
	"[role, scope] in which the peer speaks on this channel (R9.4)."
	^ side = 0 ifTrue: [ context responderRole ] ifFalse: [ context initiatorRole ]
]

{ #category : #initialization }
TesseraChannel >> setContext: aContext side: aSide own: aRecord peer: anotherRecord [
	context := aContext.
	side := aSide.
	own := aRecord.
	peer := anotherRecord
]

{ #category : #accessing }
TesseraChannel >> side [
	"0 where this machine initiated the connection, 1 where it accepted it."
	^ side
]
