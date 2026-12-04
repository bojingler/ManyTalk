"I am a staging home's leader's record of its requests for observations of publication (TESSERA §2.3, 'Observations of publication'; §1.2 rule 5; TM5's slice 5e2) and of its lookups at the identity authority (rule 5, 'An OID that no home holds'; TM5's slice 5e4a), leader memory as the attempt queue that keeps me is: never logged, checkpointed or moved, and losing me loses no information.

At most one request is outstanding to each other home (§2.3, 'One request at a time'), and one lookup at the authority, under the destination #authority (rule 5, 'The lookup': 'Lookups are sent as requests for observations are'): outstanding maps the destination to { token. oids }, the token the queue's (nextToken), so that it orders the request among the passes of the stagings — an answer serves only a staging whose first pass began before the request was sent, whose token is lower (§1.2 rule 5: 'whose request the staging home's leader sent after the attempt's staging began') —, and oids what it named. A request is ended by its answer (end:) or by its channel closing, or by an answer that is refused (close:), and is never resent for time. sent, answered and closed count the requests for observations, lookupsSent, lookupsAnswered and lookupsClosed the lookups, apart (TM5's slice 5e4b), and records keeps the last 256 requests and lookups sent, { token. home or #authority. OIDs named. attempts named }, from which a run reports the rounds (§2.3, 'Rounds'). report answers { sent. answered. closed }, lookupReport { lookupsSent. lookupsAnswered. lookupsClosed }.

The records of answers (rule 5, 'Records of answers'; §7.2 L2281; TM5's slice 5e4b): answers keeps the last 256 answers that verified, each { token. home or #authority. credential identity. epoch. position } — the credential and epoch of the machine that answered, the home's leader or the authority, and the revision an observation gave, nil for a lookup, which gives none in Phase 0 (noteAnswerFrom:token:record:, answerRecords)."
Class {
	#name : #TesseraObservationRequester,
	#superclass : #IdentityObject,
	#instVars : [ 'outstanding', 'sent', 'answered', 'closed', 'records', 'lookupsSent', 'lookupsAnswered', 'lookupsClosed', 'answers' ],
	#category : 'Tessera-Homes'
}

{ #category : #'instance creation' }
TesseraObservationRequester class >> empty [
	^ self new setEmpty
]

{ #category : #requests }
TesseraObservationRequester >> close: aToken [
	"The channel of the request outstanding under aToken closed — a redirect, a crash of the home's leader —, or its answer was refused: answers { home. token. oids }, no longer outstanding, so that the next request may be sent, or nil where none is; a lookup is counted apart (TM5's slice 5e4b)."
	| request |
	request := self requestOfToken: aToken.
	request ifNil: [ ^ nil ].
	outstanding removeKey: request first.
	request first = #authority
		ifTrue: [ lookupsClosed := lookupsClosed + 1 ]
		ifFalse: [ closed := closed + 1 ].
	^ request
]

{ #category : #requests }
TesseraObservationRequester >> end: aToken [
	"The request outstanding under aToken was answered: answers { home. token. oids }, no longer outstanding, or nil where none is; a lookup is counted apart (TM5's slice 5e4b)."
	| request |
	request := self requestOfToken: aToken.
	request ifNil: [ ^ nil ].
	outstanding removeKey: request first.
	request first = #authority
		ifTrue: [ lookupsAnswered := lookupsAnswered + 1 ]
		ifFalse: [ answered := answered + 1 ].
	^ request
]

{ #category : #requests }
TesseraObservationRequester >> isOutstanding: aHome [
	^ outstanding includesKey: aHome
]

{ #category : #reporting }
TesseraObservationRequester >> report [
	^ { sent. answered. closed } asReadOnlyCopy
]

{ #category : #requests }
TesseraObservationRequester >> requestOfToken: aToken [
	"{ home. token. oids } of the request outstanding under aToken, or nil."
	outstanding keysAndValuesDo: [ :home :request | request first = aToken ifTrue: [ ^ { home. request first. request last } asReadOnlyCopy ] ].
	^ nil
]

{ #category : #reporting }
TesseraObservationRequester >> requestRecords [
	^ records asArray asReadOnlyCopy
]

{ #category : #requests }
TesseraObservationRequester >> send: someOids to: aHome token: aToken attempts: aCount [
	"A request naming someOids, of aCount attempts, sent to aHome under aToken, a lookup at the identity authority where aHome is #authority, counted apart (TM5's slice 5e4b)."
	aHome = #authority
		ifTrue: [ lookupsSent := lookupsSent + 1 ]
		ifFalse: [ sent := sent + 1 ].
	outstanding at: aHome put: { aToken. someOids asArray asReadOnlyCopy } asReadOnlyCopy.
	records add: { aToken. aHome. someOids size. aCount } asReadOnlyCopy.
	records size > 256 ifTrue: [ records removeFirst ]
]

{ #category : #private }
TesseraObservationRequester >> setEmpty [
	outstanding := Dictionary new.
	sent := 0.
	answered := 0.
	closed := 0.
	lookupsSent := 0.
	lookupsAnswered := 0.
	lookupsClosed := 0.
	records := OrderedCollection new.
	answers := OrderedCollection new
]

{ #category : #requests }
TesseraObservationRequester >> abandonAll [
	"The leader that sent my requests no longer leads: the stagings they served are gone, and an answer to one finds no request outstanding and is discarded (§2.3: a request is abandoned when the home's leadership changes)."
	outstanding := Dictionary new
]

{ #category : #reporting }
TesseraObservationRequester >> lookupReport [
	"{ lookupsSent. lookupsAnswered. lookupsClosed }: the lookups at the identity authority, counted apart from the requests for observations (report; TM5's slice 5e4b)."
	^ { lookupsSent. lookupsAnswered. lookupsClosed } asReadOnlyCopy
]

{ #category : #reporting }
TesseraObservationRequester >> noteAnswerFrom: aDestination token: aToken record: aVerificationRecord [
	"Keep the record of an answer that verified, of the request or lookup sent to aDestination under aToken, among the last 256: { token. home or #authority. credential identity. epoch. position } (§1.2 rule 5, 'Records of answers': 'the credential identity and epoch of the machine that answered … and the lineage, timeline, and position that the answer gave'; §7.2 L2281; TM5's slice 5e4b)."
	answers add: { aToken. aDestination. aVerificationRecord credential. aVerificationRecord epoch. aVerificationRecord position } asReadOnlyCopy.
	answers size > 256 ifTrue: [ answers removeFirst ]
]

{ #category : #reporting }
TesseraObservationRequester >> answerRecords [
	"The records of the last 256 answers that verified, in the order they arrived, each { token. home or #authority. credential identity. epoch. position } (noteAnswerFrom:token:record:; TM5's slice 5e4b)."
	^ answers asArray asReadOnlyCopy
]
