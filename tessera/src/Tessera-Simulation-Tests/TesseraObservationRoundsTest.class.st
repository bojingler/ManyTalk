"More than one request holds (TESSERA §2.3, 'What a request names', 'The first request, and the next at once', 'Rounds are bounded', 'Who waits'; §1.2 rule 8, 'The wait for a place'; §7.2 L2276-L2279; TM5's slice 5e5b), on the ground of TesseraSeveralGroupsCase: B is the first home, A the second. A's attempt queue is scaled to 24 positions, k — the OIDs one request names — to 6 (scaleSecond:; TesseraHomeConfiguration withObservationOids:), its staging deadline to 250 ms, with four staging places: 23 attempts each declare one OID of B under which nothing is published, and the last one declares k of them, as many as one request names at that k, in place of the binding bound's (attemptsOn:), so that the queue holds its positions. Every key must be decided, Rejected(NotYetPublished), and places must be given in the order of positions (checkPlacesInOrder:positions:). A's leader keeps a record of each request (TesseraHome requesterRecords: the attempts it named, by their keys' digests, those it left, when it was sent and answered, and what was still awaited after the answer) and of each place given up (placeHolds, naming the attempt), from which every request is checked to name whole attempts in the order of positions, as many as fit, none whose staging began after it was sent (checkRequests:positions:). With B answering at once, no request names more attempts than places, no attempt awaits publication, there are at least as many requests as attempts per place, and each key's wait for a place, less the time some place was held by an attempt that was ready or being evaluated, is within ⌈n/places⌉ deadlines of the n passes it waited behind (checkWaits:positions:). With B's entries slower than the deadline (its followers' acknowledgments 300 ms late) and its observations held back until more attempts await it than one request names (the world's { #holdObservations. home }; holdBSlowUntilMoreAwaitThanOneRequestNames:), attempts give up their places at their deadlines and await publication, at most places of them in any deadline (checkParks:); each request follows the answer to the one before at once wherever an attempt still awaited (checkAtOnce:), one is full, the large binding is named whole in one request (checkFullAndLarge:attempts:), and each attempt is named in the round its position allows, one more than the requests that left it, which is no more than one more than the waits ahead of it they named (checkRounds:positions:). In a third run, slow and held as the second, 24 new attempts take the positions freed as keys are decided, one for each reply, so that none is sent while the queue is full (refill:with:; a full queue would shed its latest attempt awaiting publication): every key, earlier and new, must still be Rejected(NotYetPublished), no request that names a newcomer may leave out an earlier attempt, and each earlier attempt's round is bounded by the waits of earlier attempts alone, so that none is named later than it would have been without the newcomers (L2279). The scales — 24 positions, k of 6, a deadline of 250 ms — are a gate run's and are reported in docs/profile.md."
Class {
	#name : #TesseraObservationRoundsTest,
	#superclass : #TesseraSeveralGroupsCase,
	#category : 'Tessera-Simulation-Tests'
}

{ #category : #helpers }
TesseraObservationRoundsTest >> attemptReading: someStandIns token: aToken [
	"Bob's key at A declaring someStandIns for reading and sending labelOf: to the first."
	^ Tessera attemptOn: secondTarget reading: someStandIns testing: #() requestId: (bob requestId: aToken) send: #labelOf: withArguments: { someStandIns first } attempt: 1
]

{ #category : #helpers }
TesseraObservationRoundsTest >> attemptsOn: someUnused [
	"The case's keys at A in the order of their positions (§7.2 L2276): positions - 1 attempts, each declaring one of someUnused, OIDs of B under which nothing is published, and one more whose binding declares k of them, as many as one request names at the scaled k."
	| singles large |
	singles := (1 to: self positions - 1) collect: [ :each | self attemptReading: { someUnused at: each } token: 'key-' , each printString ].
	large := self attemptReading: (someUnused copyFrom: self positions to: self positions + self observationOids - 1) token: 'key-large'.
	^ singles asArray , { large }
]

{ #category : #helpers }
TesseraObservationRoundsTest >> byPosition: aDictionary [
	"aDictionary's values in the order of its keys, positions 1 and on."
	^ ((aDictionary keys asArray sorted: [ :a :b | a <= b ]) collect: [ :each | aDictionary at: each ]) asArray
]

{ #category : #checks }
TesseraObservationRoundsTest >> checkAtOnce: someRequests [
	"Each request followed the answer to the one before at once wherever an attempt still awaited B after that answer (§2.3, 'The first request, and the next at once'; §7.2 L2278): sent at the leader's timer's reading at which the answer came. Answers how many requests so followed."
	| var followed |
	followed := 0.
	1 to: someRequests size - 1 do: [ :each | | answered next |
		answered := someRequests at: each.
		next := someRequests at: each + 1.
		((answered at: 7) notNil and: [ (answered at: 8) > 0 ]) ifTrue: [
			self assert: (next at: 6) = (answered at: 7) description: 'a request sent ' , ((next at: 6) - (answered at: 7)) printString , ' us after the answer before it'.
			followed := followed + 1 ] ].
	^ followed
]

{ #category : #helpers }
TesseraObservationRoundsTest >> checkDecided: someReplies unused: someUnused [
	"Every key decided, Rejected(NotYetPublished) naming the OID of B it sends to, its first declared (§7.2 L2276)."
	1 to: someReplies size do: [ :each | self assertNotYetPublished: (self responseOn: (someReplies at: each)) oid: (someUnused at: each) oid ]
]

{ #category : #checks }
TesseraObservationRoundsTest >> checkParks: someHolds [
	"Attempts gave up their places at their deadlines to await publication, at most places of them in any span of one deadline (§2.3, 'Who waits'; §7.2 L2278). Answers the parks."
	| parks deadline |
	deadline := self secondDeadlineMicros.
	parks := someHolds select: [ :each | (each at: 6) = #awaitingPublication ].
	parks do: [ :park |
		self assert: (park at: 5) - (park at: 3) >= deadline description: 'a place given up before its deadline: ' , park printString.
		self assert: (parks count: [ :other | (other at: 5) >= (park at: 5) and: [ (other at: 5) < ((park at: 5) + deadline) ] ]) <= self places description: 'more parks than places in a deadline from ' , (park at: 5) printString ].
	^ parks
]

{ #category : #checks }
TesseraObservationRoundsTest >> checkPlacesInOrder: someHolds positions: positionOf [
	"Places were given in the order of positions (§1.2 rule 8): no pass took a place before a pass of an attempt ahead of it that waited for one already, a pass's token telling which took its place first."
	someHolds do: [ :behind |
		someHolds do: [ :ahead |
			((positionOf at: (ahead at: 8)) < (positionOf at: (behind at: 8)) and: [ (behind at: 1) < (ahead at: 1) ]) ifTrue: [
				self assert: (ahead at: 2) >= (behind at: 3) description: 'position ' , (positionOf at: (behind at: 8)) printString , ' took a place while position ' , (positionOf at: (ahead at: 8)) printString , ' waited for one: ' , { behind. ahead } printString ] ] ]
]

{ #category : #checks }
TesseraObservationRoundsTest >> checkRequests: someRequests positions: positionOf [
	"What §2.3 requires of every request A sent to B (§7.2 L2276, L2278): no more than k OIDs; whole attempts, in the order of their positions; none whose staging began after it was sent; nothing ahead of what it named left out; and as many as fit: the first attempt it left would not have fit."
	self assert: someRequests notEmpty.
	someRequests do: [ :request | | named left places |
		named := request at: 4.
		left := request at: 5.
		places := named collect: [ :each | positionOf at: each first ].
		self assert: (request at: 3) <= self observationOids description: 'more than k: ' , request printString.
		self assert: named notEmpty description: 'a request that names nothing: ' , request printString.
		self assert: (named allSatisfy: [ :each | (each at: 3) = (each at: 2) ]) description: 'an attempt named in part: ' , places printString.
		self assert: ((1 to: places size - 1) allSatisfy: [ :each | (places at: each) < (places at: each + 1) ]) description: 'not in the order of positions: ' , places printString.
		self assert: (named allSatisfy: [ :each | (each at: 4) notNil and: [ (each at: 4) < request first ] ]) description: 'an attempt whose staging began after the request: ' , places printString.
		self assert: (left allSatisfy: [ :each | (positionOf at: each first) > places last ]) description: 'an attempt ahead left out: ' , places printString.
		self assert: (left isEmpty or: [ (request at: 3) + (left first at: 2) > self observationOids ]) description: 'not as many as fit: ' , places printString , ' left ' , (left collect: [ :each | positionOf at: each first ]) printString ]
]

{ #category : #checks }
TesseraObservationRoundsTest >> checkRounds: someRequests positions: positionOf [
	"§2.3, 'Rounds are bounded': each attempt is named whole in one request, in round r, one more than the requests sent after it began to wait that left it; r is no more than j + 1, j the waits of attempts ahead of it named in those requests and its own. Answers each attempt's round by position."
	| rounds |
	rounds := Dictionary new.
	positionOf keysAndValuesDo: [ :digest :position | | naming leaving round ahead |
		naming := someRequests select: [ :request | (request at: 4) anySatisfy: [ :each | each first = digest ] ].
		self assert: naming size = 1 description: 'position ' , position printString , ' named in ' , naming size printString , ' requests'.
		leaving := someRequests select: [ :request | request first < naming first first and: [ (request at: 5) anySatisfy: [ :each | each first = digest ] ] ].
		round := leaving size + 1.
		ahead := (leaving , naming) inject: 0 into: [ :sum :request | sum + ((request at: 4) count: [ :each | (positionOf at: each first) < position ]) ].
		self assert: round <= (ahead + 1) description: 'position ' , position printString , ' named in round ' , round printString , ' behind ' , ahead printString , ' waits'.
		rounds at: position put: round ].
	^ rounds
]

{ #category : #checks }
TesseraObservationRoundsTest >> checkWaits: someHolds positions: positionOf [
	"§1.2 rule 8, 'The wait for a place': each pass waited behind n passes, those that took a place before it and still held it when it came to wait, and its wait, less the time of the slot within it (slotTimeOf:from:to:), is no more than ⌈n/places⌉ staging deadlines. Answers each key's wait in microseconds by position."
	| waits |
	waits := Dictionary new.
	someHolds do: [ :hold | | queued taken behind fetching |
		queued := hold at: 2.
		taken := hold at: 3.
		behind := someHolds count: [ :other | (other at: 1) < (hold at: 1) and: [ (other at: 5) > queued ] ].
		fetching := taken - queued - (self slotTimeOf: someHolds from: queued to: taken).
		self assert: fetching <= ((behind + self places - 1) // self places * self secondDeadlineMicros) description: 'position ' , (positionOf at: (hold at: 8)) printString , ' waited ' , fetching printString , ' us behind ' , behind printString , ' passes'.
		waits at: (positionOf at: (hold at: 8)) put: taken - queued ].
	^ waits
]

{ #category : #helpers }
TesseraObservationRoundsTest >> digestOf: anAttempt [
	"The digest of anAttempt's key, by which A's records name it (TesseraHome receive:)."
	^ TesseraRecords digestOf: (TesseraTce decode: anAttempt key)
]

{ #category : #helpers }
TesseraObservationRoundsTest >> holdsAtA [
	"The places A's leader gave up, { pass. queued. taken. ended. released. outcome. members. key } each (TesseraHome placeHolds)."
	^ self askSecondGroupHome: second home selector: #placeHolds
]

{ #category : #running }
TesseraObservationRoundsTest >> observationOids [
	"k at A: 6 OIDs a request, a gate run's scale of the profile's 478 (TesseraProfile observationOids; reported in docs/profile.md), so that more attempts await B than one request names."
	^ 6
]

{ #category : #running }
TesseraObservationRoundsTest >> places [
	"A's staging places, the profile's four (TesseraSeveralGroupsCase setUp)."
	^ 4
]

{ #category : #running }
TesseraObservationRoundsTest >> positions [
	"A's attempt queue: 24 positions, a gate run's scale of P0-default-22's 1,024 (reported in docs/profile.md)."
	^ 24
]

{ #category : #helpers }
TesseraObservationRoundsTest >> positionsOf: someAttempts [
	"Each attempt's key digest to its position, 1 for the first queued."
	| positions |
	positions := Dictionary new.
	1 to: someAttempts size do: [ :each | positions at: (self digestOf: (someAttempts at: each)) put: each ].
	^ positions
]

{ #category : #helpers }
TesseraObservationRoundsTest >> queueAll: someAttempts [
	"Every attempt delivered now to A's leader, in order, so that they take its positions in that order: the queues their responses come back on."
	^ someAttempts collect: [ :each | self deliver: each toSecondGroupHome: second home ]
]

{ #category : #helpers }
TesseraObservationRoundsTest >> requestsToB [
	"A's leader's requests for observations to B, in the order they were sent, { token. home. OIDs. named. left. sent. answered. awaiting } each (TesseraHome requesterRecords)."
	^ ((self askSecondGroupHome: second home selector: #requesterRecords) select: [ :each | (each at: 2) = configuration home ]) asArray
]

{ #category : #helpers }
TesseraObservationRoundsTest >> run: aBlock within: someTicks [
	"Run the world 50 ticks at a time until aBlock answers true, at most someTicks; answers whether it did."
	| var waited |
	waited := 0.
	[ aBlock value or: [ waited >= someTicks ] ] whileFalse: [
		self runFor: 50.
		waited := waited + 50 ].
	^ aBlock value
]

{ #category : #helpers }
TesseraObservationRoundsTest >> runUntilDecided: someReplies [
	"Run the world until every key is answered, within 20 seconds of its time."
	self assert: (self run: [ someReplies allSatisfy: [ :each | each size > 0 ] ] within: 20000) description: 'keys undecided: ' , (someReplies count: [ :each | each size = 0 ]) printString
]

{ #category : #running }
TesseraObservationRoundsTest >> scaleSecond: aConfiguration [
	"A with its queue scaled to positions and k to observationOids (§2.3; reported in docs/profile.md)."
	^ (aConfiguration withQueueOf: self positions groupsOf: 64) withObservationOids: self observationOids
]

{ #category : #running }
TesseraObservationRoundsTest >> secondDeadlineMicros [
	"A's staging deadline, scaled to 250 ms (reported in docs/profile.md): longer than two rounds of a request to a B that answers at once, so that with B at once no attempt awaits publication."
	^ 250000
]

{ #category : #checks }
TesseraObservationRoundsTest >> slotTimeOf: someHolds from: aStart to: anEnd [
	"The time within aStart to anEnd when some place was held by an attempt that was ready or being evaluated: the union of each hold's span from the end of its fetching to its release (§1.2 rule 8, 'time of the slot')."
	| spans var total var reach |
	spans := ((someHolds collect: [ :each | { (each at: 4) max: aStart. (each at: 5) min: anEnd } ]) select: [ :each | each first < each last ]) asArray sorted: [ :a :b | a first <= b first ].
	total := 0.
	reach := aStart.
	spans do: [ :each |
		each last > reach ifTrue: [
			total := total + (each last - (each first max: reach)).
			reach := each last ] ].
	^ total
]

{ #category : #running }
TesseraObservationRoundsTest >> slowAckTicks [
	"How late B's followers acknowledge in the slow run: 300 ms, longer than A's deadline, so that B's entries are slower than it (§7.2 L2278; the world's #slowAcks)."
	^ 300
]

{ #category : #tests }
TesseraObservationRoundsTest >> testWithBAnsweringAtOnceNoRequestNamesMoreAttemptsThanPlaces [
	"§7.2 L2276-L2277 at a reported scale: A's queue holds its 24 positions, 23 attempts each awaiting one unpublished OID of B and one awaiting k; B answers at once. Every key is decided, places are given in the order of positions, every request names whole attempts in that order, as many as fit, none whose staging had not begun; no request names more attempts than A has places, no attempt awaits publication, the requests are at least the attempts divided by the places, and each key's wait for a place is within rule 8's bound. The run reports the requests and the waits."
	| unused attempts positionOf replies holds requests waits |
	unused := self unpublishedOfB: self positions + self observationOids - 1.
	attempts := self attemptsOn: unused.
	positionOf := self positionsOf: attempts.
	replies := self queueAll: attempts.
	self runUntilDecided: replies.
	self checkDecided: replies unused: unused.
	holds := self holdsAtA.
	requests := self requestsToB.
	self assert: self positions equals: holds size.
	self assert: (holds allSatisfy: [ :each | (each at: 6) = #staged ]) description: 'an attempt awaited publication: ' , (holds collect: [ :each | each at: 6 ]) printString.
	self checkPlacesInOrder: holds positions: positionOf.
	self checkRequests: requests positions: positionOf.
	self assert: (requests allSatisfy: [ :each | (each at: 4) size <= self places ]) description: 'a request named more attempts than places'.
	self assert: requests size * self places >= self positions description: 'fewer requests than attempts per place: ' , requests size printString.
	waits := self checkWaits: holds positions: positionOf.
	Transcript show: 'B at once: ' , requests size printString , ' requests for ' , self positions printString , ' attempts and ' , self places printString , ' places, naming ' , (requests collect: [ :each | (each at: 4) collect: [ :named | positionOf at: named first ] ]) printString , '; waits for a place (ms) ' , ((self byPosition: waits) collect: [ :each | each // 1000 ]) printString; cr
]

{ #category : #tests }
TesseraObservationRoundsTest >> testWithBSlowAndHeldEachRequestFollowsTheLastFullAndInOrder [
	"§7.2 L2276 and L2278 at a reported scale: as with B at once, but B's entries slower than A's deadline — its followers acknowledge 300 ms late — and its observations held back until more attempts await it than one request names. Every key is decided, places are given in the order of positions, every request names whole attempts in that order, as many as fit, none whose staging had not begun; attempts give up their places at their deadlines and await publication, no more than places of them in any deadline; each request follows the answer to the one before at once wherever an attempt still awaits, one is full, the large binding is named whole in one request, and each attempt is named no later than its position allows. The run reports, for each request, the attempts it named, and each attempt's round."
	| unused attempts positionOf replies holds requests parks followed rounds |
	unused := self unpublishedOfB: self positions + self observationOids - 1.
	attempts := self attemptsOn: unused.
	positionOf := self positionsOf: attempts.
	replies := self holdBSlowUntilMoreAwaitThanOneRequestNames: attempts.
	self runUntilDecided: replies.
	self checkDecided: replies unused: unused.
	holds := self holdsAtA.
	requests := self requestsToB.
	self checkPlacesInOrder: holds positions: positionOf.
	self checkRequests: requests positions: positionOf.
	parks := self checkParks: holds.
	followed := self checkAtOnce: requests.
	self checkFullAndLarge: requests attempts: attempts.
	rounds := self checkRounds: requests positions: positionOf.
	Transcript show: 'B slow and held: ' , parks size printString , ' places given up to await publication; ' , requests size printString , ' requests naming ' , (requests collect: [ :each | (each at: 4) collect: [ :named | positionOf at: named first ] ]) printString , ', OIDs ' , (requests collect: [ :each | each at: 3 ]) printString , ', ' , followed printString , ' sent at the answer before; rounds by position ' , (self byPosition: rounds) printString; cr
]

{ #category : #running }
TesseraObservationRoundsTest >> refills [
	"How many new attempts take freed positions in the refilled run (§7.2 L2279): as many as the queue's positions, so that newcomers wait beside earlier attempts throughout."
	^ 24
]

{ #category : #helpers }
TesseraObservationRoundsTest >> holdBSlowUntilMoreAwaitThanOneRequestNames: someAttempts [
	"B's entries slower than A's deadline — its followers acknowledge slowAckTicks late — and its observations held back (the world's #holdObservations) while someAttempts are queued at A, until more of them await publication than one request names; then released. Answers the queues their responses come back on (§7.2 L2278)."
	| leader replies |
	leader := self leader.
	(#(1 2 3) reject: [ :each | each = leader ]) do: [ :each | self fault: { #slowAcks. each. self slowAckTicks } asReadOnlyCopy ].
	self fault: { #holdObservations. configuration home } asReadOnlyCopy.
	replies := self queueAll: someAttempts.
	self assert: (self run: [ (self holdsAtA count: [ :each | (each at: 6) = #awaitingPublication ]) > self observationOids ] within: 5000) description: 'no more attempts await B than one request names'.
	self fault: { #releaseObservations. configuration home } asReadOnlyCopy.
	^ replies
]

{ #category : #helpers }
TesseraObservationRoundsTest >> refill: someReplies with: someNewcomers [
	"§7.2 L2279: as keys are decided, deliver someNewcomers to A one by one into the positions freed, never more than are free, so that none is sent while the queue is full (§6.2; a full queue would shed its latest attempt awaiting publication, TesseraHome giveWay) — a position is free once a reply has come, since A removes a group from its queue before it evaluates it (TesseraHome serveNext) —, running the world 20 ticks at a time until every key is answered, within 20 seconds. Answers how many newcomers were delivered before the last of the earlier keys was decided."
	| earlier var delivered var waited var before |
	earlier := someReplies size.
	delivered := 0.
	waited := 0.
	before := nil.
	[ (delivered = someNewcomers size and: [ someReplies allSatisfy: [ :each | each size > 0 ] ]) or: [ waited >= 20000 ] ] whileFalse: [ | free |
		(before isNil and: [ (1 to: earlier) allSatisfy: [ :each | (someReplies at: each) size > 0 ] ]) ifTrue: [ before := delivered ].
		free := (someReplies count: [ :each | each size > 0 ]) - delivered.
		1 to: (free min: someNewcomers size - delivered) do: [ :each |
			delivered := delivered + 1.
			someReplies add: (self deliver: (someNewcomers at: delivered) toSecondGroupHome: second home) ].
		self runFor: 20.
		waited := waited + 20 ].
	self assert: someNewcomers size equals: delivered.
	self assert: (someReplies allSatisfy: [ :each | each size > 0 ]) description: 'keys undecided: ' , (someReplies count: [ :each | each size = 0 ]) printString.
	^ before ifNil: [ delivered ]
]

{ #category : #checks }
TesseraObservationRoundsTest >> checkFullAndLarge: someRequests attempts: someAttempts [
	"§7.2 L2278: some request followed an answer at once (checkAtOnce:), one was sent full, with k OIDs, and the large binding — the case's last queued attempt, of k OIDs — was named whole in one request (checkRequests:positions:, checkRounds:positions:)."
	| large |
	self assert: (someRequests anySatisfy: [ :each | (each at: 7) notNil and: [ (each at: 8) > 0 ] ]) description: 'no request followed an answer'.
	self assert: (someRequests anySatisfy: [ :each | (each at: 3) = self observationOids ]) description: 'no request was full: ' , (someRequests collect: [ :each | each at: 3 ]) printString.
	large := self digestOf: (someAttempts at: self positions).
	self assert: (someRequests anySatisfy: [ :request | (request at: 4) anySatisfy: [ :each | each first = large and: [ (each at: 3) = self observationOids ] ] ]) description: 'the large binding was never named whole'
]

{ #category : #tests }
TesseraObservationRoundsTest >> testWithBSlowHeldAndRefilledNoEarlierAttemptIsNamedLater [
	"§7.2 L2276, L2278 and L2279 at a reported scale: the slow and held run, and as keys are decided, refills new attempts — each declaring one more unpublished OID of B — take the freed positions throughout, none sent while the queue is full (refill:with:). Every key, earlier and new, is decided, Rejected(NotYetPublished), so none was shed for a full queue; places are given in the order of positions and every request is checked as before; and no earlier attempt is named later than it would have been without the newcomers: no request that names a newcomer leaves out an earlier attempt that awaited, and each earlier attempt's round is within one more than the waits ahead of it, of earlier attempts alone (checkRounds:positions:; §2.3, 'An attempt behind it is named after it'). The run reports how many newcomers came while earlier keys were undecided, and the earlier attempts' rounds."
	| unused originals newcomers attempts positionOf replies firsts during holds requests rounds |
	unused := self unpublishedOfB: self positions + self observationOids - 1 + self refills.
	originals := self attemptsOn: unused.
	newcomers := (1 to: self refills) collect: [ :each | self attemptReading: { unused at: self positions + self observationOids - 1 + each } token: 'new-' , each printString ].
	attempts := originals , newcomers asArray.
	positionOf := self positionsOf: attempts.
	firsts := (unused copyFrom: 1 to: self positions) asArray , ((1 to: self refills) collect: [ :each | unused at: self positions + self observationOids - 1 + each ]) asArray.
	replies := OrderedCollection withAll: (self holdBSlowUntilMoreAwaitThanOneRequestNames: originals).
	during := self refill: replies with: newcomers asArray.
	self assert: during > 0 description: 'no newcomer came while earlier keys were undecided'.
	self checkDecided: replies asArray unused: firsts.
	holds := self holdsAtA.
	requests := self requestsToB.
	self checkPlacesInOrder: holds positions: positionOf.
	self checkRequests: requests positions: positionOf.
	self checkParks: holds.
	self checkAtOnce: requests.
	self checkFullAndLarge: requests attempts: attempts.
	requests do: [ :request |
		((request at: 4) anySatisfy: [ :each | (positionOf at: each first) > self positions ]) ifTrue: [
			self assert: ((request at: 5) noneSatisfy: [ :each | (positionOf at: each first) <= self positions ]) description: 'a request named a newcomer and left an earlier attempt: ' , ((request at: 4) collect: [ :each | positionOf at: each first ]) printString ] ].
	rounds := self checkRounds: requests positions: positionOf.
	Transcript show: 'B slow, held and refilled: ' , during printString , ' of ' , self refills printString , ' newcomers came while earlier keys were undecided; ' , requests size printString , ' requests naming ' , (requests collect: [ :each | (each at: 4) collect: [ :named | positionOf at: named first ] ]) printString , '; rounds by position ' , (self byPosition: rounds) printString; cr
]
