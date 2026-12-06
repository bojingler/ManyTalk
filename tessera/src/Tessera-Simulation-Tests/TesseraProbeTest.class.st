"Probes and early shedding on a simulated group of three (TESSERA §1.2 rule 8, 'Probes', 'Early shedding'; §7.2 L2236–L2244; TM5's slice 5d2), on the ground of TesseraStagingCase, at the gate's staging deadline of one second. A stager's leader probes each home a staging that begins fetches from — a fetch of limit zero, answered by a reply that verifies within one deadline or failed at its end — and sheds an attempt waiting for a place, NotAdmitted(UnstagedDependency) before it takes one, only where its own last probe of a home the attempt fetches from failed, in its current term, no longer than a deadline ago, with none answered since. The silent supplier is the world's #silenceSupplier, and #answerFetches its recovery; the stager's leader reports its probes (probeReport: { sent. answered. failed. shed }) and the attempts it shed (shedRecords: { at. home. failedAt. oid }, on its timer in microseconds). Each test that §7.2 asks to report writes what it measured to the Transcript. A supplier that is slow but answers every probe has no probe fail and no attempt shed for it: TesseraStagingTimeTest's slow suppliers assert so (§7.2 L2237, L2243), and a staging that ends at its deadline is no evidence there. Out of 5d2: a cache that stages a shed key (L2242, slice 5f), a probe under protected mode (L2245, TM6), and observations of publication (L2238, slice 5e)."
Class {
	#name : #TesseraProbeTest,
	#superclass : #TesseraStagingCase,
	#category : 'Tessera-Simulation-Tests'
}

{ #category : #helpers }
TesseraProbeTest >> assertNoShedOnOldEvidence: someSheds [
	"No attempt was shed on a probe that failed longer ago than one staging deadline (§7.2 L2240)."
	someSheds do: [ :each | self assert: each first - (each at: 3) <= self deadlineMicros description: 'shed on a probe that failed too long ago: ' , each printString ]
]

{ #category : #helpers }
TesseraProbeTest >> healthyRemote [
	"A stand-in of a catalogue published at a further home of the group, whose suppliers answer."
	| healthy published |
	healthy := self stager: self places: 4.
	published := self at: healthy send: #publishCatalogue:of: with: #(0 0) reading: #() testing: #() token: 'healthy' attempt: 1.
	self runFor: 1000.
	^ self standInOf: (self responseOn: published) result oid
]

{ #category : #helpers }
TesseraProbeTest >> leaderReading [
	"The leader's timer now, in microseconds, the timer its probes and shed records read."
	^ (world request: #readingOf: with: self leader) observation value
]

{ #category : #helpers }
TesseraProbeTest >> silentKey: anInteger attempt: anAttempt at: aStager reading: anOid [
	"Attempt anAttempt of the key numbered anInteger, reading the label of the shelf anOid of the first home and declaring it for reading, delivered now to aStager's leader: the queue its response comes back on."
	^ self at: aStager send: #labelOf: with: { self standInOf: anOid } reading: { self standInOf: anOid } testing: #() token: 'key-' , anInteger printString attempt: anAttempt
]

{ #category : #tests }
TesseraProbeTest >> testANewLeaderHoldsNoEvidence [
	"§7.2 L2241, 'Evidence is the leader's own' (TM5's slice 5d2; §1.2 rule 8: the evidence is the leader's own, in its current term): every replica of the first home is silenced, so that a stager's leader on any machine meets a silent supplier. The first leader's probe fails and it sheds an attempt; then it crashes, and a new leader is elected. The new leader holds no evidence: four keys take its places, each holding it until its deadline, and a fifth waits for a place and is not shed until the new leader's own probe has failed, sent when its first staging began. No report of another machine reaches a leader's probes in this port, so nothing could be shed on one; a staging that ends at its deadline with nothing received is no evidence either (TesseraStagingTimeTest's slow suppliers)."
	| catalogue stager first shedFirst oldLeader after waiting holds sheds started |
	catalogue := self publish: #publishCatalogue:of: with: #(0 0) token: 'catalogue'.
	stager := self stager: self places: 4.
	#(1 2 3) do: [ :each | self fault: { #silenceSupplier. each. configuration home } asReadOnlyCopy ].
	first := (1 to: 4) collect: [ :each | self silentKey: each attempt: 1 at: stager reading: catalogue ].
	self runFor: 1200.
	shedFirst := self silentKey: 5 attempt: 1 at: stager reading: catalogue.
	self runFor: 100.
	first do: [ :each | self assert: (self responseOn: each) isRefused: #UnstagedDependency ].
	self assert: (self responseOn: shedFirst) isRefused: #UnstagedDependency.
	self assert: ((self at: stager ask: #probeReport) at: 4) equals: 1.
	oldLeader := self leader.
	self fault: { #crash. oldLeader } asReadOnlyCopy.
	self runFor: 3000.
	self deny: self leader = oldLeader.
	self assert: (self at: stager ask: #shedRecords) isEmpty.
	after := (6 to: 9) collect: [ :each | self silentKey: each attempt: 1 at: stager reading: catalogue ].
	self runFor: 100.
	waiting := self silentKey: 10 attempt: 1 at: stager reading: catalogue.
	self runFor: 2000.
	after do: [ :each | self assert: (self responseOn: each) isRefused: #UnstagedDependency ].
	self assert: (self responseOn: waiting) isRefused: #UnstagedDependency.
	holds := self at: stager ask: #placeHolds.
	self assert: holds size equals: 4.
	holds do: [ :each | self assert: (self fetchingOf: each) >= self deadlineMicros description: 'an attempt at the new leader gave up its place before its deadline: ' , each printString ].
	sheds := self at: stager ask: #shedRecords.
	self assert: sheds size equals: 1.
	started := holds inject: (holds first at: 3) into: [ :least :each | least min: (each at: 3) ].
	self assert: (sheds first at: 3) >= (started + self deadlineMicros) description: 'shed before the new leader''s own probe failed: ' , sheds first printString.
	self assert: sheds first first >= (sheds first at: 3)
]

{ #category : #tests }
TesseraProbeTest >> testAProbeOfNothingIsAnswered [
	"§7.2 L2244, 'A probe of nothing' (TM5's slice 5d2; §1.2 rule 8, 'Answered or failed'): a caller keeps declaring, at the first home, a healthy one, an OID under which nothing is published, one key a little over a deadline after the other, so that each staging probes it again. Every probe naming it is answered by the supplier's statement that nothing is published there, which has no signed form and verifies by lineage and timeline alone; no probe fails, and no attempt is shed. Each attempt then awaits an observation of publication at the first home and is recorded Rejected(NotYetPublished) at its observation's revision (§1.2 rule 5; slice 5e2), where it ended NotAdmitted(UnstagedDependency) before. A statement of another lineage or timeline answers no probe (TesseraSupplierTest testOnlyWhatVerifiesAnswersAProbe)."
	| stager unpublished refusals revisions report |
	stager := self stager: self places: 1.
	unpublished := TesseraOids oidOfHome: configuration home serial: configuration highSerial.
	refusals := (1 to: 4) collect: [ :each | | replies |
		replies := self silentKey: each attempt: 1 at: stager reading: unpublished.
		self runFor: 1100.
		replies ].
	revisions := self publicationRevisionsOf: configuration home.
	self assert: 4 equals: revisions size.
	(1 to: 4) do: [ :each |
		self assert: (self responseOn: (refusals at: each)) isRecordedAs: (self unpublished: #NotYetPublished oid: unpublished home: configuration home position: (revisions at: each)) ].
	report := self at: stager ask: #probeReport.
	self assert: report first equals: 4.
	self assert: (report at: 2) equals: 4.
	self assert: (report at: 3) equals: 0.
	self assert: (report at: 4) equals: 0
]

{ #category : #tests }
TesseraProbeTest >> testSheddingEndsWithinADeadlineOfRecovery [
	"§7.2 L2240, 'Recovery' (TM5's slice 5d2; §1.2 rule 8, 'What follows'): the first home's supplier is silent, and a silent key comes every 300 ms; the first take the places, and once the first probe has failed the next are shed. The supplier recovers between two probes: the probe on its way, whose fetch was lost, fails, and asks for the next, which it answers. Shedding for it ends no later than one staging deadline after it can answer, and the time of the probe it answers; a silent key then is staged and commits. No attempt is shed on a probe that failed longer ago than one deadline."
	| catalogue stager early recoveredAt late sheds report |
	catalogue := self publish: #publishCatalogue:of: with: #(0 0) token: 'catalogue'.
	stager := self stager: self places: 4.
	self fault: { #silenceSupplier. self leader. configuration home } asReadOnlyCopy.
	early := (1 to: 5) collect: [ :each | | replies |
		replies := self silentKey: each attempt: 1 at: stager reading: catalogue.
		self runFor: 300.
		replies ].
	recoveredAt := self leaderReading.
	self fault: { #answerFetches. self leader. configuration home } asReadOnlyCopy.
	late := (6 to: 9) collect: [ :each | | replies |
		replies := self silentKey: each attempt: 1 at: stager reading: catalogue.
		self runFor: 300.
		replies ].
	self runFor: 1000.
	early do: [ :each | self assert: (self responseOn: each) isRefused: #UnstagedDependency ].
	(late copyFrom: 1 to: 2) do: [ :each | self assert: (self responseOn: each) isRefused: #UnstagedDependency ].
	(late copyFrom: 3 to: 4) do: [ :each | | admitted |
		admitted := self responseOn: each.
		self assert: (admitted notNil and: [ admitted isCommitted ]) description: 'a key after the recovery was not staged: ' , admitted printString.
		self assert: admitted result equals: 'catalogue' ].
	sheds := self at: stager ask: #shedRecords.
	self assert: sheds size equals: 3.
	self assertNoShedOnOldEvidence: sheds.
	sheds do: [ :each | self assert: each first <= (recoveredAt + self deadlineMicros + (2 * self delays last * 1000)) description: 'shedding went on past a deadline after the recovery: ' , each printString ].
	report := self at: stager ask: #probeReport.
	self assert: (report at: 3) equals: 2.
	self assert: (report at: 2) >= 1 description: 'no probe was answered after the recovery: ' , report printString
]

{ #category : #tests }
TesseraProbeTest >> testSilentAttemptsAreShedFromTheFirstFailedProbe [
	"§7.2 L2236 and L2239, 'Many silent keys' and 'Shedding' (TM5's slice 5d2; §1.2 rule 8, 'Early shedding'): at a stager of four places and an attempt queue of nine positions, eight keys fill the queue but one, each declaring an object of the first home, whose supplier does not answer; behind them a key H declares an object of a third home, whose supplier is healthy and answers H's probe. Before the first probe of the silent home has failed, the places are all taken by silent attempts; from that failure on, the silent attempts waiting are shed without a place, NotAdmitted(UnstagedDependency), and no silent attempt takes a place. H is given a place within one staging deadline of the first silent staging, with the evaluations ahead of it, and commits. The silent keys go on being retried: each retry is shed at once, and the probes of the silent home follow one another while they come — each failure, an attempt shed since its probe was sent, asks for the next —, every one failing. No attempt is shed on a probe that failed longer ago than one deadline. The run reports the time until H was given a place, the number of attempts shed and the number of probes of the silent home."
	| catalogue remote stager silent h retries holds silentHolds hold sheds report evaluations started waited |
	catalogue := self publish: #publishCatalogue:of: with: #(0 0) token: 'catalogue'.
	remote := self healthyRemote.
	stager := self openStager: [ :each | (each withStagedBytes: TesseraProfile gateStagedBytes places: 4 deadline: self deadlineMicros) withQueueOf: 9 groupsOf: 64 ].
	self fault: { #silenceSupplier. self leader. configuration home } asReadOnlyCopy.
	silent := (1 to: 8) collect: [ :each | self silentKey: each attempt: 1 at: stager reading: catalogue ].
	self runFor: 20.
	h := self at: stager send: #labelOf: with: { remote } reading: { remote } testing: #() token: 'key-h' attempt: 1.
	self runFor: 1500.
	silent do: [ :each | self assert: (self responseOn: each) isRefused: #UnstagedDependency ].
	self assert: (self responseOn: h) isCommitted description: 'H was not staged behind the silent keys'.
	retries := (1 to: 6) collect: [ :each |
		self runFor: 300.
		self silentKey: each attempt: 2 at: stager reading: catalogue ].
	self runFor: 2500.
	retries do: [ :each | self assert: (self responseOn: each) isRefused: #UnstagedDependency ].
	holds := self at: stager ask: #placeHolds.
	self assert: holds size equals: 5.
	self assertFetchingWithinTheDeadline: holds.
	hold := holds detect: [ :each | (each at: 6) = #staged ].
	silentHolds := holds select: [ :each | (each at: 6) = #UnstagedDependency ].
	self assert: silentHolds size equals: 4.
	sheds := self at: stager ask: #shedRecords.
	self assert: sheds size equals: 10.
	silentHolds do: [ :each | self assert: (each at: 3) < (sheds first at: 3) description: 'a silent attempt took a place after the first probe failed' ].
	self assertNoShedOnOldEvidence: sheds.
	evaluations := silentHolds inject: 0 into: [ :sum :each | sum + ((each at: 5) - (each at: 4)) ].
	started := silentHolds inject: (silentHolds first at: 3) into: [ :least :each | least min: (each at: 3) ].
	waited := (hold at: 3) - started.
	self assert: waited <= (self deadlineMicros + evaluations + 20000) description: 'H was given a place ' , waited printString , ' µs after the first silent staging'.
	report := self at: stager ask: #probeReport.
	self assert: (report at: 2) equals: 1.
	self assert: (report at: 3) equals: report first - 1.
	self assert: (report at: 3) >= 4 description: 'the probes of the silent home did not follow one another: ' , report printString.
	self assert: (report at: 4) equals: 10.
	Transcript show: 'probes, shedding: H given a place ' , (waited // 1000) printString , ' ms after the first silent staging (a deadline of ' , self deadlineTicks printString , ' ms); ' , (report at: 4) printString , ' attempts shed; ' , (report at: 3) printString , ' probes of the silent home, each failing'; cr
]

{ #category : #tests }
TesseraProbeTest >> testAnAttemptIsNotShedForAnObjectWhoseRangeTheLeaderDoesNotHold [
	"§1.2 rule 8, 'A failed probe', L480: 'An object whose range neither holds is of no home that the leader knows until a lookup names one, and the lookup is made once the attempt's staging has begun, so the attempt is not shed on that object's account' (TESSERA v1.6, slice 5m). The first home's supplier is silent, and two silent keys at a stager of four places have the stager's leader's probe of it fail. A key then declares, under the first home's key, an OID past its first reservation, which no range holds: it is not shed, though the last probe of the home its key names failed, and that home is not probed for it; it takes a place, its lookup answers that no range holds the OID, and it is recorded Rejected(NotYetPublished) naming the OID, the stager's home and the revision its evaluation read. Before slice 5m the leader took the home from the key and shed it."
	| catalogue stager silent failed unknown key response read sheds |
	catalogue := self publish: #publishCatalogue:of: with: #(0 0) token: 'catalogue'.
	stager := self openStager: [ :each | each withStagedBytes: TesseraProfile gateStagedBytes places: 4 deadline: self deadlineMicros ].
	self fault: { #silenceSupplier. self leader. configuration home } asReadOnlyCopy.
	silent := (1 to: 2) collect: [ :each | self silentKey: each attempt: 1 at: stager reading: catalogue ].
	self runFor: 1500.
	failed := (self at: stager ask: #probeReport) at: 3.
	self assert: failed >= 1 description: 'the probe of the silent home did not fail'.
	unknown := RemoteStandIn for: (Smalltalk at: #TesseraShelfFixture) oid: (TesseraOids oidOfHome: configuration home serial: configuration highSerial + 1) timeline: 1.
	key := self at: stager send: #labelOf: with: { unknown } reading: { unknown } testing: #() token: 'unknown' attempt: 1.
	self runFor: 1500.
	silent do: [ :each | self assert: (self responseOn: each) isRefused: #UnstagedDependency ].
	response := self responseOn: key.
	self assert: (response notNil and: [ response isRejected ]) description: 'not rejected (shed?): ' , response printString.
	read := (response outcomeRecord at: 3) at: 3.
	self assert: (read isInteger and: [ read < response revision ]) description: 'the revision read is not below the turn''s: ' , response outcomeRecord printString.
	self assert: response isRecordedAs: (self unpublished: #NotYetPublished oid: unknown oid home: stager first home position: read).
	sheds := self at: stager ask: #shedRecords.
	self assert: (sheds noneSatisfy: [ :each | (each at: 4) = unknown oid ]) description: 'shed for an object of no range: ' , sheds printString
]
