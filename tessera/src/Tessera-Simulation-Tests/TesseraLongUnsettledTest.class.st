"One key of the old lineage that stays unsettled while the new one goes on for long (TESSERA §7.6 L2741, L2706; §1.5; TM9's slice 9h). T_retire, a day, is scaled to a minute, and certification to two."
Class {
	#name : #TesseraLongUnsettledTest,
	#superclass : #TesseraRestorationCase,
	#category : 'Tessera-Simulation-Tests'
}

{ #category : #running }
TesseraLongUnsettledTest >> configure: aConfiguration [
	^ (((super configure: aConfiguration) withTicksOf: 6400000 rateBound: 101 / 100) withRetirementAfter: 60000000 inclusionLag: 12800000) withCertificationEvery: 120000000 count: 3
]

{ #category : #helpers }
TesseraLongUnsettledTest >> closeAtTheAuthority: aSession [
	^ (authority request: #closeSession:requestedBy: with: aSession session with: aSession caller) observation value
]

{ #category : #tests }
TesseraLongUnsettledTest >> testAnOldKeyIsSettledAfterManyNewSessionsWereCompacted [
	"r2 is of after the backup, and the old voters stop soon after it, before its result is discarded (TesseraEndedRequestsTest has the other case). Alice's session is closed with r2 unsettled. Eight sessions of the new lineage do their work, are closed and compacted meanwhile, and alice's is not. Then the old voters are read: they still show r2, which is answered as carried out late, and any other key of alice as one that never ran. r2 stays on the list until a person has decided about it, and with that her session is compacted as well."
	| kinds later found |
	self assert: (self replenish: 5 token: 'r1' as: alice) isCommitted description: 'r1'.
	self backUp.
	self assert: (self replenish: 5 token: 'r2' as: alice) isCommitted description: 'r2'.
	self runFor: 20000.
	#(1 2 3) do: [ :each | self fault: { #crash. each } asReadOnlyCopy ].
	self restoreReading: #().
	self activate.
	self closeAtTheAuthority: alice.
	later := (1 to: 8) collect: [ :i | | session |
		session := self sessionOf: 'dave'.
		self assert: (self replenish: 1 token: 'd' as: session) isCommitted description: 'session ' , i printString.
		self closeAtTheAuthority: session.
		session ].
	self runFor: (self minutes: 12).
	kinds := [ :sessions :token | (sessions collect: [ :each | (self lookUp: token as: each) kind ]) asSet asArray ].
	self assert: (kinds value: later value: 'd') equals: { #sessionRetired }.
	self assert: { (self lookUp: 'r2' as: alice) kind. (self lookUp: 'never' as: alice) kind } equals: { #outcomeUnknown. #outcomeUnknown }.
	self readLater: #(1 2 3).
	self reconcile.
	found := self lookUp: 'r2' as: alice.
	self assert: found isLate description: found printString.
	self assert: (self lookUp: 'never' as: alice) kind equals: #closedSession.
	self runFor: (self minutes: 12).
	self assert: (self lookUp: 'r2' as: alice) isLate description: 'it stays until a person has decided about it'.
	(world request: #order:by: withArguments: { 1. TesseraTce encode: { 2. (self attempt: #replenish: with: #(5) token: 'r2' session: alice attempt: 1) key. TesseraSha384 digestOf: 'done again' utf8Encoded } }) observation value.
	self runFor: (self minutes: 12).
	self assert: { (self lookUp: 'r2' as: alice) kind. (self lookUp: 'never' as: alice) kind } equals: { #sessionRetired. #sessionRetired }
]
