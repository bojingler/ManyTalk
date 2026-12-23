"I am a leader's memory of its requests to the identity authority for the certification of closed runs of sessions (TESSERA §1.5 L871; Appendix A L3324; TM6's slice 6c): not applied state, kept by the replica that leads and begun afresh at each term it leads (beginTerm:), since a new leader does not know when the home last asked and asks once at the start of its term, counting from that request. term is the term I was begun for: the port's leader begins me at its election (TesseraHome led), before its readiness, which it takes only for work (TM6's slice 6n: an idle leader under churn never became ready, and so never asked, against L871's 'A home MUST request this certification at the interval'), and its readiness later in the same term keeps what I hold. count is how many sessions the leader closed at the home, outside certified coverage, since the last request (noteClosedOutsideCoverage), reset at every request whatever its answer, so that sessions closed at the home and open at the authority, which no certification covers, do not make it ask again; askedAt is the leader's reading of the last request, nil before the first; outstanding the token of the request whose answer is awaited, one at a time (a token that is not answered is given up at the next interval); pending the certifications received and not yet committed, each { bytes. low. high }, oldest first. isDueAt:every:count: says whether to ask: before the first request, once the interval has passed since the last, or, with no request outstanding, once the count is passed. continueAt: asks for the next page of an answer that says more remain, as part of the same request. keepsCount: true is a broken variant for the tests (§7.3 L2537, L2959): a request does not reset the count, so a home whose closed sessions stay open at the authority asks again at every closure; the case must yield that counterexample. asks counts the requests and their pages, for the reports."
Class {
	#name : #TesseraCertificationAsker,
	#superclass : #IdentityObject,
	#instVars : [ 'count', 'askedAt', 'outstanding', 'nextToken', 'pending', 'asks', 'keepsCount', 'term' ],
	#category : 'Tessera-Homes'
}

{ #category : #'instance creation' }
TesseraCertificationAsker class >> new [
	"A memory with no request made."
	^ self basicNew setKeepsCount: false
]

{ #category : #pending }
TesseraCertificationAsker >> addPending: aCertification [
	"{ bytes. low. high }: a certification received and verified, to be committed."
	pending addLast: aCertification
]

{ #category : #asking }
TesseraCertificationAsker >> answered: aToken [
	"Whether aToken is the request awaited; if so it is awaited no longer. An answer to a request given up, or to an earlier term's, is not."
	(outstanding notNil and: [ outstanding = aToken ]) ifFalse: [ ^ false ].
	outstanding := nil.
	^ true
]

{ #category : #accessing }
TesseraCertificationAsker >> askedAt [
	^ askedAt
]

{ #category : #asking }
TesseraCertificationAsker >> askedAt: aReading [
	"A request made at aReading: the count starts again from it (unless the broken variant keeps it), and its token, answered, is the one awaited."
	askedAt := aReading.
	keepsCount ifFalse: [ count := 0 ].
	^ self nextOutstanding
]

{ #category : #accessing }
TesseraCertificationAsker >> asks [
	^ asks
]

{ #category : #initialization }
TesseraCertificationAsker >> beginTerm [
	"A term this replica leads begins: nothing asked yet in it, nothing counted, nothing awaited or pending; a request is due at once (L871: a new leader asks once when it is ready). The token count and the broken variant stay."
	count := 0.
	askedAt := nil.
	outstanding := nil.
	pending := OrderedCollection new
]

{ #category : #asking }
TesseraCertificationAsker >> continueAt: aReading [
	"The next page of the request whose answer said more remain: a new token awaited, the count and the reading of the request unchanged."
	^ self nextOutstanding
]

{ #category : #accessing }
TesseraCertificationAsker >> count [
	^ count
]

{ #category : #pending }
TesseraCertificationAsker >> hasPending [
	^ pending notEmpty
]

{ #category : #asking }
TesseraCertificationAsker >> isDueAt: aReading every: someMicros count: aCount [
	"Whether to ask now: before the first request of the term; once someMicros have passed on the leader's clock since the last, an outstanding request then given up; or, with none outstanding, once more than aCount sessions have been closed outside coverage since the last (§1.5 L871; Appendix A L3324)."
	askedAt isNil ifTrue: [ ^ true ].
	aReading - askedAt >= someMicros ifTrue: [ ^ true ].
	outstanding notNil ifTrue: [ ^ false ].
	^ count > aCount
]

{ #category : #testing }
TesseraCertificationAsker >> keepsCount: aBoolean [
	"The broken variant of §7.3 L2537 when aBoolean is true: a request does not reset the count."
	keepsCount := aBoolean
]

{ #category : #private }
TesseraCertificationAsker >> nextOutstanding [
	nextToken := nextToken + 1.
	asks := asks + 1.
	outstanding := nextToken.
	^ outstanding
]

{ #category : #counting }
TesseraCertificationAsker >> noteClosedOutsideCoverage [
	"The leader closed a session at the home that the certified coverage does not hold (a caller's close, SCL kind 1)."
	count := count + 1
]

{ #category : #accessing }
TesseraCertificationAsker >> outstanding [
	^ outstanding
]

{ #category : #pending }
TesseraCertificationAsker >> putBack: someCertifications [
	"Certifications not committed (the store had no room): they are pending again, ahead of any received since."
	pending := (OrderedCollection withAll: someCertifications) , pending
]

{ #category : #initialization }
TesseraCertificationAsker >> setKeepsCount: aBoolean [
	keepsCount := aBoolean.
	nextToken := 0.
	asks := 0.
	self beginTerm
]

{ #category : #pending }
TesseraCertificationAsker >> takePending [
	"The certifications to commit, oldest first; none are pending after."
	| taken |
	taken := pending asArray.
	pending := OrderedCollection new.
	^ taken
]

{ #category : #initialization }
TesseraCertificationAsker >> beginTerm: aTerm [
	"The term aTerm that this replica leads begins for me, at its election or at its readiness, whichever comes first (TesseraHome led, ensureReady): unless I was begun for aTerm already, nothing asked yet in it, nothing counted, nothing awaited or pending (beginTerm), and a request is due at once (L871: a new leader asks once at the start of its term)."
	term = aTerm ifTrue: [ ^ self ].
	self beginTerm.
	term := aTerm
]

{ #category : #accessing }
TesseraCertificationAsker >> term [
	"The term I was begun for (beginTerm:), nil before any."
	^ term
]
