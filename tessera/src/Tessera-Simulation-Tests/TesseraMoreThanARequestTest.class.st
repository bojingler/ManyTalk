"More than a request holds (TESSERA §7.2 L2301; §2.3, 'What a request names', 'The first request, and the next at once', 'Rounds are bounded'; §1.2 rule 5; TM5's slice 5e5c), on the ground of TesseraSeveralGroupsCase: B is the first home, A the second, and C a third home in A's group (third, thirdTarget), opened at setUp. At the gate staging scale — A's and C's staged-byte bound the gate's 256 KiB —, with A's k scaled from the profile's 478 to 40 (observationOids, scaleSecond:; reported in docs/profile.md), B publishes 60 small deeply immutable objects (leafCount) and a root that references them (TesseraShopFixture publishLeaves:) while its voter on A's leader's machine is cut off and so lags them (lagging), and C publishes an object that holds references to all of them (publishHolderOf:). A key at A declares only C's object and sums the labels of the leaves (sumOfLabelsIn:): every first fetch of a leaf goes to the lagging replica and finds nothing published, so the key awaits all of them at once, more than one request names. At the profile's k the same runs took 600 leaves, some 1,800 fetches of B and 8,500 events of the world each, past the reference executor's step budget; the scaled k keeps every proportion of the case at a tenth of the work. Its staging deadline is the profile's 10 seconds, not the case's one second, so that the key's one pass outlasts the holds of B's observations and its rounds of requests (secondDeadlineMicros). A first run has an attempt behind the key await one unpublished OID of B, its fetch held back (the world's #holdFetchesOf) until the key's first request is sent and B's observations held (#holdObservations) until the attempt behind awaits too; a second run puts an attempt ahead of the key whose binding declares 30 such OIDs, three quarters of a request as 360 are of 478 (aheadOids), and has the attempt behind open the round, B's observations held until the attempts ahead of it await. Each run checks that every request to B names no more than k OIDs, that the key is named in full within j + ⌈leafCount/k⌉ requests, each request naming it but the last full, that the attempt ahead is named whole and the key's OIDs fill what is left, that the attempt behind is named within §2.3's bound, and that the key stages the leaves from a supplier that applied the answers — each leaf fetched first and again from the lagging replica, which declines the second, then from another — and commits; the transcript reports the requests, the rounds and the staging time. The checks of what a request names read A's requester records (TesseraHome requesterRecords), the fetches the world's fetch log (fetchesOfBSince:)."
Class {
	#name : #TesseraMoreThanARequestTest,
	#superclass : #TesseraSeveralGroupsCase,
	#instVars : [ 'third', 'thirdTarget', 'lagging' ],
	#category : 'Tessera-Simulation-Tests'
}

{ #category : #running }
TesseraMoreThanARequestTest >> aheadOids [
	"The OIDs of B the binding of the attempt ahead of the key declares: three quarters of a request of k OIDs, as 360 are of the profile's 478, and within the binding bound (§7.2 L2301's repeat)."
	^ 30
]

{ #category : #helpers }
TesseraMoreThanARequestTest >> attemptReading: someStandIns token: aToken [
	"Bob's key at A declaring someStandIns for reading and sending labelOf: to the first."
	^ Tessera attemptOn: secondTarget reading: someStandIns testing: #() requestId: (bob requestId: aToken) send: #labelOf: withArguments: { someStandIns first } attempt: 1
]

{ #category : #checks }
TesseraMoreThanARequestTest >> checkLeavesFromALaggingSupplier: someFetches except: someOids [
	"§1.2 rule 5, 'After an answer shows an OID published' (§7.2 L2301): every leaf of B was fetched first from the lagging replica, which found nothing published, then again from it, which declined the answer's least revision, then from another supplier, which had applied it. Answers how many leaves were fetched."
	| leaves |
	leaves := someFetches keys reject: [ :each | someOids includes: each ].
	self assert: self leafCount equals: leaves size.
	leaves do: [ :each | | suppliers |
		suppliers := someFetches at: each.
		self assert: (suppliers size = 3 and: [ suppliers first = lagging and: [ (suppliers at: 2) = lagging and: [ (suppliers last = lagging) not ] ] ]) description: 'a leaf fetched from ' , suppliers asArray printString , ', lagging ' , lagging printString ].
	^ leaves size
]

{ #category : #checks }
TesseraMoreThanARequestTest >> checkNamed: aDigest inFull: aCount within: aBound in: someRequests [
	"§2.3, 'Rounds are bounded' (§7.2 L2301): the attempt of aDigest, which awaits aCount OIDs of B, is named in full — the OIDs the requests name of it add up to aCount — within aBound requests from the first sent after it began to wait, and each request that names it but the last names k OIDs in all, as many as fit. Answers its rounds (roundsOf:in:)."
	| rounds naming |
	rounds := self roundsOf: aDigest in: someRequests.
	self assert: aCount equals: (rounds inject: 0 into: [ :sum :request | sum + (self namedOf: aDigest in: request) ]).
	self assert: rounds size <= aBound description: 'named in full in round ' , rounds size printString , ' against a bound of ' , aBound printString.
	naming := rounds select: [ :request | (self namedOf: aDigest in: request) > 0 ].
	(naming copyFrom: 1 to: naming size - 1) do: [ :request | self assert: second observationOids equals: (request at: 3) ].
	^ rounds
]

{ #category : #checks }
TesseraMoreThanARequestTest >> checkWithinK: someRequests [
	"§2.3, 'What a request names' (§7.2 L2301): no request to B is larger than the binding bound, so none names more than k OIDs (A's k, observationOids; the profile's is 478 at 17 bytes a bare OID: TesseraRequestsTest)."
	self assert: someRequests notEmpty.
	someRequests do: [ :request | self assert: (request at: 3) <= second observationOids description: 'more than k: ' , (request at: 3) printString ]
]

{ #category : #helpers }
TesseraMoreThanARequestTest >> digestOf: anAttempt [
	"The digest of anAttempt's key, by which A's records name it (TesseraHome receive:)."
	^ TesseraRecords digestOf: (TesseraTce decode: anAttempt key)
]

{ #category : #helpers }
TesseraMoreThanARequestTest >> fetchesOfBSince: aMark [
	"From the world's fetch log after its first aMark entries, A's leader's fetches for reading of objects of B — a limit above zero; a probe's is zero (§1.2 rule 8) —: { the suppliers each root was fetched from, in order, by root. the fetches still unanswered } (TesseraWorld fetchLog)."
	| log suppliers out |
	log := self ask: #fetchLog.
	suppliers := Dictionary new.
	out := Set new.
	(aMark + 1 to: log size) do: [ :index | | each |
		each := log at: index.
		((each at: 2) = #fetch and: [ (each at: 6) > 0 and: [ (TesseraOids homeOf: (each at: 5)) = configuration home ] ]) ifTrue: [
			(suppliers at: (each at: 5) ifAbsentPut: [ OrderedCollection new ]) add: (each at: 4) first.
			out add: (each at: 3) ].
		(each at: 2) = #reply ifTrue: [ out remove: (each at: 3) ifAbsent: [ nil ] ] ].
	^ { suppliers. out size }
]

{ #category : #helpers }
TesseraMoreThanARequestTest >> holdsAtA [
	"The places A's leader gave up, { pass. queued. taken. ended. released. outcome. members. key } each (TesseraHome placeHolds)."
	^ self askSecondGroupHome: second home selector: #placeHolds
]

{ #category : #helpers }
TesseraMoreThanARequestTest >> keyReading: aHolder token: aToken [
	"Bob's key at A declaring only aHolder, C's object, for reading and summing the labels of what it holds (TesseraShopFixture sumOfLabelsIn:)."
	^ Tessera attemptOn: secondTarget reading: { aHolder } testing: #() requestId: (bob requestId: aToken) send: #sumOfLabelsIn: withArguments: { aHolder } attempt: 1
]

{ #category : #running }
TesseraMoreThanARequestTest >> leafCount [
	"The objects of B behind C's object (§7.2 L2301): more than k, so that more than a request holds, and more than twice k less the OIDs ahead, so that the repeat's key needs a request of its own after the two it shares (observationOids, aheadOids)."
	^ 60
]

{ #category : #helpers }
TesseraMoreThanARequestTest >> namedOf: aDigest in: aRequest [
	"How many OIDs of the attempt of aDigest aRequest names."
	^ (aRequest at: 4) inject: 0 into: [ :sum :each | each first = aDigest ifTrue: [ sum + (each at: 3) ] ifFalse: [ sum ] ]
]

{ #category : #helpers }
TesseraMoreThanARequestTest >> publishHolderOf: aRoot [
	"C's object that holds references to every leaf of aRoot (TesseraShopFixture publishHolderOf:), its key declaring aRoot for reading, committed at C: a stand-in of it."
	| replies response |
	replies := self deliver: (Tessera attemptOn: thirdTarget reading: { aRoot } testing: #() requestId: (alice requestId: 'holder') send: #publishHolderOf: withArguments: { aRoot } attempt: 1) toSecondGroupHome: third home.
	self assert: (self run: [ replies size > 0 ] within: 20000) description: 'C''s object was not decided'.
	response := replies next.
	self assert: (response notNil and: [ response isCommitted ]) description: 'C''s object was not published: ' , response printString.
	self runFor: 500.
	^ RemoteStandIn for: (Smalltalk at: #TesseraShelfFixture) oid: response result oid timeline: 1
]

{ #category : #helpers }
TesseraMoreThanARequestTest >> publishLeavesBehindALaggingReplica [
	"Cut B's voter on A's leader's machine off from every other voter, the first group's leader moved off that machine first (as TesseraSeveralGroupsTest testAFetchALaggingSupplierDeclinesGoesToAnotherSupplier does), and have B publish leafCount leaves behind a root (TesseraShopFixture publishLeaves:), so that its replica there lags them: a stand-in of the root. lagging is that voter, the supplier every fetch of B from A's leader goes to first."
	| machine response |
	machine := (self leaderOfGroup: 2) - 1 \\ 3 + 1.
	self leader = machine ifTrue: [
		self fault: { #crash. machine } asReadOnlyCopy.
		self runFor: 3000.
		self fault: { #restart. machine } asReadOnlyCopy.
		self runFor: 3000 ].
	self deny: self leader = machine description: 'the first group''s leader is still on the stager''s machine ' , machine printString.
	lagging := machine.
	self fault: { #partition. { { machine } asReadOnlyCopy. (#(1 2 3 4 5 6) reject: [ :each | each = machine ]) asReadOnlyCopy } asReadOnlyCopy } asReadOnlyCopy.
	response := self submit: (self attempt: #publishLeaves: with: { self leafCount } token: 'leaves' session: alice attempt: 1) at: self leader.
	self assert: (response notNil and: [ response isCommitted ]) description: 'the leaves were not published: ' , response printString.
	self runFor: 1000.
	^ RemoteStandIn for: (Smalltalk at: #TesseraShelfFixture) oid: response result oid timeline: 1
]

{ #category : #helpers }
TesseraMoreThanARequestTest >> requestsToB [
	"A's leader's requests for observations to B, in the order they were sent, { token. home. OIDs. named. left. sent. answered. awaiting } each, named { key digest. OIDs it awaits. of them named. token of its first pass } each (TesseraHome requesterRecords)."
	^ ((self askSecondGroupHome: second home selector: #requesterRecords) select: [ :each | (each at: 2) = configuration home ]) asArray
]

{ #category : #helpers }
TesseraMoreThanARequestTest >> roundsOf: aDigest in: someRequests [
	"The requests to B that name the attempt of aDigest or leave it, from the first sent after it began to wait to the last that names it: its rounds (§2.3, 'Rounds are bounded')."
	| involved var rounds |
	involved := OrderedCollection new.
	rounds := #().
	someRequests do: [ :request |
		((request at: 4) anySatisfy: [ :each | each first = aDigest ])
			ifTrue: [
				involved add: request.
				rounds := involved asArray ]
			ifFalse: [ ((request at: 5) anySatisfy: [ :each | each first = aDigest ]) ifTrue: [ involved add: request ] ] ].
	^ rounds
]

{ #category : #helpers }
TesseraMoreThanARequestTest >> run: aBlock within: someTicks [
	"Run the world 50 ticks at a time until aBlock answers true, at most someTicks; answers whether it did."
	| var waited |
	waited := 0.
	[ aBlock value or: [ waited >= someTicks ] ] whileFalse: [
		self runFor: 50.
		waited := waited + 50 ].
	^ aBlock value
]

{ #category : #helpers }
TesseraMoreThanARequestTest >> runUntilDecided: someReplies [
	"Run the world until every key is answered, within 30 seconds of its time."
	self assert: (self run: [ someReplies allSatisfy: [ :each | each size > 0 ] ] within: 30000) description: 'keys undecided: ' , (someReplies count: [ :each | each size = 0 ]) printString
]

{ #category : #running }
TesseraMoreThanARequestTest >> secondDeadlineMicros [
	"A's staging deadline: the profile's 10 seconds, not the case's one second (reported in docs/profile.md), so that the key's one pass outlasts the holds of B's observations and its two to four rounds of requests to B (§7.2 L2301)."
	^ TesseraProfile stagingDeadlineMicros
]

{ #category : #running }
TesseraMoreThanARequestTest >> setUp [
	super setUp.
	third := (self newHomeConfigurationInGroup: ((self ask: #groupNames) at: 2)) withStagedBytes: TesseraProfile gateStagedBytes places: 4 deadline: TesseraProfile stagingDeadlineMicros.
	thirdTarget := RemoteStandIn for: (Smalltalk at: self rootClass) oid: (self openHome: third) oid timeline: 1
]

{ #category : #checks }
TesseraMoreThanARequestTest >> stagingMillisOf: aDigest [
	"How long the key of aDigest fetched in its one pass at A, from taking its place to the end of its fetching, in milliseconds (TesseraHome placeHolds)."
	| holds |
	holds := self holdsAtA select: [ :each | (each at: 8) = aDigest ].
	self assert: 1 equals: holds size.
	^ ((holds first at: 4) - (holds first at: 3)) // 1000
]

{ #category : #tests }
TesseraMoreThanARequestTest >> testAnAttemptAheadIsNamedWholeAndTheKeysOidsFillWhatIsLeft [
	"§7.2 L2301's repeat; §2.3, 'What a request names', 'Rounds are bounded': as the first run, with an attempt ahead of the key whose binding declares aheadOids unpublished OIDs of B, three quarters of a request, and the attempt behind, whose one fetch comes back first, opening the round: B's observations are held until the attempts ahead of it await too. The next request names the attempt ahead whole and fills what is left with k − aheadOids of the key's OIDs, and the requests after it name the key's rest, k at a time; the key is named in full within j + ⌈leafCount/k⌉, j 1 for the wait ahead of it; the attempt ahead is named whole in one request; the key commits, and the other two are decided Rejected(NotYetPublished)."
	| k root holder unused ahead key behind mark replies response requests filling keyRounds |
	k := second observationOids.
	root := self publishLeavesBehindALaggingReplica.
	holder := self publishHolderOf: root.
	unused := self unpublishedOfB: self aheadOids + 1.
	ahead := self attemptReading: (unused copyFrom: 2 to: self aheadOids + 1) token: 'ahead'.
	key := self keyReading: holder token: 'key'.
	behind := self attemptReading: { unused first } token: 'behind'.
	mark := (self ask: #fetchLog) size.
	self fault: { #holdObservations. configuration home } asReadOnlyCopy.
	replies := { ahead. key. behind } collect: [ :each | self deliver: each toSecondGroupHome: second home ].
	self assert: (self run: [ | seen | seen := self fetchesOfBSince: mark. seen first size = (self leafCount + self aheadOids + 1) and: [ (seen at: 2) = 0 ] ] within: 10000) description: 'the attempts did not all come to await B'.
	self runFor: 100.
	self assert: 1 equals: self requestsToB size.
	self fault: { #releaseObservations. configuration home } asReadOnlyCopy.
	self runUntilDecided: replies.
	self assertNotYetPublished: replies first next oid: (unused at: 2) oid.
	response := (replies at: 2) next.
	self assert: (response notNil and: [ response isCommitted ]) description: 'the key did not commit: ' , response printString.
	self assert: self leafCount * (self leafCount + 1) // 2 equals: response result.
	self assertNotYetPublished: replies last next oid: unused first oid.
	self checkLeavesFromALaggingSupplier: (self fetchesOfBSince: mark) first except: (unused collect: [ :each | each oid ]).
	requests := self requestsToB.
	self checkWithinK: requests.
	self assert: { 1. k. k. self leafCount - (k - self aheadOids) - k } equals: (requests collect: [ :each | each at: 3 ]).
	filling := requests at: 2.
	self assert: self aheadOids equals: (self namedOf: (self digestOf: ahead) in: filling).
	self assert: k - self aheadOids equals: (self namedOf: (self digestOf: key) in: filling).
	self checkNamed: (self digestOf: ahead) inFull: self aheadOids within: 1 in: requests.
	self checkNamed: (self digestOf: behind) inFull: 1 within: 1 in: requests.
	keyRounds := self checkNamed: (self digestOf: key) inFull: self leafCount within: 1 + (self leafCount + k - 1 // k) in: requests.
	Transcript show: 'more than a request holds, L2301 repeated: requests to B naming ' , (requests collect: [ :each | each at: 3 ]) printString , ' OIDs at k ' , k printString , ', the attempt ahead named whole with ' , self aheadOids printString , ' and the key''s ' , (k - self aheadOids) printString , ' filling what was left; the key named in full in ' , keyRounds size printString , ' requests (bound ' , (1 + (self leafCount + k - 1 // k)) printString , '), staged in ' , (self stagingMillisOf: (self digestOf: key)) printString , ' ms, and committed ' , response result printString; cr
]

{ #category : #running }
TesseraMoreThanARequestTest >> observationOids [
	"A's k, the OIDs one request names: 40 in place of the profile's 478 (TesseraProfile observationOids; reported in docs/profile.md), so that more than a request holds at a tenth of the fetches (§7.2 L2301)."
	^ 40
]

{ #category : #running }
TesseraMoreThanARequestTest >> scaleSecond: aConfiguration [
	"A's configuration with k scaled (observationOids)."
	^ aConfiguration withObservationOids: self observationOids
]

{ #category : #tests }
TesseraMoreThanARequestTest >> testAKeyThatAwaitsMoreOidsThanKIsNamedInFullAsSoonAsKAllows [
	"§7.2 L2301, 'More than a request holds'; §2.3, 'What a request names', 'The first request, and the next at once', 'Rounds are bounded': the key at A declares only C's object, every first fetch of B's leaves (leafCount, more than k) goes to the lagging replica, and the key awaits all of them at once. An attempt behind it awaits one unpublished OID of B, its fetch held back until the key's first request is sent, and B's observations are held until it awaits too. Each request names no more than k OIDs; the key is named in full in ⌈leafCount/k⌉ requests, the first naming k of its OIDs, the next the rest at once with the attempt behind (j is 0: nothing ahead of the key waits), within the bound; the attempt behind is named within j + 1, j the key's wait counted once for each k of its OIDs; the key stages the leaves from a supplier that applied the answers and commits, and the attempt behind is decided Rejected(NotYetPublished)."
	| k root holder unused mark key behind replies response fetches leaves requests keyRounds behindRounds |
	k := second observationOids.
	root := self publishLeavesBehindALaggingReplica.
	holder := self publishHolderOf: root.
	unused := (self unpublishedOfB: 1) first.
	mark := (self ask: #fetchLog) size.
	key := self keyReading: holder token: 'key'.
	behind := self attemptReading: { unused } token: 'behind'.
	self fault: { #holdObservations. configuration home } asReadOnlyCopy.
	self fault: { #holdFetchesOf. unused oid } asReadOnlyCopy.
	replies := { self deliver: key toSecondGroupHome: second home. self deliver: behind toSecondGroupHome: second home }.
	self assert: (self run: [ self requestsToB notEmpty ] within: 10000) description: 'the key did not come to await B'.
	self fault: { #releaseFetchesOf. unused oid } asReadOnlyCopy.
	self assert: (self run: [ | seen | seen := self fetchesOfBSince: mark. (seen first includesKey: unused oid) and: [ (seen at: 2) = 0 ] ] within: 2000) description: 'the attempt behind was not answered'.
	self runFor: 100.
	self assert: 1 equals: self requestsToB size.
	self fault: { #releaseObservations. configuration home } asReadOnlyCopy.
	self runUntilDecided: replies.
	response := replies first next.
	self assert: (response notNil and: [ response isCommitted ]) description: 'the key did not commit: ' , response printString.
	self assert: self leafCount * (self leafCount + 1) // 2 equals: response result.
	self assertNotYetPublished: replies last next oid: unused oid.
	fetches := (self fetchesOfBSince: mark) first.
	leaves := self checkLeavesFromALaggingSupplier: fetches except: { unused oid }.
	requests := self requestsToB.
	self checkWithinK: requests.
	self assert: { k. self leafCount - k + 1 } equals: (requests collect: [ :each | each at: 3 ]).
	keyRounds := self checkNamed: (self digestOf: key) inFull: self leafCount within: self leafCount + k - 1 // k in: requests.
	behindRounds := self checkNamed: (self digestOf: behind) inFull: 1 within: self leafCount + k - 1 // k + 1 in: requests.
	Transcript show: 'more than a request holds, L2301: ' , leaves printString , ' leaves of B behind C''s object, each fetched first and again from B''s replica on the stager''s machine, which lags them, then from another; requests to B naming ' , (requests collect: [ :each | each at: 3 ]) printString , ' OIDs at k ' , k printString , '; the key named in full in ' , keyRounds size printString , ' requests (bound ' , (self leafCount + k - 1 // k) printString , '), the attempt behind it in round ' , behindRounds size printString , ' (bound ' , (self leafCount + k - 1 // k + 1) printString , '); the key staged in ' , (self stagingMillisOf: (self digestOf: key)) printString , ' ms under a deadline of ' , (self secondDeadlineMicros // 1000) printString , ' ms and committed ' , response result printString; cr
]
