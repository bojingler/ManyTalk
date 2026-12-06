"The ground the tests of time in staging and of probes stand on (TESSERA §1.2 rules 6 and 8, §7.2 L2217–L2247; TM5's slices 5d1 and 5d2), abstract, with no tests of its own: a simulated group of three, the shop fixture of Tessera-Homes-Tests at the root of every home; the case's home supplies, and each test opens a further home that stages (openStager:, stager:places:), at the gate's staging deadline of one second — the profile's ten seconds scaled by a tenth (deadlineTicks, deadlineMicros), with the reply times of §7.2's cases scaled alike (replyTicks:). The helpers publish at the first home (publish:with:token:), deliver an attempt to a stager's leader without running the world (at:send:with:reading:testing:token:attempt:, deliver:toHome:), measure a closure (closureBytesOf:) and the reply times of the world's fetch log (replyTimesAbove:), ask the stager's leader what it kept (at:ask: — placeHolds, discardedReplies, probeReport, shedRecords) and check the holds (fetchingOf:, assertFetchingWithinTheDeadline:) and a supplier that is slow, not silent (assertNothingShedAt:). The world's faults make the suppliers slow (#slowSupplier), sign one member to a reply (#signEach), or not answer at all (#silenceSupplier, #answerFetches)."
Class {
	#name : #TesseraStagingCase,
	#superclass : #TesseraGroupCase,
	#category : 'Tessera-Simulation-Tests'
}

{ #category : #helpers }
TesseraStagingCase >> assert: aResponse isRefused: aReason [
	self assert: (aResponse notNil and: [ aResponse kind = #notAdmitted ]) description: 'not refused: ' , aResponse printString.
	self assert: aResponse text equals: aReason
]

{ #category : #helpers }
TesseraStagingCase >> assertFetchingWithinTheDeadline: someHolds [
	"No hold's fetching lasted longer than the staging deadline, give or take the ticks a wake waits behind the replica's turn (§1.2 rule 8: the deadline bounds fetching)."
	someHolds do: [ :each | self assert: (self fetchingOf: each) <= (self deadlineMicros + 20000) description: 'a place fetched past its deadline: ' , each printString ]
]

{ #category : #helpers }
TesseraStagingCase >> assertNothingShedAt: aStager [
	"The stager's leader probed the supplier, no probe of it failed, and no attempt was shed (§1.2 rule 8: a supplier that answers every probe at once is slow, not silent; TesseraHome probeReport, { sent. answered. failed. shed }; TM5's slice 5d2)."
	| report |
	report := self at: aStager ask: #probeReport.
	self assert: report first >= 1 description: 'no probe was sent: ' , report printString.
	self assert: (report at: 3) equals: 0.
	self assert: (report at: 4) equals: 0
]

{ #category : #helpers }
TesseraStagingCase >> at: aStager ask: aSelector [
	"What the leader's replica of aStager's home answers aSelector (placeHolds, discardedReplies, probeReport, shedRecords)."
	^ ((world request: #homeOf:home: with: self leader with: aStager first home) observation value request: aSelector) observation value
]

{ #category : #helpers }
TesseraStagingCase >> at: aStager send: aSelector with: someArguments reading: someReads testing: someTests token: aToken attempt: anInteger [
	"Alice's attempt anInteger of aSelector at the root of aStager ({ configuration. root }, openStager:), its binding declaring someReads for reading and someTests for testing (§1.2 rule 2), delivered now to the stager's leader: the queue its response comes back on."
	^ self deliver: (Tessera attemptOn: aStager last reading: someReads testing: someTests requestId: (alice requestId: aToken) send: aSelector withArguments: someArguments attempt: anInteger) toHome: aStager first home
]

{ #category : #running }
TesseraStagingCase >> classNames [
	^ #(#TesseraShopFixture #TesseraItemFixture #TesseraShelfFixture)
]

{ #category : #helpers }
TesseraStagingCase >> closureBytesOf: anOid [
	"The bytes of the members of the first home's closure of anOid, as its leader's replica supplies it whole to a fetch at the gate's bound."
	| replies bundle |
	replies := SharedQueue new: 4.
	(world request: #fetch:node:home:at:replyTo: withArguments: { { anOid. TesseraProfile gateStagedBytes. 0 } asReadOnlyCopy. self leader. configuration home. self now. replies reference } asReadOnlyCopy) observation value.
	self runFor: 100.
	bundle := self responseOn: replies.
	self assert: (bundle notNil and: [ bundle isComplete ]) description: 'no whole closure: ' , bundle printString.
	^ bundle members inject: 0 into: [ :sum :each | sum + each size ]
]

{ #category : #helpers }
TesseraStagingCase >> deadlineMicros [
	^ self deadlineTicks * 1000
]

{ #category : #helpers }
TesseraStagingCase >> deadlineTicks [
	"The staging deadline of every stager here, in ticks of a millisecond: the gate's one second, the profile's ten scaled by a tenth (Appendix A, the staging deadline; docs/profile.md, gate runs)."
	^ 1000
]

{ #category : #helpers }
TesseraStagingCase >> deliver: anAttempt toHome: aHome [
	"Have anAttempt delivered now to the leader's replica of the home aHome, without running the world; answers the queue its response comes back on (responseOn:)."
	| replies |
	replies := SharedQueue new: 4.
	(world request: #invoke:operation:node:home:at:replyTo: withArguments: { anAttempt. #submit:. self leader. aHome. self now. replies reference } asReadOnlyCopy) observation value.
	^ replies
]

{ #category : #helpers }
TesseraStagingCase >> fetchingOf: aHold [
	"How long a hold's fetching lasted, in microseconds: from its place taken to its staging's end (TesseraStaging holdReleasedAt:)."
	^ (aHold at: 4) - (aHold at: 3)
]

{ #category : #helpers }
TesseraStagingCase >> openStager: aBlock [
	"A further home, its configuration the case's as aBlock scales it (TesseraHomeConfiguration withStagedBytes:places:deadline:), opened in the group: answers { its configuration. a stand-in of its root }."
	| scaled opened |
	scaled := aBlock value: self newHomeConfiguration.
	opened := self openHome: scaled.
	^ { scaled. RemoteStandIn for: (Smalltalk at: self rootClass) oid: opened oid timeline: 1 }
]

{ #category : #helpers }
TesseraStagingCase >> publish: aSelector with: someArguments token: aToken [
	"Alice's request of aSelector at the first home's root, delivered to the leader and applied at every replica; answers the OID of the object its result references."
	| response |
	response := self submit: (self attempt: aSelector with: someArguments token: aToken session: alice attempt: 1) at: self leader.
	self assert: (response notNil and: [ response isCommitted ]) description: 'not committed: ' , response printString.
	self runFor: 1000.
	^ response result oid
]

{ #category : #helpers }
TesseraStagingCase >> replyTicks: someTenths [
	"The slowness, in ticks, that makes a supplier's reply take about someTenths tenths of the staging deadline — §7.2's seconds under the profile's ten, scaled as the deadline is —: the way there and back takes the network's delays besides (delays), from 2 to 20 ticks."
	^ someTenths * self deadlineTicks // 10 - self delays last
]

{ #category : #helpers }
TesseraStagingCase >> replyTimesAbove: aLimit [
	"The reply times, in ticks, of the stagers' fetches whose limit is above aLimit, each its answer's arrival less its sending, in the order the answers arrived — a reply discarded unread among them (TesseraWorld fetchLog)."
	| entries sent |
	entries := self ask: #fetchLog.
	sent := Dictionary new.
	entries do: [ :each | (each at: 2) = #fetch ifTrue: [ sent at: (each at: 3) put: each ] ].
	^ ((entries select: [ :each | (each at: 2) = #reply and: [ (sent includesKey: (each at: 3)) and: [ ((sent at: (each at: 3)) at: 6) > aLimit ] ] ])
		collect: [ :each | each first - (sent at: (each at: 3)) first ]) asArray
]

{ #category : #running }
TesseraStagingCase >> rootClass [
	^ #TesseraShopFixture
]

{ #category : #helpers }
TesseraStagingCase >> stager: aStager places: aPlaceCount [
	"A stager (openStager:) of the gate's staged-byte bound, aPlaceCount places and the deadline of this case (deadlineMicros)."
	^ self openStager: [ :each | each withStagedBytes: TesseraProfile gateStagedBytes places: aPlaceCount deadline: self deadlineMicros ]
]

{ #category : #helpers }
TesseraStagingCase >> standInOf: anOid [
	"A stand-in of the shelf of OID anOid."
	^ RemoteStandIn for: (Smalltalk at: #TesseraShelfFixture) oid: anOid timeline: 1
]

{ #category : #helpers }
TesseraStagingCase >> heldSupplier [
	"A catalogue of a further home, C, whose fetches the world holds (#holdFetchesOf) until a test releases them (#releaseFetchesOf): a dependency that an attempt still stages while the rest is staged — of another home than the case's, since a staging awaits a home's observation only once it knows of nothing more to fetch from that home (§1.2 rule 5; TM5's slices 5h2 and 5h3). Its OID."
	| supplier oid |
	supplier := self openStager: [ :each | each ].
	oid := (self submit: #publishCatalogue:of: with: #(1 8) at: supplier token: 'held') result oid.
	self runFor: 1000.
	self fault: { #holdFetchesOf. oid } asReadOnlyCopy.
	^ oid
]

{ #category : #helpers }
TesseraStagingCase >> waitingStager [
	"A stager of the gate's staged-byte bound and four places whose staging deadline, twenty seconds, outlasts what a test does while a fetch is held (heldSupplier)."
	^ self openStager: [ :each | each withStagedBytes: TesseraProfile gateStagedBytes places: 4 deadline: 20000 * 1000 ]
]

{ #category : #helpers }
TesseraStagingCase >> submit: aSelector with: someArguments at: aStager token: aToken [
	"Alice's first attempt of aSelector at aStager's root, declaring nothing, the world run for three seconds: its response, committed."
	| response |
	response := self responseOn: (self at: aStager send: aSelector with: someArguments reading: #() testing: #() token: aToken attempt: 1) after: 3000.
	self assert: (response notNil and: [ response isCommitted ]) description: 'not committed: ' , response printString.
	^ response
]

{ #category : #helpers }
TesseraStagingCase >> responseOn: someReplies after: someTicks [
	"Run the world for someTicks, then the response on someReplies, or nil."
	self runFor: someTicks.
	^ self responseOn: someReplies
]

{ #category : #helpers }
TesseraStagingCase >> closureBytesOf: anOid home: aHome [
	"The bytes of the members of the home aHome's closure of anOid, as its replica on the case's leader supplies it to a fetch at the gate's bound; a member of another home is named, not supplied, and counts nothing here."
	| replies bundle |
	replies := SharedQueue new: 4.
	(world request: #fetch:node:home:at:replyTo: withArguments: { { anOid. TesseraProfile gateStagedBytes. 0 } asReadOnlyCopy. self leader. aHome. self now. replies reference } asReadOnlyCopy) observation value.
	self runFor: 100.
	bundle := self responseOn: replies.
	self assert: (bundle notNil and: [ bundle hasObjects ]) description: 'no closure: ' , bundle printString.
	^ bundle members inject: 0 into: [ :sum :each | sum + each size ]
]
