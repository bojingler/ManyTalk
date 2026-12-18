"A home asking the identity authority for certification, on a simulated group of three under leases (TESSERA §1.5 L871; Appendix A L3320; §7.3 steps 10 and 11, L2531–L2532, and 'Closed at the home, open at the authority', L2535; L2400; TM6's slice 6c). As a gate run may, the case scales the request's interval to 120 seconds and its count to 3 (decision T64), which it reports here. alice's and bob's sessions, issued in setUp and left open at the authority, split the runs below the sessions each case closes."
Class {
	#name : #TesseraCertificationTest,
	#superclass : #TesseraGroupCase,
	#category : 'Tessera-Simulation-Tests'
}

{ #category : #helpers }
TesseraCertificationTest >> certifiedEvents [
	"The authority's answers to the home's requests, as the world's authority traffic noted them: { time. #certified. node. home. bodies } each."
	^ (self ask: #authorityLog) select: [ :each | (each at: 2) = #certified ]
]

{ #category : #helpers }
TesseraCertificationTest >> closeAtTheAuthority: aSession [
	^ (authority request: #closeSession:requestedBy: with: aSession session with: aSession caller) observation value
]

{ #category : #helpers }
TesseraCertificationTest >> closeAtTheHome: aSession [
	"aSession closed at the home at its caller's request, after a sale under it so that the home records it — committed, or recorded as rejected once the stock is sold —; answers { session. the revision of its closure }."
	| sale closed |
	sale := self submit: (self attempt: #sellOneFor: with: { 'sale-' , aSession session printString } token: 'sale-' , aSession session printString session: aSession attempt: 1) at: self leader.
	self assert: (sale isCommitted or: [ sale isRejected ]).
	closed := self close: (TesseraSessionClose session: aSession session requester: aSession caller statement: nil) at: self leader.
	self assert: closed kind equals: #closed.
	^ { aSession session. closed revision }
]

{ #category : #running }
TesseraCertificationTest >> configure: aConfiguration [
	"A request for certification at least every 120 seconds, and at once past 3 sessions closed at the home outside coverage since the last (Appendix A L3320: 6 hours and 1,024; a gate run scales them and reports them). The gate run apart from the suites, gateRunAtTheProfilesCount, runs at Appendix A's own interval and count (decision T64)."
	testSelector = #gateRunAtTheProfilesCount ifTrue: [
		^ aConfiguration withCertificationEvery: TesseraProfile certificationIntervalMicros count: TesseraProfile certificationCount ].
	^ aConfiguration withCertificationEvery: 120000000 count: 3
]

{ #category : #helpers }
TesseraCertificationTest >> coverage [
	"The leader's certified coverage and range closures (TesseraHome coverageReport)."
	^ (self home request: #coverageReport) observation value
]

{ #category : #helpers }
TesseraCertificationTest >> home [
	"The leader's replica of the case's home."
	^ self homeOf: self leader
]

{ #category : #helpers }
TesseraCertificationTest >> newSession: aName [
	^ TesseraSession issuedBy: authority to: aName utf8Encoded
]

{ #category : #helpers }
TesseraCertificationTest >> report [
	"The leader's record of its requests for certification { asks. count. askedAt. outstanding } (TesseraHome certificationReport)."
	^ (self home request: #certificationReport) observation value
]

{ #category : #tests }
TesseraCertificationTest >> testALeaderAsksOnceWhenReadyAndAgainAtItsInterval [
	"L871: a new leader asks once when it is ready; then at least once every interval (Appendix A L3320, scaled to 120 s), with nothing closed meanwhile."
	| first |
	first := self report first.
	self assert: first >= 1 description: 'the leader asked when it became ready'.
	self assert: self certifiedEvents notEmpty.
	self runFor: 60000.
	self assert: self report first = first description: 'not before the interval'.
	self runFor: 70000.
	self assert: self report first = (first + 1) description: 'again at the interval'
]

{ #category : #tests }
TesseraCertificationTest >> testARunClosedOneByOneIsRecordedAsCoverageOnceTheCountIsPassed [
	"§7.3 step 10 (L2531), its core: four sessions, past the count of 3, closed one by one at the home at their callers' requests and closed at the authority too, none of those certifications presented: the count makes the home ask; it records the run as certified coverage although the closure closes no session, each session keeping the revision of its own closure, and the count clears; the home does not ask early again."
	| sessions asks closures closed |
	sessions := (1 to: 4) collect: [ :each | self newSession: 'caller-' , each printString ].
	sessions do: [ :each | self closeAtTheAuthority: each ].
	asks := self report first.
	closures := sessions collect: [ :each | self closeAtTheHome: each ].
	self runFor: 2000.
	self assert: self report first = (asks + 1) description: 'one request, past the count'.
	self assert: (self report at: 2) equals: 0.
	self assert: self coverage first equals: { { sessions first session. sessions last session } }.
	self assert: self coverage last isEmpty description: 'the closure closes no session'.
	closed := (TesseraTce decode: ((self home request: #checkpointBytes) observation value)) at: 19.
	closures do: [ :each |
		self assert: ((closed detect: [ :entry | entry first = each first ]) at: 2) equals: each last ].
	self runFor: 2000.
	self assert: self report first = (asks + 1) description: 'no early request again'
]

{ #category : #tests }
TesseraCertificationTest >> testAnExpiredSessionTheHomeNeverSawIsClosedThereWithNoRelay [
	"L2400, §7.3 step 11 (L2532): a session the home never saw expires at the authority (T_session scaled to 60 s); no caller relays anything, and the home's next request at its interval closes it there: a key of it that never ran answers ClosedSession. While the authority is down its requests are refused and nothing is committed; after its restart the next interval's request is answered."
	| zed var answer |
	(authority request: #sessionLifetime: with: 60000000) observation value.
	zed := self newSession: 'zed'.
	self runFor: 70000.
	(authority request: #closeExpiredAt: with: self now * 1000) observation value.
	self assert: ((authority request: #stateOfSession: with: zed session) observation value) equals: #closed.
	self fault: { #authority. #stop } asReadOnlyCopy.
	self runFor: 60000.
	self assert: ((self ask: #authorityLog) anySatisfy: [ :each | (each at: 2) = #certificationRefused ]) description: 'refused while the authority is down'.
	self deny: ((self coverage first) anySatisfy: [ :each | zed session between: each first and: each last ]).
	self fault: { #authority. #start } asReadOnlyCopy.
	self runFor: 130000.
	self assert: ((self coverage first) anySatisfy: [ :each | zed session between: each first and: each last ]) description: 'covered at the next interval'.
	answer := self lookUp: (self attempt: #sellOneFor: with: #('z-1') token: 'z-1' session: zed attempt: 1) at: self leader.
	self assert: answer kind equals: #closedSession
]

{ #category : #tests }
TesseraCertificationTest >> testSessionsClosedAtTheHomeAndOpenAtTheAuthorityAreAskedForOnce [
	"§7.3 L2535: four sessions closed at the home at their callers' requests and left open at the authority make the home ask once; the authority certifies none, and the home records no coverage; a further closure does not make it ask again, while the broken variant that keeps the count asks at every closure (L2955); once the sessions close at the authority, the next interval's request covers them."
	| sessions asks extra more |
	sessions := (1 to: 4) collect: [ :each | self newSession: 'caller-' , each printString ].
	asks := self report first.
	sessions do: [ :each | self closeAtTheHome: each ].
	self runFor: 2000.
	self assert: self report first equals: asks + 1.
	self assert: self coverage first isEmpty.
	extra := self newSession: 'caller-5'.
	self closeAtTheHome: extra.
	self runFor: 2000.
	self assert: self report first = (asks + 1) description: 'the count runs from the last request'.
	(self home request: #keepCertificationCount: with: true) observation value.
	more := (6 to: 9) collect: [ :each | self newSession: 'caller-' , each printString ].
	more do: [ :each | self closeAtTheHome: each ].
	self runFor: 2000.
	self assert: self report first > (asks + 2) description: 'the broken variant asks again at the closures'.
	(self home request: #keepCertificationCount: with: false) observation value.
	(sessions , { extra } , more) do: [ :each | self closeAtTheAuthority: each ].
	self runFor: 130000.
	self assert: self coverage first equals: { { sessions first session. more last session } }
]

{ #category : #'gate runs' }
TesseraCertificationTest >> gateRunAtTheProfilesCount [
	"§7.3 step 10 (L2531) at Appendix A's count of 1,024 and interval of 6 hours (L3320), the run decision T64 asks for apart from the suites, whose step budget it passes (TM6's slice 6z): 1,025 sessions, closed at the authority and then one by one at the home at their callers' requests, none of those certifications presented, make the home ask once, past the count, and record the run as certified coverage; the count clears, and the home does not ask early again. Run apart from the suites: (TesseraCertificationTest selector: #gateRunAtTheProfilesCount) setUp; gateRunAtTheProfilesCount, then tearDown. Answers { the requests before the closures. the requests after them. the requests 2 s later. the count after. the coverage's runs. the sessions. the microseconds it took }."
	| count sessions asks started asked |
	count := TesseraProfile certificationCount.
	started := SystemClock continuousMicros.
	sessions := (1 to: count + 1) collect: [ :each | self newSession: 'caller-' , each printString ].
	sessions do: [ :each | self closeAtTheAuthority: each ].
	asks := self report first.
	sessions do: [ :each | self closeAtTheHome: each ].
	self runFor: 2000.
	asked := self report first.
	self runFor: 2000.
	^ { asks. asked. self report first. self report at: 2. self coverage first. sessions size. SystemClock continuousMicros - started }
]
