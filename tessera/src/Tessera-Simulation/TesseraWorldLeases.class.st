"I carry a simulated group's leases of fencing mechanism 3 (§6.4.3; TM4's slice 4f3, T41): a plain object a TesseraWorld owns once it is told to use an identity authority (useAuthority:seed:timing:), which talks to the authority actor as a home talks to its log, by a request answered within the world's turn — the authority never calls the world. Each voter incarnation gets a TesseraLeaseHolder at its boot, which becomes its voter's fence before the voter starts, so that the fence holds from its first durable write (L1649); its timer is the voter's (the world's readingOf:), brought up to date before the world calls the voter (advance:). After every call the world makes of a voter I service its holder (service:): the validations it was told of go to the oracle, and once the holder's next due time has come (dues; at boot, and after each full service its nextDueReading, with a wake set then, #leaseDue) a request it has due goes to the authority — so that the many events between costs only the drain. The authority's traffic is the world's events — { #leaseRequest. node. incarnation. request } arriving after a network delay, { #leasePropose. epoch } after the batch ticks, { #leaseGrants. epoch. token } once the transition's record is written, { #leaseGrant. node. statement } arriving back, { #leaseDue. node. incarnation. tick } — on the authority's own clock (the world's #authority timer) and with delays drawn from a seeded generator of my own, so that a group's schedule draws nothing more from the world's. timing is { delayMin. delayMax. writeTicks. batchTicks }: a waiting request is proposed after the batch ticks, with every request that arrived meanwhile in one transition (L3307: at most three), and its grants are given out writeTicks after the proposal; an answer the authority refuses is noted in my log and lost. The oracle (the run's clock, which no voter sees): every validation is checked as it is drained, in the event that made it, against its request's grant — one the authority committed (else #unrecorded), and before that grant's guard ends on the authority's clock, the grant's reading plus Δ_guard (else #afterGuard; L2694, L2701); the grant last found for each voter is kept (checked), since its validations come under one lease at a time. Inspectors: leases ({ node. live. remaining. request } of every holder), traffic ({ requests. transitions. grants }), violations, validationCount, log."
Class {
	#name : #TesseraWorldLeases,
	#superclass : #IdentityObject,
	#instVars : [ 'world', 'authority', 'facts', 'credential', 'floor', 'holders', 'timing', 'random', 'epoch', 'proposal', 'dues', 'traffic', 'granted', 'validations', 'violations', 'log', 'checked' ],
	#category : 'Tessera-Simulation'
}

{ #category : #'instance creation' }
TesseraWorldLeases class >> world: aWorld authority: anAuthority seed: aSeed timing: someTiming [
	"Leases for aWorld's voters from anAuthority, an identity authority actor, its traffic timed by someTiming { delayMin. delayMax. writeTicks. batchTicks } with delays drawn from a generator seeded from aSeed."
	^ self new setWorld: aWorld authority: anAuthority seed: aSeed timing: someTiming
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
	"A voter's process starts: a new holder of its own, its timer the voter's, its boot nonce the incarnation (4f's Q1), made the voter's fence before the voter starts (L1649: the fence holds from the first entry)."
	| holder |
	holder := TesseraLeaseHolder
		machine: ((facts at: 3) at: aNode)
		group: facts first
		servingEpoch: (facts at: 2)
		suite: TesseraOpenSuite open
		credential: credential
		floor: floor
		bootNonce: anIncarnation.
	holder now: (world readingOf: aNode).
	holders at: aNode put: holder.
	dues removeKey: aNode ifAbsent: [ nil ].
	aRaftNode fence: holder
]

{ #category : #oracle }
TesseraWorldLeases >> check: aValidation node: aNode [
	"aValidation { reading. request. record }, drained in the event that made it: under a grant the authority committed, before that grant's guard ends on the authority's clock (L2694, L2701). The grant last found for the voter is kept (checked), its request compared by identity, since a holder's validations come under one lease at a time."
	| request last var reading |
	validations := validations + 1.
	request := aValidation at: 2.
	last := checked at: aNode ifAbsent: [ nil ].
	(last notNil and: [ last first == request ])
		ifTrue: [ reading := last last ]
		ifFalse: [
			reading := granted at: request ifAbsent: [ nil ].
			reading isNil ifTrue: [ ^ violations add: { world now. aNode. #unrecorded. request } asReadOnlyCopy ].
			checked at: aNode put: { request. reading } ].
	self reading >= (reading + (facts at: 5)) ifTrue: [ violations add: { world now. aNode. #afterGuard. request } asReadOnlyCopy ]
]

{ #category : #events }
TesseraWorldLeases >> commit: aToken in: anEpoch [
	"The authority records the transition and gives out its grants, one statement per holder, each reaching its voter after a network delay; what waited meanwhile is proposed next. The oracle learns each grant's reading."
	| grants reading |
	anEpoch = epoch ifFalse: [ ^ self ].
	proposal := nil.
	grants := [ self ask: #commitGrants:at: with: { aToken. self reading } ] on: TesseraAuthorityRefused do: [ :e | e return: nil ].
	grants isNil ifTrue: [ ^ self ].
	reading := self ask: #lastGrantReading with: #().
	self count: 2.
	grants do: [ :each |
		self count: 3.
		granted at: (each at: 2) put: reading.
		world schedule: { #leaseGrant. (facts at: 3) indexOf: (each at: 1). each at: 3 } asReadOnlyCopy after: self delay ].
	(self ask: #waitingCount with: #()) > 0 ifTrue: [ self proposeSoon ]
]

{ #category : #authority }
TesseraWorldLeases >> count: anIndex [
	"Count one more of traffic's anIndex: 1 requests sent, 2 transitions committed, 3 grants given out."
	traffic at: anIndex put: (traffic at: anIndex) + 1
]

{ #category : #holders }
TesseraWorldLeases >> crash: aNode [
	"A voter's process ends: its holder with it (L1697's 'need not': no lease survives a restart)."
	holders removeKey: aNode ifAbsent: [ nil ].
	dues removeKey: aNode ifAbsent: [ nil ]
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
	"{ #leaseGrant. node. statement } at the voter: its holder takes it if it is a lease of its own, and the voter validates what is durable (revalidate)."
	| node holder |
	node := anEvent at: 2.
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
	kind = #leaseDue ifTrue: [ ^ self dueAt: anEvent ]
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
	"The authority fixes its next transition's grants; their record is written writeTicks later."
	| token |
	anEpoch = epoch ifFalse: [ ^ self ].
	token := [ self ask: #proposeGrantsAt: with: { self reading } ] on: TesseraAuthorityRefused do: [ :e | e return: nil ].
	token isNil ifTrue: [ ^ proposal := nil ].
	proposal := token.
	world schedule: { #leaseGrants. epoch. token } asReadOnlyCopy after: (timing at: 3)
]

{ #category : #events }
TesseraWorldLeases >> proposeSoon [
	"Have the authority propose a transition after the batch ticks, unless one is proposed or about to be."
	proposal isNil ifFalse: [ ^ self ].
	proposal := #scheduled.
	world schedule: { #leasePropose. epoch } asReadOnlyCopy after: (timing at: 4)
]

{ #category : #authority }
TesseraWorldLeases >> reading [
	"The authority's clock: the world's #authority timer, in microseconds."
	^ world authorityReading
]

{ #category : #events }
TesseraWorldLeases >> requestArrives: anEvent [
	"{ #leaseRequest. node. incarnation. request } at the authority: waiting for a transition, which is proposed after the batch ticks; a repeat of a granted request answered with its statement; a refusal noted and lost."
	| answer |
	answer := [ self ask: #requestLease:at: with: { anEvent at: 4. self reading } ]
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
	"After the world called the voter: drain its holder's validations into the oracle; once its next due time has come (dues), send the request it has due and set a wake for when it next has one. Between, nothing it answers can change but by a grant, which only moves its due time later, or a new boot, which clears it."
	| holder due request tick |
	holder := holders at: aNode ifAbsent: [ ^ self ].
	holder now: (world readingOf: aNode).
	holder hasValidations ifTrue: [ holder takeValidations do: [ :each | self check: each node: aNode ] ].
	due := dues at: aNode ifAbsent: [ nil ].
	(due notNil and: [ world now < due ]) ifTrue: [ ^ self ].
	request := holder requestDue.
	request ifNotNil: [
		self count: 1.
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
	checked := Dictionary new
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
