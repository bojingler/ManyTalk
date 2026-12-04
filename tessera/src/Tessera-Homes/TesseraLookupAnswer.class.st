"I am the answer of a lookup at the identity authority (TESSERA §1.2 rule 5, 'An OID that no home holds'; TM5's slice 5e4a), a value that a machine in the role of identity authority sends to a staging home's leader: for each OID the lookup named, the home whose reserved range holds it, read from the authority's committed state after the lookup arrived, or nil where no reserved range holds it (TesseraAuthority homeOfOid:). In Phase 0 the authority answers itself and names no revision; from Phase 1 an observation at the authority home answers, and its revision would be named.

answers is { oid. home or nil } for each OID named, in the lookup's order; credential is the signed credential of the machine that answered, which the leader accepts only in the role of identity authority (role 2) and under its floor (TesseraHome isLookupAnswer:; L2280: an answer from any other machine is refused, and no fact staged from it). An answer of nil is staged as the fact { #answered. #noRange. the staging home. nil } at one fact charge (TesseraStaging lookedUp:home:ownHome:record:), on which a send or a flag test is Rejected(NotYetPublished) naming the OID, the turn's own home and its revision; an answer naming a home puts the OID back to be fetched from that home. The leader keeps the record of what answered, the credential's identity and epoch, with the answer, and drops the answer when a raised floor refuses that credential (TesseraHome raiseFloor:; slice 5e4b, L2279)."
Class {
	#name : #TesseraLookupAnswer,
	#superclass : #ValueObject,
	#kind : #value,
	#fields : [ #answers, #credential ],
	#equalityKey : [ #answers, #credential ],
	#category : 'Tessera-Homes'
}

{ #category : #'instance creation' }
TesseraLookupAnswer class >> answers: somePairs credential: someCredentialBytes [
	^ self basicNew
		setAnswers: (somePairs asArray collect: [ :each | each asArray asReadOnlyCopy ]) asReadOnlyCopy credential: someCredentialBytes;
		complete
]

{ #category : #accessing }
TesseraLookupAnswer >> answers [
	^ answers
]

{ #category : #accessing }
TesseraLookupAnswer >> credential [
	^ credential
]

{ #category : #accessing }
TesseraLookupAnswer >> homeOf: anOid [
	"The home the answer gives for an OID it names, nil where no reserved range holds it or where it does not name the OID (includes: tells which)."
	^ (answers detect: [ :each | each first = anOid ] ifNone: [ ^ nil ]) last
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

{ #category : #private }
TesseraLookupAnswer >> setAnswers: somePairs credential: someCredentialBytes [
	answers := somePairs.
	credential := someCredentialBytes
]

{ #category : #copying }
TesseraLookupAnswer >> withCredential: someCredentialBytes [
	"A copy of this answer carrying the signed credential of the machine that answered, as the answer travels to the stager (TesseraWorld lookedUp:)."
	^ self class answers: answers credential: someCredentialBytes
]
