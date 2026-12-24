"Tests of the leader's optional cache of verified objects and facts by itself (TESSERA §1.2 rule 8, 'An optional cache'; TesseraStagingCache; TM5's slice 5f): what it keeps within its room, counted as staging counts it, which entry it evicts, that an entry serves a turn only under the recovery lineage and timeline its record names (rule 4), and the facts it answers for testing and for reading. The cache in a home's staging, early shedding and a rise of the floor are TesseraCacheTest's, on a simulated group."
Class {
	#name : #TesseraStagingCacheTest,
	#superclass : #TestCase,
	#category : 'Tessera-Homes-Tests'
}

{ #category : #helpers }
TesseraStagingCacheTest >> bytes: aCount [
	"OBJ bytes of aCount bytes, a stand-in for a member's encoding."
	^ ByteArray withAll: ((1 to: aCount) collect: [ :each | 7 ])
]

{ #category : #helpers }
TesseraStagingCacheTest >> memberCost [
	"What a member of 100 bytes counts: its size plus the fact charge (§1.2 rule 6)."
	^ 100 + TesseraProfile factCharge
]

{ #category : #helpers }
TesseraStagingCacheTest >> recordOf: aLineage timeline: aTimeline [
	"A verification record naming aLineage and aTimeline (TesseraVerificationRecord)."
	^ TesseraVerificationRecord credential: 'replica' suite: 1 epoch: 1 lineage: aLineage timeline: aTimeline position: 5
]

{ #category : #tests }
TesseraStagingCacheTest >> testAMemberTakesThePlaceOfAFactOfItsObject [
	"A kept member answers for testing too, so it replaces a fact kept of its object, and a later fact does not replace it; each counts as staging counts it (§1.2 rule 6)."
	| cache record |
	cache := TesseraStagingCache bytes: 4096.
	record := self recordOf: 1 timeline: 1.
	cache keepFact: #a fact: { #immutable. 100 } asReadOnlyCopy record: record.
	self assert: TesseraProfile factCharge equals: (cache report at: 2).
	cache keepMember: #a bytes: (self bytes: 100) record: record.
	cache keepFact: #a fact: { #immutable. 100 } asReadOnlyCopy record: record.
	self assert: 1 equals: cache report first.
	self assert: self memberCost equals: (cache report at: 2).
	self assert: (cache memberOf: #a lineage: 1 timeline: 1) notNil description: 'the member was replaced by a fact'
]

{ #category : #tests }
TesseraStagingCacheTest >> testAnEntryServesOnlyItsLineageAndTimeline [
	"§1.2 rule 8: 'An attempt may be staged from it only if rule 4 holds for that attempt's turn': an entry whose record names another recovery lineage or timeline serves none."
	| cache |
	cache := TesseraStagingCache bytes: 4096.
	cache keepMember: #a bytes: (self bytes: 100) record: (self recordOf: 1 timeline: 1).
	self assert: (cache memberOf: #a lineage: 2 timeline: 1) isNil description: 'a member served another lineage'.
	self assert: (cache memberOf: #a lineage: 1 timeline: 2) isNil description: 'a member served another timeline'.
	self assert: 100 equals: (cache memberOf: #a lineage: 1 timeline: 1) first size.
	self assert: (cache peek: #b lineage: 1 timeline: 1) isNil description: 'an OID never kept was found'
]

{ #category : #tests }
TesseraStagingCacheTest >> testEvictingEverythingAndForgetting [
	"§1.2 rule 8: the leader MAY evict any entry that no attempt holds, at any time, and a leader change may lose everything: evictAll counts what it evicts, forget starts the counts again."
	| cache record |
	cache := TesseraStagingCache bytes: 4096.
	record := self recordOf: 1 timeline: 1.
	cache keepMember: #a bytes: (self bytes: 100) record: record.
	cache keepFact: #m fact: #mutable record: record.
	cache noteHit.
	self assert: 2 equals: cache evictAll.
	self assert: { 0. 0. 1. 2. 2. 0 } equals: cache report asArray.
	cache keepMember: #a bytes: (self bytes: 100) record: record.
	cache forget.
	self assert: { 0. 0. 0. 0. 0. 0 } equals: cache report asArray.
	self assert: cache isEnabled description: 'forgetting took the room away'
]

{ #category : #tests }
TesseraStagingCacheTest >> testFactsAnswerAsAStagingAnswers [
	"§1.2 rule 5, 'Staged facts': for testing, a kept fact, or a kept member as { #immutable. its size } — the size a fetch of limit zero reports —; for reading, only the fact that the object is mutable, and a member."
	| cache record test |
	cache := TesseraStagingCache bytes: 4096.
	record := self recordOf: 1 timeline: 1.
	cache keepMember: #a bytes: (self bytes: 100) record: record.
	cache keepFact: #m fact: #mutable record: record.
	cache keepFact: #i fact: { #immutable. 300 } asReadOnlyCopy record: record.
	test := (cache factOf: #a kind: #test lineage: 1 timeline: 1) first.
	self assert: #immutable equals: test first.
	self assert: 100 equals: test last.
	self assert: (cache factOf: #a kind: #read lineage: 1 timeline: 1) isNil description: 'a member answered for reading as a fact'.
	self assert: #mutable equals: (cache factOf: #m kind: #read lineage: 1 timeline: 1) first.
	self assert: #mutable equals: (cache factOf: #m kind: #test lineage: 1 timeline: 1) first.
	self assert: (cache factOf: #i kind: #read lineage: 1 timeline: 1) isNil description: 'a size answered for reading'.
	self assert: 300 equals: (cache factOf: #i kind: #test lineage: 1 timeline: 1) first last.
	self assert: (cache memberOf: #i lineage: 1 timeline: 1) isNil description: 'a fact answered as a member'.
	self assert: record equals: (cache factOf: #m kind: #test lineage: 1 timeline: 1) last
]

{ #category : #tests }
TesseraStagingCacheTest >> testNothingIsKeptWithoutRoom [
	"A cache of no bytes keeps nothing: a home keeps no cache unless its configuration gives it room (TesseraHomeConfiguration cacheBytes)."
	| cache |
	cache := TesseraStagingCache bytes: 0.
	cache keepMember: #a bytes: (self bytes: 100) record: (self recordOf: 1 timeline: 1).
	self deny: cache isEnabled description: 'a cache of no bytes is enabled'.
	self assert: (cache memberOf: #a lineage: 1 timeline: 1) isNil description: 'a cache of no bytes kept a member'.
	self assert: 0 equals: cache report first
]

{ #category : #tests }
TesseraStagingCacheTest >> testTheEntryUsedLeastRecentlyIsEvicted [
	"Within room for three members, a fourth evicts the one used least recently; an entry larger than the room is not kept. The order of uses survives its compaction: an entry used two hundred times stays."
	| cache record report |
	cache := TesseraStagingCache bytes: 3 * self memberCost.
	record := self recordOf: 1 timeline: 1.
	#(#a #b #c) do: [ :each | cache keepMember: each bytes: (self bytes: 100) record: record ].
	1 to: 200 do: [ :each | cache memberOf: #a lineage: 1 timeline: 1 ].
	cache keepMember: #d bytes: (self bytes: 100) record: record.
	self assert: (cache peek: #b lineage: 1 timeline: 1) isNil description: 'the entry used least recently was kept'.
	#(#a #c #d) do: [ :each | self assert: (cache peek: each lineage: 1 timeline: 1) notNil description: 'evicted ' , each printString ].
	cache keepMember: #e bytes: (self bytes: 3 * self memberCost) record: record.
	self assert: (cache peek: #e lineage: 1 timeline: 1) isNil description: 'an entry larger than the room was kept'.
	report := cache report.
	self assert: 3 equals: report first.
	self assert: 3 * self memberCost equals: (report at: 2).
	self assert: 4 equals: (report at: 4).
	self assert: 1 equals: (report at: 5)
]
