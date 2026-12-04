"Observations of publication at a home under load (TESSERA §2.3, 'No queue', 'Within two entries', 'Coalesced'; §7.2 L2289 and L2290; TM5's slice 5e5a), on the ground of TesseraSeveralGroupsCase. The case's home is B: its attempt queue is scaled to nine positions (positions) and kept full by its own callers' ready attempts (loadFor:, a restock delivered every four ticks, more often than B commits), so that a position that frees is taken again within four ticks and the rest are refused QueueFull; its tick interval is scaled to 128 ms (newHomeConfiguration), and a qualified checkpoint starts a retirement delay before the load (beginTicking), so that something waits and B's ledger ticks during the run. The second home is A, its staging deadline scaled to 100 ms (secondDeadlineMicros), so that ten deadlines are a second of the world's time; a further home of the second group is C (L2290). A key at A or C declares an OID of B under which nothing is published (unpublishedOfB:, the top of B's allocation block) and sends to it (keyAt:root:reading:token:). B's leader keeps with each request it receives the slot entries, the ticks and the positions held then (TesseraHome publicationRecords), from which a case checks that each observation came within two of B's state-dependent entries, checks that B's queue was at its limit, but for the one position a commit may have freed in the last four ticks, at each receipt, and, with B's commits slowed, that ticks were appended between a receipt and its observation while B's entries waited (testUnderSlowCommitsTheTicksAreReportedApart: the case that found B appending no tick at all while its queue stayed full, before a wake of the schedule reached a turn that waits for its entry). The scales — nine positions, a deadline of 100 ms, 128 ms ticks, 24 keys from each of A and C in place of a thousand — are a gate run's and are reported in docs/profile.md."
Class {
	#name : #TesseraObservationLoadTest,
	#superclass : #TesseraSeveralGroupsCase,
	#category : 'Tessera-Simulation-Tests'
}

{ #category : #helpers }
TesseraObservationLoadTest >> askB: aSelector [
	"aSelector asked of the first group's leader's replica of B, the case's home (publicationRecords, publicationReport)."
	^ (((world request: #homeOf:home: with: self leader with: configuration home) observation value) request: aSelector) observation value
]

{ #category : #helpers }
TesseraObservationLoadTest >> assertNotYetPublished: aResponse oid: anOid [
	"aResponse records Rejected(NotYetPublished) naming anOid, B and the revision of one of B's observations (§1.2 rule 5; R7): a first attempt's outcome, never NotAdmitted(UnstagedDependency)."
	| revisions |
	self assert: (aResponse notNil and: [ aResponse isRejected ]) description: 'not rejected: ' , aResponse printString.
	revisions := self publicationRevisionsOf: configuration home.
	self assert: (revisions anySatisfy: [ :each | aResponse outcome = (TesseraTce encode: (self unpublished: #NotYetPublished oid: anOid home: configuration home position: each)) ]) description: 'another rejection: ' , aResponse outcomeRecord printString
]

{ #category : #helpers }
TesseraObservationLoadTest >> checkLoad: someQueues [
	"Every attempt of B's callers was committed or refused NotAdmitted(QueueFull), and some were refused, so that the queue was full: answers { committed. refused }."
	| responses committed refused |
	responses := someQueues collect: [ :each | self responseOn: each ].
	committed := responses count: [ :each | each notNil and: [ each isCommitted ] ].
	refused := responses count: [ :each | each notNil and: [ each kind = #notAdmitted and: [ each text = #QueueFull ] ] ].
	self assert: responses size equals: committed + refused.
	self assert: refused > 0 description: 'B''s queue was never full'.
	^ { committed. refused }
]

{ #category : #helpers }
TesseraObservationLoadTest >> checkRecords: someRecords load: aPair [
	"What §7.2 L2289 requires of B's records of observations, someRecords, and what the run reports: every observation within two of B's state-dependent entries of each request it answered, ticks apart, and B's queue at its limit of positions, but for one, at every receipt. Answers the most ticks between a receipt and its observation."
	| most mostTicks fewest |
	self assert: someRecords notEmpty.
	someRecords do: [ :each |
		self assert: (each at: 3) <= 2 description: 'an observation more than two entries after a request: ' , each printString.
		self assert: (each at: 5) >= (self positions - 1) description: 'B''s queue below its limit at a receipt: ' , each printString ].
	most := someRecords inject: 0 into: [ :max :each | max max: (each at: 3) ].
	mostTicks := someRecords inject: 0 into: [ :max :each | max max: (each at: 4) ].
	fewest := someRecords inject: self positions into: [ :min :each | min min: (each at: 5) ].
	Transcript show: 'observations under load: ' , someRecords size printString , ' observations; at most ' , most printString , ' state-dependent entries between a receipt and its observation, at most ' , mostTicks printString , ' ticks apart; at least ' , fewest printString , ' of ' , self positions printString , ' positions held at a receipt; B committed ' , aPair first printString , ' attempts of its callers and refused ' , aPair last printString , ' QueueFull'; cr.
	^ mostTicks
]

{ #category : #helpers }
TesseraObservationLoadTest >> keyAt: aHome root: aTarget reading: aStandIn token: aToken [
	"Bob's key at aHome, a home of the second group whose root aTarget names, declaring aStandIn for reading and sending to it (labelOf:), delivered now to that group's leader: the queue its response comes back on."
	^ self deliver: (Tessera attemptOn: aTarget reading: { aStandIn } testing: #() requestId: (bob requestId: aToken) send: #labelOf: withArguments: { aStandIn } attempt: 1) toSecondGroupHome: aHome
]

{ #category : #helpers }
TesseraObservationLoadTest >> loadFor: someTicks [
	"Keep B's queue full of ready attempts of its own callers for someTicks from now (§7.2 L2289): an attempt of Alice's that restocks one item (stock:count:, no declared dependency) delivered to B's leader every four ticks, more often than B commits; answers the queues their responses come back on."
	| leader |
	leader := self leader.
	^ (0 to: someTicks by: 4) collect: [ :each |
		self deliver: (self attempt: #stock:count: with: #('load' 1) token: 'load-' , each printString session: alice attempt: 1) operation: #submit: at: leader after: each ]
]

{ #category : #running }
TesseraObservationLoadTest >> newHomeConfiguration [
	"B, the case's home: its queue scaled to positions, its tick interval to 128 ms with the profile's rate bound of 101/100, so that once it waits on elapsed time (beginTicking) its ledger ticks more than once in a span of slowed entries (Appendix A, Elapsed-time evidence; reported in docs/profile.md)."
	^ (super newHomeConfiguration withQueueOf: self positions groupsOf: 64) withTicksOf: 128000 rateBound: 101 / 100
]

{ #category : #running }
TesseraObservationLoadTest >> positions [
	"B's attempt queue: nine positions, a gate run's scale of P0-default-22's 1,024 (reported in docs/profile.md)."
	^ 9
]

{ #category : #running }
TesseraObservationLoadTest >> secondDeadlineMicros [
	"A's staging deadline, scaled to 100 ms (reported in docs/profile.md), so that ten deadlines are a second of the world's time."
	^ 100000
]

{ #category : #helpers }
TesseraObservationLoadTest >> sendUnderLoad: aCount [
	"B kept under load (loadFor:) for eleven of A's deadlines, a key of A's on an unpublished OID of B sent at each of the first aCount deadlines, then the world run until every key is answered: checks what §7.2 L2289 requires and answers the most ticks between a receipt and its observation (checkRecords:load:)."
	| deadline unused load keys report |
	deadline := self secondDeadlineMicros // 1000.
	unused := self unpublishedOfB: aCount.
	load := self loadFor: deadline * 11.
	self runFor: 50.
	keys := (1 to: aCount) collect: [ :each | | reply |
		reply := self keyAt: second home root: secondTarget reading: (unused at: each) token: 'key-a-' , each printString.
		self runFor: deadline.
		reply ].
	self runFor: deadline * (11 - aCount) + 4000.
	1 to: aCount do: [ :each | self assertNotYetPublished: (self responseOn: (keys at: each)) oid: (unused at: each) oid ].
	report := self askSecondGroupHome: second home selector: #requesterReport.
	self assert: report first > 0.
	self assert: report first equals: (report at: 2).
	self assert: report first equals: (self askB: #publicationReport) first.
	^ self checkRecords: (self askB: #publicationRecords) load: (self checkLoad: load)
]

{ #category : #helpers }
TesseraObservationLoadTest >> slotKindsOfB [
	"The record codes of B's committed entries that take its slot — TRN 64, OBV 66, NOP 69, RET 74, SCL 75, SRT 76, OBP 77 —, in log order: its state-dependent entries (§1.2, §2.3)."
	^ ((((self ask: #committedLog) select: [ :each | each home = configuration home ]) collect: [ :each | (TesseraTce decode: each payload) first ])
		select: [ :each | #(64 66 69 74 75 76 77) includes: each ]) asArray
]

{ #category : #tests }
TesseraObservationLoadTest >> testAHomeUnderLoadObservesWithinTwoEntriesOfEachRequest [
	"§7.2 L2289; §2.3 'No queue', 'Within two entries': B's queue is kept at its limit of positions by its own callers' ready attempts for longer than ten of A's staging deadlines, and a key at A that declares an unpublished OID of B is sent at each deadline. Each is recorded as Rejected(NotYetPublished) at its first attempt, none ends NotAdmitted(UnstagedDependency); every request of A's is answered, none refused; each observation comes within two of B's state-dependent entries of every request it answers, ticks not counted, and B's queue held its positions, but for one, at every receipt. The run reports the entries, the ticks apart and the positions."
	self sendUnderLoad: 10
]

{ #category : #tests }
TesseraObservationLoadTest >> testKeysFromTwoHomesAreAllDecided [
	"§7.2 L2290 at a reported scale, 24 keys from each of A and C in place of a thousand: under B's load, keys from two homes that declare unpublished OIDs of B, four from each at every deadline, are every one decided, Rejected(NotYetPublished); B makes no more observations than one for every two of its state-dependent entries, and one more."
	| deadline third thirdRoot thirdTarget unused load keys kinds |
	third := (self newHomeConfigurationInGroup: ((self ask: #groupNames) at: 2)) withStagedBytes: TesseraProfile gateStagedBytes places: 4 deadline: self secondDeadlineMicros.
	thirdRoot := self openHome: third.
	thirdTarget := RemoteStandIn for: (Smalltalk at: self rootClass) oid: thirdRoot oid timeline: 1.
	deadline := self secondDeadlineMicros // 1000.
	unused := self unpublishedOfB: 48.
	load := self loadFor: deadline * 7.
	self runFor: 50.
	keys := OrderedCollection new.
	0 to: 5 do: [ :round |
		1 to: 4 do: [ :each | | n |
			n := round * 4 + each.
			keys add: { self keyAt: second home root: secondTarget reading: (unused at: n) token: 'key-a-' , n printString. unused at: n }.
			keys add: { self keyAt: third home root: thirdTarget reading: (unused at: 24 + n) token: 'key-c-' , n printString. unused at: 24 + n } ].
		self runFor: deadline ].
	self runFor: deadline + 4000.
	self assert: 48 equals: keys size.
	keys do: [ :each | self assertNotYetPublished: (self responseOn: each first) oid: (each at: 2) oid ].
	self checkLoad: load.
	kinds := self slotKindsOfB.
	self assert: (kinds count: [ :each | each = 77 ]) <= (kinds size // 2 + 1) description: 'more observations than one for every two entries: ' , kinds printString.
	Transcript show: 'keys from two homes: ' , keys size printString , ' keys decided; ' , (kinds count: [ :each | each = 77 ]) printString , ' observations among ' , kinds size printString , ' state-dependent entries of B'; cr
]

{ #category : #tests }
TesseraObservationLoadTest >> testUnderSlowCommitsTheTicksAreReportedApart [
	"§7.2 L2289's repeat with B's commits slowed as §7.3 slows them — B's followers acknowledge 60 ticks late (the world's #slowAcks) —, so that B, which waits on elapsed time (beginTicking), appends ticks while an entry is unresolved: each observation still comes within two of B's state-dependent entries of every request it answers, and the ticks that came between a receipt and its observation, which are not counted, are reported apart."
	| leader mostTicks |
	self beginTicking.
	leader := self leader.
	(#(1 2 3) reject: [ :each | each = leader ]) do: [ :each | self fault: { #slowAcks. each. 60 } asReadOnlyCopy ].
	mostTicks := self sendUnderLoad: 10.
	self assert: mostTicks > 0 description: 'no tick came between a receipt and its observation: ' , (self askB: #publicationRecords) printString , ' ticks committed ' , (self ticks collect: [ :each | each last ]) printString
]

{ #category : #helpers }
TesseraObservationLoadTest >> unpublishedOfB: aCount [
	"aCount stand-ins of OIDs of B under which nothing is published: the top serials of its leader's latest allocation block, which no turn of the run takes (§1.1.1)."
	| blocks last |
	blocks := (((self ask: #committedLog) select: [ :each | each home = configuration home ]) collect: [ :each | TesseraTce decode: each payload ]) select: [ :each | each first = 68 ].
	last := blocks last at: 5.
	^ (0 to: aCount - 1) collect: [ :each | RemoteStandIn for: (Smalltalk at: #TesseraShelfFixture) oid: (TesseraOids oidOfHome: configuration home serial: last - each) timeline: 1 ]
]

{ #category : #helpers }
TesseraObservationLoadTest >> beginTicking [
	"Have B wait on elapsed time, so that its ledger ticks (§1.5, 'Waiting begins'): one of its callers' attempts committed, then a checkpoint of B's leader that qualifies, from which the completion's retirement delay runs (TesseraHome somethingWaits)."
	| response |
	response := self submit: (self attempt: #stock:count: with: #('load' 1) token: 'first' session: alice attempt: 1) at: self leader.
	self assert: (response notNil and: [ response isCommitted ]) description: 'not committed: ' , response printString.
	self checkpointAt: self leader.
	self runFor: 500.
	self assert: self ticks notEmpty description: 'B does not wait on elapsed time'
]
