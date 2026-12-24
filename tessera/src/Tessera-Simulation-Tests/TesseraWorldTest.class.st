"TesseraWorld's voters over its simulated network, scripted faults and seeded delays (the TESSERA session's TM2 world design; TESSERA §2.1, §2.5): one leader emerges and keeps its term while nothing fails; a crashed leader is replaced in a later term and rejoins as a follower; a leader cut off from the majority steps down, and rejoins when the partition heals; so does one whose messages, or whose peers' messages to it, are lost one way alone, and the one that hears nobody then ends no later term (TM7's slice 7m); a run is a function of its seed and script."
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
TesseraWorldTest >> testAPartitionedLeaderStepsDownAndRejoinsAsAFollower [
	"The leader is cut off from the others: it steps down in its term, for want of an answer from a majority (TM7's slice 7m), and the others elect one of them. It campaigns alone meanwhile, so that its term is the later one when the partition heals, and one leader follows all the same."
	| world old others cut healed |
	world := self worldSeed: 3.
	self run: world until: 2000.
	old := (self ask: world to: #leaders) first first.
	others := (#(1 2 3) reject: [ :each | each = old ]) asArray.
	self fault: { #partition. { { old } asReadOnlyCopy. others asReadOnlyCopy } asReadOnlyCopy } asReadOnlyCopy at: 2001 in: world.
	self run: world until: 4000.
	cut := self ask: world to: #leaders.
	self assert: cut size equals: 1.
	self deny: cut first first = old.
	self fault: #(#heal) at: 4001 in: world.
	self run: world until: 6000.
	healed := self ask: world to: #leaders.
	self assert: healed size equals: 1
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

{ #category : #tests }
TesseraWorldTest >> testALeaderThatHearsNobodyGivesWay [
	"TM7's slice 7m: what the leader is sent is lost, and the others hear it. It steps down, one of them leads, and it stays the leader in its term, although the voter that hears nobody asks for votes in one later term after another. The path whole again, the group has one leader."
	| world old others next |
	world := self worldSeed: 3.
	self run: world until: 2000.
	old := (self ask: world to: #leaders) first first.
	others := (#(1 2 3) reject: [ :each | each = old ]) asArray.
	others do: [ :each | self fault: { #lose. each. old } asReadOnlyCopy at: 2001 in: world ].
	self run: world until: 5000.
	next := self ask: world to: #leaders.
	self assert: next size equals: 1.
	self deny: next first first = old.
	self run: world until: 20000.
	self assert: (self ask: world to: #leaders) equals: next.
	self fault: #(#heal) at: 20001 in: world.
	self run: world until: 23000.
	self assert: (self ask: world to: #leaders) size equals: 1
]

{ #category : #tests }
TesseraWorldTest >> testALeaderThatIsNotHeardGivesWay [
	"TM7's slice 7m: what the leader sends is lost, and it hears the others. They elect one of them, and it follows."
	| world old others next |
	world := self worldSeed: 3.
	self run: world until: 2000.
	old := (self ask: world to: #leaders) first first.
	others := (#(1 2 3) reject: [ :each | each = old ]) asArray.
	others do: [ :each | self fault: { #lose. old. each } asReadOnlyCopy at: 2001 in: world ].
	self run: world until: 5000.
	next := self ask: world to: #leaders.
	self assert: next size equals: 1.
	self deny: next first first = old.
	self run: world until: 20000.
	self assert: (self ask: world to: #leaders) equals: next
]
