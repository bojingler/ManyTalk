"The connections of a process (TesseraConnections; TESSERA §6.5.4) over true loopback connections and their carrier, several machines in one process, each stepped in turn, under the suite of the trust tests (TesseraDigestSuite). The cases: a link opens and carries frames both ways; more frames than one look takes keep their order; a stranger who sends rubbish, one who sends nothing and one whose role the path does not admit end alone; a floor ends a channel at both ends; at most four openings end in a step; a machine whose credential does not stand connects to nobody and accepts nobody; a link that ended is forgotten and its place given back.

The image that runs these needs the kernel's carrier (NetSocket secureAs:); they run under manytalk test on every executor."
Class {
	#name : #TesseraConnectionsTest,
	#superclass : #TesseraTrustTestCase,
	#instVars : [ 'all', 'strangers', 'reports' ],
	#category : 'Tessera-Node-Tests'
}

{ #category : #helpers }
TesseraConnectionsTest >> connectionsUnder: aTrust [
	"The connections of a further machine, stepped with the others (stepUntil:); why a link of it ended goes to reports."
	| made |
	made := TesseraConnections trust: aTrust.
	made reporter: [ :link :text | reports addLast: text ].
	all addLast: made.
	^ made
]

{ #category : #helpers }
TesseraConnectionsTest >> framesOf: someConnections [
	"What the open links of someConnections' peers have sent, taken once."
	| got |
	got := OrderedCollection new.
	someConnections read: someConnections accepted do: [ :link :payload | got addLast: payload ].
	^ got asArray
]

{ #category : #helpers }
TesseraConnectionsTest >> link: someConnections to: aMachine port: aPort [
	^ someConnections connectTo: aMachine utf8Encoded port: aPort role: self voter peerRole: self voter millis: 2000
]

{ #category : #helpers }
TesseraConnectionsTest >> listen: someConnections [
	"The port on which someConnections admit replicas of group 3 alone."
	^ someConnections listenOn: 0 admitting: [ :context | context initiatorRole = self voter and: [ context responderRole = self voter ] ] whenOpen: nil
]

{ #category : #running }
TesseraConnectionsTest >> setUp [
	super setUp.
	all := OrderedCollection new.
	strangers := OrderedCollection new.
	reports := OrderedCollection new
]

{ #category : #helpers }
TesseraConnectionsTest >> stepUntil: aBlock [
	"Step every machine's connections in turn until aBlock holds; fails after 2,000 rounds."
	2000 timesRepeat: [
		aBlock value ifTrue: [ ^ self ].
		TesseraConnections wait: all millis: 5.
		all do: [ :each | each step ] ].
	self fail: 'not reached; ended links: ' , reports asArray printString
]

{ #category : #helpers }
TesseraConnectionsTest >> stranger: aPort [
	"A connection to aPort that knows nothing of the carrier."
	| made |
	made := NetSocket connectToPort: aPort timeoutMillis: 2000.
	strangers addLast: made.
	^ made
]

{ #category : #running }
TesseraConnectionsTest >> tearDown [
	strangers do: [ :each | each close ].
	all do: [ :each | each close ].
	super tearDown
]

{ #category : #tests }
TesseraConnectionsTest >> testAFloorEndsTheChannelsItRefuses [
	"§6.5.4, 'Ending': node-2 installs a floor that revokes node-1's credential. The channel ends before what had arrived on it is read, node-3's goes on, and node-1 finds its link ended."
	| one two three port first second trust |
	one := self voters: 'node-1'.
	two := self voters: 'node-2'.
	three := self voters: 'node-3'.
	port := self listen: two.
	first := self link: one to: 'node-2' port: port.
	second := self link: three to: 'node-2' port: port.
	self stepUntil: [ first isOpen and: [ second isOpen and: [ two accepted size = 2 ] ] ].
	one write: #[1] to: first.
	trust := two trust.
	trust meetFloor: (self floor: 8 epoch: 3 revoked: { self identityOf: 'node-1' roles: { self voter } }) issuer: trust issuer.
	self assert: two accepted size equals: 1.
	self assert: two accepted first channel peer machineId equals: 'node-3' utf8Encoded.
	self assert: (self framesOf: two) isEmpty.
	self assert: two pools others equals: 1.
	self assert: reports asArray equals: { 'the floor refuses a credential of this channel' }.
	self stepUntil: [ one read: { first } do: [ :link :payload | self fail: 'nothing was sent' ]. first isClosed ].
	self assert: second isOpen
]

{ #category : #tests }
TesseraConnectionsTest >> testALinkOpensAndCarriesFrames [
	| one two link got back opened |
	one := self voters: 'node-1'.
	two := self voters: 'node-2'.
	opened := OrderedCollection new.
	link := self link: one to: 'node-2' port: (two listenOn: 0 admitting: [ :context | true ] whenOpen: [ :its | opened addLast: its channel peer machineId ]).
	self deny: (one write: #[1] to: link) description: 'nothing goes before the channel is open'.
	self stepUntil: [ link isOpen and: [ two accepted size = 1 ] ].
	self assert: opened asArray equals: { 'node-1' utf8Encoded }.
	self assert: link channel peer machineId equals: 'node-2' utf8Encoded.
	self assert: one accepted isEmpty.
	self assert: one openCount equals: 1.
	self assert: two pools others equals: 1.
	self assert: (one write: #[1 2 3] to: link).
	self assert: (one write: #[] to: link).
	got := OrderedCollection new.
	self stepUntil: [ got addAll: (self framesOf: two). got size = 2 ].
	self assert: got asArray equals: { #[1 2 3]. #[] }.
	self assert: (two write: #[9] to: two accepted first).
	back := OrderedCollection new.
	self stepUntil: [ one read: { link } do: [ :its :payload | back addLast: payload ]. back notEmpty ].
	self assert: back asArray equals: { #[9] }
]

{ #category : #tests }
TesseraConnectionsTest >> testALinkThatEndedIsForgotten [
	| one two port link again |
	one := self voters: 'node-1'.
	two := self voters: 'node-2'.
	port := self listen: two.
	link := self link: one to: 'node-2' port: port.
	self stepUntil: [ link isOpen and: [ two accepted size = 1 ] ].
	link close.
	self assert: one pools others equals: 0.
	self deny: (one write: #[1] to: link).
	self stepUntil: [ self framesOf: two. two openCount = 0 ].
	self assert: two pools others equals: 0.
	again := self link: one to: 'node-2' port: port.
	self stepUntil: [ again isOpen and: [ two accepted size = 1 ] ].
	self should: [ self link: one to: 'node-2' port: 1 ] raise: NetError
]

{ #category : #tests }
TesseraConnectionsTest >> testAMachineWhoseCredentialDoesNotStandOpensNothing [
	"It connects to nobody, and ends whoever connects to it."
	| one two port trust link |
	one := self voters: 'node-1'.
	two := self voters: 'node-2'.
	port := self listen: one.
	trust := one trust.
	trust meetFloor: (self floor: 8 epoch: 3 revoked: { self identityOf: 'node-1' roles: { self voter } }) issuer: trust issuer.
	self assert: (self refusalOf: [ self link: one to: 'node-2' port: (self listen: two) ]) equals: 'this machine''s own credential does not stand'.
	link := self link: two to: 'node-1' port: port.
	self stepUntil: [ link isClosed ].
	self assert: one openingCount equals: 0
]

{ #category : #tests }
TesseraConnectionsTest >> testAtMostFourOpeningsEndInAStep [
	| two port made var before |
	two := self voters: 'node-2'.
	port := self listen: two.
	made := (1 to: 10) collect: [ :i | self link: (self voters: (i odd ifTrue: [ 'node-1' ] ifFalse: [ 'node-3' ])) to: 'node-2' port: port ].
	before := 0.
	self stepUntil: [
		self assert: two openCount - before <= 4.
		before := two openCount.
		before = 10 and: [ made allSatisfy: [ :each | each isOpen ] ] ].
	self assert: two pools others equals: 10
]

{ #category : #tests }
TesseraConnectionsTest >> testMoreFramesThanOneLookTakesKeepTheirOrder [
	"Forty frames, and one of 100,000 bytes among them: a look takes sixteen at most, and the rest is taken without waiting for more to come."
	| one two link got large |
	one := self voters: 'node-1'.
	two := self voters: 'node-2'.
	link := self link: one to: 'node-2' port: (self listen: two).
	self stepUntil: [ link isOpen and: [ two accepted size = 1 ] ].
	large := ByteArray new: 100000.
	1 to: 40 do: [ :i | one write: (i = 20 ifTrue: [ large ] ifFalse: [ ByteArray with: i ]) to: link ].
	got := OrderedCollection new.
	self stepUntil: [ | some |
		some := self framesOf: two.
		self assert: some size <= 16.
		got addAll: some.
		got size = 40 ].
	1 to: 40 do: [ :i | self assert: (got at: i) equals: (i = 20 ifTrue: [ large ] ifFalse: [ ByteArray with: i ]) ].
	self assert: (self framesOf: two) isEmpty
]

{ #category : #tests }
TesseraConnectionsTest >> testStrangersEndAlone [
	"One sends rubbish, one sends nothing, one proves itself in a role that this path does not admit. The first and the last end at once and the silent one at its deadline; the link beside them goes on."
	| one two port link silent caller refused later got |
	one := self voters: 'node-1'.
	two := self voters: 'node-2'.
	port := self listen: two.
	link := self link: one to: 'node-2' port: port.
	self stepUntil: [ link isOpen and: [ two accepted size = 1 ] ].
	(self stranger: port) write: 'GET / HTTP/1.1' utf8Encoded , #[13 10 13 10].
	self stepUntil: [ reports size = 1 ].
	silent := self stranger: port.
	self stepUntil: [ two openingCount = 1 ].
	caller := self connectionsUnder: (self trustOf: 'shop-1' roles: { self caller } floor: (self floor: 7 epoch: 3 revoked: #())).
	refused := caller connectTo: 'node-2' utf8Encoded port: port role: self caller peerRole: self voter millis: 2000.
	self stepUntil: [ refused isClosed ].
	self assert: (reports anySatisfy: [ :each | each = 'TesseraTrustRefused: a role that this path does not admit' ]).
	self assert: two openingCount equals: 1.
	later := two reading + TesseraProfile openingDeadlineMicros.
	two stepAt: later.
	self assert: two openingCount equals: 0.
	self assert: reports last equals: 'TesseraTrustRefused: an opening not done at the opening deadline'.
	self assert: (one write: #[7] to: link).
	got := OrderedCollection new.
	self stepUntil: [ got addAll: (self framesOf: two). got notEmpty ].
	self assert: got asArray equals: { #[7] }.
	self assert: two openCount equals: 1
]

{ #category : #helpers }
TesseraConnectionsTest >> voters: aMachine [
	^ self connectionsUnder: (self voterNamed: aMachine)
]

{ #category : #tests }
TesseraConnectionsTest >> testAFurtherProcessOfAMachineTrustsTheSame [
	"A node's server has a trust of its own, made from what the voter's process holds (TesseraMachineTrust facts, suite:facts:): it judges the same, shows the same credential, and refuses a floor that it does not hold already, since it could not record it."
	| first further peer signed |
	first := self voterNamed: 'node-1'.
	further := TesseraMachineTrust suite: self suite facts: first facts.
	peer := self voterNamed: 'node-2'.
	self assert: further facts equals: first facts.
	self assert: (peer judge: further credential signed issuer: peer issuer) machineId equals: 'node-1' utf8Encoded.
	self assert: (further meetFloor: first floor signed issuer: further issuer) sequence equals: 7.
	signed := self floor: 8 epoch: 4 revoked: #().
	self should: [ further meetFloor: signed issuer: further issuer ] raise: TesseraTrustRefused.
	self assert: further floor sequence equals: 7.
	self assert: (first meetFloor: signed issuer: first issuer) sequence equals: 8
]
