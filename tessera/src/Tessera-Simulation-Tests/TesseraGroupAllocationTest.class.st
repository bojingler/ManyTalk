"TESSERA §7.2's leader-change cases of allocation by term (§1.1.1) for one home on a simulated group of three (TesseraGroupCase), the home's root the shop fixture of Tessera-Homes-Tests: a leader cut off while it evaluates a request that publishes, kept alive and proposing, is replaced; the new leader commits a block of its own, above every committed block, before it allocates, and publishes from it alone, so no ID it gives can equal one the old leader handed out; the old leader commits nothing and its caller is answered OutcomeUnknown or not at all; an evaluation that burned OIDs and was refused, recording nothing, and then a crash of its leader: the next leader allocates from a block of its own term, above the burned ones."
Class {
	#name : #TesseraGroupAllocationTest,
	#superclass : #TesseraGroupCase,
	#category : 'Tessera-Simulation-Tests'
}

{ #category : #running }
TesseraGroupAllocationTest >> rootClass [
	^ #TesseraShopFixture
]

{ #category : #running }
TesseraGroupAllocationTest >> classNames [
	^ #(#TesseraShopFixture #TesseraItemFixture)
]

{ #category : #helpers }
TesseraGroupAllocationTest >> committedBlocks [
	"The allocation blocks of the committed log, in order, each BLK [68, home, term, lowSerial, highSerial, lowEffect, highEffect] decoded."
	^ ((self ask: #committedLog) select: [ :each | each type = #allocationBlock ]) asArray collect: [ :each | TesseraTce decode: each payload ]
]

{ #category : #helpers }
TesseraGroupAllocationTest >> serialsOfLastTransition [
	"The serials of the OIDs whose versions the committed log's last transition records."
	| transition |
	transition := ((self ask: #committedLog) select: [ :each | each type = #mutationCompletion ]) last.
	^ ((TesseraTce decode: transition payload) at: 5) asArray collect: [ :each | TesseraOids serialOf: (TesseraObjectVersions oidOf: each) ]
]

{ #category : #helpers }
TesseraGroupAllocationTest >> leaderAmong: someNodes [
	"The voter among someNodes that leads (another, cut off, may still think it does)."
	^ ((self ask: #leaders) detect: [ :each | someNodes includes: each first ]) first
]

{ #category : #tests }
TesseraGroupAllocationTest >> testALeaderReplacedBeforeItCommitsAllocatesNothingTheNextOneDoes [
	"§7.2, 'A leader replaced before it proposes' (L2405): the leader is cut off and evaluates a request that publishes — it takes an OID from its block and proposes, alive, never committing —; the voters that remain elect another, which commits a block of its own above every committed block before it allocates, and publishes from that block alone. The old leader commits nothing: once the partition heals its caller is answered OutcomeUnknown, or not at all, and the key is unrecorded."
	| first others oldQueue second committed blocks newBlock serials old |
	first := self leader.
	others := (#(1 2 3) reject: [ :each | each = first ]) asArray.
	self fault: { #partition. { { first } asReadOnlyCopy. others asReadOnlyCopy } asReadOnlyCopy } asReadOnlyCopy.
	oldQueue := self deliver: (self attempt: #publishNew:count: with: #('a' 1) token: 't1' session: alice attempt: 1) operation: #submit: at: first after: 0.
	self runFor: 2000.
	second := self leaderAmong: others.
	committed := self submit: (self attempt: #publishNew:count: with: #('b' 1) token: 't2' session: alice attempt: 1) at: second.
	self assert: committed isCommitted.
	blocks := self committedBlocks.
	newBlock := blocks last.
	self assert: (newBlock at: 3) > (blocks first at: 3) description: 'a block of the new term'.
	self assert: ((blocks allButLast) allSatisfy: [ :each | (newBlock at: 4) > (each at: 5) ]) description: 'above every block committed before it'.
	serials := self serialsOfLastTransition.
	self assert: serials notEmpty.
	self assert: (serials allSatisfy: [ :each | each between: (newBlock at: 4) and: (newBlock at: 5) ]) description: 'published from the new block alone'.
	self fault: { #heal } asReadOnlyCopy.
	self runFor: 3000.
	old := self responseOn: oldQueue.
	self assert: (old isNil or: [ old kind = #outcomeUnknown ]) description: 'the old leader commits nothing'.
	self assert: (self lookUp: (self attempt: #publishNew:count: with: #('a' 1) token: 't1' session: alice attempt: 2) at: self leader) kind equals: #unrecorded
]

{ #category : #tests }
TesseraGroupAllocationTest >> testAnAbortWithNoRecordThenACrashLeavesTheBurnedIdsBurned [
	"§7.2, 'An abort with no record, then a crash' (L2411): an evaluation takes OIDs and is refused, recording nothing; its leader crashes; the next leader commits a block of its own, above every committed block, and allocates from it alone, so it gives none of the burned IDs."
	| first refused blocks newBlock committed serials |
	first := self leader.
	refused := self submit: (self attempt: #publishPriceList:of: with: #(3 400000) token: 't1' session: alice attempt: 1) at: first.
	self assert: refused kind equals: #notAdmitted.
	self fault: { #crash. first } asReadOnlyCopy.
	self runFor: 2000.
	committed := self submit: (self attempt: #publishNew:count: with: #('b' 1) token: 't2' session: alice attempt: 1) at: self leader.
	self assert: committed isCommitted.
	blocks := self committedBlocks.
	newBlock := blocks last.
	self assert: ((blocks allButLast) allSatisfy: [ :each | (newBlock at: 4) > (each at: 5) ]) description: 'above every earlier block, the burned IDs among them'.
	serials := self serialsOfLastTransition.
	self assert: (serials allSatisfy: [ :each | each between: (newBlock at: 4) and: (newBlock at: 5) ])
]
