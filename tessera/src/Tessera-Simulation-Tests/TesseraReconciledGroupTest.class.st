"A restored group that begins with what the old voters still show after the backup, and settles what it can about old requests (TESSERA §6.4.3, step 5; §6.4.4; TM9's slice 9e2)."
Class {
	#name : #TesseraReconciledGroupTest,
	#superclass : #TesseraRestorationCase,
	#category : 'Tessera-Simulation-Tests'
}

{ #category : #tests }
TesseraReconciledGroupTest >> testWhatTheOldVotersShowIsBroughtBack [
	"r2 and carol's request were committed after the backup and are answered with the receipts that they had. One entry stood in its leader's log alone. All three voters are read, so that every old session is settled, and a key that the home does not hold was never admitted."
	| carol dave receipt leader |
	self assert: (self replenish: 5 token: 'r1' as: alice) isCommitted.
	self backUp.
	receipt := (self replenish: 5 token: 'r2' as: alice) receipt.
	carol := self sessionOf: 'carol'.
	self assert: (self replenish: 5 token: 'r1' as: carol) isCommitted.
	leader := self leader.
	self fault: { #partition. { { leader } asReadOnlyCopy. (#(1 2 3) reject: [ :each | each = leader ]) asArray asReadOnlyCopy } asReadOnlyCopy } asReadOnlyCopy.
	self assert: (self replenish: 5 token: 'cut off' as: alice) isNil.
	self restoreReading: #(1 2 3).
	self assert: reconciliation isWhole.
	dave := self sessionOf: 'dave'.
	self runFor: (self minutes: 1).
	self reconcile.
	self declareBaseline.
	self runFor: 20000.
	self assert: self controlKinds equals: #(106 107 108) asArray.
	self assert: (self replenish: 5 token: 'r2' as: alice) receipt equals: receipt.
	self assert: (self replenish: 5 token: 'r1' as: carol) isCommitted.
	self assert: (self queryAt: self leader selector: #count with: #()) result equals: 15.
	#('cut off' 'never sent') do: [ :each | self assert: (self lookUp: each as: alice) kind equals: #closedSession ].
	self assert: (self replenish: 7 token: 'r1' as: dave) isCommitted.
	self runFor: 20000.
	self assertReplicasAgree
]

{ #category : #tests }
TesseraReconciledGroupTest >> testOneOldVoterBringsBackWhatItKnewCommittedAndSettlesNothing [
	"Two machines of three are gone with their disks. What the third recorded as committed is enough to bring the requests back (§6.4.4, 'Shown committed, by state made from it'); that there was no other nobody can tell."
	self assert: (self replenish: 5 token: 'r1' as: alice) isCommitted.
	self backUp.
	self assert: (self replenish: 5 token: 'r2' as: alice) isCommitted.
	self runFor: 30000.
	self restoreReading: #(2).
	self activate.
	self reconcile.
	self assert: (self replenish: 5 token: 'r2' as: alice) isCommitted.
	self assert: (self lookUp: 'never sent' as: alice) kind equals: #outcomeUnknown.
	self assert: self controlKinds equals: #(106 108) asArray
]

{ #category : #tests }
TesseraReconciledGroupTest >> testWithNoOldVoterTheGroupBeginsFromTheBackup [
	self assert: (self replenish: 5 token: 'r1' as: alice) isCommitted.
	self backUp.
	self assert: (self replenish: 5 token: 'r2' as: alice) isCommitted.
	self restoreReading: #().
	self activate.
	self reconcile.
	self assert: (self replenish: 5 token: 'r1' as: alice) isCommitted.
	self assert: (self replenish: 5 token: 'r2' as: alice) kind equals: #outcomeUnknown
]

{ #category : #tests }
TesseraReconciledGroupTest >> testAnOpenKeyKeepsItsSessionOpen [
	"alice sent two requests more. 'cut off' stands in the log of a leader that was cut off and stopped, and nowhere else: it was never admitted, and the home gets the proof for this one key. 'r2' stalled at the other follower, written and not validated: it is open, and so is every other key of alice's session. bob's is settled."
	| var leader var answer |
	self assert: (self replenish: 5 token: 'r1' as: alice) isCommitted.
	self backUp.
	leader := self leader.
	self fault: { #partition. { { leader } asReadOnlyCopy. (#(1 2 3) reject: [ :each | each = leader ]) asArray asReadOnlyCopy } asReadOnlyCopy } asReadOnlyCopy.
	self assert: (self replenish: 5 token: 'cut off' as: alice) isNil.
	self fault: { #crash. leader } asReadOnlyCopy.
	self runFor: (self minutes: 2).
	self fenceOld.
	self holdNextRequest: #validation for: (self minutes: 11).
	answer := self replenish: 5 token: 'r2' as: alice.
	self assert: answer isNil.
	self recoverReading: #(1 2 3).
	self assert: ((self reportOn: configuration home) at: 3) size equals: 1.
	self beginNew.
	self activate.
	self reconcile.
	self assert: (self lookUp: 'cut off' as: alice) kind equals: #closedSession.
	#('r2' 'never sent') do: [ :each | self assert: (self lookUp: each as: alice) kind equals: #outcomeUnknown ].
	self assert: (self lookUp: 'never sent' as: bob) kind equals: #closedSession.
	self assert: self controlKinds equals: #(106 108 107 107) asArray.
	self reconcile.
	self assert: self controlKinds size equals: 4
]

{ #category : #tests }
TesseraReconciledGroupTest >> testAHomeCreatedAfterTheBackupIsBroughtBack [
	"No backup holds it; its whole history is in the logs of the old voters."
	| further reference |
	self assert: (self replenish: 5 token: 'r1' as: alice) isCommitted.
	self backUp.
	further := self newHomeConfiguration.
	reference := self openHome: further.
	configurations add: further.
	targets add: (RemoteStandIn for: (Smalltalk at: self rootClass) oid: reference oid timeline: 1).
	self assert: (self deliver: #replenish: with: #(3) token: 'n1' as: alice home: 2 at: self leader) isCommitted.
	self restoreReading: #(1 2 3).
	self activate.
	self reconcile.
	self assert: (self deliver: #replenish: with: #(3) token: 'n1' as: alice home: 2 at: self leader) isCommitted.
	self assert: (self deliver: #replenish: with: #(3) token: 'never sent' as: alice home: 2 at: self leader) kind equals: #closedSession.
	self assert: (self deliver: #replenish: with: #(3) token: 'n1' as: (self sessionOf: 'dave') home: 2 at: self leader) result equals: 6
]

{ #category : #tests }
TesseraReconciledGroupTest >> testOldVotersThatCompactedPastTheBackupAreTheImage [
	"The old group took a checkpoint after the backup and dropped its log's prefix, so that the backup and the logs do not meet. The state of an old voter's checkpoint goes further, and the replay begins there."
	self assert: (self replenish: 5 token: 'r1' as: alice) isCommitted.
	self backUp.
	self assert: (self replenish: 5 token: 'r2' as: alice) isCommitted.
	self checkpointAt: self leader.
	self runFor: (self minutes: 1).
	self assert: (self replenish: 5 token: 'r3' as: alice) isCommitted.
	self assert: ((self ask: #bases) allSatisfy: [ :each | (each at: 2) > backup description position first ]).
	self restoreReading: #(1 2 3).
	self assert: reconciliation isWhole.
	self activate.
	self reconcile.
	#('r1' 'r2' 'r3') do: [ :each | self assert: (self replenish: 5 token: each as: alice) isCommitted ].
	self assert: (self lookUp: 'never sent' as: alice) kind equals: #closedSession.
	self assert: (self queryAt: self leader selector: #count with: #()) result equals: 15
]

{ #category : #tests }
TesseraReconciledGroupTest >> testWhatIsFoundLateIsAnsweredAndChangesNothing [
	"T93, T96. The group began from the backup alone and is in service. Then the old voters' directories are found. r2 completed: it is answered with its old receipt, never without LATE beside it, and the count stays. The deployment sees it on its list until somebody has decided."
	| receipt dave var found late key |
	self assert: (self replenish: 5 token: 'r1' as: alice) isCommitted.
	self backUp.
	receipt := (self replenish: 5 token: 'r2' as: alice) receipt.
	self restoreReading: #().
	self activate.
	dave := self sessionOf: 'dave'.
	found := self replenish: 7 token: 'd1' as: dave.
	self assert: { found isCommitted. found lineages asArray } equals: { true. { 2. 2 } }.
	self assert: (self queryAt: self leader selector: #count with: #()) lineages asArray equals: { nil. 2 }.
	self assert: (self replenish: 5 token: 'r2' as: alice) kind equals: #outcomeUnknown.
	self readLater: #(1 2 3).
	self assert: (self reportOn: configuration home) last size = 1 description: 'r2 alone, and nothing that the backup held'.
	self reconcile.
	found := self replenish: 5 token: 'r2' as: alice.
	self assert: { found isCommitted. found receipt. found isLate. found lineages asArray } equals: { true. receipt. true. { 1. 2 } }.
	late := TesseraTce decode: found late.
	key := TesseraTce decode: (self attempt: #replenish: with: #(5) token: 'r2' session: alice attempt: 1) key.
	self assert: { late first. late at: 2. late at: 3. late at: 4. (late at: 5) first } equals: { 51. key. 1. TesseraSha384 digestOf: receipt. 2 }.
	self assert: (self queryAt: self leader selector: #count with: #()) result equals: 12.
	found := self replenish: 5 token: 'r1' as: alice.
	self assert: { found isCommitted. found isLate. found lineages asArray } equals: { true. false. { 1. 2 } }.
	found := self replenish: 7 token: 'd1' as: dave.
	self assert: { found isLate. found lineages asArray } equals: { false. { 2. 2 } }.
	self assert: (self lookUp: 'never sent' as: alice) kind equals: #closedSession.
	self assert: ((self homeOf: self leader) request: #lateReport) observation value size equals: 1.
	((self homeOf: self leader) request: #lateReport) observation value do: [ :each | self assert: { (TesseraTce decode: each first) at: 2. each at: 3. (each at: 4) size. each last } equals: { key. receipt. 0. (self attempt: #replenish: with: #(5) token: 'r2' session: alice attempt: 1) binding } ].
	self runFor: 20000.
	self assertReplicasAgree
]
