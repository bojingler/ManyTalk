"Time in staging on a simulated group of three (TESSERA §1.2 rules 6 and 8, §7.2 L2233–L2238 and L2248–L2263; TM5's slices 5d1 and 5d2), on the ground of TesseraStagingCase: the case's home supplies, and each test opens a further home that stages, at the gate's staging deadline of one second. The world's faults make the suppliers slow (#slowSupplier: an answer carrying more members' bytes than the fault names arrives later, an answer with no members — a probe's — at once), sign one member to a reply (#signEach), or not answer at all (#silenceSupplier); its fetch log gives the reply times (replyTimesAbove:), and the stager's leader keeps the record of each staging place it gave up (TesseraHome placeHolds: { pass. queued. taken. ended. released. outcome. members }, on its timer in microseconds), counts the replies it discarded unread (discardedReplies), and reports its probes (probeReport): a supplier that is slow but answers every probe has no probe fail and no attempt shed for it. Each test writes what it measured to the Transcript beside the deadline in force, as §7.2's cases ask a run to report. Early shedding for a silent supplier is TesseraProbeTest's; a cache that keeps verified members (L2237) is slice 5f's."
Class {
	#name : #TesseraStagingTimeTest,
	#superclass : #TesseraStagingCase,
	#category : 'Tessera-Simulation-Tests'
}

{ #category : #tests }
TesseraStagingTimeTest >> testAChainThatArrivesInTimeCommitsInOneAttempt [
	"§7.2 L2236 and L2238 (TM5's slice 5d1): the same chain, from the same supplier that signs one member to a reply, with every reply taking two tenths of the staging deadline: the three replies arrive in time, and the request commits in one attempt, its turn reading the whole chain from what was staged. The run reports the reply times beside the deadline."
	| chain stager reader response holds times |
	chain := self publish: #publishChainOf: with: #(3) token: 'chain'.
	stager := self stager: self places: 1.
	self fault: { #signEach. self leader. configuration home. true } asReadOnlyCopy.
	self fault: { #slowSupplier. self leader. configuration home. self replyTicks: 2. 0 } asReadOnlyCopy.
	reader := self at: stager send: #sumAlong: with: { self standInOf: chain } reading: { self standInOf: chain } testing: #() token: 'chain-fast' attempt: 1.
	self runFor: 3000.
	response := self responseOn: reader.
	self assert: (response notNil and: [ response isCommitted ]) description: 'not committed: ' , response printString.
	self assert: response result equals: 6.
	holds := self at: stager ask: #placeHolds.
	self assert: holds size equals: 1.
	self assert: (holds first at: 6) equals: #staged.
	self assert: (holds first at: 7) equals: 3.
	self assert: (self fetchingOf: holds first) < self deadlineMicros.
	times := self replyTimesAbove: 0.
	self assert: times size equals: 3.
	times do: [ :each | self assert: (each between: (self replyTicks: 2) + 2 and: (self replyTicks: 2) + 20) description: 'a reply time of ' , each printString ].
	Transcript show: 'staging time, a chain within the deadline: replies of ' , times printString , ' ms under a staging deadline of ' , self deadlineTicks printString , ' ms; staged in ' , ((self fetchingOf: holds first) // 1000) printString , ' ms'; cr
]

{ #category : #tests }
TesseraStagingTimeTest >> testAClosureThatFitsInBytesAndNotInTime [
	"§7.2 L2233–L2235, L2238 and L2262 (TM5's slice 5d1; §1.2 rule 6, 'Bytes and time are two bounds'): a cold chain A → B → C of the first home, each child's OID learned only from its parent, from a supplier whose machine signs one member to a reply and whose every reply takes four tenths of the staging deadline. A read of A fits the bound, and its staging ends at its deadline with two members staged: the attempt ends NotAdmitted(UnstagedDependency), never LimitExceeded(stagedBytes), and is not evaluated; it gives up its one place to the attempt behind it in the queue, which stages and commits. The third reply arrives after the deadline and is discarded unread. The run reports the reply times beside the deadline."
	| chain stager slow behind holds times |
	chain := self publish: #publishChainOf: with: #(3) token: 'chain'.
	stager := self stager: self places: 1.
	self fault: { #signEach. self leader. configuration home. true } asReadOnlyCopy.
	self fault: { #slowSupplier. self leader. configuration home. self replyTicks: 4. 0 } asReadOnlyCopy.
	slow := self at: stager send: #sumAlong: with: { self standInOf: chain } reading: { self standInOf: chain } testing: #() token: 'chain-slow' attempt: 1.
	self runFor: 20.
	behind := self at: stager send: #stock:count: with: { 'behind'. 1 } reading: #() testing: { self standInOf: chain } token: 'chain-behind' attempt: 1.
	self runFor: 3000.
	self assert: (self responseOn: slow) isRefused: #UnstagedDependency.
	self assert: (self responseOn: behind) isCommitted description: 'the attempt behind was not given the place'.
	holds := self at: stager ask: #placeHolds.
	self assert: holds size equals: 2.
	self assert: (holds first at: 6) equals: #UnstagedDependency.
	self assert: (holds first at: 7) equals: 2.
	self assert: (self fetchingOf: holds first) >= self deadlineMicros.
	self assertFetchingWithinTheDeadline: holds.
	self assert: (holds last at: 6) equals: #staged.
	self assert: (holds last at: 3) >= (holds first at: 5) description: 'the place was given before it was given up'.
	self assert: (self at: stager ask: #discardedReplies) equals: 1.
	times := self replyTimesAbove: 0.
	self assert: times size equals: 3.
	times do: [ :each | self assert: (each between: (self replyTicks: 4) + 2 and: (self replyTicks: 4) + 20) description: 'a reply time of ' , each printString ].
	Transcript show: 'staging time, a chain slower than the deadline: replies of ' , times printString , ' ms under a staging deadline of ' , self deadlineTicks printString , ' ms; staged ' , (holds first at: 7) printString , ' of 3 members'; cr
]

{ #category : #tests }
TesseraStagingTimeTest >> testASlowSupplierOfALargeClosureHoldsAPlaceUntilTheDeadline [
	"§7.2 L2259, L2262 and L2263 (TM5's slices 5d1 and 5d2): a supplier of the first home that takes twice the staging deadline to send a closure larger than a small one, and sends the small one, and the answer to every probe, at once. An attempt that declares the large closure, which fits the bound, ends NotAdmitted(UnstagedDependency) at its deadline, holding its one place no longer; an attempt that declares the small closure, queued behind it, is then given the place, staged and committed. No probe of the supplier fails, and no attempt is shed for it. The large reply arrives after the deadline and is discarded unread. The run reports the longest time a place was held, beside the deadline and the time of the evaluation that followed."
	| large small threshold stager big little admitted holds longest |
	large := self publish: #publishCatalogue:of: with: #(6 64) token: 'large'.
	small := self publish: #publishCatalogue:of: with: #(0 0) token: 'small'.
	threshold := self closureBytesOf: small.
	self assert: (self closureBytesOf: large) > threshold.
	stager := self stager: self places: 1.
	self fault: { #slowSupplier. self leader. configuration home. 2 * self deadlineTicks. threshold } asReadOnlyCopy.
	big := self at: stager send: #sumOfLabelsIn: with: { self standInOf: large } reading: { self standInOf: large } testing: #() token: 'slow-big' attempt: 1.
	self runFor: 20.
	little := self at: stager send: #labelOf: with: { self standInOf: small } reading: { self standInOf: small } testing: #() token: 'slow-little' attempt: 1.
	self runFor: 4000.
	self assert: (self responseOn: big) isRefused: #UnstagedDependency.
	admitted := self responseOn: little.
	self assert: (admitted notNil and: [ admitted isCommitted ]) description: 'the small closure was not staged: ' , admitted printString.
	self assert: admitted result equals: 'catalogue'.
	holds := self at: stager ask: #placeHolds.
	self assert: holds size equals: 2.
	self assert: (holds first at: 6) equals: #UnstagedDependency.
	self assert: (holds first at: 7) equals: 0.
	self assertFetchingWithinTheDeadline: holds.
	self assert: (holds last at: 3) >= (holds first at: 5) description: 'the place was given before it was given up'.
	self assert: (self at: stager ask: #discardedReplies) equals: 1.
	self assertNothingShedAt: stager.
	longest := holds inject: holds first into: [ :most :each | ((each at: 5) - (each at: 3)) > ((most at: 5) - (most at: 3)) ifTrue: [ each ] ifFalse: [ most ] ].
	Transcript show: 'staging time, a slow supplier: the longest hold ' , (((longest at: 5) - (longest at: 3)) // 1000) printString , ' ms beside a staging deadline of ' , self deadlineTicks printString , ' ms, its fetching ' , ((self fetchingOf: longest) // 1000) printString , ' ms and the evaluation that followed ' , (((longest at: 5) - (longest at: 4)) // 1000) printString , ' ms'; cr
]

{ #category : #tests }
TesseraStagingTimeTest >> testPlacesHeldForTheWholeDeadline [
	"§7.2 L2252–L2253 (TM5's slices 5d1 and 5d2; §1.2 rule 8, 'The wait for a place'): at a stager of four places and an attempt queue of nine positions, eight keys fill the queue but one, each declaring a closure of the first home whose supplier answers it more slowly than the staging deadline, and every probe at once, so that nothing is shed for it; behind them a key H declares a small closure the supplier sends at once. The slow attempts take the places four at a time, each holding its place for the whole deadline and ending NotAdmitted(UnstagedDependency) without an evaluation; H is given a place in the order of the queue, stages and commits. The time until H is given a place is no more than one deadline for each group of four slow attempts ahead of it, with the evaluations between. The run reports that time and the bound."
	| large small threshold stager slowOnes h admitted holds hold before bound waited |
	large := self publish: #publishCatalogue:of: with: #(6 64) token: 'large'.
	small := self publish: #publishCatalogue:of: with: #(0 0) token: 'small'.
	threshold := self closureBytesOf: small.
	stager := self openStager: [ :each | (each withStagedBytes: TesseraProfile gateStagedBytes places: 4 deadline: self deadlineMicros) withQueueOf: 9 groupsOf: 64 ].
	self fault: { #slowSupplier. self leader. configuration home. 2 * self deadlineTicks. threshold } asReadOnlyCopy.
	slowOnes := (1 to: 8) collect: [ :each | self at: stager send: #sumOfLabelsIn: with: { self standInOf: large } reading: { self standInOf: large } testing: #() token: 'held-' , each printString attempt: 1 ].
	self runFor: 20.
	h := self at: stager send: #labelOf: with: { self standInOf: small } reading: { self standInOf: small } testing: #() token: 'held-h' attempt: 1.
	self runFor: 5000.
	slowOnes do: [ :each | self assert: (self responseOn: each) isRefused: #UnstagedDependency ].
	admitted := self responseOn: h.
	self assert: (admitted notNil and: [ admitted isCommitted ]) description: 'H was not staged: ' , admitted printString.
	holds := self at: stager ask: #placeHolds.
	self assert: holds size equals: 9.
	self assertFetchingWithinTheDeadline: holds.
	hold := holds detect: [ :each | (each at: 6) = #staged ].
	before := holds select: [ :each | (each at: 6) = #UnstagedDependency ].
	self assert: before size equals: 8.
	before do: [ :each |
		self assert: (self fetchingOf: each) >= self deadlineMicros description: 'a slow attempt let its place go before its deadline'.
		self assert: (each at: 5) <= (hold at: 3) description: 'H was given a place ahead of a slow attempt' ].
	bound := (8 / 4) ceiling * self deadlineMicros + (before inject: 0 into: [ :sum :each | sum + ((each at: 5) - (each at: 4)) ]).
	waited := (hold at: 3) - (hold at: 2).
	self assert: waited <= bound description: 'H waited ' , waited printString , ' µs, past ' , bound printString.
	self assert: waited > self deadlineMicros description: 'H did not wait behind the second group of slow attempts'.
	self assertNothingShedAt: stager.
	Transcript show: 'staging time, places held for the whole deadline: H given a place after ' , (waited // 1000) printString , ' ms, the bound ' , (bound // 1000) printString , ' ms (8 slow attempts, 4 places, a deadline of ' , self deadlineTicks printString , ' ms)'; cr
]

{ #category : #tests }
TesseraStagingTimeTest >> testSilentKeysTakePlacesInTurnAndSuspendNothing [
	"§7.2 L2248–L2251 (TM5's slices 5d1 and 5d2; §1.2 rules 6 and 8): at a stager of four places, as many keys declare an object of the first home, whose supplier does not answer, and behind them a key H declares an object of a third home, whose supplier is healthy. Each silent staging ends no later than its deadline, its attempt NotAdmitted(UnstagedDependency) without an evaluation; H is given a place when one is free, in the order of the queue, and stages and commits. The silent supplier never recovers: retried well over a deadline after the last probe of it failed — so that its failure is no evidence any more, and nothing is shed (rule 8, 'Early shedding'; TesseraProbeTest sheds) —, the silent keys take places again in their turn, each for no longer than the deadline, and a later key of the healthy home still commits behind them."
	| catalogue healthy published remote stager silent h retries later holds allHolds report |
	catalogue := self publish: #publishCatalogue:of: with: #(0 0) token: 'catalogue'.
	healthy := self stager: self places: 4.
	published := self at: healthy send: #publishCatalogue:of: with: #(0 0) reading: #() testing: #() token: 'healthy' attempt: 1.
	self runFor: 1000.
	remote := self standInOf: (self responseOn: published) result oid.
	stager := self stager: self places: 4.
	self fault: { #silenceSupplier. self leader. configuration home } asReadOnlyCopy.
	silent := (1 to: 4) collect: [ :each | self at: stager send: #labelOf: with: { self standInOf: catalogue } reading: { self standInOf: catalogue } testing: #() token: 'silent-' , each printString attempt: 1 ].
	self runFor: 20.
	h := self at: stager send: #labelOf: with: { remote } reading: { remote } testing: #() token: 'silent-h' attempt: 1.
	self runFor: 3500.
	silent do: [ :each | self assert: (self responseOn: each) isRefused: #UnstagedDependency ].
	self assert: (self responseOn: h) isCommitted description: 'H was not staged behind the silent keys'.
	holds := self at: stager ask: #placeHolds.
	self assert: holds size equals: 5.
	self assertFetchingWithinTheDeadline: holds.
	self assert: (holds last at: 6) equals: #staged.
	(holds copyFrom: 1 to: 4) do: [ :each | self assert: (each at: 5) <= (holds last at: 3) description: 'H was given a place out of turn' ].
	retries := (1 to: 4) collect: [ :each | self at: stager send: #labelOf: with: { self standInOf: catalogue } reading: { self standInOf: catalogue } testing: #() token: 'silent-' , each printString attempt: 2 ].
	self runFor: 20.
	later := self at: stager send: #labelOf: with: { remote } reading: { remote } testing: #() token: 'silent-later' attempt: 1.
	self runFor: 3000.
	retries do: [ :each | self assert: (self responseOn: each) isRefused: #UnstagedDependency ].
	self assert: (self responseOn: later) isCommitted description: 'the silent keys suspended a later key of a healthy home'.
	allHolds := self at: stager ask: #placeHolds.
	self assert: allHolds size equals: 10.
	self assertFetchingWithinTheDeadline: allHolds.
	report := self at: stager ask: #probeReport.
	self assert: (report at: 3) >= 2 description: 'the silent supplier''s probes did not fail: ' , report printString.
	self assert: (report at: 4) equals: 0
]
