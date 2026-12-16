"I carry a simulated deployment's requests to its test journal and test recipient of NonProduction mode (TESSERA §6.4.1, §6.4.2, §6.4.5; TM6's slice 6h): a plain object a TesseraWorld owns once it is told to use them (useDispatch:seed:), which keeps the journal (TesseraTestJournal) and the recipient (TesseraTestRecipient, mode #idempotent, #nonIdempotent or #seenBeforeCreate) as the world's own objects, kept across every crash and restart of the homes as a journal outside image rollback is, and never handed to a test: they are mutable, and only what is read-only at every level crosses an actor. A leader's request { home. target. operation. arguments. token } arrives after a network delay ({ #dispatchCall. replica. incarnation. request }; want:replica:incarnation:), is performed (perform:) and noted in the world's log as { time. #dispatch. home. target. operation. arguments. answer }, which the history writes as a journal or recipient event (version 9), and its answer goes back after another delay as { #dispatched. replica. incarnation. { token. answer } }. My delays come from a generator of my own, seeded apart, so that a run without dispatch draws and schedules exactly what it did before. Faults (fault:): { #journal. #unavailable | #available | #loseReply | #ambiguous }, the same for #recipient, and { #recipient. #crashBetweenSeenAndCreate } for the defect's recipient; reconcile:as: is the test as the operator (§6.4.5 L1776), noted as a journal event of its own. report, journalRecordOf: and ordersOf: answer read-only copies for the cases."
Class {
	#name : #TesseraWorldDispatch,
	#superclass : #IdentityObject,
	#instVars : [ 'world', 'mode', 'journal', 'recipient', 'random', 'delays', 'calls' ],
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
	"{ #journal | #recipient. #unavailable | #available | #loseReply | #ambiguous }, or { #recipient. #crashBetweenSeenAndCreate }."
	| target what |
	target := aFault first = #journal ifTrue: [ journal ] ifFalse: [ recipient ].
	what := aFault at: 2.
	what = #unavailable ifTrue: [ ^ target beUnavailable ].
	what = #available ifTrue: [ ^ target beAvailable ].
	what = #loseReply ifTrue: [ ^ target loseNextReply ].
	what = #ambiguous ifTrue: [ ^ target ambiguousNextReply ].
	what = #crashBetweenSeenAndCreate ifTrue: [ ^ recipient crashBetweenSeenAndCreate ]
]

{ #category : #events }
TesseraWorldDispatch >> handle: anEvent [
	"{ #dispatchCall. replica. incarnation. request } at the journal or the recipient: performed and noted, its answer sent back after another delay to the replica that asked."
	| request answer |
	request := anEvent at: 4.
	answer := (self perform: request) asReadOnlyCopy.
	world note: { world now. #dispatch. request first. request at: 2. request at: 3. request at: 4. answer } asReadOnlyCopy.
	world schedule: { #dispatched. anEvent at: 2. anEvent at: 3. { request at: 5. answer } asReadOnlyCopy } asReadOnlyCopy after: self delay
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
	"The answer of the journal or the recipient to { home. target. operation. arguments. token }, under the faults set on it."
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
	"The test as the operator (§6.4.1 L1615; §6.4.5 L1776): #resolve resolves an unresolved effect, #another authorizes one further attempt; noted as a journal event with no home."
	| answer |
	answer := (aResolution = #resolve
		ifTrue: [ journal reconcile: anEffectId resolve: 'reconciled by the test' utf8Encoded ]
		ifFalse: [ journal reconcileAuthorizingAnother: anEffectId ]) asReadOnlyCopy.
	world note: { world now. #dispatch. nil. #journal. #reconcile. { anEffectId. aResolution } asReadOnlyCopy. answer } asReadOnlyCopy.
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
	"A leader's request on its way, arriving after a network delay."
	world schedule: { #dispatchCall. aReplica. anIncarnation. aRequest } asReadOnlyCopy after: self delay
]
