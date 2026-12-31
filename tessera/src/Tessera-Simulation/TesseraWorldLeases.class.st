"I carry a simulated group's leases of fencing mechanism 3 (§6.4.3; TM4's slice 4f3, T41): a plain object a TesseraWorld owns once it is told to use an identity authority (useAuthority:seed:timing:), which talks to the authority actor as a home talks to its log, by a request answered within the world's turn — the authority never calls the world. Each voter incarnation gets a TesseraLeaseHolder at its boot, which becomes its voter's fence before the voter starts, so that the fence holds from its first durable write (L1659); its timer is the voter's (the world's readingOf:), brought up to date before the world calls the voter (advance:). After every call the world makes of a voter I service its holder (service:): the validations it was told of go to the oracle, and once the holder's next due time has come (dues; at boot, and after each full service its nextDueReading, with a wake set then, #leaseDue) a request it has due goes to the authority — so that the many events between cost only the drain. The authority's traffic is the world's events — { #leaseRequest. node. incarnation. request } arriving after a network delay, { #leasePropose. epoch } after the batch ticks, { #leaseGrants. epoch. token } once the transition's record is written, { #leaseGrant. node. statement } arriving back, { #leaseDue. node. incarnation. tick } — on the authority's own clock (the world's #authority timer) and with delays drawn from a seeded generator of my own, so that a group's schedule draws nothing more from the world's. timing is { delayMin. delayMax. writeTicks. batchTicks }: a waiting request is proposed after the batch ticks, with every request that arrived meanwhile in one transition (L3366: at most three), and its grants are given out writeTicks after the proposal; an answer the authority refuses is noted in my log and lost.

A home's requests for further ranges travel the same way (TM4's slice 4f5; TesseraHome askForFurtherRanges): want:replica:incarnation: sends { #rangeRequest. replica. incarnation. { home. kind. number. allocation incarnation } } to the authority after a network delay, which answers the range of that number (TesseraAuthority range:of:for:incarnation:), and { #rangeGrant. replica. incarnation. { kind. number. range } } arrives back at the replica that asked (TesseraHome worldRangeGranted:) after another, the replica named by its key { node. home } (TesseraWorld replicaOf:home:; TM5's slice 5a2); a refusal — the authority down, a number past the next — is noted with the replica's node and lost, and the home asks again before its next turn.

So do a staging leader's lookups at the identity authority (§1.2 rule 5, 'An OID that no home holds'; TM5's slice 5e4a; TesseraHome requestLookups): lookUp:token:replica:incarnation: sends { #lookupRequest. replica. incarnation. { oids. token } } to the authority after a network delay, drawn from a generator of their own (lookupRandom), so that a case that makes lookups draws nothing more from the leases'; the authority answers each OID from its committed state as it arrives (TesseraAuthority homeOfOid:), and { #lookedUp. replica. incarnation. answer. token } arrives back after another, the answer a TesseraLookupAnswer under the authority's credential (TesseraHome worldLookedUp:token:). A lookup that reaches the authority while it is down, or while lookups are withheld (withholdLookups:, §7.2 L2302's case: the authority cannot be reached), is held (heldLookups) and answered once they are no longer withheld, or at the next lookup that reaches it up: the attempt waits at its position meanwhile. answerLookupsAs: has the machine of a voter answer in the authority's place, under its own machine credential (TesseraWorld supplierCredentialOf:home:; L2295: an answer from a machine not in the role of identity authority is refused). lookupLog notes { time. #lookupAnswered or #lookupHeld. node. number of OIDs } for each.

Renewals and a rise of the floor at the homes (§6.5.3; §1.2 rule 5, 'When the floor refuses one'; §7.2 L2294, L2324; TM5's slice 5e4b), the stub of TM7's trust acts: renewals maps a machine — a voter's machine number, or #authority — to the epoch of the credential it holds from now on, above the issuer's first (renew:, epochOfMachine:); a voter's machine then signs what its replicas supply and answer under a credential of that epoch (TesseraWorld supplierCredentialOf:home:), and the authority answers lookups under one (authorityLookupCredential), while its other statements — leases, sessions — stay under its first credential. raiseFloorRevoking: has the issuer sign a floor of the next sequence that revokes the identities given, besides those revoked before (homeFloor holds the latest), which the world hands every replica of every home on a machine that is up (TesseraWorld raiseFloor:; TesseraHome worldRaiseFloor:). The lease holders keep the floor they booted with, and a replica that boots later starts from its configuration's.

The authority's faults (the world's inject:): authority: #stop ends the authority's process — its actor crashes in place (TesseraAuthority crash), what waited and what was outstanding is lost, and the events of its traffic then in flight that belong to the authority itself (a proposal, a transition's record) carry the epoch before and are dropped; the requests that reach it while it is down are refused and lost, and the holders ask again on their backoff. authority: #start restarts it on its journal (§7.2 L2400–L2402, §7.6 L2722, L2724, L2726). withhold:grants: withholds the grants given out to one voter, so that it runs out of lease while the others renew (§7.6 L2729's first half, the one group of Phase 0). withholdRanges: has the authority answer no request for a range while it goes on granting leases (§7.2 L2427's case; withholdsRanges). A voter's variants (variants), kept across its boots: refuseSigner: has its holders refuse the authority's key (a TS-0 suite that refuses it), which ends the lease it holds and every later one (L2410's rule; T38); and two broken variants for the oracle to catch (broken:at:), #keepLease — its next incarnation takes over the lease its last one held (kept), measured on a timer started again, against L1707 (L2401) — and #fromLastSending — its holders measure a lease from its request's last sending (L2730).

The oracle (the run's clock, which no voter sees; L2723, L2730, L2566): every validation is checked as it is drained, in the event that made it, against its request's grant — one the authority committed (else #unrecorded), sent by the voter's present incarnation (else #fromEarlierIncarnation: a lease kept across a restart, L2401), and before that grant's guard ends on the authority's clock, the grant's reading plus Δ_guard (else #afterGuard); the grant last found for each voter is kept (checked), since its validations come under one lease at a time. Every grant a transition gives out must answer a request that arrived before its proposal (else #addedAfterProposal; L2726: what arrives meanwhile waits for the next; arrivals are numbered in order, sequence, proposedAt). Every report a voter sends after a call (audit:from:) names no more than its last validation made eligible (records): an append's acknowledgment or hint no index beyond it, or beyond the log's base (else #reportBeyondEligible), and a vote is granted only as the validated vote (else #voteNotValidated; L1695). And beside the leader's commit index the run records when a majority's validated records first agree on an index (#eligibleMajority in the world's log, majority; §7.3 L2539: the run records both). Inspectors: leases ({ node. live. remaining. request } of every holder), traffic ({ requests. transitions. grants }), violations (takeViolations clears them, for a case that provokes some), validationCount, log, lookupLog."
Class {
	#name : #TesseraWorldLeases,
	#superclass : #IdentityObject,
	#instVars : [ 'world', 'authority', 'facts', 'credential', 'floor', 'holders', 'timing', 'random', 'epoch', 'proposal', 'dues', 'traffic', 'granted', 'validations', 'violations', 'log', 'checked', 'arrivals', 'sequence', 'proposedAt', 'senders', 'records', 'majority', 'withheld', 'variants', 'kept', 'withholdsRanges', 'lookupRandom', 'withholdsLookups', 'heldLookups', 'lookupAnswerer', 'lookupLog', 'renewals', 'homeFloor', 'storages' ],
	#category : 'Tessera-Simulation'
}

{ #category : #'instance creation' }
TesseraWorldLeases class >> world: aWorld authority: anAuthority seed: aSeed timing: someTiming [
	"Leases for aWorld's voters from anAuthority, an identity authority actor, its traffic timed by someTiming { delayMin. delayMax. writeTicks. batchTicks } with delays drawn from a generator seeded from aSeed."
	^ self new setWorld: aWorld authority: anAuthority seed: aSeed timing: someTiming
]

{ #category : #authority }
TesseraWorldLeases >> storages: someStorages [
	"The identity of the storage of each voter, 1 to n, which its lease requests name from now on, as a node's do."
	storages := someStorages
]

{ #category : #authority }
TesseraWorldLeases >> naming: aRequest of: aNode [
	"aRequest with the voter's storage, where the case gave one."
	^ storages isNil ifTrue: [ aRequest ] ifFalse: [ (aRequest asArray copyWith: (storages at: aNode)) asReadOnlyCopy ]
]

{ #category : #holders }
TesseraWorldLeases >> advance: aNode [
	"Bring the voter's holder up to its timer, before the world calls the voter."
	(holders at: aNode ifAbsent: [ ^ self ]) now: (world readingOf: aNode)
]

{ #category : #authority }
TesseraWorldLeases >> ask: aSelector with: someArguments [
	"A request to the authority, answered within the world's turn; a refusal is signalled here."
	^ (authority request: aSelector withArguments: someArguments asReadOnlyCopy) observation value
]

{ #category : #holders }
TesseraWorldLeases >> boot: aNode node: aRaftNode incarnation: anIncarnation [
	"A voter's process starts: a new holder of its own, its timer the voter's, its boot nonce the incarnation (4f's Q1), made the voter's fence before the voter starts (L1659: the fence holds from the first entry). The voter's variants apply to it (variantsOf:): a refusing suite; the broken measure from the last sending; and the broken take-over of the lease its last incarnation held (kept). The oracle forgets the incarnation before: its grant (checked) and its last validated record (records)."
	| holder mine |
	holder := TesseraLeaseHolder
		machine: ((facts at: 3) at: aNode)
		group: facts first
		servingEpoch: (facts at: 2)
		suite: TesseraOpenSuite open
		credential: credential
		floor: floor
		bootNonce: anIncarnation.
	holder now: (world readingOf: aNode).
	mine := self variantsOf: aNode.
	(mine includes: #refuseSigner) ifTrue: [ holder suite: self refusingSuite ].
	(mine includes: #fromLastSending) ifTrue: [ holder measureFromLastSending: true ].
	((mine includes: #keepLease) and: [ kept includesKey: aNode ]) ifTrue: [ holder adoptLease: (kept removeKey: aNode) ].
	holders at: aNode put: holder.
	dues removeKey: aNode ifAbsent: [ nil ].
	checked removeKey: aNode ifAbsent: [ nil ].
	records removeKey: aNode ifAbsent: [ nil ].
	aRaftNode fence: holder
]

{ #category : #oracle }
TesseraWorldLeases >> check: aValidation node: aNode [
	"aValidation { reading. request. record }, drained in the event that made it: under a grant the authority committed (#unrecorded), whose request the voter's present incarnation sent (#fromEarlierIncarnation; L2401), before that grant's guard ends on the authority's clock (#afterGuard; L2723, L2730). The grant last found for the voter is kept (checked), its request compared by identity, since a holder's validations come under one lease at a time; the record becomes the voter's last validated one (records), and a new index may give a majority (noteMajority)."
	| request record previous last var sender var reading |
	validations := validations + 1.
	request := aValidation at: 2.
	record := aValidation at: 3.
	previous := records at: aNode ifAbsent: [ nil ].
	records at: aNode put: record.
	last := checked at: aNode ifAbsent: [ nil ].
	(last notNil and: [ last first == request ])
		ifTrue: [ reading := last last ]
		ifFalse: [
			reading := granted at: request ifAbsent: [ nil ].
			reading isNil ifTrue: [ ^ violations add: { world now. aNode. #unrecorded. request } asReadOnlyCopy ].
			sender := senders at: request ifAbsent: [ nil ].
			(sender notNil and: [ sender last ~= (world incarnationOf: aNode) ]) ifTrue: [ violations add: { world now. aNode. #fromEarlierIncarnation. request } asReadOnlyCopy ].
			checked at: aNode put: { request. reading } ].
	self reading >= (reading + (facts at: 5)) ifTrue: [ violations add: { world now. aNode. #afterGuard. request } asReadOnlyCopy ].
	(previous isNil or: [ previous first ~= record first ]) ifTrue: [ self noteMajority ]
]

{ #category : #events }
TesseraWorldLeases >> commit: aToken in: anEpoch [
	"The authority records the transition and gives out its grants, one statement per holder, each reaching its voter after a network delay; what waited meanwhile is proposed next. The oracle learns each grant's reading, and finds a grant whose request arrived after the transition's proposal (#addedAfterProposal; L2726, L2730)."
	| grants reading |
	anEpoch = epoch ifFalse: [ ^ self ].
	proposal := nil.
	grants := [ self ask: #commitGrants:at: with: { aToken. self reading } ] on: TesseraAuthorityRefused do: [ :e | e return: nil ].
	grants isNil ifTrue: [ ^ self ].
	reading := self ask: #lastGrantReading with: #().
	self count: 2.
	grants do: [ :each | | node |
		self count: 3.
		node := (facts at: 3) indexOf: (each at: 1).
		granted at: (each at: 2) put: reading.
		(arrivals at: (each at: 2) ifAbsent: [ 0 ]) > proposedAt ifTrue: [ violations add: { world now. node. #addedAfterProposal. each at: 2 } asReadOnlyCopy ].
		world schedule: { #leaseGrant. node. each at: 3 } asReadOnlyCopy after: self delay ].
	(self ask: #waitingCount with: #()) > 0 ifTrue: [ self proposeSoon ]
]

{ #category : #authority }
TesseraWorldLeases >> count: anIndex [
	"Count one more of traffic's anIndex: 1 requests sent, 2 transitions committed, 3 grants given out."
	traffic at: anIndex put: (traffic at: anIndex) + 1
]

{ #category : #holders }
TesseraWorldLeases >> crash: aNode [
	"A voter's process ends: its holder with it (L1707's 'need not': no lease survives a restart) — but under the broken variant #keepLease the lease it held is kept for its next incarnation (kept)."
	| holder |
	holder := holders removeKey: aNode ifAbsent: [ nil ].
	dues removeKey: aNode ifAbsent: [ nil ].
	(holder notNil and: [ holder lease notNil and: [ (self variantsOf: aNode) includes: #keepLease ] ]) ifTrue: [ kept at: aNode put: holder lease ]
]

{ #category : #authority }
TesseraWorldLeases >> delay [
	"A network delay between a voter and the authority, from my own generator."
	^ (timing at: 1) + (random nextBelow: (timing at: 2) - (timing at: 1) + 1)
]

{ #category : #events }
TesseraWorldLeases >> dueAt: anEvent [
	"{ #leaseDue. node. incarnation. tick }: the holder's wake, for the incarnation that set it."
	| node |
	node := anEvent at: 2.
	(holders includesKey: node) ifFalse: [ ^ self ].
	(world incarnationOf: node) = (anEvent at: 3) ifFalse: [ ^ self ].
	(dues at: node ifAbsent: [ nil ]) = (anEvent at: 4) ifTrue: [ dues removeKey: node ].
	self service: node
]

{ #category : #events }
TesseraWorldLeases >> grantArrives: anEvent [
	"{ #leaseGrant. node. statement } at the voter: its holder takes it if it is a lease of its own, and the voter validates what is durable (revalidate); a grant withheld from the voter (withhold:grants:) is noted and lost."
	| node holder |
	node := anEvent at: 2.
	(withheld includes: node) ifTrue: [ ^ log add: { world now. #withheld. node } asReadOnlyCopy ].
	holder := holders at: node ifAbsent: [ ^ self ].
	holder now: (world readingOf: node).
	(holder take: (anEvent at: 3)) ifTrue: [ (world nodeAt: node) revalidate ].
	self service: node
]

{ #category : #events }
TesseraWorldLeases >> handle: anEvent [
	"One of the authority's events (my class comment)."
	| kind |
	kind := anEvent first.
	kind = #leaseRequest ifTrue: [ ^ self requestArrives: anEvent ].
	kind = #leasePropose ifTrue: [ ^ self proposeIn: (anEvent at: 2) ].
	kind = #leaseGrants ifTrue: [ ^ self commit: (anEvent at: 3) in: (anEvent at: 2) ].
	kind = #leaseGrant ifTrue: [ ^ self grantArrives: anEvent ].
	kind = #leaseDue ifTrue: [ ^ self dueAt: anEvent ].
	kind = #rangeRequest ifTrue: [ ^ self rangeRequestArrives: anEvent ].
	kind = #certificationRequest ifTrue: [ ^ self certificationRequestArrives: anEvent ].
	kind = #lookupRequest ifTrue: [ ^ self lookupArrives: anEvent ]
]

{ #category : #inspecting }
TesseraWorldLeases >> leases [
	"{ node. live. remaining. request } of every holder as its timer reads now, in node order, read-only."
	^ ((holders keys asArray sorted: [ :a :b | a <= b ]) collect: [ :each | | holder |
		self advance: each.
		holder := holders at: each.
		{ each. holder isLive. holder remaining. holder lease isNil ifTrue: [ nil ] ifFalse: [ holder lease first ] } asReadOnlyCopy ]) asArray asReadOnlyCopy
]

{ #category : #inspecting }
TesseraWorldLeases >> log [
	"The authority's refusals: { time. #refused. node. text } each."
	^ log asArray asReadOnlyCopy
]

{ #category : #events }
TesseraWorldLeases >> proposeIn: anEpoch [
	"The authority fixes its next transition's grants; their record is written writeTicks later. The oracle notes how many requests had arrived by then (proposedAt)."
	| token |
	anEpoch = epoch ifFalse: [ ^ self ].
	token := [ self ask: #proposeGrantsAt: with: { self reading } ] on: TesseraAuthorityRefused do: [ :e | e return: nil ].
	token isNil ifTrue: [ ^ proposal := nil ].
	proposal := token.
	proposedAt := sequence.
	world schedule: { #leaseGrants. epoch. token } asReadOnlyCopy after: (timing at: 3)
]

{ #category : #events }
TesseraWorldLeases >> proposeSoon [
	"Have the authority propose a transition after the batch ticks, unless one is proposed or about to be."
	proposal isNil ifFalse: [ ^ self ].
	proposal := #scheduled.
	world schedule: { #leasePropose. epoch } asReadOnlyCopy after: (timing at: 4)
]

{ #category : #accessing }
TesseraWorldLeases >> groupNumber [
	"The number of the group whose leases I hold, as the authority gave it when I was made."
	^ facts first
]

{ #category : #accessing }
TesseraWorldLeases >> machineOf: aNode [
	"The identity of the machine that runs voter aNode."
	^ (facts at: 3) at: aNode
]

{ #category : #authority }
TesseraWorldLeases >> reading [
	"The authority's clock: the world's #authority timer, in microseconds."
	^ world authorityReading
]

{ #category : #events }
TesseraWorldLeases >> requestArrives: anEvent [
	"{ #leaseRequest. node. incarnation. request } at the authority, its first arrival numbered for the oracle (arrivals): waiting for a transition, which is proposed after the batch ticks; a repeat of a granted request answered with its statement; a refusal noted and lost."
	| answer |
	sequence := sequence + 1.
	(arrivals includesKey: ((anEvent at: 4) at: 3)) ifFalse: [ arrivals at: ((anEvent at: 4) at: 3) put: sequence ].
	answer := [ self ask: #requestLease:at: with: { self naming: (anEvent at: 4) of: (anEvent at: 2). self reading } ]
		on: TesseraAuthorityRefused
		do: [ :e |
			log add: { world now. #refused. anEvent at: 2. e messageText } asReadOnlyCopy.
			e return: nil ].
	answer isNil ifTrue: [ ^ self ].
	answer = #waiting ifTrue: [ ^ self proposeSoon ].
	world schedule: { #leaseGrant. anEvent at: 2. answer } asReadOnlyCopy after: self delay
]

{ #category : #holders }
TesseraWorldLeases >> service: aNode [
	"After the world called the voter: drain its holder's validations into the oracle; once its next due time has come (dues), send the request it has due, noting which incarnation sent it first (senders), and set a wake for when it next has one. Between, nothing it answers can change but by a grant, which only moves its due time later, or a new boot, which clears it."
	| holder due var request tick |
	holder := holders at: aNode ifAbsent: [ ^ self ].
	holder now: (world readingOf: aNode).
	holder hasValidations ifTrue: [ holder takeValidations do: [ :each | self check: each node: aNode ] ].
	due := dues at: aNode ifAbsent: [ nil ].
	(due notNil and: [ world now < due ]) ifTrue: [ ^ self ].
	request := holder requestDue.
	request ifNotNil: [
		self count: 1.
		(senders includesKey: (request at: 3)) ifFalse: [ senders at: (request at: 3) put: { aNode. world incarnationOf: aNode } ].
		(world storageOf: aNode) ifNotNil: [ :storage | request := (request , { storage }) asReadOnlyCopy ].
		world schedule: { #leaseRequest. aNode. world incarnationOf: aNode. request } asReadOnlyCopy after: self delay ].
	tick := world tickOf: holder nextDueReading node: aNode.
	dues at: aNode put: tick.
	world schedule: { #leaseDue. aNode. world incarnationOf: aNode. tick } asReadOnlyCopy after: tick - world now
]

{ #category : #initialization }
TesseraWorldLeases >> setWorld: aWorld authority: anAuthority seed: aSeed timing: someTiming [
	world := aWorld.
	authority := anAuthority.
	timing := someTiming asArray.
	random := TesseraSeededRandom seed: aSeed + 7919.
	facts := self ask: #leaseFacts with: #().
	credential := self ask: #credentialBytes with: #().
	floor := self ask: #floorBytes with: #().
	holders := Dictionary new.
	epoch := 1.
	proposal := nil.
	dues := Dictionary new.
	traffic := { 0. 0. 0 }.
	granted := Dictionary new.
	validations := 0.
	violations := OrderedCollection new.
	log := OrderedCollection new.
	checked := Dictionary new.
	arrivals := Dictionary new.
	sequence := 0.
	proposedAt := 0.
	senders := Dictionary new.
	records := Dictionary new.
	majority := 0.
	withheld := Set new.
	variants := Dictionary new.
	kept := Dictionary new.
	withholdsRanges := false.
	lookupRandom := TesseraSeededRandom seed: aSeed + 104729.
	withholdsLookups := false.
	heldLookups := OrderedCollection new.
	lookupAnswerer := nil.
	lookupLog := OrderedCollection new.
	renewals := Dictionary new.
	homeFloor := floor
]

{ #category : #inspecting }
TesseraWorldLeases >> traffic [
	"{ requests sent. transitions committed. grants given out }."
	^ traffic asReadOnlyCopy
]

{ #category : #inspecting }
TesseraWorldLeases >> validationCount [
	^ validations
]

{ #category : #inspecting }
TesseraWorldLeases >> violations [
	"What the oracle found: { time. node. kind. request } each, in order."
	^ violations asArray asReadOnlyCopy
]

{ #category : #oracle }
TesseraWorldLeases >> noteMajority [
	"Note in the world's log when a majority's validated records first agree on an index (§7.3 L2539, the run records it beside the leader's commit index): the majority-th highest index among the voters' last validated records, once a majority of the voters' stores hold one term there; { time. #eligibleMajority. index }."
	| need indices candidate counts |
	need := (facts at: 3) size // 2 + 1.
	indices := (records values collect: [ :each | each first ]) asArray sorted: [ :a :b | a >= b ].
	indices size < need ifTrue: [ ^ self ].
	candidate := indices at: need.
	candidate > majority ifFalse: [ ^ self ].
	counts := Dictionary new.
	records keysAndValuesDo: [ :node :record |
		record first >= candidate ifTrue: [ | term |
			term := [ (world storeOf: node) termAt: candidate ] on: Error do: [ :e | e return: nil ].
			term ifNotNil: [ counts at: term put: (counts at: term ifAbsent: [ 0 ]) + 1 ] ] ].
	(counts values anySatisfy: [ :each | each >= need ]) ifFalse: [ ^ self ].
	majority := candidate.
	world note: { world now. #eligibleMajority. candidate }
]

{ #category : #oracle }
TesseraWorldLeases >> audit: someActions from: aNode [
	"The reports a voter sends after a call, against its last validated record (§6.4.3 L1695; L2566's audit): an append's answer names no index beyond that record, or beyond its log's base (#reportBeyondEligible), and a vote is granted only as the validated vote (#voteNotValidated)."
	| var record var base |
	(holders includesKey: aNode) ifFalse: [ ^ self ].
	someActions do: [ :each |
		(each first = #send and: [ (each at: 3) first = #appended or: [ (each at: 3) first = #vote ] ]) ifTrue: [
			record := records at: aNode ifAbsent: [ nil ].
			(each at: 3) first = #appended
				ifTrue: [
					base := (world storeOf: aNode) base.
					((each at: 3) at: 5) > ((record isNil ifTrue: [ base ] ifFalse: [ record first ]) max: base)
						ifTrue: [ violations add: { world now. aNode. #reportBeyondEligible. (each at: 3) at: 5 } asReadOnlyCopy ] ]
				ifFalse: [
					(((each at: 3) at: 4) and: [ record isNil or: [ (record at: 3) ~= ((each at: 3) at: 2) or: [ (record at: 4) ~= (each at: 2) ] ] ])
						ifTrue: [ violations add: { world now. aNode. #voteNotValidated. (each at: 3) at: 2 } asReadOnlyCopy ] ] ] ]
]

{ #category : #inspecting }
TesseraWorldLeases >> takeViolations [
	"The violations found so far, which I then forget: for a case that provokes some and asserts them."
	| taken |
	taken := self violations.
	violations := OrderedCollection new.
	^ taken
]

{ #category : #authority }
TesseraWorldLeases >> timing: someTiming [
	"Time the authority's traffic from now by someTiming { delayMin. delayMax. writeTicks. batchTicks }."
	timing := someTiming asArray
]

{ #category : #faults }
TesseraWorldLeases >> authority: aSymbol [
	"#stop: the authority's process ends — its actor crashes in place, what waited and what was outstanding is lost, and its own events then in flight (a proposal, a transition's record) are dropped, since they carry the epoch before; #start: it restarts on its journal (§7.2 L2400–L2402, §7.6 L2722, L2724, L2726), and the lookups that reached it while it was down are answered (releaseHeldLookups; TM5's slice 5e4a)."
	aSymbol = #stop ifTrue: [
		self ask: #crash with: #().
		epoch := epoch + 1.
		proposal := nil.
		^ log add: { world now. #authorityStopped } asReadOnlyCopy ].
	aSymbol = #start ifTrue: [
		self ask: #restart with: #().
		log add: { world now. #authorityStarted } asReadOnlyCopy.
		^ self releaseHeldLookups ]
]

{ #category : #faults }
TesseraWorldLeases >> withhold: aNode grants: aBoolean [
	"Withhold the grants given out to aNode from now on (true), or no longer (false): it runs out of lease while the others renew (§7.6 L2729's first half)."
	aBoolean
		ifTrue: [ withheld add: aNode ]
		ifFalse: [ withheld remove: aNode ifAbsent: [ nil ] ]
]

{ #category : #faults }
TesseraWorldLeases >> variantsOf: aNode [
	"The variants that apply to aNode's holders, kept across its boots: #refuseSigner, #keepLease, #fromLastSending."
	^ variants at: aNode ifAbsent: [ #() ]
]

{ #category : #faults }
TesseraWorldLeases >> refusingSuite [
	"A TS-0 suite that refuses the authority's key: a lease the authority signed no longer verifies under it (L2410's rule; T38)."
	^ TesseraOpenSuite withRefusedKeys: { (TesseraCredential fromSigned: credential) publicKey }
]

{ #category : #faults }
TesseraWorldLeases >> endLeases [
	"Every lease in force ends at once and each voter asks for its next, as where the floor of every machine comes to refuse the credential that signed them all: a key rotation of the authority's machine (§6.4.3, 'A lease whose signer is refused'; the fault #endLeases; TM7's slice 7z). The next grants verify, since TS-0 looks for no key."
	(holders keys asArray sorted: [ :a :b | a <= b ]) do: [ :node | | holder |
		holder := holders at: node.
		holder suite: self refusingSuite.
		holder suite: TesseraOpenSuite open.
		dues removeKey: node ifAbsent: [ nil ].
		self service: node ]
]

{ #category : #faults }
TesseraWorldLeases >> refuseSigner: aNode [
	"From now on and at every boot, aNode's holders refuse the authority's key: the lease it holds ends at once (its holder re-verifies it) and no grant verifies (L2410's rule through TS-0; T38). Its due time is cleared, so that its holder asks at the next service."
	variants at: aNode put: ((self variantsOf: aNode) copyWith: #refuseSigner).
	(holders at: aNode ifAbsent: [ nil ]) ifNotNil: [ :holder | holder suite: self refusingSuite ].
	dues removeKey: aNode ifAbsent: [ nil ]
]

{ #category : #faults }
TesseraWorldLeases >> broken: aVariant at: aNode [
	"A broken variant for aNode's holders, for the oracle to catch (tests only): #keepLease — its next incarnation takes over the lease its present one holds (L2401, against L1707) — or #fromLastSending — its holders measure a lease from its request's last sending (L2730); the present holder measures so at once."
	variants at: aNode put: ((self variantsOf: aNode) copyWith: aVariant).
	aVariant = #fromLastSending ifTrue: [ (holders at: aNode ifAbsent: [ nil ]) ifNotNil: [ :holder | holder measureFromLastSending: true ] ]
]

{ #category : #ranges }
TesseraWorldLeases >> rangeRequestArrives: anEvent [
	"{ #rangeRequest. replica. incarnation. { home. kind. number. allocation incarnation } } at the authority: the range of that number for the home's allocation incarnation (TesseraAuthority range:of:for:incarnation:), sent back to the replica that asked as { #rangeGrant. replica. incarnation. { kind. number. range } } after a network delay; withheld (withholdRanges:), or refused — the authority down, a number past the next —, noted with the replica's node and lost. A range granted is noted in the world's log as the authority's reservation (TesseraWorld noteReservation:, once per range), for the history's reservation events."
	| request range |
	request := anEvent at: 4.
	withholdsRanges ifTrue: [ ^ log add: { world now. #rangeWithheld. (anEvent at: 2) first. request } asReadOnlyCopy ].
	range := [ self ask: #range:of:for:incarnation: with: { request at: 3. request at: 2. request first. request at: 4 } ]
		on: TesseraAuthorityRefused
		do: [ :e |
			log add: { world now. #rangeRefused. (anEvent at: 2) first. e messageText } asReadOnlyCopy.
			e return: nil ].
	range isNil ifTrue: [ ^ self ].
	world noteReservation: { request first. request at: 2. request at: 3. range first. range last } asReadOnlyCopy.
	world schedule: { #rangeGrant. anEvent at: 2. anEvent at: 3. { request at: 2. request at: 3. range } asReadOnlyCopy } asReadOnlyCopy after: self delay
]

{ #category : #faults }
TesseraWorldLeases >> withholdRanges: aBoolean [
	"While aBoolean is true the authority answers no request for a range, while it goes on granting leases (§7.2, 'An abort with no record, then a crash', L2427: the case withholds the authority's reservations, and nothing else)."
	withholdsRanges := aBoolean
]

{ #category : #ranges }
TesseraWorldLeases >> want: aRequest replica: aReplica incarnation: anIncarnation [
	"A home replica's request for a further range, { home. kind. number } (TesseraHome askForFurtherRanges): sent to the authority, arriving after a network delay (TM4's slice 4f5), and carrying the replica { node. home } that asked (TesseraWorld replicaOf:home:), so that the grant comes back to it."
	world schedule: { #rangeRequest. aReplica. anIncarnation. aRequest } asReadOnlyCopy after: self delay
]

{ #category : #lookups }
TesseraWorldLeases >> lookupDelay [
	"A network delay between a staging leader and the authority for a lookup, from the lookups' own generator (lookupRandom), within the leases' delays but never under one tick, so that a lookup whose answer is refused and asked again at once moves the world's time (TM5's slice 5e4a)."
	^ ((timing at: 1) max: 1) + (lookupRandom nextBelow: ((timing at: 2) max: 1) - ((timing at: 1) max: 1) + 1)
]

{ #category : #lookups }
TesseraWorldLeases >> lookUp: someOids token: aToken replica: aReplica incarnation: anIncarnation [
	"A staging leader's lookup at the identity authority (TesseraHome requestLookups; §1.2 rule 5, 'The lookup'; TM5's slice 5e4a): sent to the authority, arriving after a network delay, carrying the replica { node. home } that asked, so that the answer comes back to it."
	world schedule: { #lookupRequest. aReplica. anIncarnation. { someOids asArray asReadOnlyCopy. aToken } asReadOnlyCopy } asReadOnlyCopy after: self lookupDelay
]

{ #category : #lookups }
TesseraWorldLeases >> lookupArrives: anEvent [
	"{ #lookupRequest. replica. incarnation. { oids. token } } at the authority: held while lookups are withheld or the authority is down (heldLookups); otherwise, after any held before it, answered from the authority's committed state now, each OID with the record of the reservation whose range holds it, { home. low. high }, or nil (TesseraAuthority rangeOfOid:; TESSERA v1.6, slice 5m), under the credential the authority's machine holds (authorityLookupCredential; TM5's slice 5e4b) — or the machine credential of the voter that answers in its place (answerLookupsAs:) —, sent back as { #lookedUp. replica. incarnation. answer. token } after a network delay (TM5's slice 5e4a)."
	| request answers signer |
	request := anEvent at: 4.
	withholdsLookups ifTrue: [ ^ self holdLookup: anEvent ].
	answers := [ request first collect: [ :oid | { oid. self ask: #rangeOfOid: with: { oid } } asReadOnlyCopy ] ]
		on: TesseraAuthorityRefused
		do: [ :e | e return: nil ].
	answers isNil ifTrue: [ ^ self holdLookup: anEvent ].
	signer := lookupAnswerer isNil
		ifTrue: [ self authorityLookupCredential ]
		ifFalse: [ (world supplierCredentialOf: lookupAnswerer home: (anEvent at: 2) last) signed ].
	lookupLog add: { world now. #lookupAnswered. (anEvent at: 2) first. request first size } asReadOnlyCopy.
	world
		schedule: { #lookedUp. anEvent at: 2. anEvent at: 3. TesseraLookupAnswer answers: answers peer: (TesseraCredentialRecord of: (TesseraCredential fromSigned: signer)). request last } asReadOnlyCopy
		after: self lookupDelay.
	self releaseHeldLookups
]

{ #category : #lookups }
TesseraWorldLeases >> holdLookup: anEvent [
	"Keep a lookup that reached the authority while it could not answer, to be answered once it can (releaseHeldLookups)."
	lookupLog add: { world now. #lookupHeld. (anEvent at: 2) first. (anEvent at: 4) first size } asReadOnlyCopy.
	heldLookups add: anEvent
]

{ #category : #lookups }
TesseraWorldLeases >> releaseHeldLookups [
	"Each lookup held, in the order it arrived, arrives again now (lookupArrives:), unless lookups are still withheld."
	| held |
	(withholdsLookups or: [ heldLookups isEmpty ]) ifTrue: [ ^ self ].
	held := heldLookups asArray.
	heldLookups := OrderedCollection new.
	held do: [ :each | world schedule: each after: 0 ]
]

{ #category : #faults }
TesseraWorldLeases >> withholdLookups: aBoolean [
	"While aBoolean is true the authority answers no lookup, which it holds (§7.2 L2302's case: the authority cannot be reached); set false, the lookups held are answered (TM5's slice 5e4a)."
	withholdsLookups := aBoolean.
	self releaseHeldLookups
]

{ #category : #faults }
TesseraWorldLeases >> answerLookupsAs: aNode [
	"From now on the machine that runs voter aNode answers lookups in the authority's place, under its own machine credential, nil the authority again (§7.2 L2295: an answer from a machine not in the role of identity authority is refused, and no fact staged from it; TM5's slice 5e4a)."
	lookupAnswerer := aNode
]

{ #category : #inspecting }
TesseraWorldLeases >> lookupLog [
	"{ time. #lookupAnswered or #lookupHeld. node. number of OIDs } for each lookup that reached the authority, in order (TM5's slice 5e4a)."
	^ lookupLog asArray asReadOnlyCopy
]

{ #category : #trust }
TesseraWorldLeases >> renew: aNodeOrAuthority [
	"The machine that runs voter aNodeOrAuthority, or the authority's where it is #authority, holds a credential of the next epoch from now on (renewals; §6.5's renewal, as TS-0 stubs it; TM5's slice 5e4b): what it signs after is signed under it (epochOfMachine:)."
	| machine |
	machine := aNodeOrAuthority = #authority
		ifTrue: [ #authority ]
		ifFalse: [ world machineOf: aNodeOrAuthority ].
	renewals at: machine put: (self epochOfMachine: machine) + 1
]

{ #category : #trust }
TesseraWorldLeases >> epochOfMachine: aMachine [
	"The epoch of the credential aMachine — a machine number, or #authority — holds: the issuer's first, or the one its last renewal gave (renew:; TM5's slice 5e4b)."
	^ renewals at: aMachine ifAbsent: [ (TesseraCredential fromSigned: credential) epoch ]
]

{ #category : #trust }
TesseraWorldLeases >> authorityLookupCredential [
	"The signed credential under which the authority's machine answers lookups: its first, or, once renewed (renew: #authority), one of the same machine, roles and key at the epoch renewals gives (TM5's slice 5e4b)."
	| first |
	(renewals includesKey: #authority) ifFalse: [ ^ credential ].
	first := TesseraCredential fromSigned: credential.
	^ TesseraOpenSuite open
		signRecord: (TesseraTrustRecords
			machineCredentialSuite: first suiteNumber
			deployment: first deployment
			lineage: first lineage
			epoch: (renewals at: #authority)
			machine: first machineId
			roles: first roles
			publicKey: first publicKey)
		key: TesseraTrustSuite issuerKeyName
]

{ #category : #trust }
TesseraWorldLeases >> raiseFloorRevoking: someIdentities [
	"The issuer's next floor for the homes, of the next sequence and the same epoch, revoking someIdentities besides those it revoked before (homeFloor; §6.5.3; TM5's slice 5e4b): answers its signed bytes, which the world hands every replica (TesseraWorld raiseFloor:)."
	| current first |
	current := TesseraFloor fromSigned: homeFloor.
	first := TesseraCredential fromSigned: credential.
	homeFloor := TesseraOpenSuite open
		signRecord: (TesseraTrustRecords
			floorSuite: first suiteNumber
			deployment: first deployment
			lineage: first lineage
			sequence: current sequence + 1
			epoch: current epoch
			revoked: (current revoked asArray , someIdentities asArray) asArray
			retiredSuites: current retiredSuites)
		key: TesseraTrustSuite issuerKeyName.
	^ homeFloor
]

{ #category : #certifications }
TesseraWorldLeases >> wantCertification: aRequest replica: aReplica incarnation: anIncarnation [
	"A home replica's request for the runs of sessions closed at the authority, { home. low. limit. token } (TesseraHome askForCertificationIfDue; TM6's slice 6c): sent to the authority, arriving after a network delay, and carrying the replica { node. home } that asked, as a request for a range does (want:replica:incarnation:)."
	world schedule: { #certificationRequest. aReplica. anIncarnation. aRequest } asReadOnlyCopy after: self delay
]

{ #category : #certifications }
TesseraWorldLeases >> certificationRequestArrives: anEvent [
	"{ #certificationRequest. replica. incarnation. { home. low. limit. token } } at the authority (TM6's slice 6c): the runs closed there at or above low, at most limit of them, each its own type-3 statement, and whether more remain (TesseraAuthority closedRunsFrom:limit:, which closes first what expired on its clock), sent back after another delay to the replica that asked as { #certificationGrant. replica. incarnation. { token. statements. more } }, and noted (#certified, with the runs' bounds, read-only at every level, for a run's report and the history's authority events). A refusal — the authority down (§7.2 L2402) — is noted (#certificationRefused) and lost: the home asks again at its next interval."
	| request answer |
	request := anEvent at: 4.
	answer := [ self ask: #closedRunsFrom:limit: with: { request at: 2. request at: 3 } ]
		on: TesseraAuthorityRefused
		do: [ :e |
			log add: { world now. #certificationRefused. (anEvent at: 2) first. e messageText } asReadOnlyCopy.
			e return: nil ].
	answer isNil ifTrue: [ ^ self ].
	log add: { world now. #certified. (anEvent at: 2) first. request first. ((answer first collect: [ :each | (TesseraStatement fromSigned: each) body asArray asReadOnlyCopy ]) asArray) asReadOnlyCopy } asReadOnlyCopy.
	world schedule: { #certificationGrant. anEvent at: 2. anEvent at: 3. { request at: 4. answer first. answer last } asReadOnlyCopy } asReadOnlyCopy after: self delay
]
