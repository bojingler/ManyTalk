"Full checkpoints on a simulated group of three (TESSERA §5.1, §1.5 'Which manifests qualify', Appendix A 'Checkpoints'; TM4's slice 4b): the leader commits a CPT, every replica captures the same state and its voter's store keeps it, the voters report their verified copies in their answers to appends, and once two voters hold one the leader commits the inclusion record INC; with checkpoint storage withheld on two of the three (§7.3's 'Checkpoints withheld') nothing qualifies; a restarted replica starts from its voter's copy and applies only what follows. The tick interval is scaled to 6.4 seconds, so that the leader asks after the copies every 0.4 s."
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
	"§7.3 'Checkpoints withheld': with checkpoint storage taken from two of the three voters, the leader's copy alone does not qualify; once the storage is back, the next checkpoint does."
	| leader others |
	self replenish: 3 token: 'deploy'.
	leader := self leader.
	others := (#(1 2 3) reject: [ :each | each = leader ]) asReadOnlyCopy.
	others do: [ :each | self fault: { #withhold. each. true } asReadOnlyCopy ].
	self checkpointAt: leader.
	self runFor: 5000.
	self assert: (self inclusions allSatisfy: [ :each | each last isNil ]) description: 'nothing qualifies on one copy'.
	others do: [ :each | self fault: { #withhold. each. false } asReadOnlyCopy ].
	self checkpointAt: self leader.
	self runFor: 3000.
	self assert: (self inclusions allSatisfy: [ :each | each last notNil ]) description: 'the storage back, the next checkpoint qualifies'.
	self assert: self digests asSet size equals: 1
]
