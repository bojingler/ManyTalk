"The leader's optional cache of verified objects and facts on a simulated group of three (TESSERA §1.2 rule 8, 'An optional cache', 'Early shedding'; §7.2 L2222, L2223, L2248, L2269, L2324; decision T51; TM5's slice 5f), on the ground of TesseraStagingCase: the case's home supplies, and each test opens further homes that stage, at the gate's staging deadline of one second, those that keep a cache with the profile's 12 MiB at the gate staging scale, 3 MiB (cacheBytes, cachingStager:; TesseraHomeConfiguration withCacheBytes:). A stager's leader keeps each member and flag fact it staged, with its record, and stages a later attempt from them where rule 4 holds, the bytes it counts the same as by a fetch; it reports what its cache holds and did (cacheReport: { entries. bytes. hits. kept. evicted. dropped }), evicts every entry on request (evictCache, asked only while its turn does not wait for its proposal: evictAt:), and gives each hold's count toward the bound (placeHolds, its ninth element). fetchCount counts the fetches for reading in the world's fetch log, so that a run shows what was fetched and what was found. A cache changes no outcome, no count toward the bound and no recorded transition (L2324); a closure that does not fit is refused LimitExceeded(stagedBytes) cold and warm, and never without a supplier's statement of a size (L2222, L2223); a key whose declaration the cache holds is staged from it while the keys of a silent home are shed (L2269); a slow chain's retry may complete from it (L2248); and a rise of the floor drops what it keeps under a refused credential (T51). Each test that §7.2 asks to report writes what it measured to the Transcript. The cache of ranges of L2286 is not built: each attempt looks up an OID that no home holds afresh (TesseraLookupTest)."
Class {
	#name : #TesseraCacheTest,
	#superclass : #TesseraStagingCase,
	#category : 'Tessera-Simulation-Tests'
}

{ #category : #helpers }
TesseraCacheTest >> cacheBytes [
	"The cache of the stagers that keep one: the profile's 12 MiB at the gate staging scale, where the staged-byte bound is a quarter of the profile's (TesseraProfile stagingCacheBytes, gateStagedBytes, stagedBytes), 3 MiB."
	^ TesseraProfile stagingCacheBytes * TesseraProfile gateStagedBytes // TesseraProfile stagedBytes
]

{ #category : #helpers }
TesseraCacheTest >> cachingStager: aPlaceCount [
	"A stager (openStager:) of the gate's staged-byte bound, aPlaceCount places, this case's deadline and a cache of cacheBytes."
	^ self openStager: [ :each | (each withStagedBytes: TesseraProfile gateStagedBytes places: aPlaceCount deadline: self deadlineMicros) withCacheBytes: self cacheBytes ]
]

{ #category : #helpers }
TesseraCacheTest >> evictAt: aStager [
	"Evict every entry of aStager's leader's cache (TesseraHome evictCache), unless its turn waits for its proposal, when a question to it would wait behind that turn until a run answers the proposal (TesseraWorld waitsForProposal:): the entries evicted, or nil."
	| replica |
	replica := { self leader. aStager first home } asReadOnlyCopy.
	(world request: #waitsForProposal: with: replica) observation value ifTrue: [ ^ nil ].
	^ self at: aStager ask: #evictCache
]

{ #category : #helpers }
TesseraCacheTest >> fetchCount [
	"The fetches for reading the stagers have made so far, each with a limit above zero — no probe, no fetch for testing (TesseraWorld fetchLog)."
	^ ((self ask: #fetchLog) select: [ :each | (each at: 2) = #fetch and: [ (each at: 6) > 0 ] ]) size
]

{ #category : #helpers }
TesseraCacheTest >> labelOf: aShelf at: aStager token: aToken [
	"The first attempt of a key that reads the label of the shelf aShelf of the first home, declaring it for reading, delivered now to aStager's leader: the queue its response comes back on."
	^ self at: aStager send: #labelOf: with: { self standInOf: aShelf } reading: { self standInOf: aShelf } testing: #() token: aToken attempt: 1
]

{ #category : #helpers }
TesseraCacheTest >> run: aQueue at: aStager evictingEvery: someTicks [
	"Run the world 3,000 ticks — every someTicks of them evicting each entry of aStager's leader's cache (evictAt:), where someTicks is not nil —, then answer { the response on aQueue. aStager's leader's last hold. the fetches for reading made meanwhile. the entries evicted }."
	| before var evicted |
	before := self fetchCount.
	evicted := 0.
	someTicks isNil
		ifTrue: [ self runFor: 3000 ]
		ifFalse: [
			1 to: 3000 // someTicks do: [ :each |
				(self evictAt: aStager) ifNotNil: [ :count | evicted := evicted + count ].
				self runFor: someTicks ] ].
	^ { self responseOn: aQueue. (self at: aStager ask: #placeHolds) last. self fetchCount - before. evicted } asReadOnlyCopy
]

{ #category : #helpers }
TesseraCacheTest >> sumAlong: aChain at: aStager token: aToken attempt: anInteger [
	"Attempt anInteger of a key that sums the labels along the chain aChain of the first home, declaring its root for reading, delivered now to aStager's leader: the queue its response comes back on."
	^ self at: aStager send: #sumAlong: with: { self standInOf: aChain } reading: { self standInOf: aChain } testing: #() token: aToken attempt: anInteger
]

{ #category : #tests }
TesseraCacheTest >> testACacheChangesNothing [
	"§7.2 L2324, 'A cache changes nothing', on the first staging case, L2208, 'A declared closure, staged once' (TM5's slice 5f; §1.2 rule 8, 'An optional cache': 'A cache changes no outcome and no count'): a key that declares the root of a deeply immutable chain of three shelves of the first home, from a supplier whose machine signs one member to a reply, and sums the labels along it, runs at a stager with no cache, at one with a cold cache, again there with the cache that run warmed, and at a fourth whose cache is evicted every ten ticks while it stages ('The leader MAY evict any entry that no attempt holds, at any time'). Each commits in one attempt with the same result, the same three members staged and the same count toward the bound (placeHolds' bytes); the warm run fetches nothing for reading, its members staged from the cache, and the others fetch all three, the evicted one losing nothing it staged. The run reports the counts and the warm cache's report."
	| chain plain cold evicting runs report |
	chain := self publish: #publishChainOf: with: #(3) token: 'chain'.
	self fault: { #signEach. self leader. configuration home. true } asReadOnlyCopy.
	plain := self stager: self places: 4.
	cold := self cachingStager: 4.
	evicting := self cachingStager: 4.
	runs := {
		self run: (self sumAlong: chain at: plain token: 'plain' attempt: 1) at: plain evictingEvery: nil.
		self run: (self sumAlong: chain at: cold token: 'cold' attempt: 1) at: cold evictingEvery: nil.
		self run: (self sumAlong: chain at: cold token: 'warm' attempt: 1) at: cold evictingEvery: nil.
		self run: (self sumAlong: chain at: evicting token: 'evicted' attempt: 1) at: evicting evictingEvery: 10 }.
	report := self at: cold ask: #cacheReport.
	runs do: [ :each |
		self assert: (each first notNil and: [ each first isCommitted ]) description: 'not committed: ' , each first printString.
		self assert: runs first first result equals: each first result.
		self assert: #staged equals: ((each at: 2) at: 6).
		self assert: 3 equals: ((each at: 2) at: 7).
		self assert: ((runs first at: 2) at: 9) equals: ((each at: 2) at: 9) ].
	self assert: #(3 3 0 3) asArray equals: (runs collect: [ :each | each at: 3 ]) asArray.
	self assert: 3 equals: (report at: 3).
	self assert: (runs last at: 4) >= 1 description: 'nothing was evicted while the fourth key staged'.
	Transcript show: 'a cache changes nothing: no cache, cold, warm and evicted every 10 ticks each committed ' , runs first first result printString , ' with 3 members and ' , ((runs first at: 2) at: 9) printString , ' bytes toward the bound; fetches for reading ' , (runs collect: [ :each | each at: 3 ]) asArray printString , '; the warm cache ' , report printString , ' { entries. bytes. hits. kept. evicted. dropped }; ' , (runs last at: 4) printString , ' entries evicted while the fourth staged'; cr
]

{ #category : #tests }
TesseraCacheTest >> testACachedKeyIsStagedWhileOthersAreShed [
	"§7.2 L2269, 'A cache' (TM5's slice 5f; §1.2 rule 8, 'Early shedding': 'Not from a cache. The leader cannot stage what the attempt declares at B from verified entries that it already holds'): at a stager of four places, a queue of ten positions and a cache, key W reads the label of a shelf X of the first home and commits, X kept; more than two staging deadlines later, so that the probe W's staging sent is no longer recent and the next staging probes again, the first home's supplier falls silent. Eight keys each read the label of another shelf Y, and behind them key K reads X's label. Four Y keys take the places and end at their deadline; from the first failed probe of the first home on, the four Y keys waiting are shed, NotAdmitted(UnstagedDependency) without a place, but not K, whose declaration the cache holds: K takes a place, is staged from the cache and commits. The run reports the attempts shed and the cache's report."
	| x y stager warm silent k var response sheds report |
	x := self publish: #publishCatalogue:of: with: #(0 0) token: 'x'.
	y := self publish: #publishCatalogue:of: with: #(0 0) token: 'y'.
	stager := self openStager: [ :each | ((each withStagedBytes: TesseraProfile gateStagedBytes places: 4 deadline: self deadlineMicros) withQueueOf: 10 groupsOf: 64) withCacheBytes: self cacheBytes ].
	warm := self labelOf: x at: stager token: 'w'.
	self runFor: 2 * self deadlineTicks + 500.
	response := self responseOn: warm.
	self assert: (response notNil and: [ response isCommitted ]) description: 'W did not commit: ' , response printString.
	self fault: { #silenceSupplier. self leader. configuration home } asReadOnlyCopy.
	silent := (1 to: 8) collect: [ :each | self labelOf: y at: stager token: 'y-' , each printString ].
	self runFor: 20.
	k := self labelOf: x at: stager token: 'k'.
	self runFor: 2500.
	silent do: [ :each | self assert: (self responseOn: each) isRefused: #UnstagedDependency ].
	response := self responseOn: k.
	self assert: (response notNil and: [ response isCommitted ]) description: 'K was not staged from the cache: ' , response printString.
	sheds := self at: stager ask: #shedRecords.
	self assert: 4 equals: sheds size.
	report := self at: stager ask: #cacheReport.
	self assert: (report at: 3) >= 1 description: 'K was not staged from the cache: ' , report printString.
	Transcript show: 'a cached key while a silent home is shed: K committed from the cache, ' , sheds size printString , ' attempts shed; the cache ' , report printString; cr
]

{ #category : #tests }
TesseraCacheTest >> testAClosureThatDoesNotFitIsRefusedColdAndWarm [
	"§7.2 L2220–L2223, 'A closure that does not fit', with a cold cache and a warm one (TM5's slice 5f; §1.2 rule 6: only a supplier's verified statement of a size establishes LimitExceeded(stagedBytes)): at a stager that keeps a cache and whose staged-byte bound holds the first home's chain of three shelves but one byte, with the fact charges, a key reads the chain. Its first attempt, the cache cold, is refused NotAdmitted(LimitExceeded(stagedBytes)) by the size of the third shelf, the first two staged and kept; its second, the cache warm, is refused the same, the two staged from the cache and the third fetched and answered by its size. With the supplier silent, a third attempt, the cache still warm, ends NotAdmitted(UnstagedDependency), never LimitExceeded: no statement of a size arrives. Nothing is recorded against the key."
	| chain bound stager first second report third |
	chain := self publish: #publishChainOf: with: #(3) token: 'chain'.
	bound := (self closureBytesOf: chain) + (3 * TesseraProfile factCharge) - 1.
	stager := self openStager: [ :each | (each withStagedBytes: bound places: 4 deadline: self deadlineMicros) withCacheBytes: self cacheBytes ].
	first := self sumAlong: chain at: stager token: 'big' attempt: 1.
	self runFor: 3000.
	self assert: (self responseOn: first) isRefused: #'LimitExceeded(stagedBytes)'.
	self assert: 2 equals: (self at: stager ask: #cacheReport) first.
	second := self sumAlong: chain at: stager token: 'big' attempt: 2.
	self runFor: 3000.
	self assert: (self responseOn: second) isRefused: #'LimitExceeded(stagedBytes)'.
	self assert: 2 equals: ((self at: stager ask: #cacheReport) at: 3).
	self fault: { #silenceSupplier. self leader. configuration home } asReadOnlyCopy.
	third := self sumAlong: chain at: stager token: 'big' attempt: 3.
	self runFor: 3000.
	self assert: (self responseOn: third) isRefused: #UnstagedDependency.
	report := self at: stager ask: #cacheReport.
	self assert: 4 equals: (report at: 3).
	Transcript show: 'a closure that does not fit, bound ' , bound printString , ' bytes: cold and warm LimitExceeded(stagedBytes), silent and warm UnstagedDependency; the cache ' , report printString; cr
]

{ #category : #tests }
TesseraCacheTest >> testARisenFloorDropsWhatTheCacheKeeps [
	"T51, the cache's floor drops (TM5's slice 5f; §1.2 rule 5, 'Verification records': 'A staged entry whose record names a credential that the leader's floor now refuses is dropped'): key W at a stager with a cache reads the label of a shelf of the first home and commits, the shelf kept under the supplier's credential. The supplier's machine renews its credential and the floor rises past the first ({ #renew. node }, { #raiseFloor. identities }; TesseraLookupTest): every entry is dropped, and key V, reading the same shelf, fetches it again under the renewed credential and commits."
	| x stager warm var response kept identity report before again |
	x := self publish: #publishCatalogue:of: with: #(0 0) token: 'x'.
	stager := self cachingStager: 4.
	warm := self labelOf: x at: stager token: 'w'.
	self runFor: 1000.
	response := self responseOn: warm.
	self assert: (response notNil and: [ response isCommitted ]) description: 'W did not commit: ' , response printString.
	kept := (self at: stager ask: #cacheReport) first.
	self assert: kept >= 1 description: 'nothing was kept'.
	identity := (world request: #supplierCredentialOf:home: with: self leader with: configuration home) observation value identity.
	self fault: { #renew. self leader } asReadOnlyCopy.
	self fault: { #raiseFloor. { identity } asReadOnlyCopy } asReadOnlyCopy.
	self runFor: 50.
	report := self at: stager ask: #cacheReport.
	self assert: 0 equals: report first.
	self assert: kept equals: (report at: 6).
	before := self fetchCount.
	again := self labelOf: x at: stager token: 'v'.
	self runFor: 1000.
	response := self responseOn: again.
	self assert: (response notNil and: [ response isCommitted ]) description: 'V did not commit: ' , response printString.
	self assert: self fetchCount > before description: 'V was not fetched again'
]

{ #category : #tests }
TesseraCacheTest >> testASlowChainIsRetriedFromTheCache [
	"§7.2 L2248 (TM5's slice 5f; §1.2 rule 8: 'Nothing is promised of a cache'): the cold chain of TesseraStagingTimeTest's L2244 case, A → B → C of the first home, from a supplier whose machine signs one member to a reply and whose every reply takes four tenths of the staging deadline, at a stager of one place that keeps a cache: the first attempt ends at its deadline with two members staged, NotAdmitted(UnstagedDependency), and they are kept; its retry stages them from the cache, fetches the third alone, and commits. Neither outcome is required of a retry; the run reports which it was."
	| chain stager first retry response report |
	chain := self publish: #publishChainOf: with: #(3) token: 'chain'.
	stager := self cachingStager: 1.
	self fault: { #signEach. self leader. configuration home. true } asReadOnlyCopy.
	self fault: { #slowSupplier. self leader. configuration home. self replyTicks: 4. 0 } asReadOnlyCopy.
	first := self sumAlong: chain at: stager token: 'chain-slow' attempt: 1.
	self runFor: 3000.
	self assert: (self responseOn: first) isRefused: #UnstagedDependency.
	retry := self sumAlong: chain at: stager token: 'chain-slow' attempt: 2.
	self runFor: 3000.
	response := self responseOn: retry.
	report := self at: stager ask: #cacheReport.
	Transcript show: 'a slow chain retried with a cache: the retry ' , ((response notNil and: [ response isCommitted ]) ifTrue: [ 'committed' ] ifFalse: [ 'did not commit' ]) , ' under a staging deadline of ' , self deadlineTicks printString , ' ms; the cache ' , report printString; cr.
	self assert: (response notNil and: [ response isCommitted ]) description: 'the retry did not commit: ' , response printString.
	self assert: 2 equals: (report at: 3)
]
