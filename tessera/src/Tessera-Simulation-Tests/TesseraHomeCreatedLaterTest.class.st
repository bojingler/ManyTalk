"A home created in a group that has compacted its log already (TESSERA §1.1.2, §5.1): its replicas find neither the log's first entry nor a checkpoint of their home, and begin at the log's base (TesseraHome beginAfterBase; TesseraMemoryStore startOf:). The guide lets an operator add homes to a deployment (tessera/docs/deploying.md)."
Class {
	#name : #TesseraHomeCreatedLaterTest,
	#superclass : #TesseraGroupCase,
	#instVars : [ 'second', 'replies' ],
	#category : 'Tessera-Simulation-Tests'
}

{ #category : #running }
TesseraHomeCreatedLaterTest >> configure: aConfiguration [
	"Checkpoints qualify as in TesseraCheckpointTest."
	^ aConfiguration withTicksOf: 6400000 rateBound: 101 / 100
]

{ #category : #helpers }
TesseraHomeCreatedLaterTest >> compact: aHome [
	(world request: #checkpoint:home:at: withArguments: { self leader. aHome. self now } asReadOnlyCopy) observation value.
	self runFor: 5000
]

{ #category : #helpers }
TesseraHomeCreatedLaterTest >> openSecond [
	"The root's reference, or nil where the home did not open."
	second := self newHomeConfiguration.
	replies := SharedQueue new: 4.
	world send: #openHome:replyTo: withArguments: { second. replies reference } asReadOnlyCopy.
	self runFor: 5000.
	^ self responseOn: replies
]

{ #category : #helpers }
TesseraHomeCreatedLaterTest >> replenish: aToken to: aReference home: aHome [
	^ self ask: aToken operation: #submit: to: aReference home: aHome at: self leader
]

{ #category : #helpers }
TesseraHomeCreatedLaterTest >> ask: aToken operation: aSelector to: aReference home: aHome at: aNode [
	| stand |
	stand := RemoteStandIn for: (Smalltalk at: self rootClass) oid: aReference oid timeline: 1.
	replies := SharedQueue new: 4.
	(world request: #invoke:operation:node:home:at:replyTo: withArguments: { Tessera attemptOn: stand requestId: (alice requestId: aToken) send: #replenish: withArguments: #(2) attempt: 1. aSelector. aNode. aHome. self now. replies reference } asReadOnlyCopy) observation value.
	self runFor: 3000.
	^ self responseOn: replies
]

{ #category : #helpers }
TesseraHomeCreatedLaterTest >> assertReplicasOf: aHome [
	| digests |
	digests := ((self ask: #roles) collect: [ :each | ((world request: #homeOf:home: withArguments: { each first. aHome } asReadOnlyCopy) observation value request: #stateDigest) observation value ]) asArray.
	self assert: digests size equals: 3.
	self assert: (digests allSatisfy: [ :each | each = digests first ]) description: 'the replicas of home ' , aHome printString , ' differ'
]

{ #category : #tests }
TesseraHomeCreatedLaterTest >> testAHomeOpensInAGroupThatHasCompactedItsLog [
	"And once it has a checkpoint of its own the group's log is compacted again, which no home without one allows."
	| reference bases |
	self assert: (self replenish: 'one' to: root home: configuration home) isCommitted.
	self compact: configuration home.
	bases := self bases.
	self assert: (bases allSatisfy: [ :each | (each at: 2) > 0 ]).
	reference := self openSecond.
	self assert: reference notNil description: 'the home did not open'.
	self assert: (self replenish: 'two' to: reference home: second home) result equals: 2.
	self assert: (self replenish: 'three' to: root home: configuration home) result equals: 4.
	self compact: configuration home.
	self compact: second home.
	self assert: (self bases with: bases collect: [ :now :before | (now at: 2) > (before at: 2) ]) asSet size equals: 1.
	self assert: (self bases first at: 2) > (bases first at: 2).
	self assertReplicasOf: configuration home.
	self assertReplicasOf: second home
]

{ #category : #tests }
TesseraHomeCreatedLaterTest >> testAFollowerThatLacksTheEntriesBeginsTheHomeAtTheLeadersBase [
	"The follower was down while the others compacted and the home was opened: it gets the leader's checkpoint, which holds none of the new home, and all of the new home's entries behind it."
	| follower reference |
	follower := #(1 2 3) detect: [ :each | each ~= self leader ].
	self fault: { #crash. follower } asReadOnlyCopy.
	self assert: (self replenish: 'one' to: root home: configuration home) isCommitted.
	self compact: configuration home.
	reference := self openSecond.
	self assert: reference notNil description: 'the home did not open'.
	self assert: (self replenish: 'two' to: reference home: second home) isCommitted.
	self fault: { #restart. follower } asReadOnlyCopy.
	self runFor: 5000.
	self assert: ((self ask: #log) anySatisfy: [ :each | (each includes: #installed) and: [ (each at: 2) = follower ] ]).
	self assertReplicasOf: configuration home.
	self assertReplicasOf: second home
]

{ #category : #helpers }
TesseraHomeCreatedLaterTest >> tell: aNode homes: someHomes [
	(world request: #store:homes: withArguments: { aNode. someHomes asReadOnlyCopy } asReadOnlyCopy) observation value
]

{ #category : #helpers }
TesseraHomeCreatedLaterTest >> leadFrom: aNode [
	"Whoever else leads is down for a while, until aNode does."
	| var tries |
	tries := 0.
	[ self leader = aNode or: [ tries >= 20 ] ] whileFalse: [ | other |
		tries := tries + 1.
		other := self leader.
		self fault: { #crash. other } asReadOnlyCopy.
		self runFor: 5000.
		self fault: { #restart. other } asReadOnlyCopy.
		self runFor: 2000 ].
	self assert: self leader equals: aNode
]

{ #category : #tests }
TesseraHomeCreatedLaterTest >> testANodeThatIsToldOfTheHomeLast [
	"The operator adds the home and starts the nodes again one after the other. The last one runs without it while the home commits a request and the first home's checkpoints qualify; then it is started with both homes, and leads. Had its store let the new home's entries go, it would take the home for one created since, answer that it knows nothing of the request, and open the home again."
	| late reference answer |
	late := #(1 2 3) detect: [ :each | each ~= self leader ].
	reference := self openSecond.
	self tell: late homes: { configuration home }.
	self assert: (self replenish: 'two' to: reference home: second home) isCommitted.
	self assert: (self replenish: 'one' to: root home: configuration home) isCommitted.
	self compact: configuration home.
	self fault: { #crash. late } asReadOnlyCopy.
	self tell: late homes: { configuration home. second home }.
	self fault: { #restart. late } asReadOnlyCopy.
	self runFor: 5000.
	self leadFrom: late.
	answer := self ask: 'two' operation: #lookUp: to: reference home: second home at: late.
	self assert: answer isCommitted.
	self assertReplicasOf: second home
]
