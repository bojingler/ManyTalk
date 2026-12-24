"I am the answer of a lookup at the identity authority (TESSERA §1.2 rule 5, 'An OID that no home holds'; TM5's slice 5e4a), a value that a machine in the role of identity authority sends to a staging home's leader: for each OID the lookup named, the record of the reservation whose range holds it, { home. low. high }, read from the authority's committed state after the lookup arrived, or nil where no reserved range holds it (TesseraAuthority rangeOfOid:; TESSERA v1.6, slice 5m: the range comes with the home, so that the leader caches it, L452). In Phase 0 the authority answers itself and names no revision; from Phase 1 an observation at the authority home answers, and its revision would be named.

answers is { oid. range or nil } for each OID named, in the lookup's order (homeOf: and rangeOf: read it); peer is what the leader's machine keeps of the credential of the machine that answered, as their channel proved it (TesseraCredentialRecord), which the leader accepts only in the role of identity authority (role 2) and under its floor (TesseraHome isLookupAnswer:; L2291: an answer from any other machine is refused, and no fact staged from it). An answer of nil is staged as the fact { #answered. #noRange. the staging home. nil } at one fact charge (TesseraStaging lookedUp:home:ownHome:record:), on which a send or a flag test is Rejected(NotYetPublished) naming the OID, the turn's own home and the revision of its applied state at the serialization point, unless that state then holds a range containing the OID (L455); an answer naming a home puts the OID back to be fetched from that home, and the leader caches its range (TesseraRangeCache). The leader keeps the record of what answered, the credential's identity and epoch, with the answer and with the cached range, and drops both when a raised floor refuses that credential (TesseraHome raiseFloor:; slice 5e4b, L2290; L464)."
Class {
	#name : #TesseraLookupAnswer,
	#superclass : #ValueObject,
	#kind : #value,
	#fields : [ #answers, #peer ],
	#equalityKey : [ #answers, #peer ],
	#category : 'Tessera-Homes'
}

{ #category : #accessing }
TesseraLookupAnswer >> answers [
	^ answers
]

{ #category : #accessing }
TesseraLookupAnswer >> homeOf: anOid [
	"The home the answer gives for an OID it names, nil where no reserved range holds it or where it does not name the OID (includes: tells which)."
	^ (self rangeOf: anOid) ifNotNil: [ :range | range first ]
]

{ #category : #accessing }
TesseraLookupAnswer >> includes: anOid [
	^ answers anySatisfy: [ :each | each first = anOid ]
]

{ #category : #accessing }
TesseraLookupAnswer >> kind [
	"As a response's kind, so that a caller's history names what it received."
	^ #lookedUp
]

{ #category : #accessing }
TesseraLookupAnswer >> rangeOf: anOid [
	"The record of the reservation the answer gives for an OID it names, { home. low. high }, nil where no reserved range holds it or where it does not name the OID (TESSERA v1.6, slice 5m)."
	^ (answers detect: [ :each | each first = anOid ] ifNone: [ ^ nil ]) last
]

{ #category : #'instance creation' }
TesseraLookupAnswer class >> answers: somePairs peer: aCredentialRecord [
	^ self basicNew
		setAnswers: (somePairs asArray collect: [ :each | each asArray asReadOnlyCopy ]) asReadOnlyCopy peer: aCredentialRecord;
		complete
]

{ #category : #accessing }
TesseraLookupAnswer >> peer [
	"What the stager's machine keeps of the credential of the machine that answered (TesseraCredentialRecord), as the channel proved it."
	^ peer
]

{ #category : #private }
TesseraLookupAnswer >> setAnswers: somePairs peer: aCredentialRecord [
	answers := somePairs.
	peer := aCredentialRecord
]
