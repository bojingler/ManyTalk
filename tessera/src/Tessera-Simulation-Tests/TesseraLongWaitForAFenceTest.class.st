"A restored group whose machines hear nothing of the authority's statement for longer than it takes to retire a session (T_retire, a minute here), and then serve (TESSERA §6.4.3, §6.4.4; TM9's slice 9d). An independent reader found that its leader compacted what it could not know."
Class {
	#name : #TesseraLongWaitForAFenceTest,
	#superclass : #TesseraRestorationCase,
	#category : 'Tessera-Simulation-Tests'
}

{ #category : #running }
TesseraLongWaitForAFenceTest >> configure: aConfiguration [
	^ super configure: (((aConfiguration withTicksOf: 6400000 rateBound: 101 / 100) withRetirementAfter: 60000000 inclusionLag: 12800000) withDispositionsFor: 600000000 bound: 64)
]

{ #category : #tests }
TesseraLongWaitForAFenceTest >> testNothingIsCommittedWhileTheFenceIsAwaited [
	"carol's session was issued after the backup, and its request ran in the old lineage. All old sessions are closed at the authority, which certifies them to every leader that asks."
	| carol |
	self assert: (self replenish: 5 token: 'r1' as: alice) isCommitted.
	self backUp.
	carol := self sessionOf: 'carol'.
	self assert: (self replenish: 5 token: 'r1' as: carol) isCommitted.
	self restore.
	self fault: #(#withholdFences true).
	self runFor: (self minutes: 16).
	self assert: (self ask: #leaders) size equals: 1.
	self assert: (self ask: #committedLog) isEmpty.
	self assert: (self replenish: 5 token: 'r1' as: alice) kind equals: #outcomeUnknown.
	self assert: (self submit: (self attempt: #replenish: with: #(5) token: 'r1' session: alice attempt: 1) at: self leader \\ 3 + 1) kind equals: #redirect.
	self fault: #(#withholdFences false).
	self runFor: 20000.
	self declareBaseline.
	self runFor: (self minutes: 4).
	self assert: self controlKinds equals: #(106 108) asArray.
	{ alice. carol } do: [ :each | self assert: (self replenish: 5 token: 'lost' as: each) kind equals: #outcomeUnknown ].
	self assert: (self replenish: 5 token: 'r1' as: carol) kind equals: #outcomeUnknown.
	self assert: (self replenish: 5 token: 'r1' as: (self sessionOf: 'dave')) isCommitted
]
