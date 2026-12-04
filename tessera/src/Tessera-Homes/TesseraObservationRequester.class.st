"I am a staging home's leader's record of its requests for observations of publication (TESSERA §2.3, 'Observations of publication'; §1.2 rule 5; TM5's slice 5e2), leader memory as the attempt queue that keeps me is: never logged, checkpointed or moved, and losing me loses no information.

At most one request is outstanding to each other home (§2.3, 'One request at a time'): outstanding maps the home to { token. oids }, the token the queue's (nextToken), so that it orders the request among the passes of the stagings — an answer serves only a staging whose first pass began before the request was sent, whose token is lower (§1.2 rule 5: 'whose request the staging home's leader sent after the attempt's staging began') —, and oids what it named. A request is ended by its answer (end:) or by its channel closing (close:), and is never resent for time. sent, answered and closed count them, and records keeps the last 256 requests sent, { token. home. OIDs named. attempts named }, from which a run reports the rounds (§2.3, 'Rounds'). report answers { sent. answered. closed }."
Class {
	#name : #TesseraObservationRequester,
	#superclass : #IdentityObject,
	#instVars : [ 'outstanding', 'sent', 'answered', 'closed', 'records' ],
	#category : 'Tessera-Homes'
}

{ #category : #'instance creation' }
TesseraObservationRequester class >> empty [
	^ self new setEmpty
]

{ #category : #requests }
TesseraObservationRequester >> close: aToken [
	"The channel of the request outstanding under aToken closed — a redirect, a crash of the home's leader —: answers { home. token. oids }, no longer outstanding, so that the next request may be sent, or nil where none is."
	| request |
	request := self requestOfToken: aToken.
	request ifNil: [ ^ nil ].
	outstanding removeKey: request first.
	closed := closed + 1.
	^ request
]

{ #category : #requests }
TesseraObservationRequester >> end: aToken [
	"The request outstanding under aToken was answered: answers { home. token. oids }, no longer outstanding, or nil where none is."
	| request |
	request := self requestOfToken: aToken.
	request ifNil: [ ^ nil ].
	outstanding removeKey: request first.
	answered := answered + 1.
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
	"A request naming someOids, of aCount attempts, sent to aHome under aToken."
	sent := sent + 1.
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
	records := OrderedCollection new
]

{ #category : #requests }
TesseraObservationRequester >> abandonAll [
	"The leader that sent my requests no longer leads: the stagings they served are gone, and an answer to one finds no request outstanding and is discarded (§2.3: a request is abandoned when the home's leadership changes)."
	outstanding := Dictionary new
]
