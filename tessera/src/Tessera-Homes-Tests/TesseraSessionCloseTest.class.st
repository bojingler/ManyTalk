"Closing a session at one home (TESSERA §1.5 'Closing a session', 'Evidence for closing a session at a home'; §1.4 rule 4; TM4's slice 4d), on TesseraExampleDeployment: the cases of 'Closing a session that a home has not recorded' (L2396–2405) that one home runs. A close on the caller's word alone is refused, of a session issued to another caller or of an ID not yet issued, and records nothing, so that the owner's first request is still admitted; a statement of issuance naming another caller, or a session record naming another caller, makes the close unauthorized; the owner's close on its statement commits SessionClose without a session record, and a key that never ran then answers ClosedSession to a lookup and to an attempt — the façade signals TesseraSessionClosed —, while a completed key keeps its exact result; the identity authority's certification closes a session whoever presents it, and only the session it names. Y and X of the cases are the callers yves and xena."
Class {
	#name : #TesseraSessionCloseTest,
	#superclass : #TestCase,
	#instVars : [ 'deployment', 'yves', 'xena' ],
	#category : 'Tessera-Homes-Tests'
}

{ #category : #helpers }
TesseraSessionCloseTest >> close: aClose [
	^ (deployment home request: #closeSession: with: aClose) observation value
]

{ #category : #helpers }
TesseraSessionCloseTest >> deliver: aSelector session: aSession token: aToken [
	"A sale under aSession's key aToken, delivered raw (submit: or lookUp:), answered with the home's response."
	^ (deployment home request: aSelector with: (deployment attemptFor: aSession token: aToken send: #sellOneFor: withArguments: { aToken })) observation value
]

{ #category : #helpers }
TesseraSessionCloseTest >> revision [
	^ (deployment home request: #revision) observation value
]

{ #category : #helpers }
TesseraSessionCloseTest >> sessionRecords [
	"The home's session records, [sessionId, caller] each, from its checkpoint's content, which crosses as its canonical bytes."
	^ (TesseraTce decode: (deployment home request: #checkpointBytes) observation value) at: 12
]

{ #category : #running }
TesseraSessionCloseTest >> setUp [
	deployment := TesseraExampleDeployment withStock: 3.
	yves := deployment sessionFor: 'yves'.
	xena := deployment sessionFor: 'xena'
]

{ #category : #running }
TesseraSessionCloseTest >> tearDown [
	deployment close
]

{ #category : #tests }
TesseraSessionCloseTest >> testACertificationClosesWhoeverPresentsIt [
	"L2402: the identity authority's certification that S2 is closed at the authority closes S2 at the home whoever presents it, here X; a key of S2 that never ran answers ClosedSession, a completed one its exact result (§1.5: completions remain queryable until they retire)."
	| done certification closed retry gap |
	done := self deliver: #submit: session: yves token: 'order-1'.
	self assert: done isCommitted.
	certification := (deployment authority request: #closeSession:requestedBy: with: yves session with: yves caller) observation value.
	closed := self close: (TesseraSessionClose session: yves session requester: xena caller statement: certification).
	self assert: closed kind equals: #closed.
	retry := self deliver: #submit: session: yves token: 'order-1'.
	self assert: retry isCommitted.
	self assert: retry receipt equals: done receipt.
	gap := self deliver: #lookUp: session: yves token: 'order-2'.
	self assert: gap kind equals: #closedSession
]

{ #category : #tests }
TesseraSessionCloseTest >> testACertificationServesOnlyTheSessionItNames [
	"A certification of one session presented in a close of another is no evidence for it: SessionUnverified, nothing recorded. The authority certifies no session that is open there."
	| certification before refused |
	certification := (deployment authority request: #closeSession:requestedBy: with: xena session with: xena caller) observation value.
	before := self revision.
	refused := self close: (TesseraSessionClose session: yves session requester: nil statement: certification).
	self assert: refused text equals: #SessionUnverified.
	self assert: self revision equals: before.
	self should: [ (deployment authority request: #certificationOf: with: yves session) observation value ] raise: Error
]

{ #category : #tests }
TesseraSessionCloseTest >> testACloseOfAnIdNotYetIssuedIsRefused [
	"L2398: X asks the home to close a session ID above every ID yet issued: refused in the same way; when the authority later issues that ID, the first request under it is admitted."
	| unissued refused later first |
	unissued := xena session + 2.
	refused := self close: (TesseraSessionClose session: unissued requester: xena caller statement: nil).
	self assert: refused text equals: #SessionUnverified.
	deployment sessionFor: 'someone'.
	later := deployment sessionFor: 'zoe'.
	self assert: later session equals: unissued.
	first := self deliver: #submit: session: later token: 'order-1'.
	self assert: first isCommitted
]

{ #category : #tests }
TesseraSessionCloseTest >> testAMalformedCloseIsAnsweredAtOnce [
	"A request to close that names no session by an integer, or carries evidence that is not bytes, is malformed and records nothing."
	| before answer |
	before := self revision.
	answer := self close: (TesseraSessionClose session: 'yves' requester: yves caller statement: nil).
	self assert: answer kind equals: #malformed.
	self assert: self revision equals: before
]

{ #category : #tests }
TesseraSessionCloseTest >> testARecordedSessionIsClosedOnlyByItsCaller [
	"L2400: after Y has committed a request under S3, X asks the home to close S3: unauthorized, on the session record; Y's own close needs no statement."
	| refused closed |
	self assert: (self deliver: #submit: session: yves token: 'order-1') isCommitted.
	refused := self close: (TesseraSessionClose session: yves session requester: xena caller statement: xena closeRequest statement).
	self assert: refused kind equals: #unauthorized.
	closed := self close: (TesseraSessionClose session: yves session requester: yves caller statement: nil).
	self assert: closed kind equals: #closed
]

{ #category : #tests }
TesseraSessionCloseTest >> testAStatementNamingAnotherCallerIsUnauthorized [
	"L2399: X presents Y's statement of issuance with its request to close S: unauthorized, since the statement names another caller; nothing is recorded."
	| before refused |
	before := self revision.
	refused := self close: (TesseraSessionClose session: yves session requester: xena caller statement: yves closeRequest statement).
	self assert: refused kind equals: #unauthorized.
	self assert: self revision equals: before
]

{ #category : #tests }
TesseraSessionCloseTest >> testAnotherCallersCloseOfAnUnrecordedSessionRecordsNothing [
	"L2397: X asks the home to close Y's session S, which the home has not recorded: refused with SessionUnverified, nothing recorded, and Y's first request under S is then admitted."
	| before refused first |
	before := self revision.
	refused := self close: (TesseraSessionClose session: yves session requester: xena caller statement: nil).
	self assert: refused kind equals: #notAdmitted.
	self assert: refused text equals: #SessionUnverified.
	self assert: self revision equals: before.
	first := self deliver: #submit: session: yves token: 'order-1'.
	self assert: first isCommitted
]

{ #category : #tests }
TesseraSessionCloseTest >> testTheCallersCloseOnItsStatement [
	"L2401: Y asks the home to close S and presents the statement: SessionClose is committed, a lookup of a key under S answers ClosedSession, and the home holds no session record for S. A second close changes nothing and answers the first closure. An attempt under S never runs: ClosedSession, and through the façade TesseraSessionClosed (§1.5 'Session lifetime')."
	| closed again lookup attempt var signalled |
	closed := self close: yves closeRequest.
	self assert: closed kind equals: #closed.
	self assert: closed session equals: yves session.
	again := self close: yves closeRequest.
	self assert: again revision equals: closed revision.
	lookup := self deliver: #lookUp: session: yves token: 'order-1'.
	self assert: lookup kind equals: #closedSession.
	self assert: lookup session equals: yves session.
	self assert: (self sessionRecords noneSatisfy: [ :each | each first = yves session ]).
	attempt := self deliver: #submit: session: yves token: 'order-2'.
	self assert: attempt kind equals: #closedSession.
	signalled := false.
	[ deployment reserve: 'order-3' for: yves ] on: TesseraSessionClosed do: [ :e | signalled := true. e return: nil ].
	self assert: signalled.
	self assert: deployment outboxItems isEmpty
]

{ #category : #helpers }
TesseraSessionCloseTest >> coverage [
	"The home's certified coverage and range closures (TesseraHome coverageReport; TM6's slice 6a)."
	^ (deployment home request: #coverageReport) observation value
]

{ #category : #helpers }
TesseraSessionCloseTest >> closedAtTheAuthority: aSession [
	"aSession closed at the identity authority at its caller's request, answered with the authority's certification of the closed run that holds it (type 3)."
	^ (deployment authority request: #closeSession:requestedBy: with: aSession session with: aSession caller) observation value
]

{ #category : #tests }
TesseraSessionCloseTest >> testACertificationOfOneSessionIsARangeOfOne [
	"§1.5 L821 (TM6's slice 6a; v1.6 L2099 puts it in 0a): a certification of one session closes it as the range of one, and the home records [session, session] as certified coverage, one range closure holding the session alone."
	| s closed report |
	s := yves session.
	closed := self close: (TesseraSessionClose session: s requester: xena caller statement: (self closedAtTheAuthority: yves)).
	self assert: closed kind equals: #closed.
	report := self coverage.
	self assert: report first equals: { { s. s } }.
	self assert: report last size equals: 1.
	self assert: (report last first at: 1) equals: { { s. s } }.
	self assert: (report last first at: 2) equals: closed revision
]

{ #category : #tests }
TesseraSessionCloseTest >> testACertifiedRangeClosesSessionsTheHomeNeverSaw [
	"§1.5 'Certified coverage' (TM6's slice 6a): the authority's certification of a range [low, high], presented by anyone with a close of one session of it, closes at the home every session of the range, those it never saw among them; a key of any of them that never ran answers ClosedSession, a completed one its exact result, and the range is the home's certified coverage."
	| zara done low high range closed |
	zara := deployment sessionFor: 'zara'.
	done := self deliver: #submit: session: yves token: 'order-1'.
	self assert: done isCommitted.
	{ yves. xena. zara } do: [ :each | self closedAtTheAuthority: each ].
	low := { yves session. xena session. zara session } inject: yves session into: [ :a :b | a min: b ].
	high := { yves session. xena session. zara session } inject: yves session into: [ :a :b | a max: b ].
	range := (deployment authority request: #certificationFrom:to: with: low with: high) observation value.
	closed := self close: (TesseraSessionClose session: xena session requester: nil statement: range).
	self assert: closed kind equals: #closed.
	self assert: (self deliver: #lookUp: session: zara token: 'z-1') kind equals: #closedSession.
	self assert: (self deliver: #submit: session: xena token: 'x-1') kind equals: #closedSession.
	self assert: (self deliver: #submit: session: yves token: 'order-1') receipt equals: done receipt.
	self assert: (self deliver: #lookUp: session: yves token: 'order-2') kind equals: #closedSession.
	self assert: self coverage first equals: { { low. high } }
]

{ #category : #tests }
TesseraSessionCloseTest >> testARangeLeavesAnEarlierClosureAndTheSameCertificationChangesNothing [
	"§1.5 (TM6's slice 6a): a session the home closed earlier, here at its caller's request once the home recorded it, keeps its closure and its delay when a certified range that holds it closes the rest — the new range closure holds the others alone —; and the same certification presented again changes nothing (§7.3 'Present the same certification again')."
	| first low high range closed revision |
	self assert: (self deliver: #submit: session: yves token: 'order-1') isCommitted.
	first := self close: (TesseraSessionClose session: yves session requester: yves caller statement: nil).
	self assert: first kind equals: #closed.
	{ yves. xena } do: [ :each | self closedAtTheAuthority: each ].
	low := yves session min: xena session.
	high := yves session max: xena session.
	range := (deployment authority request: #certificationFrom:to: with: low with: high) observation value.
	closed := self close: (TesseraSessionClose session: yves session requester: nil statement: range).
	self assert: closed revision equals: first revision.
	self assert: self coverage last size equals: 1.
	self assert: (self coverage last first at: 1) equals: { { xena session. xena session } }.
	revision := self revision.
	self assert: (self close: (TesseraSessionClose session: xena session requester: nil statement: range)) kind equals: #closed.
	self assert: self revision equals: revision
]

{ #category : #tests }
TesseraSessionCloseTest >> testTheAuthorityCertifiesOnlyARangeOfClosedSessions [
	"§1.5 L821, L3242 (TM6's slice 6a): the authority refuses to certify a range that holds a session still open, or an ID it has not issued; a range of closed sessions it certifies, a statement of type 3 naming it."
	| range |
	self closedAtTheAuthority: yves.
	self should: [ (deployment authority request: #certificationFrom:to: with: (yves session min: xena session) with: (yves session max: xena session)) observation value ] raise: Error.
	self should: [ (deployment authority request: #certificationFrom:to: with: yves session with: (yves session max: xena session) + 1) observation value ] raise: Error.
	range := TesseraStatement fromSigned: (deployment authority request: #certificationFrom:to: with: yves session with: yves session) observation value.
	self assert: range statementType equals: 3.
	self assert: range body asArray equals: { yves session. yves session }
]

{ #category : #tests }
TesseraSessionCloseTest >> testCoverageAndRangeClosuresSurviveARecoveryFromACheckpoint [
	"§5.1 (TM6's slice 6a): the range closures and the certified coverage are applied state, in a checkpoint's content (positions 26 and 27): a replica recovered from the checkpoint holds the same, answers ClosedSession for a key of a session the range closed, and has the same state digest."
	| low high range replica |
	{ yves. xena } do: [ :each | self closedAtTheAuthority: each ].
	low := yves session min: xena session.
	high := yves session max: xena session.
	range := (deployment authority request: #certificationFrom:to: with: low with: high) observation value.
	self assert: (self close: (TesseraSessionClose session: xena session requester: nil statement: range)) kind equals: #closed.
	replica := TesseraHome spawnWith: deployment configuration log: deployment log.
	self assert: (replica request: #recoverFrom: with: (deployment home request: #checkpointBytes) observation value) observation value equals: self revision.
	self assert: (replica request: #coverageReport) observation value equals: self coverage.
	self assert: (replica request: #stateDigest) observation value equals: (deployment home request: #stateDigest) observation value
]
