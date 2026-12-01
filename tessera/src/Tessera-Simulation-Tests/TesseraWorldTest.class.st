"TesseraWorld's voters over its simulated network, scripted faults and seeded delays (the TESSERA session's TM2 world design; TESSERA §2.1, §2.5): one leader emerges and keeps its term while nothing fails; a crashed leader is replaced in a later term and rejoins as a follower; a leader cut off from the majority is deposed when the partition heals; a run is a function of its seed and script."
Class {
	#name : #TesseraWorldTest,
	#superclass : #TestCase,
	#category : 'Tessera-Simulation-Tests'
}

{ #category : #helpers }
TesseraWorldTest >> ask: aWorld to: aSelector [
	^ (aWorld request: aSelector) observation value
]

{ #category : #helpers }
TesseraWorldTest >> fault: aFault at: aTime in: aWorld [
	^ (aWorld request: #fault:at: withArguments: { aFault. aTime } asReadOnlyCopy) observation value
]

{ #category : #helpers }
TesseraWorldTest >> run: aWorld until: aTime [
	| queue |
	queue := SharedQueue new: 1.
	aWorld send: #runUntil:replyTo: withArguments: { aTime. queue reference } asReadOnlyCopy.
	queue next
]

{ #category : #tests }
TesseraWorldTest >> testACrashedLeaderIsReplacedAndRejoinsAsAFollower [
	| world old next |
	world := self worldSeed: 2.
	self run: world until: 2000.
	old := (self ask: world to: #leaders) first.
	self fault: { #crash. old first } asReadOnlyCopy at: 2001 in: world.
	self run: world until: 4000.
	next := self ask: world to: #leaders.
	self assert: next size equals: 1.
	self deny: next first first = old first.
	self assert: next first last > old last.
	self fault: { #restart. old first } asReadOnlyCopy at: 4001 in: world.
	self run: world until: 6000.
	self assert: (self ask: world to: #leaders) equals: next.
	self assert: (((self ask: world to: #roles) detect: [ :each | each first = old first ]) at: 2) equals: #follower
]

{ #category : #tests }
TesseraWorldTest >> testAPartitionedLeaderIsDeposedWhenThePartitionHeals [
	| world old others cut healed |
	world := self worldSeed: 3.
	self run: world until: 2000.
	old := (self ask: world to: #leaders) first first.
	others := (#(1 2 3) reject: [ :each | each = old ]) asArray.
	self fault: { #partition. { { old } asReadOnlyCopy. others asReadOnlyCopy } asReadOnlyCopy } asReadOnlyCopy at: 2001 in: world.
	self run: world until: 4000.
	cut := self ask: world to: #leaders.
	self assert: cut size = 2 description: 'the old leader in its term, a new one in a later term'.
	self fault: #(#heal) at: 4001 in: world.
	self run: world until: 6000.
	healed := self ask: world to: #leaders.
	self assert: healed size equals: 1.
	self deny: healed first first = old
]

{ #category : #tests }
TesseraWorldTest >> testARunIsAFunctionOfItsSeedAndScript [
	| logs |
	logs := (1 to: 2) collect: [ :i | | world |
		world := self worldSeed: 5.
		self fault: #(#crash 1) at: 1500 in: world.
		self fault: #(#restart 1) at: 3000 in: world.
		self run: world until: 5000.
		self ask: world to: #log ].
	self assert: logs first equals: logs last.
	self assert: logs first notEmpty
]

{ #category : #tests }
TesseraWorldTest >> testOneLeaderEmergesAndKeepsItsTerm [
	| world first |
	world := self worldSeed: 1.
	self run: world until: 2000.
	first := self ask: world to: #leaders.
	self assert: first size equals: 1.
	self run: world until: 10000.
	self assert: (self ask: world to: #leaders) equals: first
]

{ #category : #helpers }
TesseraWorldTest >> worldSeed: aSeed [
	| world |
	world := TesseraWorld spawnSeed: aSeed voters: 3.
	(world request: #start) observation value.
	^ world
]
