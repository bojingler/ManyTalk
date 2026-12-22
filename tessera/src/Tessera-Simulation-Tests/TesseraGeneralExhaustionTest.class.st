"§7.3's general resource exhaustion test with concurrent homes and entries of the largest size (TESSERA L2497 to L2504; §2.4; TM6's slice 6i2; with one home and small entries it is TesseraStorageClassTest's): eight homes in one simulated group of three, whose stores have a quota Q of 32 MiB (reported, as a gate run must; the profile's is 8 GiB), so that a home's quota, an eighth, holds one transition at the transition bound of 960 KiB and what its copy can take of it, and seven of them fill the group's normal high-water mark, which the eighth then meets with its own quota empty. Checkpoint storage is withheld from every voter while mutations, strict reads and retry lookups are delivered to all eight homes at once. The case follows the test's four points: admission sheds before the reserves are touched, each delivery answered as its protocol says; admitted work resolves, a session is closed and a new leader becomes ready from the reserves; what was refused erased nothing; and with the storage given back the homes checkpoint, the logs are dropped, and every home serves again, the refused keys among them. The second case holds the account to its word: no copy takes more than its home's holdings said, for the requests that make a copy grow most beside their entries."
Class {
	#name : #TesseraGeneralExhaustionTest,
	#superclass : #TesseraManyHomesCase,
	#category : 'Tessera-Simulation-Tests'
}

{ #category : #running }
TesseraGeneralExhaustionTest >> classNames [
	^ #(#TesseraShopFixture #TesseraItemFixture #TesseraShelfFixture)
]

{ #category : #running }
TesseraGeneralExhaustionTest >> configure: aConfiguration [
	"Ticks of 6.4 s, an inclusion lag bound of 12.8 s, and T_retire 600 s, so that nothing is retired within the case."
	^ (aConfiguration withTicksOf: 6400000 rateBound: 101 / 100) withRetirementAfter: 600000000 inclusionLag: 12800000
]

{ #category : #helpers }
TesseraGeneralExhaustionTest >> every: someResponses are: aKind [
	"Whether every response came and is of aKind."
	^ someResponses allSatisfy: [ :each | each notNil and: [ each kind = aKind ] ]
]

{ #category : #helpers }
TesseraGeneralExhaustionTest >> fillFrom: someSizes [
	"Mutations, strict reads and retry lookups of the token 'small' delivered to every home at once, round after round: the mutations of one size after the other, the next size once every home refuses this one, then reads and lookups until every home refuses both. Every delivery is answered on the way, a refused mutation NotAdmitted(ResourceExhausted). Answers how many rounds it took."
	| var rounds |
	rounds := 0.
	someSizes do: [ :size | | var admitted |
		admitted := true.
		[ admitted ] whileTrue: [ | answers |
			rounds := rounds + 1.
			answers := self mutateEvery: size + rounds token: 'f' , rounds printString attempt: 1.
			self assert: (answers allSatisfy: [ :each | each notNil and: [ each isCommitted or: [ each kind = #notAdmitted and: [ each text = #ResourceExhausted ] ] ] ]).
			admitted := (answers anySatisfy: [ :each | each isCommitted ]) and: [ rounds < 60 ] ] ].
	[ ((self every: self readEvery are: #unavailable) and: [ self every: (self lookUpEvery: 'small' size: 100) are: #outcomeUnknown ]) or: [ rounds >= 120 ] ] whileFalse: [ rounds := rounds + 1 ].
	^ rounds
]

{ #category : #running }
TesseraGeneralExhaustionTest >> homeCount [
	^ 8
]

{ #category : #helpers }
TesseraGeneralExhaustionTest >> largestGrowth [
	"The size whose mutation (mutationOf:) is charged exactly the transition bound (R5.5; TesseraHomeTest testATransitionAtTheBoundCommits): one of 64 KiB at the last home commits first, and its charge, recomputed from its entry, gives the size, since from there on the charge grows by one with each byte."
	| transition |
	self assert: (self submit: (self mutationOf: 65536) first with: (self mutationOf: 65536) last token: 'probe' attempt: 1 home: homes size) isCommitted.
	transition := self lastTransition first.
	^ 65536 + TesseraProfile transitionBound - (TesseraRecords chargeOfBinding: (transition at: 3) dependencies: (transition at: 9) size objects: (transition at: 5) outcome: (transition at: 4) effects: #())
]

{ #category : #helpers }
TesseraGeneralExhaustionTest >> lastTransition [
	"The last completion the group committed, decoded, and the bytes of its entry."
	| entry |
	entry := ((self ask: #committedLog) asArray select: [ :each | each type = #mutationCompletion ]) last.
	^ { TesseraTce decode: entry payload. entry payload size }
]

{ #category : #helpers }
TesseraGeneralExhaustionTest >> lookUpEvery: aToken size: aSize [
	"A retry lookup of aToken's mutation of about aSize bytes delivered to every home at once."
	| mutation |
	mutation := self mutationOf: aSize.
	^ self atEveryHome: [ :place | self deliver: (self attempt: mutation first with: mutation last token: aToken attempt: 1 home: place) operation: #lookUp: home: place ]
]

{ #category : #helpers }
TesseraGeneralExhaustionTest >> mutateEvery: aSize token: aToken attempt: anInteger [
	"A mutation of about aSize bytes (mutationOf:) delivered to every home at once, under aToken; the responses in the homes' order."
	| mutation |
	mutation := self mutationOf: aSize.
	^ self atEveryHome: [ :place | self deliver: (self attempt: mutation first with: mutation last token: aToken attempt: anInteger home: place) operation: #submit: home: place ]
]

{ #category : #helpers }
TesseraGeneralExhaustionTest >> readEvery [
	"A strict read of the item 'x' delivered to every home at once."
	^ self atEveryHome: [ :place | self deliver: (self queryBytes: #countOf: with: #('x') home: place) operation: #query: home: place ]
]

{ #category : #running }
TesseraGeneralExhaustionTest >> rootClass [
	^ #TesseraShopFixture
]

{ #category : #running }
TesseraGeneralExhaustionTest >> storeQuota [
	"Q scaled to 32 MiB: a home's quota 4 MiB, the group's normal high-water mark 70% of Q."
	^ 32 * 1024 * 1024
]

{ #category : #tests }
TesseraGeneralExhaustionTest >> testConcurrentHomesFillTheGroupAndComeBack [
	"§7.3 'General resource exhaustion test' (L2497 to L2504), the class comment's course."
	| largest mutation first refused before carol leader next |
	self withholdAll: true.
	self assert: (self every: (self atEveryHome: [ :place | self deliver: (self attempt: #stock:count: with: #('x' 5) token: 'stock' attempt: 1 home: place) operation: #submit: home: place ]) are: #committed).
	largest := self largestGrowth.
	mutation := self mutationOf: largest.
	self assert: (self every: (self mutateEvery: 100 token: 'small' attempt: 1) are: #committed).
	first := self mutateEvery: largest token: 'largest' attempt: 1.
	self assert: (first allSatisfy: [ :each | each notNil ]) description: 'every request is answered'.
	refused := (1 to: homes size) select: [ :place | (first at: place) isCommitted not ].
	self assert: refused notEmpty.
	self assert: homes size - refused size >= 6.
	self assert: (refused allSatisfy: [ :place | (first at: place) text = #ResourceExhausted ]).
	self assert: self lastTransition last > TesseraProfile transitionBound.
	self assert: self lastTransition last <= TesseraProfile entryBound.
	self assert: ((self useOf: refused last) first + (self useOf: refused last) last) * 4 < self homeShare description: 'the refused home''s own quota has room: the group''s is spent'.
	self assert: (self fillFrom: #(300000 64000 16000 4000 1000 100)) < 120 description: 'every delivery is refused in the end'.
	self assert: self groupUse + 300 > self groupShare description: 'the normal budget is in fact full'.
	self assert: self groupUse <= (self groupShare + self controlGrowth) description: 'only control entries pass it'.
	self assert: ((1 to: homes size) allSatisfy: [ :place | (self useOf: place) first + (self useOf: place) last <= self homeShare ]).
	self assert: (self every: (self mutateEvery: 100 token: 'small' attempt: 2) are: #outcomeUnknown) description: 'a retry of a recorded key'.
	self assert: ((self mutateEvery: 7 token: 'late' attempt: 1) allSatisfy: [ :each | each kind = #notAdmitted and: [ each text = #ResourceExhausted ] ]).
	self assert: ((self ask: #roles) allSatisfy: [ :each | (each at: 4) = (each at: 5) ]) description: 'every admitted entry resolved'.
	leader := self leader.
	before := self storage detect: [ :each | each first = leader ].
	carol := TesseraSession issuedBy: authority to: 'carol' utf8Encoded.
	self assert: (self close: (TesseraSessionClose session: carol session requester: nil statement: (authority request: #closeSession:requestedBy: with: carol session with: carol caller) observation value) at: leader) kind equals: #closed.
	self assert: ((self storage detect: [ :each | each first = leader ]) at: 3) > (before at: 3) description: 'the closure took the reclamation reserve'.
	self fault: { #crash. leader } asReadOnlyCopy.
	self runFor: 3000.
	next := self leader.
	self assert: ((self mutateEvery: 7 token: 'late' attempt: 2) allSatisfy: [ :each | each kind = #notAdmitted and: [ each text = #ResourceExhausted ] ]) description: 'the new leader is ready at every home, and refuses alike'.
	self assert: ((self storage detect: [ :each | each first = next ]) at: 4) > (before at: 4) description: 'its blocks took the readiness reserve'.
	self fault: { #restart. leader } asReadOnlyCopy.
	self runFor: 1000.
	self assert: (self bases allSatisfy: [ :each | (each at: 2) = 0 ]) description: 'nothing was dropped while storage was withheld'.
	self withholdAll: false.
	self assert: self secondsUntilEveryLogIsDropped notNil description: 'every voter dropped its log''s prefix'.
	self assert: (self homeStorage allSatisfy: [ :each | (each at: 3) > 0 ]) description: 'every home has a copy'.
	self assert: (self storage allSatisfy: [ :each | (each at: 5) <= (each at: 6) ]).
	self assert: (self every: (self lookUpEvery: 'small' size: 100) are: #committed) description: 'no record was lost'.
	refused do: [ :place |
		self assert: (self lookUp: mutation first with: mutation last token: 'largest' home: place) kind equals: #unrecorded.
		self assert: (self submit: mutation first with: mutation last token: 'largest' attempt: 2 home: place) isCommitted ].
	self assert: (self every: (self mutateEvery: 7 token: 'late' attempt: 3) are: #committed).
	self assert: (self readEvery allSatisfy: [ :each | each kind = #read and: [ each result = 5 ] ]).
	1 to: homes size do: [ :place | self assert: (self digestsAt: place) asSet size equals: 1 ]
]

{ #category : #tests }
TesseraGeneralExhaustionTest >> testNoCopyTakesMoreThanItsHomesHoldings [
	"§2.4, 'Where exact size is not yet known, reserve a safe upper bound': for the requests whose completion adds most to a copy beside its entry — the largest result, kept twice; sixteen effects, each an outbox item with its row; many small new objects, each with a row of its publication; a recorded rejection; the least request —, the copy the leader's store then takes is no larger than the home's holdings said just before."
	| cases |
	cases := { #(#bytesOfSize: 65527). #(#bytesOfSize: 1). #(#enqueueMany: 16). #(#enqueueMany: 1). #(#publishLeaves: 1). #(#publishLeaves: 60). #(#keepItems: 60). #(#countOf: 'none') }.
	1 to: cases size do: [ :i | | said copy answer |
		answer := self submit: (cases at: i) first with: { (cases at: i) last } token: 'c' , i printString attempt: 1 home: 1.
		self assert: (#(#committed #rejected) includes: answer kind) description: 'an entry was committed'.
		said := (self useOf: 1) last.
		self checkpoint: 1.
		copy := (self useOf: 1) at: 2.
		self assert: copy > 0.
		self assert: copy <= said description: 'the copy after request ' , i printString , ' takes ' , copy printString , ' of ' , said printString ]
]

{ #category : #helpers }
TesseraGeneralExhaustionTest >> controlGrowth [
	"What the committed control entries can add to the homes' copies (TesseraProfile copyGrowthOf:size:): they are admitted from the reserves, so what they add may pass the normal high-water mark, as the checkpoints do that are tried again while their storage is withheld."
	^ ((self ask: #committedLog) asArray reject: [ :each | (TesseraProfile storageClassOf: each type) = #normal ])
		inject: 0
		into: [ :sum :each | sum + (TesseraProfile copyGrowthOf: each type size: each payload size) ]
]

{ #category : #running }
TesseraGeneralExhaustionTest >> settleTicks [
	"Half a second: every home's answer is there well within it, and each second with the copies of the largest entries costs the simulated store their verification at every heartbeat."
	^ 500
]

{ #category : #helpers }
TesseraGeneralExhaustionTest >> secondsUntilEveryLogIsDropped [
	"Run until every voter's log begins after a base, 15 s at most; answers the whole seconds it took, or nil."
	1 to: 15 do: [ :second |
		self runFor: 1000.
		(self bases allSatisfy: [ :each | (each at: 2) > 0 ]) ifTrue: [ ^ second ] ].
	^ nil
]

{ #category : #helpers }
TesseraGeneralExhaustionTest >> mutationOf: aSize [
	"{ selector. arguments } of a mutation of about aSize bytes, of the shop's operations that the history format knows, so that the checker judges the run: a result of aSize bytes up to 65,000, one published object of aSize bytes past that."
	^ aSize > 65000
		ifTrue: [ { #publishBlob:. { aSize } } ]
		ifFalse: [ { #bytesOfSize:. { aSize } } ]
]

{ #category : #running }
TesseraGeneralExhaustionTest >> outrunsTheHistoryFormat [
	"testNoCopyTakesMoreThanItsHomesHoldings alone: sixteen effects in one request and new objects kept without a publication (enqueueMany:, keepItems:) are what makes a copy grow most beside its entry, and no operation of the format's shop-2 does either, so the checker would refuse the history as unsupported. The concurrent case keeps to the format's operations and is checked."
	^ self selector = #testNoCopyTakesMoreThanItsHomesHoldings
]
