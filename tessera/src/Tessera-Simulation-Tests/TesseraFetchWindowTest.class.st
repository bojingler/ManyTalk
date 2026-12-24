"The fetch window of a staging (TESSERA §1.2 rule 6, 'Evidence awaiting verification': 'An attempt's staging has at most the fetch window of replies unanswered or unverified at one time', the profile's 16; 'The bound': 'The limits of an attempt's fetches together never exceed it'; §7.2 L2307; TM5's slice 5e5c), and the bound on what staging counted, fact charges included (§1.2 rule 6, L469; §7.2 L2225; TESSERA v1.6, slice 5n), on the ground of TesseraStagingCase: the case's home, B, supplies, and each test opens a further home that stages; L2225's case opens one more, whose object B's link holds, so that the stager's closure reaches a third home (closureBytesOf:home:). The world's fetch log gives, for the fetches for reading (a limit above zero, so that the leader's probes, of limit zero, are left out), the most on their way at once and the most bytes their limits came to at once (windowOf:), and the arrival of the last reply to a fetch of some roots (lastReplyTo:); its observation log gives the time each request for observations was made (requestTimes), which the stager's leader's records of its requests name the attempts of (TesseraHome requesterRecords), and how many answers have come back (observationAnswers). A supplier that signs one member to a reply (#signEach) makes a closure of 182 objects take 182 fetches; a large object (TesseraShopFixture publishBlob:) does not fit a share of what a small bound has left; the fault #holdFetchesOf holds back the fetch of one OID until #releaseFetchesOf, and #holdObservations a home's requests for observations until #releaseObservations."
Class {
	#name : #TesseraFetchWindowTest,
	#superclass : #TesseraStagingCase,
	#category : 'Tessera-Simulation-Tests'
}

{ #category : #helpers }
TesseraFetchWindowTest >> attemptAt: aStager reading: someStandIns token: aToken [
	"Alice's key at aStager's root declaring someStandIns for reading and sending labelOf: to the first."
	^ Tessera attemptOn: aStager last reading: someStandIns testing: #() requestId: (alice requestId: aToken) send: #labelOf: withArguments: { someStandIns first } attempt: 1
]

{ #category : #checks }
TesseraFetchWindowTest >> checkNamedWhole: aDigest oids: aCount in: someRequests [
	"The attempt of aDigest is named in exactly one of someRequests, with every one of the aCount OIDs it awaits, and left out of none (§7.2 L2307: 'Each must then be named whole, with every OID of B that it awaits, in one request'; TesseraHome requesterRecords: named { digest. awaited. named. began }, left { digest. awaited })."
	| named |
	named := OrderedCollection new.
	someRequests do: [ :each | (each at: 4) do: [ :entry | entry first = aDigest ifTrue: [ named add: entry ] ] ].
	self assert: named size equals: 1.
	self assert: (named first at: 2) equals: aCount.
	self assert: (named first at: 3) equals: aCount.
	self assert: (someRequests allSatisfy: [ :each | (each at: 5) noneSatisfy: [ :left | left first = aDigest ] ]) description: 'an attempt was left out of a request'
]

{ #category : #checks }
TesseraFetchWindowTest >> checkRequests: someRequests at: someTimes name: aDigest after: aTime [
	"Every one of someRequests, made at someTimes, that names the attempt of aDigest was made at or after aTime, when the last reply to its fetches of B arrived (§7.2 L2307: 'Neither may await B while a fetch of B that it knows to make is unsent or unanswered')."
	1 to: someRequests size do: [ :each |
		((someRequests at: each) at: 4) do: [ :entry |
			entry first = aDigest ifTrue: [
				self assert: (someTimes at: each) >= aTime description: 'named at ' , (someTimes at: each) printString , ' before the last reply to its fetches arrived at ' , aTime printString ] ] ]
]

{ #category : #helpers }
TesseraFetchWindowTest >> digestOf: anAttempt [
	"The digest of anAttempt's key, by which the stager's records name it (TesseraHome receive:)."
	^ TesseraRecords digestOf: (TesseraTce decode: anAttempt key)
]

{ #category : #helpers }
TesseraFetchWindowTest >> largeOids [
	"The OIDs of B the large binding declares, more than the fetch window holds (§7.2 L2307), and k, the OIDs one request names, scaled to them (reported in docs/profile.md), so that the large binding is named whole only in a request of its own."
	^ 40
]

{ #category : #helpers }
TesseraFetchWindowTest >> lastReplyTo: someOids [
	"The world time at which the last reply to a staging's fetch of one of someOids arrived, nil where none did (TesseraWorld fetchLog). A probe, a fetch of limit zero that a home sends beside the staging (§1.2 rule 8), is none: nobody awaits its reply."
	| roots var last |
	roots := Dictionary new.
	last := nil.
	(self ask: #fetchLog) do: [ :each |
		((each at: 2) = #fetch and: [ (each at: 6) > 0 ]) ifTrue: [ roots at: (each at: 3) put: (each at: 5) ].
		((each at: 2) = #reply and: [ someOids includes: (roots at: (each at: 3) ifAbsent: [ nil ]) ]) ifTrue: [ last := each first ] ].
	^ last
]

{ #category : #helpers }
TesseraFetchWindowTest >> repliedRoots [
	"The roots of the fetches for reading a reply has come to (TesseraWorld fetchLog)."
	| roots replied |
	roots := Dictionary new.
	replied := Set new.
	(self ask: #fetchLog) do: [ :each |
		((each at: 2) = #fetch and: [ (each at: 6) > 0 ]) ifTrue: [ roots at: (each at: 3) put: (each at: 5) ].
		((each at: 2) = #reply and: [ roots includesKey: (each at: 3) ]) ifTrue: [ replied add: (roots at: (each at: 3)) ] ].
	^ replied
]

{ #category : #helpers }
TesseraFetchWindowTest >> requestTimes [
	"The world time at which each request for observations was made, in the order they were made: a request's first entry in the world's observation log, #request, #held or #lost (TesseraWorld observationLog)."
	| seen times |
	seen := Set new.
	times := OrderedCollection new.
	(self ask: #observationLog) do: [ :each |
		(((each at: 2) = #request or: [ (each at: 2) = #held or: [ (each at: 2) = #lost ] ]) and: [ (seen includes: (each at: 3)) not ]) ifTrue: [
			seen add: (each at: 3).
			times add: each first ] ].
	^ times asArray
]

{ #category : #helpers }
TesseraFetchWindowTest >> run: aBlock within: someTicks [
	"Run the world 50 ticks at a time until aBlock answers true, at most someTicks; answers whether it did."
	| var waited |
	waited := 0.
	[ aBlock value or: [ waited >= someTicks ] ] whileFalse: [
		self runFor: 50.
		waited := waited + 50 ].
	^ aBlock value
]

{ #category : #helpers }
TesseraFetchWindowTest >> smallBound [
	"A staged-byte bound of 16 KiB, a gate run's scale (reported in docs/profile.md), against which a blob of 6 or 9 KiB does not fit a share."
	^ 16 * 1024
]

{ #category : #tests }
TesseraFetchWindowTest >> testARootLargerThanItsShareIsFetchedAgainWithTheRoomItNeeds [
	"§1.2 rule 5, 'An object that does not fit a fetch', and rule 6, 'The bound' (TM5's slice 5e5c): at a stager whose bound is 16 KiB, a key declares a blob of 6 KiB and two small objects of B for reading; its three fetches go out at once, each with a share of the bound, so that the blob does not fit its fetch and is answered with its size. The blob fits what the bound has left, so it is fetched again, once the replies on their way have freed the room, with a limit that holds it, and the request commits: the size of a root that did not fit a share establishes nothing."
	| blob small other stager reader response blobFetches needed window |
	blob := self publish: #publishBlob: with: #(6144) token: 'blob'.
	small := self publish: #publishCatalogue:of: with: #(0 0) token: 'small'.
	other := self publish: #publishChainOf: with: #(1) token: 'other'.
	stager := self openStager: [ :each | each withStagedBytes: self smallBound places: 1 deadline: self deadlineMicros ].
	reader := self at: stager send: #labelOf: with: { self standInOf: blob } reading: { self standInOf: blob. self standInOf: small. self standInOf: other } testing: #() token: 'share' attempt: 1.
	self runFor: 3000.
	response := self responseOn: reader.
	self assert: (response notNil and: [ response isCommitted ]) description: 'not committed: ' , response printString.
	self assert: response result equals: 'blob'.
	window := self windowOf: nil.
	self assert: window first equals: 3.
	self assert: window last <= self smallBound.
	blobFetches := (self ask: #fetchLog) select: [ :each | (each at: 2) = #fetch and: [ (each at: 6) > 0 and: [ (each at: 5) = blob ] ] ].
	needed := (self closureBytesOf: blob) + TesseraProfile factCharge.
	self assert: blobFetches size equals: 2.
	self assert: (blobFetches first at: 6) < needed description: 'the first fetch held the blob'.
	self assert: (blobFetches last at: 6) >= needed description: 'the second fetch did not hold the blob'
]

{ #category : #tests }
TesseraFetchWindowTest >> testAStagingKeepsTheWindowOfFetchesOnTheirWayAndStagesInTime [
	"§1.2 rule 6, 'Evidence awaiting verification' and 'The bound' (TM5's slice 5e5c): a catalogue of 60 entries, 182 objects of B, read from a supplier whose machine signs one member to a reply, so that each object takes a fetch of its own, each learned from the one before it. The staging keeps up to the fetch window of 16 fetches on their way at once, never more, their limits together within the bound; it stages all 182 within the staging deadline of one second, although its replies one after another would have taken longer, and the request commits in one attempt. The run reports the replies, the window and the times."
	| catalogue stager reader response holds window times total |
	catalogue := self publish: #publishCatalogue:of: with: #(60 8) token: 'catalogue'.
	stager := self stager: self places: 1.
	self fault: { #signEach. self leader. configuration home. true } asReadOnlyCopy.
	reader := self at: stager send: #sumOfLabelsIn: with: { self standInOf: catalogue } reading: { self standInOf: catalogue } testing: #() token: 'window' attempt: 1.
	self runFor: 3000.
	response := self responseOn: reader.
	self assert: (response notNil and: [ response isCommitted ]) description: 'not committed: ' , response printString.
	self assert: response result equals: 1830.
	holds := self at: stager ask: #placeHolds.
	self assert: holds size equals: 1.
	self assert: (holds first at: 6) equals: #staged.
	self assert: (holds first at: 7) equals: 182.
	self assertFetchingWithinTheDeadline: holds.
	window := self windowOf: nil.
	self assert: window first equals: TesseraProfile fetchWindow.
	self assert: window last <= TesseraProfile gateStagedBytes.
	times := self replyTimesAbove: 0.
	self assert: times size equals: 182.
	total := times inject: 0 into: [ :sum :each | sum + each ].
	self assert: total > self deadlineTicks description: 'the replies one after another would have fitted the deadline'.
	Transcript show: 'fetch window: ' , times size printString , ' replies of one staging, at most ' , window first printString , ' on their way at once, their limits at most ' , window last printString , ' of ' , TesseraProfile gateStagedBytes printString , ' bytes; the replies'' times add up to ' , total printString , ' ms, staged in ' , ((self fetchingOf: holds first) // 1000) printString , ' ms under a deadline of ' , self deadlineTicks printString , ' ms'; cr
]

{ #category : #tests }
TesseraFetchWindowTest >> testNeitherAwaitsTheHomeWhileAFetchOfItIsUnsentOrUnanswered [
	"§7.2 L2307 (TM5's slice 5e5c): a key declares two OIDs of B under which nothing is published, X1, whose fetch is answered at once, and X2, whose fetch is held back; a large binding behind it declares 40 such OIDs, more than the fetch window of 16 holds at once, at a stager whose k is 40. The large binding's fetches go 16 at a time, and it awaits B only once all 40 are answered; the first key awaits B only once X2 is answered, though X1 was answered long before. Each is then named whole, with every OID of B it awaits, in one request, and is decided Rejected(NotYetPublished). The run reports when each was named beside the last reply to its fetches."
	| unused x1 x2 larges largeOids stager small large smallReply largeReply early requests times window smallLast largeLast |
	unused := self unpublishedOfB: self largeOids + 2.
	x1 := unused first.
	x2 := unused at: 2.
	larges := unused copyFrom: 3 to: self largeOids + 2.
	largeOids := larges collect: [ :each | each oid ].
	stager := self openStager: [ :each | (each withStagedBytes: TesseraProfile gateStagedBytes places: 2 deadline: self deadlineMicros) withObservationOids: self largeOids ].
	small := self attemptAt: stager reading: { x1. x2 } token: 'x1-x2'.
	large := self attemptAt: stager reading: larges token: 'large'.
	self fault: { #holdFetchesOf. x2 oid } asReadOnlyCopy.
	smallReply := self deliver: small toHome: stager first home.
	largeReply := self deliver: large toHome: stager first home.
	self runFor: 300.
	self assert: (self repliedRoots includes: x1 oid) description: 'X1 was not answered at once'.
	self assert: (largeOids allSatisfy: [ :each | self repliedRoots includes: each ]) description: 'a fetch of the large binding was not answered'.
	self deny: (self repliedRoots includes: x2 oid).
	early := self at: stager ask: #requesterRecords.
	self assert: (early allSatisfy: [ :each | (each at: 4) noneSatisfy: [ :entry | entry first = (self digestOf: small) ] ]) description: 'the first key was named while its fetch of X2 was unanswered'.
	self fault: { #releaseFetchesOf. x2 oid } asReadOnlyCopy.
	self assert: (self run: [ smallReply size > 0 and: [ largeReply size > 0 ] ] within: 3000) description: 'a key was not decided'.
	self assertNotYetPublished: (self responseOn: smallReply) oid: x1 oid.
	self assertNotYetPublished: (self responseOn: largeReply) oid: larges first oid.
	requests := self at: stager ask: #requesterRecords.
	times := self requestTimes.
	self assert: times size equals: requests size.
	self checkNamedWhole: (self digestOf: small) oids: 2 in: requests.
	self checkNamedWhole: (self digestOf: large) oids: self largeOids in: requests.
	smallLast := self lastReplyTo: { x1 oid. x2 oid }.
	largeLast := self lastReplyTo: largeOids.
	self assert: (self lastReplyTo: { x1 oid }) < smallLast.
	self checkRequests: requests at: times name: (self digestOf: small) after: smallLast.
	self checkRequests: requests at: times name: (self digestOf: large) after: largeLast.
	window := self windowOf: largeOids.
	self assert: window first equals: TesseraProfile fetchWindow.
	Transcript show: 'fetch window, L2307: X1 answered at ' , (self lastReplyTo: { x1 oid }) printString , ' ms, X2 at ' , smallLast printString , ' ms, the large binding''s 40 fetches at most ' , window first printString , ' at once, its last answered at ' , largeLast printString , ' ms; requests made at ' , times printString , ' ms naming ' , (requests collect: [ :each | (each at: 4) collect: [ :entry | entry at: 3 ] ]) printString , ' OIDs'; cr
]

{ #category : #tests }
TesseraFetchWindowTest >> testTwoRootsThatFitTheBoundOnlyOneAtATimeAreRefusedLimitExceeded [
	"§1.2 rule 6, 'The bound' (TM5's slice 5e5c): at a stager whose bound is 16 KiB, a key declares two blobs of 9 KiB of B for reading. Both fetches go out at once with half the bound each, and both blobs are answered with their sizes; each fits what the bound has left, so one is fetched again and staged, and the other no longer fits: its verified size with the fact charge passes what the bound has left, and the attempt ends NotAdmitted(LimitExceeded(stagedBytes)), the limits of its fetches never together above the bound."
	| first second stager reader holds window |
	first := self publish: #publishBlob: with: #(9216) token: 'blob-1'.
	second := self publish: #publishBlob: with: #(9216) token: 'blob-2'.
	stager := self openStager: [ :each | each withStagedBytes: self smallBound places: 1 deadline: self deadlineMicros ].
	reader := self at: stager send: #labelOf: with: { self standInOf: first } reading: { self standInOf: first. self standInOf: second } testing: #() token: 'two-blobs' attempt: 1.
	self runFor: 3000.
	self assert: (self responseOn: reader) isRefused: #'LimitExceeded(stagedBytes)'.
	holds := self at: stager ask: #placeHolds.
	self assert: holds size equals: 1.
	self assert: (holds first at: 6) equals: #'LimitExceeded(stagedBytes)'.
	self assert: (holds first at: 7) equals: 1.
	window := self windowOf: nil.
	self assert: window first equals: 2.
	self assert: window last <= self smallBound
]

{ #category : #helpers }
TesseraFetchWindowTest >> windowOf: someOids [
	"From the world's fetch log, the most fetches for reading — a limit above zero — whose root is one of someOids, all where nil, on their way at once, sent and not yet answered, and the most bytes their limits came to at once: { fetches. bytes } (§1.2 rule 6; TM5's slice 5e5c)."
	| out var most var bytes |
	out := Dictionary new.
	most := 0.
	bytes := 0.
	(self ask: #fetchLog) do: [ :each |
		((each at: 2) = #fetch and: [ (each at: 6) > 0 and: [ someOids isNil or: [ someOids includes: (each at: 5) ] ] ]) ifTrue: [
			out at: (each at: 3) put: (each at: 6).
			most := most max: out size.
			bytes := bytes max: (out inject: 0 into: [ :sum :limit | sum + limit ]) ].
		(each at: 2) = #reply ifTrue: [ out removeKey: (each at: 3) ifAbsent: [ nil ] ] ].
	^ { most. bytes }
]

{ #category : #helpers }
TesseraFetchWindowTest >> observationAnswers [
	"How many answers of observations of publication have come back so far (TesseraWorld observationLog, #answer)."
	^ (self ask: #observationLog) inject: 0 into: [ :sum :each | (each at: 2) = #answer ifTrue: [ sum + 1 ] ifFalse: [ sum ] ]
]

{ #category : #tests }
TesseraFetchWindowTest >> testAFactChargePastTheBoundIsRefusedLimitExceededInEitherOrder [
	"§7.2 L2225 (TESSERA v1.6, slice 5n; §1.2 rule 6, 'The bound', L469: the fact charge of a fact that is to be staged establishes that a binding does not fit as a size does, 'so the order in which sizes and facts arrive does not decide it'): a further home D publishes a shelf X, and B a link R holding it, its key declaring X for reading. At a stager of one place whose bound holds R's closure, R and X, with their fact charges and one fact charge more but one byte, a key reads R beside an OID of B under which nothing is published. The stager awaits B once its fetches of B are answered, whether X, of D, is staged or not (§7.2 L2307). With B's observations held until X is staged, the answer's fact charge takes the count one byte past the bound; with X's fetches held until B's answer has arrived, the fact charge comes first, before the closure is staged, and X no longer fits what the bound has left. Both attempts are refused NotAdmitted(LimitExceeded(stagedBytes)), neither UnstagedDependency."
	| other x replies response root unused bound stager after answers before |
	other := self openStager: [ :each | each ].
	x := (self submit: #publishLink:holding: with: { 1. nil } at: other token: 'x') result oid.
	replies := self deliver: (Tessera attemptOn: target reading: { self standInOf: x } testing: #() requestId: (alice requestId: 'r') send: #publishLink:holding: withArguments: { 2. self standInOf: x } attempt: 1) toHome: configuration home.
	response := self responseOn: replies after: 3000.
	self assert: (response notNil and: [ response isCommitted ]) description: 'R was not published: ' , response printString.
	root := self standInOf: response result oid.
	self runFor: 1000.
	unused := (self unpublishedOfB: 1) first.
	bound := (self closureBytesOf: root oid home: configuration home) + (self closureBytesOf: x home: other first home) + (3 * TesseraProfile factCharge) - 1.
	stager := self openStager: [ :each | each withStagedBytes: bound places: 1 deadline: self deadlineMicros ].
	self fault: { #holdObservations. configuration home } asReadOnlyCopy.
	after := self at: stager send: #labelOf: with: { root } reading: { root. unused } testing: #() token: 'after' attempt: 1.
	self assert: (self run: [ self repliedRoots includes: x ] within: 600) description: 'X was not fetched'.
	self runFor: 100.
	self assert: after size equals: 0.
	self fault: { #releaseObservations. configuration home } asReadOnlyCopy.
	self assert: (self run: [ after size > 0 ] within: 1000) description: 'the first attempt was not decided'.
	self assert: (self responseOn: after) isRefused: #'LimitExceeded(stagedBytes)'.
	self assert: ((self at: stager ask: #placeHolds) last at: 9) equals: bound + 1.
	answers := self observationAnswers.
	self fault: { #holdFetchesOf. x } asReadOnlyCopy.
	before := self at: stager send: #labelOf: with: { root } reading: { root. unused } testing: #() token: 'before' attempt: 1.
	self assert: (self run: [ self observationAnswers > answers ] within: 600) description: 'B was not awaited while X was held'.
	self assert: before size equals: 0.
	self fault: { #releaseFetchesOf. x } asReadOnlyCopy.
	self assert: (self run: [ before size > 0 ] within: 1000) description: 'the second attempt was not decided'.
	self assert: (self responseOn: before) isRefused: #'LimitExceeded(stagedBytes)'.
	Transcript show: 'a fact charge past the bound, L2225, bound ' , bound printString , ' bytes: B''s answer after the closure and before it, LimitExceeded(stagedBytes) both'; cr
]
