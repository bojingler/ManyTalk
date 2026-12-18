"I am the test recipient of NonProduction mode (TESSERA §6.4.5 L1776; §6.4.2 L1628–L1638; TM6's slice 6g): the external system an outbox item's instruction is dispatched to, which performs no action outside the test environment. My orders are durable state; whoever owns me keeps me across the homes' crashes.

In my idempotent mode (idempotent) I offer the contract §6.4.2 asks of a recipient for automatic retries: createIfAbsent:instruction:order: atomically creates one durable order for an effect ID, or recognizes the same one — #created, or #exists for the same instruction —, and rejects different instruction data for the ID (#rejected); lookup: answers the order an effect ID made, so that a lost reply is resolved by a lookup or a retry of the same ID. Each order carries the instruction's { homeId. revision. ordinal } (L1626), from which a recipient that needs order would enforce it; I keep it and enforce none. One durable order is not one physical shipment.

In my non-idempotent mode (nonIdempotent) every create:order: makes an order of its own and there is no lookup by effect ID: a lost reply cannot be told from a lost request, which is why the journal authorizes at most one attempt for such a recipient (L1638).

In the defect mode of §7.6 L2656 (seenBeforeCreate) I mark the effect ID seen before I create its order — the shape §6.4.2 says is not equivalent: with crashBetweenSeenAndCreate set, the next create stops after marking it seen, and a retry is answered #exists although no order was made — the counterexample a dispatcher must not be able to pass.

Faults (§6.4.5 L1780–L1783) as the journal's: beUnavailable, loseNextReply, ambiguousNextReply. ordersOf: and orderCount, for the tests, read every order made, an effect ID's or all."
Class {
	#name : #TesseraTestRecipient,
	#superclass : #IdentityObject,
	#instVars : [ 'mode', 'orders', 'seen', 'crashAfterSeen', 'fault' ],
	#category : 'Tessera-Dispatch'
}

{ #category : #'instance creation' }
TesseraTestRecipient class >> idempotent [
	"A recipient with atomic idempotency: createIfAbsent:instruction:order: and lookup: (§6.4.2)."
	^ self new setMode: #idempotent
]

{ #category : #'instance creation' }
TesseraTestRecipient class >> nonIdempotent [
	"A recipient without atomic idempotency: every create:order: makes an order (§6.4.2 L1638)."
	^ self new setMode: #nonIdempotent
]

{ #category : #'instance creation' }
TesseraTestRecipient class >> seenBeforeCreate [
	"The defect of §7.6 L2656: an effect ID marked seen before its order is created."
	^ self new setMode: #seenBeforeCreate
]

{ #category : #faults }
TesseraTestRecipient >> ambiguousNextReply [
	fault := #ambiguous
]

{ #category : #faults }
TesseraTestRecipient >> beAvailable [
	fault = #unavailable ifTrue: [ fault := nil ]
]

{ #category : #faults }
TesseraTestRecipient >> beUnavailable [
	fault := #unavailable
]

{ #category : #faults }
TesseraTestRecipient >> crashBetweenSeenAndCreate [
	"In the defect mode, the next create stops after marking its effect ID seen, before its order (§7.6 L2656)."
	crashAfterSeen := true
]

{ #category : #orders }
TesseraTestRecipient >> create: anEffectId instruction: someBytes order: aTriple [
	"The non-idempotent recipient's operation: an order of its own each time, no deduplication (§6.4.2 L1638): { #created }. In the other modes, createIfAbsent:instruction:order:."
	mode = #nonIdempotent ifFalse: [ ^ self createIfAbsent: anEffectId instruction: someBytes order: aTriple ].
	^ self reply: [
		orders add: { anEffectId. someBytes. aTriple asArray asReadOnlyCopy } asReadOnlyCopy.
		#(#created) ]
]

{ #category : #orders }
TesseraTestRecipient >> createIfAbsent: anEffectId instruction: someBytes order: aTriple [
	"Create one durable order for anEffectId, or recognize the same one (§6.4.2 L1630): { #created. evidence } or { #exists. evidence }, evidence H of [effectId, instruction]; { #rejected } for different instruction data under the ID. Not offered in the non-idempotent mode ({ #unsupported }); in the defect mode, a seen ID is #exists whether or not its order was made."
	^ self reply: [ self created: anEffectId instruction: someBytes order: aTriple ]
]

{ #category : #private }
TesseraTestRecipient >> created: anEffectId instruction: someBytes order: aTriple [
	| existing evidence |
	mode = #nonIdempotent ifTrue: [ ^ #(#unsupported) ].
	evidence := TesseraRecords digestOf: { anEffectId. someBytes }.
	mode = #seenBeforeCreate ifTrue: [
		(seen includes: anEffectId) ifTrue: [ ^ { #exists. evidence } ].
		seen add: anEffectId.
		crashAfterSeen ifTrue: [
			crashAfterSeen := false.
			^ #(#crashed) ] ].
	existing := orders detect: [ :each | each first = anEffectId ] ifNone: [ nil ].
	existing ifNotNil: [ :found | ^ (found at: 2) = someBytes ifTrue: [ { #exists. evidence } ] ifFalse: [ #(#rejected) ] ].
	orders add: { anEffectId. someBytes. aTriple asArray asReadOnlyCopy } asReadOnlyCopy.
	^ { #created. evidence }
]

{ #category : #accessing }
TesseraTestRecipient >> isIdempotent [
	"Whether I offer createIfAbsent's atomic idempotency (the defect mode claims it)."
	^ mode ~= #nonIdempotent
]

{ #category : #private }
TesseraTestRecipient >> lookedUp: anEffectId [
	| found |
	mode = #nonIdempotent ifTrue: [ ^ #(#unsupported) ].
	found := orders detect: [ :each | each first = anEffectId ] ifNone: [ nil ].
	found isNil ifTrue: [ ^ #(#absent) ].
	^ { #found. TesseraRecords digestOf: { anEffectId. found at: 2 } }
]

{ #category : #orders }
TesseraTestRecipient >> lookup: anEffectId [
	"The order anEffectId made, { #found. evidence }, or { #absent }; { #unsupported } in the non-idempotent mode (§6.4.2: lost replies may be resolved by lookup)."
	^ self reply: [ self lookedUp: anEffectId ]
]

{ #category : #faults }
TesseraTestRecipient >> loseNextReply [
	fault := #lost
]

{ #category : #accessing }
TesseraTestRecipient >> orderCount [
	^ orders size
]

{ #category : #accessing }
TesseraTestRecipient >> ordersOf: anEffectId [
	"Every order anEffectId made, { effectId. instruction. order } each, for the tests."
	^ (orders select: [ :each | each first = anEffectId ]) asArray asReadOnlyCopy
]

{ #category : #private }
TesseraTestRecipient >> reply: aBlock [
	| answer |
	fault = #unavailable ifTrue: [ ^ #(#unavailable) ].
	answer := aBlock value.
	(fault = #lost or: [ fault = #ambiguous ]) ifTrue: [ | replaced |
		replaced := { fault } asReadOnlyCopy.
		fault := nil.
		^ replaced ].
	^ answer asReadOnlyCopy
]

{ #category : #initialization }
TesseraTestRecipient >> setMode: aSymbol [
	mode := aSymbol.
	orders := OrderedCollection new.
	seen := Set new.
	crashAfterSeen := false.
	fault := nil
]
