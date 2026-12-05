"More than a request holds (TESSERA §7.2 L2301; §2.3, 'What a request names', 'The first request, and the next at once', 'Rounds are bounded'; §1.2 rule 5; TM5's slice 5e5c), on the ground of TesseraLaggingReplicaCase: B is the first home, A the second, and C a third home in A's group. At the gate staging scale — A's and C's staged-byte bound the gate's 256 KiB —, with A's k scaled from the profile's 478 to 40 (observationOids, scaleSecond:; reported in docs/profile.md), B publishes 60 small deeply immutable objects (leafCount) and a root that references them (TesseraShopFixture publishLeaves:) once its voter on A's leader's machine is cut off and so lags them (cutOffTheStagersSupplier, lagging), and C publishes an object that holds references to all of them (publishHolderOf:). A key at A declares only C's object and sums the labels of the leaves (sumOfLabelsIn:): every first fetch of a leaf goes to the lagging replica and finds nothing published, so the key awaits all of them at once, more than one request names. At the profile's k the same runs took 600 leaves, some 1,800 fetches of B and 8,500 events of the world each, past the reference executor's step budget; the scaled k keeps every proportion of the case at a tenth of the work. Its staging deadline is the profile's 10 seconds, not TesseraSeveralGroupsCase's one second, so that the key's one pass outlasts the holds of B's observations and its rounds of requests (secondDeadlineMicros). A first run has an attempt behind the key await one unpublished OID of B, its fetch held back (the world's #holdFetchesOf) until the key's first request is sent and B's observations held (#holdObservations) until the attempt behind awaits too; a second run puts an attempt ahead of the key whose binding declares 30 such OIDs, three quarters of a request as 360 are of 478 (aheadOids), and has the attempt behind open the round, B's observations held until the attempts ahead of it await. Each run checks that every request to B names no more than k OIDs, that the key is named in full within j + ⌈leafCount/k⌉ requests, each request naming it but the last full, that the attempt ahead is named whole and the key's OIDs fill what is left, that the attempt behind is named within §2.3's bound, and that the key stages the leaves from a supplier that applied the answers — each leaf fetched first and again from the lagging replica, which declines the second, then from another — and commits; the transcript reports the requests, the rounds and the staging time. The checks of what a request names read A's requester records (TesseraHome requesterRecords), the fetches the world's fetch log (fetchesOfBSince:)."
Class {
	#name : #TesseraMoreThanARequestTest,
	#superclass : #TesseraLaggingReplicaCase,
	#category : 'Tessera-Simulation-Tests'
}

{ #category : #running }
TesseraMoreThanARequestTest >> aheadOids [
	"The OIDs of B the binding of the attempt ahead of the key declares: three quarters of a request of k OIDs, as 360 are of the profile's 478, and within the binding bound (§7.2 L2301's repeat)."
	^ 30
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
TesseraMoreThanARequestTest >> publishLeavesBehindALaggingReplica [
	"B's leafCount leaves behind a root (TesseraShopFixture publishLeaves:), published once its replica on A's leader's machine is cut off, which so lags them (cutOffTheStagersSupplier): a stand-in of the root."
	self cutOffTheStagersSupplier.
	^ self publishAtB: #publishLeaves: with: { self leafCount } reading: #() token: 'leaves'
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
