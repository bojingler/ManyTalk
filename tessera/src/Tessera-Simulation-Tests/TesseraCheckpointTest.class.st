"Full checkpoints on a simulated group of three (TESSERA §5.1, §1.5 'Which manifests qualify', Appendix A 'Checkpoints'; TM4's slices 4b and 4b2): the leader commits a CPT, every replica captures the same state and its voter's store keeps it, the voters report their verified copies in their answers to appends, and once two voters hold one the leader commits the inclusion record INC; with checkpoint storage withheld on two of the three (§7.3's 'Checkpoints withheld', L2536–2542) nothing qualifies and no prefix is dropped, and once it is back the prefix is; a restarted replica starts from its voter's copy and applies only what follows. After an INC the voters that hold the copy drop their logs' prefixes (§2.4); a follower down meanwhile catches up by the leader's checkpoint; each voter in turn removed while the others capture and compact leaves every replica with the same state (L2483); a damaged copy after compaction stops its voter until it is rebuilt (L1020). The tick interval is scaled to 6.4 seconds, so that the leader asks after the copies every 0.4 s."
Class {
	#name : #TesseraCheckpointTest,
	#superclass : #TesseraGroupCase,
	#category : 'Tessera-Simulation-Tests'
}

{ #category : #running }
TesseraCheckpointTest >> configure: aConfiguration [
	^ aConfiguration withTicksOf: 6400000 rateBound: 101 / 100
]

{ #category : #helpers }
TesseraCheckpointTest >> replenish: aCount token: aToken [
	| response |
	response := self submit: (self attempt: #replenish: with: { aCount } token: aToken session: alice attempt: 1) at: self leader.
	self assert: response isCommitted.
	^ response
]

{ #category : #tests }
TesseraCheckpointTest >> testARestartedReplicaStartsFromItsCopy [
	| leader follower |
	self replenish: 3 token: 'deploy'.
	leader := self leader.
	self checkpointAt: leader.
	self runFor: 3000.
	self replenish: 2 token: 'more'.
	follower := (#(1 2 3) detect: [ :each | each ~= self leader ]).
	self fault: { #crash. follower } asReadOnlyCopy.
	self runFor: 500.
	self fault: { #restart. follower } asReadOnlyCopy.
	self runFor: 3000.
	self assert: ((self ask: #log) anySatisfy: [ :each | (each includes: #restored) and: [ (each at: 2) = follower ] ]) description: 'the restarted replica loaded its copy'.
	self assert: self digests asSet size equals: 1
]

{ #category : #tests }
TesseraCheckpointTest >> testCopiesOnTwoVotersQualify [
	| leader inclusions |
	self replenish: 3 token: 'deploy'.
	leader := self leader.
	self checkpointAt: leader.
	self runFor: 3000.
	inclusions := self inclusions.
	self assert: inclusions size equals: 3.
	self assert: (inclusions allSatisfy: [ :each | each last notNil ]) description: 'every replica applied the inclusion record'.
	self assert: (inclusions collect: [ :each | each last first ]) asSet size equals: 1.
	self assert: (inclusions first last last size >= 2) description: 'two voters at least hold a verified copy'.
	self assert: (self countOf: #checkpointControl) >= 2.
	self assert: self digests asSet size equals: 1
]

{ #category : #tests }
TesseraCheckpointTest >> testWithheldStorageQualifiesNothing [
	"§7.3 'Checkpoints withheld' (L2536–2542): with checkpoint storage taken from two of the three voters, the leader's copy alone does not qualify, and no voter drops a prefix; once the storage is back, the next checkpoint qualifies and the capacity of the prefix is reclaimed."
	| leader others |
	self replenish: 3 token: 'deploy'.
	leader := self leader.
	others := (#(1 2 3) reject: [ :each | each = leader ]) asReadOnlyCopy.
	others do: [ :each | self fault: { #withhold. each. true } asReadOnlyCopy ].
	self checkpointAt: leader.
	self runFor: 5000.
	self assert: (self inclusions allSatisfy: [ :each | each last isNil ]) description: 'nothing qualifies on one copy'.
	self assert: (self bases allSatisfy: [ :each | (each at: 2) = 0 ]) description: 'no further prefix is dropped'.
	others do: [ :each | self fault: { #withhold. each. false } asReadOnlyCopy ].
	self checkpointAt: self leader.
	self runFor: 3000.
	self assert: (self inclusions allSatisfy: [ :each | each last notNil ]) description: 'the storage back, the next checkpoint qualifies'.
	self assert: (self bases count: [ :each | (each at: 2) > 0 ]) >= 2 description: 'the storage back, the prefix is dropped'.
	self assert: self digests asSet size equals: 1
]

{ #category : #tests }
TesseraCheckpointTest >> testAnInclusionCompactsTheVotersThatHoldACopy [
	"§2.4, §5.1: once a checkpoint qualifies, every voter whose store holds its verified copy drops its log's prefix through the cut, and the group goes on."
	self replenish: 3 token: 'deploy'.
	self checkpointAt: self leader.
	self runFor: 3000.
	self assert: (self bases count: [ :each | (each at: 2) > 0 ]) >= 2 description: 'two voters at least dropped their prefix'.
	self assert: ((self ask: #log) anySatisfy: [ :each | each includes: #compacted ]) description: 'the compaction is in the log'.
	self replenish: 2 token: 'more'.
	self assert: self digests asSet size equals: 1
]

{ #category : #tests }
TesseraCheckpointTest >> testAFollowerDownWhileTheOthersCompactCatchesUpBySnapshot [
	"A follower down while the two others qualify a checkpoint and drop their prefixes lacks entries no log holds any more: the leader sends it its checkpoint, which it installs, and its replica starts again from it."
	| follower |
	self replenish: 3 token: 'deploy'.
	follower := #(1 2 3) detect: [ :each | each ~= self leader ].
	self fault: { #crash. follower } asReadOnlyCopy.
	self runFor: 500.
	self replenish: 2 token: 'more'.
	self checkpointAt: self leader.
	self runFor: 3000.
	self assert: ((self bases reject: [ :each | each first = follower ]) allSatisfy: [ :each | (each at: 2) > 0 ]) description: 'the two voters that are up dropped their prefix'.
	self fault: { #restart. follower } asReadOnlyCopy.
	self runFor: 3000.
	self assert: ((self ask: #log) anySatisfy: [ :each | (each includes: #installed) and: [ (each at: 2) = follower ] ]) description: 'the follower installed the leader''s checkpoint'.
	self replenish: 1 token: 'after'.
	self assert: self digests asSet size equals: 1
]

{ #category : #tests }
TesseraCheckpointTest >> testEachVoterRemovedInTurnDuringCompaction [
	"§7.3 L2483: each voter in turn is down while the two others capture, qualify and compact a checkpoint, then comes back; the group answers throughout, and every replica ends with the same state."
	self replenish: 3 token: 'deploy'.
	1 to: 3 do: [ :voter |
		self fault: { #crash. voter } asReadOnlyCopy.
		self runFor: 2000.
		self checkpointAt: self leader.
		self runFor: 3000.
		self fault: { #restart. voter } asReadOnlyCopy.
		self runFor: 3000.
		self replenish: 1 token: 'round-' , voter printString.
		self assert: self digests asSet size equals: 1 ].
	self assert: (self bases allSatisfy: [ :each | (each at: 2) > 0 ]) description: 'every voter''s log begins after a base'
]

{ #category : #tests }
TesseraCheckpointTest >> testADamagedCopyAfterCompactionStopsItsVoterUntilRebuilt [
	"L1020: a voter whose log was compacted has nothing but its copy for the prefix; a copy that fails its checksum stops the voter, which serves again once rebuilt from its peers — by the leader's checkpoint."
	| follower |
	self replenish: 3 token: 'deploy'.
	self checkpointAt: self leader.
	self runFor: 3000.
	follower := (self bases detect: [ :each | (each at: 2) > 0 and: [ each first ~= self leader ] ]) first.
	self fault: { #damageCheckpoint. follower } asReadOnlyCopy.
	self runFor: 1000.
	self assert: (((self ask: #roles) detect: [ :each | each first = follower ]) at: 2) equals: #stopped.
	self fault: { #rebuild. follower } asReadOnlyCopy.
	self runFor: 3000.
	self assert: ((self ask: #log) anySatisfy: [ :each | (each includes: #installed) and: [ (each at: 2) = follower ] ]) description: 'the rebuilt voter installed the leader''s checkpoint'.
	self replenish: 1 token: 'after'.
	self assert: self digests asSet size equals: 1
]
