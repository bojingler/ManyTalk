"The ground the cases of the outbox lifecycle stand on (TESSERA §6.4.1, §6.4.2, §6.4.5, §7.3; TM6's slice 6h), abstract: a home on a simulated group of three that dispatches its outbox (dispatchMode #nonProduction) under an outbox quota of 1,000 bytes, a gate run's scaling of Appendix A's 32 MiB that the run reports, so that a few sales fill it, and a world that keeps a test journal and a test recipient of recipientMode, which a subclass chooses (useDispatch:seed:). The helpers sell, replenish and look up through the leader; read the replicas' outbox states (statesAt:), the journal's records and the recipient's orders through the world (journalRecordOf:, ordersOf:), the OutboxControl entries of the committed log (outboxControls) and a receipt's effect IDs (effectIdsOf:); and take the operator's part (reconcile:as:). My subclasses hold the tests."
Class {
	#name : #TesseraDispatchCase,
	#superclass : #TesseraGroupCase,
	#category : 'Tessera-Simulation-Tests'
}

{ #category : #helpers }
TesseraDispatchCase >> codesOfControls [
	"The codes of every change of the OutboxControl entries, in log order (1 Registered, 2 Dispatching, 3 Resolved, 4 UnresolvedDelivery, 5 compacted)."
	^ (self outboxControls inject: OrderedCollection new into: [ :all :each | all addAll: (each collect: [ :change | change at: 2 ]); yourself ]) asArray
]

{ #category : #running }
TesseraDispatchCase >> configure: aConfiguration [
	"The home dispatches its outbox (§6.4.5), under an outbox quota of 1,000 bytes, which a few sales fill (§2.4 L1020; Appendix A's 32 MiB scaled, as a gate run may and must report)."
	^ (aConfiguration withDispatchMode: #nonProduction) withOutboxQuota: 1000
]

{ #category : #helpers }
TesseraDispatchCase >> effectIdsOf: aResponse [
	"The effect IDs a committed response's receipt names (RCPT's effects, [ordinal, effectId] each)."
	^ ((TesseraTce decode: aResponse receipt) last collect: [ :each | each last ]) asArray
]

{ #category : #helpers }
TesseraDispatchCase >> journalRecordOf: anEffectId [
	^ (world request: #journalRecordOf: with: anEffectId) observation value
]

{ #category : #helpers }
TesseraDispatchCase >> lookUpSale: aToken [
	^ self lookUp: (self attempt: #sellOneFor: with: { aToken } token: aToken session: alice attempt: 1) at: self leader
]

{ #category : #helpers }
TesseraDispatchCase >> ordersOf: anEffectId [
	^ (world request: #ordersOf: with: anEffectId) observation value
]

{ #category : #helpers }
TesseraDispatchCase >> outboxControls [
	"The OutboxControl entries of the committed log, their changes decoded, in log order."
	^ ((self ask: #committedLog) select: [ :each | each type = #outboxControl ]) collect: [ :each | (TesseraTce decode: each payload) at: 3 ]
]

{ #category : #running }
TesseraDispatchCase >> recipientMode [
	"The test recipient's mode, #idempotent (createIfAbsent, §6.4.2 L1628) unless a subclass says otherwise."
	^ #idempotent
]

{ #category : #helpers }
TesseraDispatchCase >> reconcile: anEffectId as: aResolution [
	"The test as the operator (§6.4.5 L1781): #resolve resolves the unresolved effect, #another authorizes one further attempt."
	^ self fault: { #reconcile. anEffectId. aResolution } asReadOnlyCopy
]

{ #category : #helpers }
TesseraDispatchCase >> replenish: anInteger token: aToken [
	^ self submit: (self attempt: #replenish: with: { anInteger } token: aToken session: alice attempt: 1) at: self leader
]

{ #category : #helpers }
TesseraDispatchCase >> sell: aToken [
	^ self submit: (self attempt: #sellOneFor: with: { aToken } token: aToken session: alice attempt: 1) at: self leader
]

{ #category : #running }
TesseraDispatchCase >> setUp [
	super setUp.
	(world request: #useDispatch:seed: withArguments: { self recipientMode. self seed } asReadOnlyCopy) observation value
]

{ #category : #helpers }
TesseraDispatchCase >> statesAt: aNode [
	"The outbox items of aNode's replica, { effectId. state. attempt } each."
	^ ((self homeOf: aNode) request: #outboxStates) observation value
]

{ #category : #helpers }
TesseraDispatchCase >> sellTwo: aToken [
	"Alice's two sales in one request through the leader, orders aToken , '-a' and aToken , '-b': two effects of one key (stock-1's sellOneFor:andOneFor:; §7.6 L2655)."
	^ self submit: (self attempt: #sellOneFor:andOneFor: with: { aToken , '-a'. aToken , '-b' } token: aToken session: alice attempt: 1) at: self leader
]

{ #category : #helpers }
TesseraDispatchCase >> forget: anEffectId [
	"The journal fails its assumption (§6.3; §6.4.1 L1620; TM6's slice 6m): it loses the effect and the registration naming it (TesseraTestJournal forget:), scheduled as a fault at the present time, which the world's next run fires before anything later."
	^ self fault: { #forget. anEffectId } asReadOnlyCopy
]
