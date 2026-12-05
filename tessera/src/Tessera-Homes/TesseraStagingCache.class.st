"I am a leader's optional cache of verified objects and facts (TESSERA §1.2 rule 8, 'An optional cache': 'A leader MAY keep verified objects and facts after the attempt that staged them, within the profile's staging memory, and MAY stage a later attempt from them in place of a fetch'; decision T51; TM5's slice 5f), leader memory as the attempt queue that holds me is: never logged, checkpointed or moved, and nothing is promised of me. entries maps an OID to what I keep of it, { #member. OBJ bytes. record } for an object a closure bundle brought, or { #fact. fact. record } for a flag fact, #mutable or { #immutable. size }, each with the verification record of the statement that covered it (rule 5, 'A cached entry keeps its verification record'). I keep no answer of an observation of publication or of a lookup, and no reply that nothing is published or that a supplier lags: an answer serves only the stagings that began before its request was sent (rule 5; §7.2 L2288), and such a reply decides nothing.

budget is the bytes I may hold, counted as staging counts them (rule 6): a member its encoded size plus the profile's fact charge, a fact one charge; bytes is what I hold. At a budget of 0 I keep nothing (isEnabled), the configuration's default (TesseraHomeConfiguration cacheBytes), so that a home stages every attempt by fetches unless a run gives me room, as the profile allows 12 MiB beside the staging places (TesseraProfile stagingCacheBytes). An entry larger than the budget is not kept; to keep one, I evict the entries used least recently until it fits (stamps holds the last use of each OID, order a pair { oid. stamp } for each use, so that eviction costs no search; compacted when it grows past four pairs an entry).

A use is rule 4's: the home stages an attempt from an entry only where its record names the turn's recovery lineage and timeline (memberOf:lineage:timeline:, factOf:kind:lineage:timeline:; 'An attempt may be staged from it only if rule 4 holds for that attempt's turn'), and stages what its binding declares whether it was fetched or found, so that the bytes it counts are the same (TesseraHome stagedFromCache:in:). For testing, a kept member answers as the fact { #immutable. its size }, the size a fetch of limit zero reports (TesseraHome answerFetch:); for reading, a fact answers only where the object is mutable. A staging keeps its own bytes and record of what it staged, so that no entry is held by an attempt and evicting any, at any time, takes nothing from an attempt in progress (evictAll; §7.2 L2297). A rise of the floor drops every entry whose record names a credential it refuses (dropRefusedBy:), and a leader change loses me (forget).

hits, kept, evicted and dropped count the items staged from me, the entries kept, those evicted and those dropped under a risen floor, since my leader's term began, which report answers with my size (§7.2 L2221: a run reports whether a retry was staged from a cache)."
Class {
	#name : #TesseraStagingCache,
	#superclass : #IdentityObject,
	#instVars : [ 'budget', 'entries', 'stamps', 'order', 'clock', 'bytes', 'hits', 'kept', 'evicted', 'dropped' ],
	#category : 'Tessera-Homes'
}

{ #category : #'instance creation' }
TesseraStagingCache class >> bytes: aByteCount [
	"A cache of verified objects and facts within aByteCount bytes, counted as staging counts them; one that keeps nothing at 0 (§1.2 rule 8, 'An optional cache')."
	^ self new setBytes: aByteCount
]

{ #category : #accessing }
TesseraStagingCache >> costOf: anEntry [
	"What an entry counts, as staging counts it (§1.2 rule 6): a member its encoded size plus the fact charge, a fact one charge."
	^ anEntry first = #member
		ifTrue: [ (anEntry at: 2) size + TesseraProfile factCharge ]
		ifFalse: [ TesseraProfile factCharge ]
]

{ #category : #evicting }
TesseraStagingCache >> dropRefusedBy: aFloor [
	"Drop every entry whose record names a credential aFloor refuses (§1.2 rule 5, 'Verification records': 'A staged entry whose record names a credential that the leader's floor now refuses is dropped'; T51). Answers how many."
	| refused |
	refused := OrderedCollection new.
	entries keysAndValuesDo: [ :oid :entry | ((entry at: 3) notNil and: [ aFloor refusesRecord: (entry at: 3) ]) ifTrue: [ refused add: oid ] ].
	refused do: [ :each | self remove: each ].
	dropped := dropped + refused size.
	^ refused size
]

{ #category : #evicting }
TesseraStagingCache >> evictAll [
	"Evict every entry: none is held by an attempt, since a staging keeps its own bytes and record of what it staged (§1.2 rule 8: 'The leader MAY evict any entry that no attempt holds, at any time'; §7.2 L2297). Answers how many."
	| count |
	count := entries size.
	entries := Dictionary new.
	stamps := Dictionary new.
	order := OrderedCollection new.
	bytes := 0.
	evicted := evicted + count.
	^ count
]

{ #category : #evicting }
TesseraStagingCache >> evictOldest [
	"Evict the entry used least recently: the first pair of order that is still its OID's last use."
	[ order isEmpty ] whileFalse: [ | pair |
		pair := order removeFirst.
		(stamps at: pair first ifAbsent: [ nil ]) = pair last ifTrue: [
			self remove: pair first.
			evicted := evicted + 1.
			^ self ] ]
]

{ #category : #using }
TesseraStagingCache >> factOf: anOid kind: aKind lineage: aLineage timeline: aTimeline [
	"The fact a staging may stage of anOid declared with aKind, { fact. record }, where rule 4 holds for it (peek:lineage:timeline:), or nil: for testing a fact I keep, or a member I keep as { #immutable. its size }, the size a fetch of limit zero reports (TesseraHome answerFetch:); for reading only the fact that the object is mutable, as a supplier's answer stages it (rule 5, 'A mutable object'). A use, so that it is evicted later."
	| entry |
	entry := self peek: anOid lineage: aLineage timeline: aTimeline.
	entry ifNil: [ ^ nil ].
	entry first = #member ifTrue: [
		aKind = #test ifFalse: [ ^ nil ].
		self touch: anOid.
		^ { { #immutable. (entry at: 2) size } asReadOnlyCopy. entry at: 3 } asReadOnlyCopy ].
	(aKind = #test or: [ (entry at: 2) = #mutable ]) ifFalse: [ ^ nil ].
	self touch: anOid.
	^ { entry at: 2. entry at: 3 } asReadOnlyCopy
]

{ #category : #evicting }
TesseraStagingCache >> forget [
	"Lose everything I keep, as a leader change may (§1.2 rule 8: 'A leader change may lose everything staged'): I am the leader memory of one term, and my counts start again."
	self setBytes: budget
]

{ #category : #accessing }
TesseraStagingCache >> isEnabled [
	"Whether I keep anything: a budget above 0."
	^ budget > 0
]

{ #category : #keeping }
TesseraStagingCache >> keep: anOid entry: anEntry [
	"Keep anEntry for anOid in place of what I kept of it, evicting the entries used least recently until it fits my budget; an entry larger than the budget is not kept."
	| cost |
	self isEnabled ifFalse: [ ^ self ].
	cost := self costOf: anEntry.
	cost > budget ifTrue: [ ^ self ].
	self remove: anOid.
	[ bytes + cost > budget ] whileTrue: [ self evictOldest ].
	entries at: anOid put: anEntry.
	bytes := bytes + cost.
	kept := kept + 1.
	self touch: anOid
]

{ #category : #keeping }
TesseraStagingCache >> keepFact: anOid fact: aFact record: aRecord [
	"Keep a flag fact that verified, #mutable or { #immutable. size }, unless a member of anOid is kept, which answers for it. An answer of an observation or a lookup is no such fact and never comes here (rule 5: it serves only the stagings that began before its request was sent)."
	| known |
	known := entries at: anOid ifAbsent: [ nil ].
	(known notNil and: [ known first = #member ]) ifTrue: [ ^ self ].
	self keep: anOid entry: { #fact. aFact. aRecord } asReadOnlyCopy
]

{ #category : #keeping }
TesseraStagingCache >> keepMember: anOid bytes: someBytes record: aRecord [
	"Keep an object that arrived and verified, its OBJ bytes with the record of the statement that covered it, in place of a fact kept of it: a member answers for testing too."
	self keep: anOid entry: { #member. someBytes. aRecord } asReadOnlyCopy
]

{ #category : #using }
TesseraStagingCache >> memberOf: anOid lineage: aLineage timeline: aTimeline [
	"The member I keep of anOid, { bytes. record }, where rule 4 holds for it (peek:lineage:timeline:), or nil; a use, so that it is evicted later."
	| entry |
	entry := self peek: anOid lineage: aLineage timeline: aTimeline.
	(entry notNil and: [ entry first = #member ]) ifFalse: [ ^ nil ].
	self touch: anOid.
	^ { entry at: 2. entry at: 3 } asReadOnlyCopy
]

{ #category : #using }
TesseraStagingCache >> noteHit [
	"An item of a staging's work was staged from me."
	hits := hits + 1
]

{ #category : #using }
TesseraStagingCache >> peek: anOid lineage: aLineage timeline: aTimeline [
	"What I keep of anOid, { #member. bytes. record } or { #fact. fact. record }, where its record names aLineage and aTimeline — rule 4 for a turn of that lineage and timeline (§1.2 rule 8: 'An attempt may be staged from it only if rule 4 holds for that attempt's turn') —, or nil; not counted as a use."
	| entry record |
	entry := entries at: anOid ifAbsent: [ nil ].
	entry ifNil: [ ^ nil ].
	record := entry at: 3.
	(record notNil and: [ record lineage = aLineage and: [ record timeline = aTimeline ] ]) ifFalse: [ ^ nil ].
	^ entry
]

{ #category : #keeping }
TesseraStagingCache >> remove: anOid [
	"Forget what I keep of anOid, if anything; answers whether there was an entry."
	| entry |
	entry := entries removeKey: anOid ifAbsent: [ nil ].
	entry ifNil: [ ^ false ].
	stamps removeKey: anOid ifAbsent: [ nil ].
	bytes := bytes - (self costOf: entry).
	^ true
]

{ #category : #accessing }
TesseraStagingCache >> report [
	"{ entries. bytes. hits. kept. evicted. dropped }: what I hold now and its bytes, counted as staging counts them, and the items staged from me, the entries kept, evicted and dropped under a risen floor, since my leader's term began (§7.2 L2221: a run reports whether a retry was staged from a cache)."
	^ { entries size. bytes. hits. kept. evicted. dropped } asReadOnlyCopy
]

{ #category : #initialization }
TesseraStagingCache >> setBytes: aByteCount [
	budget := aByteCount.
	entries := Dictionary new.
	stamps := Dictionary new.
	order := OrderedCollection new.
	clock := 0.
	bytes := 0.
	hits := 0.
	kept := 0.
	evicted := 0.
	dropped := 0
]

{ #category : #keeping }
TesseraStagingCache >> touch: anOid [
	"anOid's entry is used now: the last pair of order for it counts (evictOldest); order is compacted where it grows past four pairs an entry."
	| pairs |
	clock := clock + 1.
	stamps at: anOid put: clock.
	order add: { anOid. clock } asReadOnlyCopy.
	order size > (4 * stamps size + 64) ifFalse: [ ^ self ].
	pairs := OrderedCollection new.
	stamps keysAndValuesDo: [ :oid :stamp | pairs add: { oid. stamp } asReadOnlyCopy ].
	order := (pairs asArray sorted: [ :a :b | a last <= b last ]) asOrderedCollection
]
