"I carry a simulated deployment's requests to its test journal and test recipient of NonProduction mode (TESSERA §6.4.1, §6.4.2, §6.4.5; TM6's slice 6h): a plain object a TesseraWorld owns once it is told to use them (useDispatch:seed:), which keeps the journal (TesseraTestJournal) and the recipient (TesseraTestRecipient, mode #idempotent, #nonIdempotent or #seenBeforeCreate) as the world's own objects, kept across every crash and restart of the homes as a journal outside image rollback is, and never handed to a test: they are mutable, and only what is read-only at every level crosses an actor. A leader's request { home. target. operation. arguments. token. attempt } arrives after a network delay ({ #dispatchCall. replica. incarnation. request. sent }; want:replica:incarnation:), is performed (perform:) and noted in the world's log as { time. #dispatch. home. target. operation. arguments. answer }, which the history writes as a journal or recipient event (version 9; a call to the recipient is noted with its attempt and the time it was sent behind its arguments, version 12, TM6's slice 6o), and its answer goes back after another delay as { #dispatched. replica. incarnation. { token. answer }. request }. My delays come from a generator of my own, seeded apart, so that a run without dispatch draws and schedules exactly what it did before. Faults (fault:): { #journal. #unavailable | #available | #loseReply | #ambiguous }, the same for #recipient, { #recipient. #crashBetweenSeenAndCreate } for the defect's recipient, { #recipient. #holdNext. ms }, which holds the next call to the recipient on its way ms longer — a packet of an earlier attempt that arrives late, after its sender was deposed (§6.4.2 L1646: 'A worker lease expiring does not prove its earlier packet cannot arrive'; TM6's slice 6j; held) —, and { #journal. #replace. effectId. #binding | #effects }, an attempt to register another binding or another effect set for the key that registered the effect (§6.4.1 L1606; replace:with:), its answer noted in the world's log as { time. #replacement. effectId. answer }; reconcile:as: is the test as the operator (§6.4.5 L1793), noted as a journal event of its own, which authorizes a further attempt, or resolves an effect as not ordered, only on its finding that no attempt of the effect made an order and none can still be dispatched or arrive — no order at the recipient, no call to it on its way, no authorization on its way back to a leader or held while the leader's Dispatching entry waits (§6.4.2 L1646 and L1648, v1.6's eighth draft; findingAgainstAnotherAttemptOf:; TM6's slices 6n and 6o) —, at either kind of recipient, resolves one on an order it finds without it, and otherwise notes { time. #operator. #notAuthorized | #notResolved. effectId. what stood against it }, no journal event. report, journalRecordOf: and ordersOf: answer read-only copies for the cases."
Class {
	#name : #TesseraWorldDispatch,
	#superclass : #IdentityObject,
	#instVars : [ 'world', 'mode', 'journal', 'recipient', 'random', 'delays', 'calls', 'held' ],
	#category : 'Tessera-Simulation'
}

{ #category : #'instance creation' }
TesseraWorldDispatch class >> world: aWorld recipient: aMode seed: aSeed delays: someDelays [
	"A journal and a recipient of aMode (#idempotent, #nonIdempotent or #seenBeforeCreate) for aWorld, with network delays of someDelays { least. most } in ticks."
	^ self new setWorld: aWorld recipient: aMode seed: aSeed delays: someDelays
]

{ #category : #events }
TesseraWorldDispatch >> delay [
	"A network delay between a voter and the journal or the recipient, from my own generator."
	^ delays first + (random nextBelow: delays last - delays first + 1)
]

{ #category : #faults }
TesseraWorldDispatch >> fault: aFault [
	"{ #journal | #recipient. #unavailable | #available | #loseReply | #ambiguous }, { #recipient. #crashBetweenSeenAndCreate }, { #recipient. #holdNext. ms } or { #journal. #replace. effectId. #binding | #effects }."
	| target what |
	target := aFault first = #journal ifTrue: [ journal ] ifFalse: [ recipient ].
	what := aFault at: 2.
	what = #unavailable ifTrue: [ ^ target beUnavailable ].
	what = #available ifTrue: [ ^ target beAvailable ].
	what = #loseReply ifTrue: [ ^ target loseNextReply ].
	what = #ambiguous ifTrue: [ ^ target ambiguousNextReply ].
	what = #crashBetweenSeenAndCreate ifTrue: [ ^ recipient crashBetweenSeenAndCreate ].
	what = #holdNext ifTrue: [ ^ held := aFault at: 3 ].
	what = #replace ifTrue: [ ^ self replace: (aFault at: 3) with: (aFault at: 4) ]
]

{ #category : #events }
TesseraWorldDispatch >> handle: anEvent [
	"{ #dispatchCall. replica. incarnation. request. sent } at the journal or the recipient: performed and noted, its answer sent back after another delay to the replica that asked, as { #dispatched. replica. incarnation. { token. answer }. request }, the request beside it so that the test as the operator can see an authorization still on its way (findingAgainstAnotherAttemptOf:; TM6's slice 6n). A call to the recipient is noted with two arguments more, the attempt it was sent under and the time it was sent (want:replica:incarnation:), so that the history tells a packet of an earlier attempt that arrives late (§6.4.2 L1646; the format's version 12; TM6's slice 6o)."
	| request arguments answer |
	request := anEvent at: 4.
	answer := (self perform: request) asReadOnlyCopy.
	arguments := (request at: 2) = #recipient
		ifTrue: [ ((request at: 4) , { request at: 6. anEvent at: 5 }) asReadOnlyCopy ]
		ifFalse: [ request at: 4 ].
	world note: { world now. #dispatch. request first. request at: 2. request at: 3. arguments. answer } asReadOnlyCopy.
	world schedule: { #dispatched. anEvent at: 2. anEvent at: 3. { request at: 5. answer } asReadOnlyCopy. request } asReadOnlyCopy after: self delay
]

{ #category : #accessing }
TesseraWorldDispatch >> journalRecordOf: anEffectId [
	"The journal's record of the effect, { state. attempts. resolution }, or { #unknown }."
	^ (journal lookup: anEffectId) asReadOnlyCopy
]

{ #category : #accessing }
TesseraWorldDispatch >> mode [
	^ mode
]

{ #category : #accessing }
TesseraWorldDispatch >> ordersOf: anEffectId [
	"Every order the recipient made under the effect ID, { effectId. instruction. order } each."
	^ recipient ordersOf: anEffectId
]

{ #category : #events }
TesseraWorldDispatch >> perform: aRequest [
	"The answer of the journal or the recipient to { home. target. operation. arguments. token. attempt }, under the faults set on it."
	| operation arguments |
	operation := aRequest at: 3.
	arguments := aRequest at: 4.
	calls := calls + 1.
	(aRequest at: 2) = #recipient ifTrue: [ ^ recipient create: arguments first instruction: (arguments at: 2) order: (arguments at: 3) ].
	operation = #register: ifTrue: [ ^ journal register: arguments first ].
	operation = #authorize: ifTrue: [ ^ journal authorize: arguments first ].
	operation = #report:attempt:outcome:evidence: ifTrue: [ ^ journal report: arguments first attempt: (arguments at: 2) outcome: (arguments at: 3) evidence: (arguments at: 4) ].
	operation = #acknowledge: ifTrue: [ ^ journal acknowledge: arguments first ].
	operation = #lookup: ifTrue: [ ^ journal statusOf: arguments first ].
	^ #(#unknownOperation)
]

{ #category : #faults }
TesseraWorldDispatch >> reconcile: anEffectId as: aResolution [
	"The test as the operator (§6.4.1 L1624; §6.4.5 L1793): #resolve resolves an unresolved effect, #another authorizes one further attempt; noted as a journal event with no home, a resolution with what it rests on behind it, #ordered or #notOrdered (the history format's version 12). A further attempt is authorized, and an effect resolved as not ordered, only on the operator's finding that no attempt of the effect made an order and none can still be dispatched or arrive; a resolution on an order found needs none (§6.4.2 L1646, and L1648 for a resolution at either kind of recipient, v1.6's eighth draft; findingAgainstAnotherAttemptOf:; TM6's slices 6n and 6o). Where something stands against it, the operator decides nothing and the journal is not asked; the world's log notes { time. #operator. #notAuthorized | #notResolved. effectId. what stood against it }, which is no journal event, and the answer is { #notAuthorized | #notResolved. what stood against it }."
	| another against finding answer |
	another := aResolution = #another.
	against := self findingAgainstAnotherAttemptOf: anEffectId.
	(against notNil and: [ another or: [ (against = #orderMade) not ] ]) ifTrue: [ | refusal |
		refusal := another ifTrue: [ #notAuthorized ] ifFalse: [ #notResolved ].
		world note: { world now. #operator. refusal. anEffectId. against } asReadOnlyCopy.
		^ { refusal. against } asReadOnlyCopy ].
	finding := against isNil ifTrue: [ #notOrdered ] ifFalse: [ #ordered ].
	answer := (another
		ifTrue: [ journal reconcileAuthorizingAnother: anEffectId ]
		ifFalse: [ journal reconcile: anEffectId resolve: ('reconciled by the test: ' , finding asString) utf8Encoded ]) asReadOnlyCopy.
	world note: { world now. #dispatch. nil. #journal. #reconcile.
		(another ifTrue: [ { anEffectId. aResolution } ] ifFalse: [ { anEffectId. aResolution. finding } ]) asReadOnlyCopy. answer } asReadOnlyCopy.
	^ answer
]

{ #category : #accessing }
TesseraWorldDispatch >> report [
	"{ recipient mode. requests performed. orders the recipient made }."
	^ { mode. calls. recipient orderCount } asReadOnlyCopy
]

{ #category : #initialization }
TesseraWorldDispatch >> setWorld: aWorld recipient: aMode seed: aSeed delays: someDelays [
	(#(#idempotent #nonIdempotent #seenBeforeCreate) includes: aMode) ifFalse: [ ^ Error signal: 'a recipient is #idempotent, #nonIdempotent or #seenBeforeCreate' ].
	world := aWorld.
	mode := aMode.
	recipient := TesseraTestRecipient perform: aMode.
	journal := TesseraTestJournal forIdempotentRecipient: recipient isIdempotent.
	random := TesseraSeededRandom seed: aSeed + 15485863.
	delays := someDelays.
	calls := 0
]

{ #category : #events }
TesseraWorldDispatch >> want: aRequest replica: aReplica incarnation: anIncarnation [
	"A leader's request on its way, sent now and arriving after a network delay; the call to the recipient that a #holdNext fault holds arrives that much later (held). The time it was sent goes with it, for the history (handle:)."
	| var delay |
	delay := self delay.
	((aRequest at: 2) = #recipient and: [ held notNil ]) ifTrue: [
		delay := delay + held.
		held := nil ].
	world schedule: { #dispatchCall. aReplica. anIncarnation. aRequest. world now } asReadOnlyCopy after: delay
]

{ #category : #faults }
TesseraWorldDispatch >> replace: anEffectId with: aKind [
	"An attempt to register another association for the key that registered anEffectId (§6.4.1 L1606; §7.6 L2671): its JREG with another binding (aKind #binding: the arguments replaced) or another effect set (#effects: the first instruction replaced), registered with the journal; the answer, which must be quarantined, is noted in the world's log as { time. #replacement. effectId. answer }."
	| bytes entry other answer |
	bytes := journal registrationNaming: anEffectId.
	bytes ifNil: [ ^ world note: { world now. #replacement. anEffectId. #(#unregistered) } asReadOnlyCopy ].
	entry := TesseraTce decode: bytes.
	other := aKind = #binding
		ifTrue: [ entry copy at: 3 put: ((entry at: 3) copy at: 4 put: { TesseraValues structureOf: 'another' }; yourself); yourself ]
		ifFalse: [ entry copy at: 6 put: ((entry at: 6) collect: [ :each | each first = 1 ifTrue: [ { each first. each at: 2. TesseraValues structureOf: 'another' } ] ifFalse: [ each ] ]); yourself ].
	answer := journal register: (TesseraTce encode: other).
	world note: { world now. #replacement. anEffectId. answer asReadOnlyCopy } asReadOnlyCopy
]

{ #category : #accessing }
TesseraWorldDispatch >> registrationOf: anEffectId [
	"The bytes of the association the journal registered for the key that names anEffectId — a JREG, { 33. key. binding. transition. receipt digest. effects } —, or nil: bytes, which cross to a case's actor."
	^ journal registrationNaming: anEffectId
]

{ #category : #faults }
TesseraWorldDispatch >> forget: anEffectId [
	"The test makes the journal fail its assumption (§6.3; §6.4.1 L1628; TM6's slice 6m): it forgets anEffectId and the registration naming it (TesseraTestJournal forget:); noted as a journal event with no home."
	| answer |
	answer := (journal forget: anEffectId) asReadOnlyCopy.
	world note: { world now. #dispatch. nil. #journal. #forget. { anEffectId } asReadOnlyCopy. answer } asReadOnlyCopy.
	^ answer
]

{ #category : #faults }
TesseraWorldDispatch >> findingAgainstAnotherAttemptOf: anEffectId [
	"What keeps the test as the operator from authorizing a further attempt of anEffectId (§6.4.2 L1646: 'only where reconciliation establishes that no attempt authorized for the item made an order, and that none can still be dispatched or arrive: none that a leader or a worker holds unsent, and none in flight'; TM6's slice 6n), and, but for an order found, from resolving it as not ordered at either kind of recipient (L1648: 'A resolution stating that no order was made needs the finding above that a further attempt needs', v1.6's eighth draft), or nil where nothing does: #orderMade where the recipient holds an order under it; #callInFlight where a call to the recipient under it is on its way; #authorizationUnsent where an authorization of it is on its way back to a leader, or a leader's turn waits for the commit of its Dispatching entry, after which it sends the attempt. The simulated world sees all three; it is the deployment's statement of how its reconciliation establishes the finding (§6.3), a deposed leader's process ending with its crash."
	(recipient ordersOf: anEffectId) isEmpty ifFalse: [ ^ #orderMade ].
	(world anyPendingEvent: [ :event |
		event first = #dispatchCall and: [ ((event at: 4) at: 2) = #recipient and: [ ((event at: 4) at: 4) first = anEffectId ] ] ]) ifTrue: [ ^ #callInFlight ].
	(world anyPendingEvent: [ :event |
		event first = #dispatched and: [ event size >= 5 and: [ ((event at: 5) at: 3) = #authorize: and: [ ((event at: 5) at: 4) first = anEffectId and: [ (event at: 4) last first = #authorized ] ] ] ] ]) ifTrue: [ ^ #authorizationUnsent ].
	(world proposesDispatchingOf: anEffectId) ifTrue: [ ^ #authorizationUnsent ].
	^ nil
]
