"I am a staging home's leader's record of its requests for observations of publication (TESSERA §2.3, 'Observations of publication'; §1.2 rule 5; TM5's slice 5e2) and of its lookups at the identity authority (rule 5, 'An OID that no home holds'; TM5's slice 5e4a), leader memory as the attempt queue that keeps me is: never logged, checkpointed or moved, and losing me loses no information.

At most one request is outstanding to each other home (§2.3, 'One request at a time'), and one lookup at the authority, under the destination #authority (rule 5, 'The lookup': 'Lookups are sent as requests for observations are'): outstanding maps the destination to { token. oids }, the token the queue's (nextToken), so that it orders the request among the passes of the stagings — an answer serves only a staging whose first pass began before the request was sent, whose token is lower (§1.2 rule 5: 'whose request the staging home's leader sent after the attempt's staging began') —, and oids what it named. A request is ended by its answer (end:at:awaiting:) or by its channel closing, or by an answer that is refused (close:), and is never resent for time. sent, answered and closed count the requests for observations, lookupsSent, lookupsAnswered and lookupsClosed the lookups, apart (TM5's slice 5e4b). report answers { sent. answered. closed }, lookupReport { lookupsSent. lookupsAnswered. lookupsClosed }.

The records of requests (§2.3, 'What a request names', 'The first request, and the next at once', 'Rounds are bounded'; §7.2 L2291-L2294; TM5's slice 5e5b): records keeps the last 256 requests and lookups sent, each { token. home or #authority. OIDs named. named. left. sent. answered. awaiting } (send:to:token:named:left:at:, requestRecords). named are the attempts it named, in the order of their positions, each { key digest. OIDs it awaits. of them named. token of its first pass }; left those that awaited and that it did not name, each { key digest. OIDs it awaits }; sent the leader's timer's reading when it was sent, answered when its answer came, and awaiting how many OIDs the stagings still awaited from its destination once that answer had served them, both nil until an answer that verified came (end:at:awaiting:). From them a run reports what each request named, that it named whole attempts in the order of positions and as many as fit, that none named an attempt whose staging began after it was sent, that each followed the answer to the one before at once where something was still awaited after it, and the round in which each attempt was named: one more than the requests that left it.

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

{ #category : #requests }
TesseraObservationRequester >> send: someOids to: aHome token: aToken named: someNamed left: someLeft at: aReading [
	"A request naming someOids sent to aHome under aToken at aReading of the leader's monotonic timer, a lookup at the identity authority where aHome is #authority, counted apart (TM5's slice 5e4b). someNamed are the attempts it names, in the order of their positions, each { key digest. OIDs it awaits. of them named here. token of its first pass }, and someLeft those that awaited and that it does not name, each { key digest. OIDs it awaits } (TesseraHome oidsAwaitedBy:; §2.3, 'What a request names'; TM5's slice 5e5b): its record keeps both, and once its answer comes the answer's time and what was still awaited after it (end:at:awaiting:)."
	aHome = #authority
		ifTrue: [ lookupsSent := lookupsSent + 1 ]
		ifFalse: [ sent := sent + 1 ].
	outstanding at: aHome put: { aToken. someOids asArray asReadOnlyCopy } asReadOnlyCopy.
	records add: { aToken. aHome. someOids size. someNamed. someLeft. aReading. nil. nil } asReadOnlyCopy.
	records size > 256 ifTrue: [ records removeFirst ]
]

{ #category : #requests }
TesseraObservationRequester >> end: aToken at: aReading awaiting: aCount [
	"The request outstanding under aToken was answered at aReading of the leader's monotonic timer, after which the stagings still awaited aCount OIDs from its destination: answers { home. token. oids }, no longer outstanding, or nil where none is; a lookup is counted apart (TM5's slice 5e4b). Its record keeps both, from which a run reports that the next request followed the answer at once wherever something was still awaited (§2.3, 'The first request, and the next at once'; TM5's slice 5e5b)."
	| request |
	request := self requestOfToken: aToken.
	request ifNil: [ ^ nil ].
	outstanding removeKey: request first.
	request first = #authority
		ifTrue: [ lookupsAnswered := lookupsAnswered + 1 ]
		ifFalse: [ answered := answered + 1 ].
	records keysAndValuesDo: [ :index :each |
		each first = aToken ifTrue: [ records at: index put: ((each copyFrom: 1 to: 6) , { aReading. aCount }) asReadOnlyCopy ] ].
	^ request
]
