"A connection from its carrier's handshake to its end (TesseraChannelLink; TESSERA §6.5.4) over two joined stand-ins of a secured socket (TesseraStandInSocket), the timer's readings the test's own. The cases: an opening whose bytes arrive one at a time, and frames both ways after it; nothing passes before; the opening deadline, at a silent handshake and at a silent peer; a length beyond the opening bound; an end in the middle; bytes sent behind the opening message; a pool without a place, and a place given back once; a floor that arrives with another opening and ends an open channel, what had arrived on it unread; and, of a path that forgets its connections (TM7's slice 7n), the sign of life, none between idle sides, the end for silence, none while signs come, none for a process that stood still, a large frame on a slow path, and what keeps a link from being idle."
Class {
	#name : #TesseraChannelLinkTest,
	#superclass : #TesseraTrustTestCase,
	#instVars : [ 'pools' ],
	#category : 'Tessera-Node-Tests'
}

{ #category : #helpers }
TesseraChannelLinkTest >> linksOver: aPair from: aTrust to: anotherTrust [
	"{ the initiator's link. the responder's } at the reading 0, both voters; the responder's places are taken in pools."
	^ { TesseraChannelLink initiate: aPair first trust: aTrust role: self voter to: anotherTrust machineId role: self voter pools: TesseraChannelPools new at: 0.
		TesseraChannelLink respond: aPair last trust: anotherTrust admitting: [ :context | context initiatorRole = self voter ] pools: pools at: 0 }
]

{ #category : #helpers }
TesseraChannelLinkTest >> open: someLinks [
	"Step both links until both are open, at most 100 times each; answer how many rounds it took."
	1 to: 100 do: [ :round |
		someLinks do: [ :each | each stepAt: round ].
		(someLinks allSatisfy: [ :each | each isOpen ]) ifTrue: [ ^ round ] ].
	^ self fail: 'the links did not open'
]

{ #category : #helpers }
TesseraChannelLinkTest >> pair [
	^ TesseraStandInSocket pairNamed: 'one' chunk: 4096 handshake: 1
]

{ #category : #running }
TesseraChannelLinkTest >> setUp [
	super setUp.
	pools := TesseraChannelPools new
]

{ #category : #tests }
TesseraChannelLinkTest >> testAFloorEndsTheLinksItRefuses [
	"§6.5.4, 'Ending': node-3 opens with a floor that revokes node-1's credential. Before node-3 is judged, node-2 has closed node-1's link, with a frame on it that had arrived and was not read; the link to node-3 opens."
	| node2 old new revoking |
	node2 := self voterNamed: 'node-2'.
	old := self linksOver: self pair from: (self voterNamed: 'node-1') to: node2.
	self open: old.
	node2 whenFloorRises: [ :floor | old last meetFloor: floor ].
	old first write: #[1 2 3].
	revoking := self floor: 8 epoch: 3 revoked: { self identityOf: 'node-1' roles: { self voter } }.
	new := self linksOver: self pair from: (self trustOf: 'node-3' roles: { self voter } floor: revoking) to: node2.
	self open: new.
	self assert: old last isClosed.
	self assert: old last channel isNil.
	self should: [ old last nextPayload ] raise: TesseraTrustRefused.
	self assert: pools others equals: 1.
	self deny: (new last meetFloor: node2 floor)
]

{ #category : #tests }
TesseraChannelLinkTest >> testAFullPoolClosesInPlaceOfAnswering [
	"The peer's proof verified, no place is left: the responder sends nothing, so its peer never opens. A place given back, once however often a link is closed, serves the next."
	| first second pair third |
	pools := TesseraChannelPools callers: 4 others: 1.
	first := self linksOver: self pair from: (self voterNamed: 'node-1') to: (self voterNamed: 'node-2').
	self open: first.
	pair := self pair.
	second := self linksOver: pair from: (self voterNamed: 'node-3') to: (self voterNamed: 'node-2').
	second first stepAt: 1.
	self assert: (self refusalOf: [ second last stepAt: 1 ]) equals: 'no place for a further channel'.
	self assert: (second first stepAt: 2) isNil.
	self assert: pair last openedCount equals: 0.
	second last close.
	self assert: pools others equals: 1.
	first last close.
	first last close.
	self assert: pools others equals: 0.
	third := self linksOver: self pair from: (self voterNamed: 'node-3') to: (self voterNamed: 'node-2').
	self open: third
]

{ #category : #tests }
TesseraChannelLinkTest >> testALengthBeyondTheBoundIsReadNoFurther [
	| pair links |
	pair := self pair.
	links := self linksOver: pair from: (self voterNamed: 'node-1') to: (self voterNamed: 'node-2').
	pair first write: #[0 2 0 1 7 7 7].
	self assert: (self refusalOf: [ links last stepAt: 1 ]) equals: 'an opening message over the opening bound'
]

{ #category : #tests }
TesseraChannelLinkTest >> testALinkOpensAndCarriesFrames [
	| links one two |
	links := self linksOver: self pair from: (self voterNamed: 'node-1') to: (self voterNamed: 'node-2').
	one := links first.
	two := links last.
	self assert: (one stepAt: 1) isNil.
	self deny: one isOpen.
	self open: links.
	self assert: one channel peer machineId equals: 'node-2' utf8Encoded.
	self assert: two channel peer machineId equals: 'node-1' utf8Encoded.
	self assert: pools others equals: 1.
	self assert: two socket openedCount equals: 1.
	one write: #[1 2 3].
	one write: #[].
	two write: #[9].
	self assert: two nextPayload equals: #[1 2 3].
	self assert: two nextPayload equals: #[].
	self assert: two nextPayload isNil.
	self assert: one nextPayload equals: #[9].
	self assert: (one stepAt: 20000000) equals: one channel
]

{ #category : #tests }
TesseraChannelLinkTest >> testAnEndInTheMiddleEndsTheOpening [
	| pair links |
	pair := self pair.
	links := self linksOver: pair from: (self voterNamed: 'node-1') to: (self voterNamed: 'node-2').
	pair first write: #[0 0 1 0 7 7 7].
	self assert: (links last stepAt: 1) isNil.
	pair first close.
	self should: [ links last stepAt: 2 ] raise: NetError.
	links last close.
	self should: [ links last stepAt: 3 ] raise: NetError
]

{ #category : #tests }
TesseraChannelLinkTest >> testAnOpeningArrivesInPieces [
	"Pieces of seven bytes: neither side waits for the rest, and each reads no more than it was sent."
	| links |
	links := self linksOver: (TesseraStandInSocket pairNamed: 'one' chunk: 7 handshake: 3) from: (self voterNamed: 'node-1') to: (self voterNamed: 'node-2').
	self open: links.
	links first write: #[1 2 3].
	self assert: links last nextPayload equals: #[1 2 3]
]

{ #category : #tests }
TesseraChannelLinkTest >> testAnOpeningEndsAtTheDeadline [
	"§6.5.4: a carrier that never ends its handshake, and a peer that ends it and sends nothing."
	| silent links |
	silent := self linksOver: (TesseraStandInSocket pairNamed: 'one' chunk: 9 handshake: 1000) from: (self voterNamed: 'node-1') to: (self voterNamed: 'node-2').
	self assert: (silent last stepAt: TesseraProfile openingDeadlineMicros - 1) isNil.
	self assert: (self refusalOf: [ silent last stepAt: TesseraProfile openingDeadlineMicros ]) equals: 'an opening not done at the opening deadline'.
	links := self linksOver: self pair from: (self voterNamed: 'node-1') to: (self voterNamed: 'node-2').
	self assert: (links last stepAt: 5) isNil.
	self assert: (self refusalOf: [ links last stepAt: TesseraProfile openingDeadlineMicros ]) equals: 'an opening not done at the opening deadline'.
	self assert: pools others equals: 0
]

{ #category : #tests }
TesseraChannelLinkTest >> testNothingIsSentBehindAnUnansweredOpening [
	"§6.5.4: a channel carries no data before both proofs. An initiator that sends a frame at once behind its opening message is refused, whatever its credential."
	| pair links |
	pair := self pair.
	links := self linksOver: pair from: (self voterNamed: 'node-1') to: (self voterNamed: 'node-2').
	links first stepAt: 1.
	pair first write: (TesseraFrames frameOf: #[1 2 3]).
	self assert: (self refusalOf: [ links last stepAt: 2 ]) equals: 'bytes behind an opening message that is not answered yet'.
	self assert: pools others equals: 0
]

{ #category : #tests }
TesseraChannelLinkTest >> testNothingPassesBeforeBothProofs [
	| links |
	links := self linksOver: self pair from: (self voterNamed: 'node-1') to: (self voterNamed: 'node-2').
	links do: [ :each |
		self should: [ each nextPayload ] raise: TesseraTrustRefused.
		self should: [ each write: #[1] ] raise: TesseraTrustRefused ].
	links first stepAt: 1.
	self should: [ links first write: #[1] ] raise: TesseraTrustRefused
]

{ #category : #tests }
TesseraChannelLinkTest >> testWhatThePeerDoesNotTakeWaitsInOrder [
	"The connection holds 100 bytes that the peer has not read: a longer frame and those behind it wait, and arrive whole and in order as the peer reads. Writing waits for nobody."
	| pair links one two got large |
	pair := self pair.
	links := self linksOver: pair from: (self voterNamed: 'node-1') to: (self voterNamed: 'node-2').
	self open: links.
	one := links first.
	two := links last.
	pair first room: 100.
	large := ByteArray new: 300.
	one write: large.
	self assert: one hasWaiting.
	one write: #[1 2 3].
	one write: #[].
	got := OrderedCollection new.
	1 to: 20 do: [ :round |
		two nextPayload ifNotNil: [ :each | got addLast: each ].
		one flushAt: round ].
	self assert: got size equals: 3.
	self assert: got first equals: large.
	self assert: (got at: 2) equals: #[1 2 3].
	self assert: got last equals: #[].
	self deny: one hasWaiting
]

{ #category : #tests }
TesseraChannelLinkTest >> testAPeerThatTakesNothingEndsTheLink [
	"What waits is waited with for stallMicros after the connection last took something."
	| pair links one stall |
	pair := self pair.
	links := self linksOver: pair from: (self voterNamed: 'node-1') to: (self voterNamed: 'node-2').
	self open: links.
	one := links first.
	stall := TesseraChannelLink stallMicros.
	pair first room: 0.
	one write: #[1 2 3].
	one flushAt: 100.
	one flushAt: 99 + stall.
	pair first room: 5.
	one flushAt: 99 + stall.
	one flushAt: 98 + stall + stall.
	self assert: one hasWaiting.
	self assert: ([ one flushAt: 99 + stall + stall. 'went on' ] on: NetError do: [ :e | e return: e messageText ]) equals: 'the peer took nothing for 10000 ms'
]

{ #category : #tests }
TesseraChannelLinkTest >> testALinkHoldsSoMuchAndNoMore [
	"Two of nearly the largest frames may wait beside a small one, and nothing more."
	| pair links one large |
	pair := self pair.
	links := self linksOver: pair from: (self voterNamed: 'node-1') to: (self voterNamed: 'node-2').
	self open: links.
	one := links first.
	pair first room: 0.
	one write: #[1].
	self deny: one isCrowded.
	large := ByteArray new: 16777216 - 40.
	one write: large.
	self assert: one isCrowded.
	one write: large.
	self should: [ one write: #[2] ] raise: NetError
]

{ #category : #helpers }
TesseraChannelLinkTest >> openPair [
	"{ one's link. two's }, both open, one's made; and both have made the first of their looks (lookAt:), at the reading 1000000."
	| links |
	links := self linksOver: self pair from: (self voterNamed: 'node-1') to: (self voterNamed: 'node-2').
	self open: links.
	links do: [ :each | each lookAt: 1000000 ].
	^ links
]

{ #category : #helpers }
TesseraChannelLinkTest >> silenceOf: aLink at: aReading [
	"What aLink says at its look at aReading, or nil where it goes on."
	^ [ aLink lookAt: aReading.
	nil ] on: NetError do: [ :e | e return: e messageText ]
]

{ #category : #tests }
TesseraChannelLinkTest >> testASignSaysThatAMessageArrived [
	"TM7's slice 7n: the side that accepted the connection read a message and wrote nothing for a second since. It writes four bytes that nobody above the framing sees; they are answered by nothing, and one message has one sign."
	| links one two |
	links := self openPair.
	one := links first.
	two := links last.
	one write: #[1 2 3].
	self assert: two nextPayload equals: #[1 2 3].
	two lookAt: 2000000.
	two lookAt: 2999999.
	self assert: one socket arrivedSize equals: 0.
	two lookAt: 3000000.
	self assert: one socket arrivedSize equals: 4.
	self assert: one nextPayload isNil.
	self assert: one socket arrivedSize equals: 0.
	4 to: 100 do: [ :second | links do: [ :each | each lookAt: second * 1000000 ] ].
	self assert: one socket arrivedSize equals: 0.
	self assert: two socket arrivedSize equals: 0
]

{ #category : #tests }
TesseraChannelLinkTest >> testIdleSidesSendNothing [
	"An hour with nothing said costs nothing and ends nothing, before a first message and after an answer, which takes the sign's place. Neither does the accepting side end the link, whose answer nobody has to answer."
	| links one two |
	links := self openPair.
	one := links first.
	two := links last.
	2 to: 3600 do: [ :second | links do: [ :each | each lookAt: second * 1000000 ] ].
	one write: #[1].
	self assert: two nextPayload equals: #[1].
	two write: #[2].
	self assert: one nextPayload equals: #[2].
	3601 to: 7200 do: [ :second | links do: [ :each | each lookAt: second * 1000000 ] ].
	links do: [ :each |
		self assert: each isOpen.
		self assert: each socket arrivedSize equals: 0 ]
]

{ #category : #tests }
TesseraChannelLinkTest >> testWhatTheMakerSaysAloneKeepsALinkFromBeingIdle [
	"The accepting side counts the looks since the side that made the connection said anything. What it writes itself changes nothing, since a path that forgot the connection takes that too."
	| links one two |
	links := self openPair.
	one := links first.
	two := links last.
	2 to: 60 do: [ :second |
		two write: #[1].
		self assert: one nextPayload equals: #[1].
		two lookAt: second * 1000000 ].
	self assert: (two isIdleFor: 60000000).
	self deny: (two isIdleFor: 61000000).
	one write: #[2].
	self assert: two nextPayload equals: #[2].
	self deny: (two isIdleFor: 1000000).
	two lookAt: 61000000.
	self assert: (two isIdleFor: 1000000)
]

{ #category : #tests }
TesseraChannelLinkTest >> testSilenceEndsTheLink [
	"The side that made the connection wrote, and nothing at all comes for silenceMicros: the path forgot the connection, say. What it writes meanwhile, as a voter does with its heartbeats, begins no new count."
	| links one |
	links := self openPair.
	one := links first.
	2 to: 11 do: [ :second |
		one write: #[1].
		self assert: (self silenceOf: one at: second * 1000000) isNil ].
	one write: #[1].
	self assert: (self silenceOf: one at: 11999999) isNil.
	self assert: (self silenceOf: one at: 12000000) equals: 'the peer was silent for 10000 ms'
]

{ #category : #tests }
TesseraChannelLinkTest >> testSignsKeepALinkOfOneDirection [
	"A voter's channel carries messages one way alone (TesseraNodeLoop send:to:): a sign a second or so is all that comes back, and the link stands. Once the signs stay away it ends, counted from the last."
	| links one two var signs |
	links := self openPair.
	one := links first.
	two := links last.
	signs := 0.
	2 to: 61 do: [ :second |
		one write: #[1].
		self assert: two nextPayload equals: #[1].
		two lookAt: second * 1000000.
		signs := signs + (one socket arrivedSize // 4).
		self assert: one nextPayload isNil.
		self assert: (self silenceOf: one at: second * 1000000) isNil ].
	self assert: signs equals: 30.
	62 to: 71 do: [ :second |
		one write: #[1].
		self assert: (self silenceOf: one at: second * 1000000) isNil ].
	self assert: (self silenceOf: one at: 72000000) equals: 'the peer was silent for 10000 ms'
]

{ #category : #tests }
TesseraChannelLinkTest >> testAProcessThatStoodStillEndsNothing [
	"What counts are the looks that a side made: an hour between two of them, in which the process was stopped or the machine slept, is one look, and the sign that came meanwhile is read before the next."
	| links one two |
	links := self openPair.
	one := links first.
	two := links last.
	one write: #[1].
	self assert: (self silenceOf: one at: 2000000) isNil.
	self assert: two nextPayload equals: #[1].
	two lookAt: 2000000.
	two lookAt: 3000000.
	self assert: (self silenceOf: one at: 3600000000) isNil.
	self assert: one nextPayload isNil.
	3601 to: 3700 do: [ :second | self assert: (self silenceOf: one at: second * 1000000) isNil ]
]

{ #category : #tests }
TesseraChannelLinkTest >> testALargeFrameMayTakeItsTime [
	"A slow path: ten bytes of a frame arrive in a second, and it takes half a minute. Its reader has no message yet and gives its signs all the same, since bytes came; its writer hears them and goes on."
	| links one two var got |
	links := self openPair.
	one := links first.
	two := links last.
	one socket room: 10.
	one write: (ByteArray new: 300).
	got := nil.
	2 to: 40 do: [ :second |
		got isNil ifTrue: [ got := two nextPayload ].
		two lookAt: second * 1000000.
		one flushAt: second * 1000000.
		self assert: one nextPayload isNil.
		self assert: (self silenceOf: one at: second * 1000000) isNil ].
	self assert: got equals: (ByteArray new: 300)
]

{ #category : #tests }
TesseraChannelLinkTest >> testSignsStandBetweenFrames [
	"The reader passes over a sign wherever a frame may begin; any other length beyond the bound ends the link as before."
	| links one two |
	links := self openPair.
	one := links first.
	two := links last.
	two socket write: TesseraFrames sign , TesseraFrames sign , (TesseraFrames frameOf: #[7]) , TesseraFrames sign.
	two write: #[].
	self assert: one nextPayload equals: #[7].
	self assert: one nextPayload equals: #[].
	self assert: one nextPayload isNil.
	two socket write: #[255 255 255 254].
	self should: [ one nextPayload ] raise: TesseraFrameError
]

{ #category : #tests }
TesseraChannelLinkTest >> testACrowdedLinkCountsNoSilence [
	"While more waits on the making side's link than the unsent bound, its owner reads nothing there, a sign neither (TesseraConnections holdsBack:): that time is no silence of the peer's, which takes something each second here. The count begins once less waits, and then as ever."
	| links one |
	links := self openPair.
	one := links first.
	one socket room: 2000.
	one write: (ByteArray new: TesseraChannelLink crowdedBytes + 700000).
	self assert: one isCrowded.
	2 to: 15 do: [ :second |
		one socket room: second * 2000.
		one flushAt: second * 1000000.
		self assert: one isCrowded.
		self assert: (self silenceOf: one at: second * 1000000) isNil ].
	one socket room: 2000000.
	one flushAt: 16000000.
	self deny: one isCrowded.
	16 to: 25 do: [ :second | self assert: (self silenceOf: one at: second * 1000000) isNil ].
	self assert: (self silenceOf: one at: 26000000) equals: 'the peer was silent for 10000 ms'
]
