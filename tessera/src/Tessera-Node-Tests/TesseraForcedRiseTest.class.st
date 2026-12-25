"The floor is forced up while machines are out of the issuer's reach, twice as many as it has places for pending connections (TESSERA §7.10, 'A forced rise'; §6.5.3, 'The size of a floor statement' and 'Enrollment'; TM7's slice 7z), in one process over loopback connections stepped in turn. The scaled values: 4 pending places (TesseraFewPlaces), 8 machines out of reach, a floor that lists two revocations.

The deployment is TesseraKeyRotationTest's, whose key rings and helpers I use. A machine that is counted here stays on its channel to the issuer under a credential at the present epoch, and its peer node-4 has taken a channel from it; the commits of a group during such a rise are the case across processes' (tessera_nodes.rs, the_floor_rises_under_load)."
Class {
	#name : #TesseraForcedRiseTest,
	#superclass : #TesseraKeyRotationTest,
	#instVars : [ 'peer', 'peerPort', 'refusals', 'mostPending' ],
	#category : 'Tessera-Node-Tests'
}

{ #category : #accessing }
TesseraForcedRiseTest class >> testSelectors [
	"My own cases alone, not those of my superclass."
	^ #(#testMachinesOutOfReachComeBackByThemselves #testTwoRotationsWhileTheListIsFull)
]

{ #category : #helpers }
TesseraForcedRiseTest >> serve: aBlock [
	"super, the authority's machine having few places."
	loop := TesseraAuthorityLoop authority: authority home: 1 inbox: nil connections: (TesseraFewPlaces trust: authority trust).
	aBlock value: loop.
	port := loop listenOn: 0
]

{ #category : #helpers }
TesseraForcedRiseTest >> listenAs: aKeeper [
	"aKeeper's machine, node-4, takes channels from voters of its group from now on; why one was refused goes to refusals."
	refusals := OrderedCollection new.
	peer := TesseraFewPlaces trust: aKeeper trust.
	peer reporter: [ :link :text | refusals addLast: text ].
	all add: peer.
	peerPort := peer listenOn: 0 admitting: [ :context | context initiatorRole = self voter and: [ context responderRole = self voter ] ] whenOpen: nil
]

{ #category : #helpers }
TesseraForcedRiseTest >> linkToPeerOver: someConnections [
	^ someConnections connectTo: 'node-4' utf8Encoded port: peerPort role: self voter peerRole: self voter millis: 2000
]

{ #category : #helpers }
TesseraForcedRiseTest >> peerTakes: someConnections [
	"Whether the peer takes a channel from the machine of someConnections now; the channel stays open."
	| link |
	link := self linkToPeerOver: someConnections.
	self stepUntil: [ link isOpen or: [ link isClosed ] ].
	^ link isOpen
]

{ #category : #helpers }
TesseraForcedRiseTest >> round [
	"One round of everybody, and how many connections were pending at the issuer after it."
	TesseraConnections wait: { loop connections } , all asArray millis: 5.
	self rounds: 1.
	mostPending := mostPending max: loop connections openingCount
]

{ #category : #helpers }
TesseraForcedRiseTest >> cutOff: someKeepers [
	"The routes of their machines are gone, for longer than an opening deadline: each channel has ended, and the issuer counts none of them as in reach any more."
	| count |
	count := loop connections openCount - someKeepers size.
	someKeepers do: [ :each |
		self away: each.
		(each instVarNamed: 'link') close ].
	loop waitForMachines: 0.
	self stepUntil: [ loop connections openCount = count ].
	self rounds: 1.
	self assert: loop behind isEmpty.
	loop waitForMachines: TesseraProfile openingDeadlineMicros
]

{ #category : #helpers }
TesseraForcedRiseTest >> placeInJournalOf: aBlock [
	"Which record of the authority is the first for which aBlock holds."
	| records |
	records := authority journal records asArray.
	^ (1 to: records size) detect: [ :each | aBlock value: (records at: each) ]
]

{ #category : #helpers }
TesseraForcedRiseTest >> actsOfAnOperator [
	"How many records of the authority are an operator's act: a provisioning, an exclusion, a revocation, an order, its withdrawal, a mark cleared."
	^ (authority journal records select: [ :each | #(92 93 96 97 98 102) includes: each first ]) size
]

{ #category : #tests }
TesseraForcedRiseTest >> testMachinesOutOfReachComeBackByThemselves [
	"Three voters are revoked while eight are out of reach. The two in reach hold their credential at the new epoch before the floor is signed, enroll no more and reach each other afterwards. Each of the eight is refused by its peer until it has enrolled again, over the key that it has; all come back by themselves through four places, beside the three revoked, which ask as eagerly and stay out."
	| first other names away outNames out operator keys risen acts began counted links took |
	first := self stayingKeeperOf: 'node-4'.
	other := self stayingKeeperOf: 'node-5'.
	names := (11 to: 18) collect: [ :each | 'node-' , each printString ].
	away := names collect: [ :each | self stayingKeeperOf: each ].
	outNames := #('node-21' 'node-22' 'node-23').
	out := outNames collect: [ :each | self stayingKeeperOf: each ].
	self listenAs: first.
	self assert: names size >= (2 * TesseraFewPlaces places).
	{ other. away first. out first } do: [ :each | self assert: (self peerTakes: each connections) ].
	keys := away collect: [ :each | each trust credential publicKey ].
	operator := self callerNamed: 'ops'.
	authority issuer period: TesseraProfile credentialRotationMicros bound: 2.
	self cutOff: away.

	"The bound is reached, and one revocation more forces the floor up, all asked for before anybody in reach has heard of the new epoch."
	out do: [ :each | | identity |
		identity := each trust credential identity.
		operator write: (TesseraAuthorityWire actRequest: #revoke argument: identity key: identity) ].
	self stepUntil: [ authority issuer floor epoch = 2 ].
	{ first. other } do: [ :each | self assert: each trust credential epoch equals: 2 ].
	risen := self placeInJournalOf: [ :each | each first = 96 and: [ (TesseraFloor fromSigned: (each at: 6)) epoch = 2 ] ].
	#('node-4' 'node-5') do: [ :name |
		self assert: (self placeInJournalOf: [ :each | each first = 94 and: [ (each at: 2) = name utf8Encoded and: [ (TesseraCredential fromSigned: (each at: 4)) epoch = 2 ] ] ]) < risen ].
	self stepUntil: [ first isStaying and: [ other isStaying and: [ first trust floor epoch = 2 and: [ other trust floor epoch = 2 ] ] ] ].
	self assert: (self peerTakes: other connections).

	"The machines out of reach reach their peer before the issuer."
	refusals := OrderedCollection new.
	away do: [ :each |
		all add: each connections.
		self deny: (self peerTakes: each connections).
		all remove: each connections ].
	self assert: refusals size equals: 8.
	self assert: (refusals allSatisfy: [ :each | each includesSubstring: 'the floor refuses' ]).

	"Their routes to the issuer return, all at once."
	acts := self actsOfAnOperator.
	counted := Dictionary new.
	links := Dictionary new.
	mostPending := 0.
	began := SystemClock monotonicMillis.
	away do: [ :each | self back: each. each renewSoon ].
	out do: [ :each | each renewSoon ].
	[ counted size = 8 ] whileFalse: [
		self round.
		self assert: SystemClock monotonicMillis - began < 60000.
		1 to: 8 do: [ :index | | keeper |
			keeper := away at: index.
			(links includesKey: index)
				ifTrue: [
					self deny: (links at: index) isClosed.
					((links at: index) isOpen and: [ (counted includesKey: index) not ]) ifTrue: [ counted at: index put: SystemClock monotonicMillis - began ] ]
				ifFalse: [
					(keeper isStaying and: [ keeper trust credential epoch = authority epoch ]) ifTrue: [ links at: index put: (self linkToPeerOver: keeper connections) ] ] ] ].
	took := counted values inject: 0 into: [ :most :each | most max: each ].
	self assert: self actsOfAnOperator equals: acts.
	self assert: mostPending <= TesseraFewPlaces places.
	self assert: mostPending > 1.
	1 to: 8 do: [ :index |
		self assert: (self issued: 1 to: (names at: index)) equals: 2.
		self assert: (away at: index) trust credential publicKey = (keys at: index).
		self assert: (self standingOf: (names at: index)) equals: 1 ].
	#('node-4' 'node-5') do: [ :name | self assert: (self issued: 1 to: name) equals: 1 ].
	self assert: authority contestedMachines isEmpty.

	"The revoked machines asked too."
	1 to: 3 do: [ :index |
		self deny: (out at: index) isStaying.
		self assert: (self standingOf: (outNames at: index)) equals: 0.
		self assert: (self issued: 1 to: (outNames at: index)) equals: 1.
		self deny: (self peerTakes: (out at: index) connections) ].
	Transcript show: 'a forced rise, machines out of reach: 8 machines through ' , TesseraFewPlaces places printString , ' pending places (at most ' , mostPending printString , ' taken); the last counted again ' , took printString , ' ms after the routes returned, 2 in reach never enrolled again, 3 revoked stay out; acts of an operator: ' , (self actsOfAnOperator - acts) printString; cr
]

{ #category : #tests }
TesseraForcedRiseTest >> testTwoRotationsWhileTheListIsFull [
	"§7.10, 'Ordinary revocation', and §6.5.3, 'Key rotation' 3: the floor's list is full, and two machines whose credentials are of the epoch before are ordered to change their keys. Each rotation needs the forced rise, which waits for the other machine. Each asks, gets no answer, and renews over its old key, so that nobody waits for the deadline, here ten minutes: both rotations are made. As the first of them raises the floor the other machine holds a credential at the new epoch, which that floor does not refuse, and the peer takes a channel from both. Nobody enrolls. The issuer may make both in one pass, so what stood between the two is read in its journal."
	| peerKeeper names both risen records raised |
	peerKeeper := self stayingKeeperOf: 'node-4'.
	names := #('node-5' 'node-6').
	both := names collect: [ :each | self stayingKeeperOf: each ].
	self listenAs: peerKeeper.
	loop waitForMachines: 600000000.
	self revokeSpares: 2.
	self assert: { authority epoch. authority issuer floor epoch. authority issuer floor revoked size } equals: #(2 1 2) asArray.
	names do: [ :each | self order: each ].
	both do: [ :each | self assert: each trust credential epoch equals: 1 ].
	self stepUntil: [ self rotations >= 1 ].
	risen := self placeInJournalOf: [ :each | each first = 95 ].
	records := authority journal records asArray.
	raised := TesseraFloor fromSigned: ((records at: risen) at: 7).
	self assert: raised epoch >= 2.
	names do: [ :name | | renewed |
		renewed := (records copyFrom: 1 to: risen) select: [ :each | each first = 94 and: [ (each at: 2) = name utf8Encoded and: [ (each at: 3) = 2 ] ] ].
		self assert: renewed isEmpty not.
		name utf8Encoded = ((records at: risen) at: 2) ifFalse: [
			self deny: (raised refuses: (TesseraCredential fromSigned: (renewed last at: 4))) ] ].
	1 to: 2 do: [ :index | self untilOneKey: (both at: index) of: (names at: index) ].
	self stepUntil: [ peerKeeper trust floor sequence = authority issuer floor sequence ].
	both do: [ :each | self assert: (self peerTakes: each connections) ].
	self assert: refusals isEmpty.
	self assert: self rotations equals: 2.
	self assert: authority issuer floor revoked size <= 2
]

{ #category : #helpers }
TesseraForcedRiseTest >> stepUntil: aBlock [
	"As my superclass's, for 30 s and not for a count of rounds: a channel of the test that holds what nobody reads ends every wait at once (TesseraConnections class >> wait:millis:), and a keeper that was refused may rest for 5 s."
	| deadline |
	deadline := SystemClock monotonicMillis + 30000.
	[ SystemClock monotonicMillis < deadline ] whileTrue: [
		aBlock value ifTrue: [ ^ self ].
		TesseraConnections wait: { loop connections } , all asArray millis: 5.
		self rounds: 1 ].
	self fail: 'not reached; the loop: ' , loop status printString
]
