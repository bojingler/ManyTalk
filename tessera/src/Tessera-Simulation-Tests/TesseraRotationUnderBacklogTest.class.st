"§7.10, 'Rotation under backlog', in the simulated world (TESSERA §6.4.1, §6.4.5, §6.5.5; TM7's slice 7z; the ground is TesseraDispatchCase's): a sale commits while the journal is unavailable, and every machine's credential and the authority's are replaced, and refused by the floor, before the journal is back. What the outbox item says needs no signature of the time of the commit: the leader registers it from the item, once, under what its machine holds then.

The world's floor rises by revocations at one epoch (TesseraWorldLeases raiseFloorRevoking:); it refuses every credential in use at the commit all the same. The channel between the leader and the journal, which carries the credential, is not the world's: TesseraJournalTrustTest has it."
Class {
	#name : #TesseraRotationUnderBacklogTest,
	#superclass : #TesseraEffectGateTest,
	#category : 'Tessera-Simulation-Tests'
}

{ #category : #accessing }
TesseraRotationUnderBacklogTest class >> testSelectors [
	"My own case alone, not those of my superclass."
	^ #(#testASaleCommittedBeforeARotationIsRegisteredAfterIt)
]

{ #category : #helpers }
TesseraRotationUnderBacklogTest >> credentialsInUse [
	"The identities of the credentials under which the voters' machines and the authority sign now."
	| voters |
	voters := (1 to: 3) collect: [ :node | (world request: #supplierCredentialOf:home: with: node with: configuration home) observation value identity ].
	^ voters asArray , { (TesseraCredential fromSigned: configuration credential) identity }
]

{ #category : #helpers }
TesseraRotationUnderBacklogTest >> registrations [
	"What the journal answered to each registration that reached it, in order."
	^ ((self ask: #log) select: [ :each | (each at: 2) = #dispatch and: [ (each at: 5) = #register: and: [ each last first ~= #unavailable ] ] ]) collect: [ :each | each last first ]
]

{ #category : #tests }
TesseraRotationUnderBacklogTest >> testASaleCommittedBeforeARotationIsRegisteredAfterIt [
	| sale ids used waiting refused |
	self assert: (self replenish: 5 token: 'r1') isCommitted.
	self fault: #(#journal #unavailable).
	sale := self sell: 's1'.
	self assert: sale isCommitted.
	ids := self effectIdsOf: sale.
	self assert: ids size equals: 1.
	used := self credentialsInUse.
	#(1 2 3 #authority) do: [ :each | self fault: { #renew. each } asReadOnlyCopy ].
	self fault: { #raiseFloor. used asReadOnlyCopy } asReadOnlyCopy.
	self runFor: 3000.
	self assert: ((self credentialsInUse copyFrom: 1 to: 3) noneSatisfy: [ :each | used includes: each ]).
	refused := self submit: (self attempt: #sellOneFor: with: #('b1') token: 'b1' session: bob attempt: 1) at: self leader.
	self deny: refused isCommitted description: 'the home takes bob''s issuance, whose signer the floor refuses'.
	self assert: refused text equals: #SessionUnverified.
	waiting := self statesAt: self leader.
	self assert: waiting size equals: 1.
	self assert: self registrations isEmpty.
	self assert: (self sell: 's2') isCommitted.

	self fault: #(#journal #available).
	self runFor: 12000.
	self assertOneOrderEach: ids.
	self assert: self registrations size equals: 2.
	self assert: ((self ask: #log) count: [ :each | (each at: 2) = #dispatch and: [ (each at: 5) = #deliver: and: [ (each at: 6) first = ids first ] ] ]) equals: 1
]
