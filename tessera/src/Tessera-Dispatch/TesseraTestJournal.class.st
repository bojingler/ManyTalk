"I am the test journal of NonProduction mode (TESSERA §6.4.5 L1778; §6.4.1 L1594–L1626; TM6's slice 6g): the independent journal outside image rollback that durably registers a key's complete association before any dispatch, authorizes each outbound attempt, records what each attempt's report says, and keeps the reconciliation, in which a test takes the operator's part. My state is what a durable journal keeps; whoever owns me (a simulated world, a process of its own) keeps me across the homes' crashes and restorations, and I perform no action outside the test environment.

Registration (register:): a JREG (edition 16 R8, [33, KEY, BIND, transition, H(RCPT), effects]; TesseraRecords journalRegistrationKey:binding:transition:receipt:effects:) keyed by the stable request key — H of its KEY, not placement or lineage (L1598). The same bytes again are #registered again (idempotent); other bytes for a registered key — another binding or effect set — are #quarantined, recorded apart, and authorize nothing (L1598, R8: accepted only if its bytes are the same). Each effect of a registration is then known by its effect ID, in state #registered.

Authorization (authorize:): durable before dispatch (L1603's order), attempt n + 1 of an effect at a time. For a recipient with atomic idempotency (createIfAbsent, L1630) an attempt whose outcome is unknown may be followed by another under the same effect ID; for one without, at most one attempt is ever outstanding: a second while one is unreported is #refused, and an unknown outcome leaves the effect #unresolved — UnresolvedDelivery, suspending blind retry (L1638) — until reconciliation.

Reports (report:attempt:outcome:evidence:): #created, #exists and #rejected are the recipient's definite answers, which resolve the effect with their evidence; #unknown — a lost reply, an ambiguous one, a crash — leaves it #retryable (idempotent recipient) or #unresolved. A report of an attempt that is not the latest is #stale.

Reconciliation, the operator's part (L1616, L1785): reconcile:resolve: resolves an #unresolved effect with the operator's evidence; reconcileAuthorizingAnother: allows one further attempt. The operator asks for a further attempt, or for a resolution stating that no order was made, only on its finding that no attempt of the effect made an order and none can still be dispatched or arrive; a resolution on an order found needs none (§6.4.2 L1638, L1640, v1.6's eighth draft; the simulated operator's finding is TesseraWorldDispatch findingAgainstAnotherAttemptOf:, the deployment's statement of how its reconciliation establishes it). Reconciliation records its decision here, and the home learns it by lookup, as it learns any outcome (L1616, v1.6's sixth draft; lookup:, TesseraHome journalLookedUp:reply:). acknowledge: answers the compaction evidence for a resolved effect (L1780), H of its resolution, after which its home may compact the item; there is no discard (L1789). An effect I do not know is reconciled by neither: the new registration in which reconciliation records its decisions after a loss (L1622), carrying each item's state as it found it and the resolutions an earlier reconciliation made (L1620), is not offered (the port's profile says so, difference 30).

Faults (§6.4.5 L1782–L1785): beUnavailable refuses every call, recording nothing, until beAvailable; loseNextReply has the next call take effect and its answer lost; ambiguousNextReply has it take effect and answer #ambiguous. forget: has me fail my assumption (§6.3; §6.4.1 L1620; TM6's slice 6m): I lose an effect and the registration naming it, as a journal that lost them, and a home that finds me so takes the item to UnresolvedDelivery (TesseraHome journalLookedUp:reply:), never registering it again. Every answer is a read-only Array, its first element the status."
Class {
	#name : #TesseraTestJournal,
	#superclass : #IdentityObject,
	#instVars : [ 'registrations', 'quarantined', 'effects', 'idempotentRecipient', 'fault' ],
	#category : 'Tessera-Dispatch'
}

{ #category : #'instance creation' }
TesseraTestJournal class >> forIdempotentRecipient: aBoolean [
	"A journal for a recipient with atomic idempotency (true: createIfAbsent) or without it (false)."
	^ self new setIdempotentRecipient: aBoolean
]

{ #category : #reconciliation }
TesseraTestJournal >> acknowledge: anEffectId [
	"The home has the effect's item Resolved: { #acknowledged. evidence }, the compaction evidence (§1.5; §6.4.5 L1780), H of the resolution, after which the item may be compacted; the same again for an effect acknowledged already. { #refused. state } for one not resolved: there is no discard (L1789)."
	^ self reply: [ self acknowledged: anEffectId ]
]

{ #category : #private }
TesseraTestJournal >> acknowledged: anEffectId [
	| effect |
	effect := effects at: anEffectId ifAbsent: [ nil ].
	effect isNil ifTrue: [ ^ #(#refused #unknown) ].
	(effect first = #resolved or: [ effect first = #acknowledged ]) ifFalse: [ ^ { #refused. effect first } ].
	effects at: anEffectId put: { #acknowledged. effect at: 2. effect at: 3 } asReadOnlyCopy.
	^ { #acknowledged. TesseraRecords digestOf: { anEffectId. (effect at: 3) first asString utf8Encoded. effect at: 2 } }
]

{ #category : #faults }
TesseraTestJournal >> ambiguousNextReply [
	"The next call takes effect and answers { #ambiguous } (§6.4.5: an ambiguous reply)."
	fault := #ambiguous
]

{ #category : #private }
TesseraTestJournal >> anotherAuthorized: anEffectId [
	| effect |
	effect := effects at: anEffectId ifAbsent: [ nil ].
	effect isNil ifTrue: [ ^ #(#refused #unknown) ].
	effect first = #unresolved ifFalse: [ ^ { #refused. effect first } ].
	effects at: anEffectId put: { #retryable. effect at: 2. nil } asReadOnlyCopy.
	^ { #retryable }
]

{ #category : #dispatch }
TesseraTestJournal >> authorize: anEffectId [
	"Authorize the next outbound attempt of a registered effect, durably, before its dispatch (§6.4.1 L1603): { #authorized. n }. Refused { #refused. state } where its state allows none: resolved, unresolved, or — for a recipient without atomic idempotency — an attempt still unreported (§6.4.2 L1638); { #unknown } for an effect no registration names."
	^ self reply: [ self authorized: anEffectId ]
]

{ #category : #private }
TesseraTestJournal >> authorized: anEffectId [
	| effect state |
	effect := effects at: anEffectId ifAbsent: [ nil ].
	effect isNil ifTrue: [ ^ { #unknown } ].
	state := effect first.
	((state = #registered or: [ state = #retryable ]) or: [ state = #dispatching and: [ idempotentRecipient ] ]) ifFalse: [ ^ { #refused. state } ].
	effects at: anEffectId put: { #dispatching. (effect at: 2) + 1. nil } asReadOnlyCopy.
	^ { #authorized. (effect at: 2) + 1 }
]

{ #category : #faults }
TesseraTestJournal >> beAvailable [
	fault = #unavailable ifTrue: [ fault := nil ]
]

{ #category : #faults }
TesseraTestJournal >> beUnavailable [
	"Refuse every call, recording nothing, until beAvailable (§6.4.5: injected unavailability)."
	fault := #unavailable
]

{ #category : #accessing }
TesseraTestJournal >> lookup: anEffectId [
	"The effect's record { state. attempts. resolution or nil }, or { #unknown }, read without a fault (the reconciliation interface's read)."
	^ effects at: anEffectId ifAbsent: [ #(#unknown) ]
]

{ #category : #faults }
TesseraTestJournal >> loseNextReply [
	"The next call takes effect and its answer is lost: it answers { #lost } (§6.4.5: a lost reply)."
	fault := #lost
]

{ #category : #accessing }
TesseraTestJournal >> quarantined [
	"The registrations quarantined, { keyDigest. bytes } each, in their order."
	^ quarantined asArray asReadOnlyCopy
]

{ #category : #reconciliation }
TesseraTestJournal >> reconcile: anEffectId resolve: someEvidence [
	"The operator resolves an unresolved effect with its own evidence (§6.4.1 L1616; §6.4.5 L1785): { #resolved }, or { #refused. state } for an effect not unresolved."
	^ self reply: [ self reconciled: anEffectId resolve: someEvidence ]
]

{ #category : #reconciliation }
TesseraTestJournal >> reconcileAuthorizingAnother: anEffectId [
	"The operator allows one further attempt of an unresolved effect (§6.4.1 L1616: reconciliation either resolves the item or authorizes one further attempt): { #retryable }, or { #refused. state } for an effect not unresolved."
	^ self reply: [ self anotherAuthorized: anEffectId ]
]

{ #category : #private }
TesseraTestJournal >> reconciled: anEffectId resolve: someEvidence [
	| effect |
	effect := effects at: anEffectId ifAbsent: [ nil ].
	effect isNil ifTrue: [ ^ #(#refused #unknown) ].
	effect first = #unresolved ifFalse: [ ^ { #refused. effect first } ].
	effects at: anEffectId put: { #resolved. effect at: 2. { #reconciled. someEvidence } asReadOnlyCopy } asReadOnlyCopy.
	^ { #resolved }
]

{ #category : #registration }
TesseraTestJournal >> register: someBytes [
	"Register a key's complete association, a JREG's canonical bytes (§6.4.1 L1594, L1598): { #registered. H of the bytes } the first time and for the same bytes again; { #quarantined } for other bytes under a registered key, recorded apart, authorizing nothing; { #malformed } for what is no JREG."
	^ self reply: [ self registered: someBytes ]
]

{ #category : #private }
TesseraTestJournal >> registered: someBytes [
	| entry key known |
	entry := [ TesseraTce decode: someBytes ] on: Error do: [ :e | e return: nil ].
	(entry isArray and: [ entry size = 6 and: [ entry first = 33 ] ]) ifFalse: [ ^ { #malformed } ].
	key := TesseraRecords digestOf: (entry at: 2).
	known := registrations at: key ifAbsent: [ nil ].
	known isNil ifTrue: [
		registrations at: key put: someBytes.
		(entry at: 6) do: [ :each | effects at: (each at: 2) put: { #registered. 0. nil } asReadOnlyCopy ].
		^ { #registered. TesseraSha384 digestOf: someBytes } ].
	known = someBytes ifTrue: [ ^ { #registered. TesseraSha384 digestOf: someBytes } ].
	quarantined add: { key. someBytes } asReadOnlyCopy.
	^ { #quarantined }
]

{ #category : #accessing }
TesseraTestJournal >> registrationOf: aKey [
	"The bytes registered for a request key (a KEY structure), or nil."
	^ registrations at: (TesseraRecords digestOf: aKey) ifAbsent: [ nil ]
]

{ #category : #private }
TesseraTestJournal >> reply: aBlock [
	"The answer of a call that aBlock performs, under the fault set: none performed while unavailable; performed, and its answer replaced, once, under a lost or ambiguous reply."
	| answer |
	fault = #unavailable ifTrue: [ ^ #(#unavailable) ].
	answer := aBlock value.
	(fault = #lost or: [ fault = #ambiguous ]) ifTrue: [ | replaced |
		replaced := { fault } asReadOnlyCopy.
		fault := nil.
		^ replaced ].
	^ answer asReadOnlyCopy
]

{ #category : #dispatch }
TesseraTestJournal >> report: anEffectId attempt: anInteger outcome: anOutcome evidence: someEvidence [
	"What attempt anInteger of an effect came to: #created, #exists or #rejected — the recipient's definite answers — resolve it with someEvidence, { #resolved }; #unknown — a lost or ambiguous reply, a crash — leaves it #retryable for a recipient with atomic idempotency, #unresolved otherwise (UnresolvedDelivery, §6.4.2 L1638). A report of the latest attempt again, once the effect has left #dispatching under it, answers the state that attempt left — #retryable, #unresolved, or #resolved, an acknowledged one too —, so that a leader whose answer was lost may report again (TM6's slice 6h). { #stale } for an attempt that is not the latest, or an effect not dispatching."
	^ self reply: [ self reported: anEffectId attempt: anInteger outcome: anOutcome evidence: someEvidence ]
]

{ #category : #private }
TesseraTestJournal >> reported: anEffectId attempt: anInteger outcome: anOutcome evidence: someEvidence [
	| effect next |
	effect := effects at: anEffectId ifAbsent: [ nil ].
	(effect notNil and: [ (effect at: 2) = anInteger and: [ #(#retryable #unresolved #resolved #acknowledged) includes: effect first ] ])
		ifTrue: [ ^ { effect first = #acknowledged ifTrue: [ #resolved ] ifFalse: [ effect first ] } ].
	(effect notNil and: [ effect first = #dispatching and: [ (effect at: 2) = anInteger ] ]) ifFalse: [ ^ { #stale } ].
	(#(#created #exists #rejected) includes: anOutcome) ifTrue: [
		effects at: anEffectId put: { #resolved. anInteger. { anOutcome. someEvidence } asReadOnlyCopy } asReadOnlyCopy.
		^ { #resolved } ].
	next := idempotentRecipient ifTrue: [ #retryable ] ifFalse: [ #unresolved ].
	effects at: anEffectId put: { next. anInteger. nil } asReadOnlyCopy.
	^ { next }
]

{ #category : #initialization }
TesseraTestJournal >> setIdempotentRecipient: aBoolean [
	registrations := Dictionary new.
	quarantined := OrderedCollection new.
	effects := Dictionary new.
	idempotentRecipient := aBoolean.
	fault := nil
]

{ #category : #dispatch }
TesseraTestJournal >> statusOf: anEffectId [
	"A leader's lookup of the effect's record, { state. attempts. resolution } or { #unknown }, as a call under the faults set (TM6's slice 6h: a new leader, or one that lost track of an answer, asks the journal where an item stands); lookup: is the operator's read, which no fault touches."
	^ self reply: [ self lookup: anEffectId ]
]

{ #category : #accessing }
TesseraTestJournal >> registrationNaming: anEffectId [
	"The bytes registered for the key whose association names anEffectId, or nil (TM6's slice 6j: what a case alters to try another association under the key)."
	^ registrations values detect: [ :bytes | ((TesseraTce decode: bytes) at: 6) anySatisfy: [ :each | (each at: 2) = anEffectId ] ] ifNone: [ nil ]
]

{ #category : #faults }
TesseraTestJournal >> forget: anEffectId [
	"The journal fails its assumption (§6.3; §6.4.1 L1620; TM6's slice 6m): it no longer knows anEffectId, nor the registration whose association names it, as a journal that lost them. From then a lookup answers { #unknown }, an authorization { #unknown }, an acknowledgement { #refused. #unknown }, a report { #stale } and a reconciliation { #refused. #unknown }; a registration of the same bytes again would be taken as new, which a correct home never sends (L1620). Answers { #forgotten }, or { #unknown } for an effect it did not know."
	| bytes |
	(effects includesKey: anEffectId) ifFalse: [ ^ #(#unknown) ].
	bytes := self registrationNaming: anEffectId.
	bytes notNil ifTrue: [
		registrations removeKey: (registrations keys detect: [ :each | (registrations at: each) = bytes ]) ].
	effects removeKey: anEffectId.
	^ #(#forgotten)
]
