"The connections of a process (TesseraConnections; TESSERA §6.5.4) over true loopback connections and their carrier, several machines in one process, each stepped in turn, under the suite of the trust tests (TesseraDigestSuite). The cases: a link opens and carries frames both ways; more frames than one look takes keep their order; a stranger who sends rubbish, one who sends nothing and one whose role the path does not admit end alone; a floor ends a channel at both ends; at most four openings end in a step; a machine whose credential does not stand connects to nobody and accepts nobody; a link that ended is forgotten and its place given back; a place is an address with its port, and one of a machine that was not granted is refused; a link is there before its connection, and one that nobody takes ends without a word; a kept link (TesseraKeptLink) is replaced before the floor ends it, and comes back after an end; of three peers written to, one that is silent for ten seconds loses its link alone (TM7's slice 7n).

The image that runs these needs the kernel's carrier (NetSocket secureAs:); they run under manytalk test on every executor."
Class {
	#name : #TesseraConnectionsTest,
	#superclass : #TesseraTrustTestCase,
	#instVars : [ 'all', 'strangers', 'reports', 'machines' ],
	#category : 'Tessera-Node-Tests'
}

{ #category : #helpers }
TesseraConnectionsTest >> connectionsUnder: aTrust [
	"The connections of a further machine, stepped with the others (stepUntil:); why a link of it ended goes to reports."
	| made |
	made := TesseraConnections trust: aTrust.
	made reporter: [ :link :text | reports addLast: text ].
	all addLast: made.
	machines addLast: made.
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
	machines := OrderedCollection new.
	strangers := OrderedCollection new.
	reports := OrderedCollection new
]

{ #category : #helpers }
TesseraConnectionsTest >> stepUntil: aBlock [
	"Step every machine's connections in turn until aBlock holds; fails after 55 s (TesseraTestDeployment until:step:)."
	(TesseraTestDeployment until: aBlock step: [
		TesseraConnections wait: all millis: 5.
		all do: [ :each | each step ] ])
			ifFalse: [ self fail: 'not reached; ended links: ' , reports asArray printString ]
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
	"Every machine that the test made is closed, also one that all lacks just then because it is not to be stepped: a listener left open holds the later tests of this process to its rule on pending connections."
	strangers do: [ :each | each close ].
	machines do: [ :each | each close ].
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

{ #category : #helpers }
TesseraConnectionsTest >> renew: someConnections epoch: anEpoch [
	"The machine of someConnections, a voter, gets its credential at anEpoch, over its key."
	| trust |
	trust := someConnections trust.
	trust
		installIssuer: trust issuer signed
		credential: (self credentialOf: trust machineId utf8Decoded roles: { self voter } epoch: anEpoch by: 'issuer')
		key: trust keyName
]

{ #category : #tests }
TesseraConnectionsTest >> testAChannelIsReplacedBeforeTheFloorEndsIt [
	"§6.5.4, 'Ending': 'opens its channels again under its new credential'. A kept link (TesseraKeptLink) whose machine renews opens a second channel and closes the first once that one is open, so that it never has none; so it does where the other machine shows a later credential. The floor that passes the old ones closes nothing then."
	| one two port kept greeted step first back |
	one := self voters: 'node-1'.
	two := self voters: 'node-2'.
	port := self listen: two.
	greeted := OrderedCollection new.
	back := OrderedCollection new.
	kept := TesseraKeptLink to: 'node-2' utf8Encoded port: port role: self voter peerRole: self voter over: one.
	kept whenOpen: [ :link | greeted addLast: { link channel own epoch. link channel peer epoch } ].
	step := [ :done | self stepUntil: [ | was |
		was := kept isOpen.
		kept stepAt: SystemClock monotonicMillis.
		(was and: [ kept isOpen not ]) ifTrue: [ self fail: 'the kept link had no open channel' ].
		self readAll: { kept links. one accepted. back asArray } of: { one. one. two }.
		self framesOf: two.
		done value ] ].
	step value: [ kept isOpen ].
	first := kept link.
	self renew: one epoch: 5.
	self assert: (one isBehind: first).
	step value: [ kept link ~~ first ].
	self assert: first isClosed.
	self assert: greeted asArray equals: { { 4. 4 }. { 5. 4 } }.
	self renew: two epoch: 5.
	self deny: (one isBehind: kept link) description: 'node-1 has not heard of it'.
	back add: (self link: two to: 'node-1' port: (self listen: one)).
	step value: [ greeted size = 3 ].
	self assert: greeted last equals: { 5. 5 }.
	step value: [ two accepted size = 1 ].
	{ one. two } do: [ :each | each trust meetFloor: (self floor: 9 epoch: 5 revoked: #()) issuer: each trust issuer ].
	self assert: kept isOpen.
	self deny: (one isBehind: kept link).
	self assert: (one openCount = 2 and: [ two openCount = 2 ])
]

{ #category : #tests }
TesseraConnectionsTest >> testAChannelIsAskedWhetherItIsBehindInAFewSteps [
	"A loop asks it of every kept link in each of its passes, 200 times a second (TesseraKeptLink stepAt:), while nothing changes. So it compares records that the trust made once (TesseraMachineTrust credentialRecord, authorityRecord), and neither takes a credential's bytes apart nor hashes them, which costs thousands of steps: the limit here ends the transaction where it is passed."
	| one two link behind |
	one := self voters: 'node-1'.
	two := self voters: 'node-2'.
	link := self link: one to: 'node-2' port: (self listen: two).
	self stepUntil: [ self framesOf: one. self framesOf: two. link isOpen ].
	behind := [ Transaction atomic: [ Transaction stepLimit: 1000 during: [ one isBehind: link ] ] ].
	self deny: behind value.
	self assert: one trust credentialRecord identity equals: one trust credential identity.
	self renew: one epoch: 5.
	self assert: one trust credentialRecord identity equals: one trust credential identity.
	self assert: behind value
]

{ #category : #tests }
TesseraConnectionsTest >> testAKeptLinkComesBack [
	"The other machine ends the channel, and later nobody listens: a further attempt waits backoffMillis each time, and whoever holds the link is told of the next channel."
	| one two port kept opened attempts |
	one := self voters: 'node-1'.
	two := self voters: 'node-2'.
	port := self listen: two.
	opened := OrderedCollection new.
	attempts := OrderedCollection new.
	kept := TesseraKeptLink to: 'node-2' utf8Encoded port: port role: self voter peerRole: self voter over: one.
	kept whenOpen: [ :link | opened addLast: link ].
	kept reporter: [ :why | attempts addLast: why ].
	self stepUntil: [ kept stepAt: SystemClock monotonicMillis. opened size = 1 and: [ two accepted size = 1 ] ].
	two accepted first close.
	self stepUntil: [ self framesOf: one. one read: kept links do: [ :link :payload | self fail: 'nothing was sent' ]. kept stepAt: SystemClock monotonicMillis. opened size = 2 ].
	self assert: opened first isClosed.
	self assert: kept links equals: { opened last }.
	kept close.
	self assert: kept links isEmpty.
	two close.
	all remove: two.
	kept stepAt: 1000000000.
	self deny: kept isOpen.
	kept stepAt: 1000000000 + TesseraKeptLink backoffMillis - 1.
	self assert: attempts size equals: 1.
	kept stepAt: 1000000000 + TesseraKeptLink backoffMillis.
	self assert: attempts size equals: 2
]

{ #category : #helpers }
TesseraConnectionsTest >> readAll: someLinks of: someConnections [
	"Read the links of each of someConnections as a loop does in each pass, nothing being sent on them: one that has something and is not read keeps every wait from resting."
	someConnections with: someLinks do: [ :its :links | its read: links do: [ :link :payload | self fail: 'nothing was sent' ] ]
]

{ #category : #tests }
TesseraConnectionsTest >> testAPeerThatDoesNotReadHoldsNobodyUp [
	"node-2 opens its channel and then reads nothing. Eight frames of 1 MiB are taken from node-1 at once, a frame to node-3 passes beside them, a kept link would leave further messages out; once node-2 reads again all eight arrive in order. Stopped anew, it ends alone after stallMicros."
	| one two three slow quick var began var got var took var later var passes |
	one := self voters: 'node-1'.
	two := self voters: 'node-2'.
	three := self voters: 'node-3'.
	slow := self link: one to: 'node-2' port: (self listen: two).
	quick := self link: one to: 'node-3' port: (self listen: three).
	self stepUntil: [ slow isOpen and: [ quick isOpen and: [ two accepted size = 1 and: [ three accepted size = 1 ] ] ] ].
	all remove: two.
	began := SystemClock monotonicMillis.
	1 to: 8 do: [ :i | self assert: (one write: (self bytes: 1048577 ending: i) to: slow) description: 'frame ' , i printString , ' is taken' ].
	self assert: slow isCrowded description: 'a kept link would leave further messages out'.
	self assert: (one write: #[7] to: quick) description: 'the frame to node-3 is taken'.
	got := OrderedCollection new.
	self stepUntil: [ got addAll: (self framesOf: three). got notEmpty ].
	took := SystemClock monotonicMillis - began.
	self assert: took < 5000 description: 'the frame to node-3 took ' , took printString , ' ms'.
	self assert: got asArray equals: { #[7] }.
	all addLast: two.
	got := OrderedCollection new.
	"node-1 reads its links, as every loop does: while something stands unread on one, no wait rests."
	self stepUntil: [
		one read: { slow. quick } do: [ :link :payload | self fail: 'nobody writes to node-1' ].
		got addAll: (self framesOf: two).
		got size = 8 ].
	1 to: 8 do: [ :i |
		self assert: (got at: i) size equals: 1048577.
		self assert: (got at: i) last equals: i ].
	self deny: slow hasWaiting.
	all remove: two.
	began := SystemClock monotonicMillis.
	1 to: 8 do: [ :i | one write: (self bytes: 1048577 ending: i) to: slow ].
	one stepAt: one reading.
	took := SystemClock monotonicMillis - began.
	self assert: slow isOpen description: 'the peer that takes nothing ends after 10 s alone; writing to it took ' , took printString , ' ms, and ended are ' , reports asArray printString.
	"What the system of a peer that does not read still takes into its buffers counts as taken: the 10 s begin again with it. It may do so between two passes, and its room ends."
	later := one reading.
	passes := 0.
	[ slow isClosed or: [ passes = 5 ] ] whileFalse: [
		passes := passes + 1.
		later := later + TesseraChannelLink stallMicros.
		one stepAt: later ].
	self assert: slow isClosed description: 'the peer took nothing for 10 s, and that in ' , passes printString , ' passes'.
	self assert: reports asArray equals: #('NetError: the peer took nothing for 10000 ms') asArray.
	self assert: quick isOpen description: 'the link to node-3 goes on'.
	all addLast: two
]

{ #category : #tests }
TesseraConnectionsTest >> testAPeerThatAsksAndDoesNotReadIsNotHeard [
	"What waits for a peer that made its link holds its next requests back until it reads, and the requests that stand unread do not keep the loop from resting."
	| one two link answers asked large began |
	one := self voters: 'node-1'.
	two := self voters: 'node-2'.
	link := self link: one to: 'node-2' port: (self listen: two).
	self stepUntil: [ link isOpen and: [ two accepted size = 1 ] ].
	large := ByteArray new: 4194304.
	asked := OrderedCollection new.
	answers := OrderedCollection new.
	1 to: 12 do: [ :i | one write: (ByteArray with: i) to: link ].
	200 timesRepeat: [
		all do: [ :each | each step ].
		two read: two accepted do: [ :from :payload |
			asked addLast: payload.
			two write: large to: from ] ].
	self assert: asked size < 12.
	self assert: two accepted size = 1 description: 'the link ended meanwhile: ' , reports asArray printString.
	self assert: two accepted first isCrowded.
	began := SystemClock monotonicMillis.
	TesseraConnections wait: { two } millis: 100.
	self assert: SystemClock monotonicMillis - began >= 90.
	self stepUntil: [
		two read: two accepted do: [ :from :payload |
			asked addLast: payload.
			two write: large to: from ].
		one read: { link } do: [ :from :payload | answers addLast: payload size ].
		answers size = 12 ].
	self assert: asked size equals: 12.
	self assert: reports isEmpty
]

{ #category : #helpers }
TesseraConnectionsTest >> bytes: aSize ending: aByte [
	| made |
	made := ByteBuffer new: aSize.
	made at: aSize put: aByte.
	^ made asByteArray
]

{ #category : #tests }
TesseraConnectionsTest >> testAPlaceIsAnAddressWithItsPort [
	"Decision T70: a machine is named by its address and port, as run --listen and --connect take them; a port alone is one of loopback. Which addresses there are the kernel judges: a place that nobody granted is refused before anything is sent (ADR-008)."
	| one |
	self assert: (TesseraConnections addressAndPortOf: 7401) equals: { '127.0.0.1'. 7401 }.
	self assert: (TesseraConnections addressAndPortOf: '192.0.2.7:7401') equals: { '192.0.2.7'. 7401 }.
	self assert: (TesseraConnections addressAndPortOf: '[2001:db8::7]:7401') equals: { '2001:db8::7'. 7401 }.
	{ ''. ':'. '7401'. ':7401'. '192.0.2.7'. '192.0.2.7:'. '192.0.2.7:74x'. '192.0.2.7:-1' } do: [ :each |
		self should: [ TesseraConnections addressAndPortOf: each ] raise: NetError ].
	one := self voters: 'node-1'.
	{ '192.0.2.7:7401'. '[2001:db8::7]:7401'. '192.0.2.7:0'. 'node-2.example:7401' } do: [ :each |
		self should: [ self link: one to: 'node-2' port: each ] raise: NetError.
		self should: [ one openTo: 'node-2' utf8Encoded port: each role: self voter peerRole: self voter millis: 100 ] raise: NetError.
		self should: [ (self voters: 'node-2') listenOn: each admitting: [ :context | true ] whenOpen: nil ] raise: NetError ].
	self assert: one openingCount equals: 0
]

{ #category : #tests }
TesseraConnectionsTest >> testALinkIsThereBeforeItsConnection [
	"A loop waits for no peer, however far it is: connectTo:port:role:peerRole:millis: answers a link whose connection is still to be made, to a place as to a port, and the steps see it made and opened."
	| one two port link got |
	one := self voters: 'node-1'.
	two := self voters: 'node-2'.
	port := self listen: two.
	link := self link: one to: 'node-2' port: '127.0.0.1:' , port printString.
	self deny: link isOpen.
	self deny: link isClosed.
	self assert: one openingCount equals: 1.
	self stepUntil: [ link isOpen and: [ two accepted size = 1 ] ].
	self deny: link isUntaken.
	self assert: (one write: #[1 2] to: link).
	got := OrderedCollection new.
	self stepUntil: [ got addAll: (self framesOf: two). got notEmpty ].
	self assert: got asArray equals: { #[1 2] }.
	self assert: reports isEmpty
]

{ #category : #tests }
TesseraConnectionsTest >> testALinkNobodyTookEndsWithoutAWord [
	"A peer that is down is normal: a link whose connection was refused, or not made in its time, ends in the next step, as untaken, and nothing is reported; one that ended in its opening is. The openings alone are moved on: the kernel waits for no stand-in."
	| one var socket link ended |
	one := self voters: 'node-1'.
	socket := (TesseraStandInSocket pairNamed: 'nobody' chunk: 100 handshake: 1) first.
	link := one newLinkTo: 'node-2' utf8Encoded over: socket role: self voter peerRole: self voter at: one reading.
	self deny: link isUntaken.
	socket refuse.
	one advanceAt: one reading.
	self assert: link isClosed.
	self assert: link isUntaken.
	self assert: one openingCount equals: 0.
	self assert: reports isEmpty.
	socket := (TesseraStandInSocket pairNamed: 'gone' chunk: 100 handshake: 1) first.
	ended := one newLinkTo: 'node-2' utf8Encoded over: socket role: self voter peerRole: self voter at: one reading - TesseraProfile openingDeadlineMicros.
	one advanceAt: one reading.
	self assert: ended isClosed.
	self deny: ended isUntaken.
	self assert: reports size equals: 1
]

{ #category : #tests }
TesseraConnectionsTest >> testALinkWhosePeerIsSilentEndsAlone [
	"TM7's slice 7n: node-1 writes to node-3 and node-4 each second, as a voter does, and asked node-2 once, whose owner paused the link over that request and works on it for forty seconds. node-2 and node-3 are stepped and give their signs; node-4's loop is busy for eight seconds, is there again, and is then busy for good. Its link ends alone, with a word for the operator. The seconds are the readings given to the steps; what is sent in one has some 15 ms of real time to arrive, and may come a second late without harm (with nine seconds and 6 ms it failed once on a busy machine: 2026-12-30)."
	| one two three four links began second |
	one := self voters: 'node-1'.
	two := self voters: 'node-2'.
	three := self voters: 'node-3'.
	four := self connectionsUnder: (self voterNamed: 'node-4').
	links := { 'node-2' -> two. 'node-3' -> three. 'node-4' -> four } collect: [ :each | self link: one to: each key port: (self listen: each value) ].
	self stepUntil: [ (links allSatisfy: [ :each | each isOpen ]) and: [ { two. three. four } allSatisfy: [ :each | each accepted size = 1 ] ] ].
	one write: #[1] to: links first.
	self stepUntil: [ (self framesOf: two) notEmpty ].
	two accepted first pause.
	began := one reading.
	second := [ :count :busy |
		(links copyFrom: 2 to: 3) do: [ :each | one write: #[1] to: each ].
		3 timesRepeat: [
			(busy ifTrue: [ { two. three. one } ] ifFalse: [ { two. three. four. one } ]) do: [ :each |
				each stepAt: began + (count * 1000000).
				each read: each accepted do: [ :link :payload | self assert: payload equals: #[1] ] ].
			one read: links do: [ :link :payload | self fail: 'a sign is no message' ].
			SystemClock sleepMillis: 5 ] ].
	1 to: 8 do: [ :count | second value: count value: true ].
	9 to: 14 do: [ :count | second value: count value: false ].
	15 to: 22 do: [ :count | second value: count value: true ].
	self assert: (links allSatisfy: [ :each | each isOpen ]).
	self assert: reports isEmpty.
	23 to: 40 do: [ :count | second value: count value: true ].
	self assert: links last isClosed.
	self assert: reports asArray equals: #('NetError: the peer was silent for 10000 ms') asArray.
	self assert: links first isOpen.
	self assert: (links at: 2) isOpen
]

{ #category : #tests }
TesseraConnectionsTest >> testAnAcceptedChannelIdleForLongEnds [
	"TM7's slice 7n: node-2 closes a channel on which the machine that made it said nothing for a minute (endIdleAfter:), whatever it writes on it itself, and one that is used stays. node-1, told nothing of the kind, closes none."
	| one two three links began |
	one := self voters: 'node-1'.
	two := self voters: 'node-2'.
	three := self voters: 'node-3'.
	two endIdleAfter: 60000000.
	links := { one. three } collect: [ :each | self link: each to: 'node-2' port: (self listen: two) ].
	self stepUntil: [ (links allSatisfy: [ :each | each isOpen ]) and: [ two accepted size = 2 ] ].
	began := two reading.
	1 to: 70 do: [ :second |
		three write: #[1] to: links last.
		two accepted do: [ :each | two write: #[2] to: each ].
		3 timesRepeat: [
			{ three. one. two } do: [ :each | each stepAt: began + (second * 1000000) ].
			two read: two accepted do: [ :link :payload | self assert: payload equals: #[1] ].
			{ one. three } with: links do: [ :each :link | each read: { link } do: [ :its :payload | self assert: payload equals: #[2] ] ].
			SystemClock sleepMillis: 1 ].
		second = 50 ifTrue: [ self assert: two accepted size equals: 2 ] ].
	self assert: reports asArray equals: #('idle' 'NetError: the connection ended') asArray.
	self assert: links first isClosed.
	self assert: two accepted size equals: 1.
	self assert: two accepted first channel peer machineId equals: 'node-3' utf8Encoded.
	self assert: links last isOpen
]

{ #category : #tests }
TesseraConnectionsTest >> testTheSideThatMadeAChannelHearsNoneThatDoesNotRead [
	"§6.5.4, 'A peer that does not read' (L1983), names no side: while node-1 holds more for node-2 than the unsent bound, it does not read what node-2 writes on the channel that node-1 made, and rests all the same; once node-2 has taken it, both hear each other."
	| one two link got began |
	one := self voters: 'node-1'.
	two := self voters: 'node-2'.
	link := self link: one to: 'node-2' port: (self listen: two).
	self stepUntil: [ link isOpen and: [ two accepted size = 1 ] ].
	1 to: 8 do: [ :i | one write: (self bytes: 1048577 ending: i) to: link ].
	two write: #[9] to: two accepted first.
	got := OrderedCollection new.
	20 timesRepeat: [
		one step.
		one read: { link } do: [ :from :payload | got addLast: payload ] ].
	self assert: link isCrowded.
	self assert: got isEmpty.
	began := SystemClock monotonicMillis.
	TesseraConnections wait: { one } millis: 100.
	self assert: SystemClock monotonicMillis - began >= 90.
	self stepUntil: [
		self framesOf: two.
		one read: { link } do: [ :from :payload | got addLast: payload ].
		got notEmpty ].
	self assert: got asArray equals: { #[9] }.
	self assert: reports isEmpty
]
