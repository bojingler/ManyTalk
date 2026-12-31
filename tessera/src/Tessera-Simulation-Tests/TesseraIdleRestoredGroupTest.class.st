"A restored group that nobody asks for anything, with an inclusion lag bound of four minutes (TESSERA §1.5, §6.4.4; TM9)."
Class {
	#name : #TesseraIdleRestoredGroupTest,
	#superclass : #TesseraRestorationCase,
	#instVars : [ 'retires' ],
	#category : 'Tessera-Simulation-Tests'
}

{ #category : #running }
TesseraIdleRestoredGroupTest >> configure: aConfiguration [
	^ (super configure: aConfiguration) withRetirementAfter: (retires == true ifTrue: [ 60000000 ] ifFalse: [ 86400000000 ]) inclusionLag: 240000000
]

{ #category : #tests }
TesseraIdleRestoredGroupTest >> testAFindingInAnIdleHomeIsIncluded [
	"The restored home has been idle, with everything included, when the old voters are found, and nobody asks it for anything afterwards: r2 is recorded, and included within the bound (§1.5 L812), or its retirement's delay would never begin."
	| waits before |
	waits := [ ((self homeOf: self leader) request: #awaitsInclusion) observation value ].
	self assert: (self replenish: 5 token: 'r1' as: alice) isCommitted.
	self backUp.
	self assert: (self replenish: 5 token: 'r2' as: alice) isCommitted.
	self restoreReading: #().
	self activate.
	self assert: (self replenish: 5 token: 'd1' as: (self sessionOf: 'dave')) isCommitted.
	self runFor: (self minutes: 12).
	before := waits value.
	self readLater: #(1 2 3).
	self reconcile.
	self assert: { before. waits value. (self replenish: 5 token: 'r2' as: alice) isLate } equals: { false. true. true }.
	self runFor: (self minutes: 12).
	self assert: waits value not description: 'r2 still waits after three times the bound'
]

{ #category : #tests }
TesseraIdleRestoredGroupTest >> testADiscardedResultKeepsItsOwnSessionOpen [
	"T_retire (a minute here, a day in the profile) passed in the old group after its backup: r2's result was discarded, and its log entry went with a compacted prefix. The checkpoint still names the keys of each session, so that alice's stays open and bob's is settled."
	| content retired named runs |
	retires := true.
	self setUp.
	self assert: (self replenish: 5 token: 'r1' as: alice) isCommitted.
	self backUp.
	self assert: (self replenish: 5 token: 'r2' as: alice) isCommitted.
	self runFor: (self minutes: 12).
	self checkpointAt: self leader.
	self runFor: (self minutes: 1).
	self restoreReading: #().
	self activate.
	self readLater: #(1 2 3).
	self assert: reconciliation isWhole.
	content := TesseraTce decode: reconciliation recovered copies first last.
	retired := ((content at: 17) collect: [ :each | each first ]) asArray.
	named := (content at: 20) inject: #() asArray into: [ :all :each | all , each last asArray ].
	self assert: retired size equals: 2.
	self assert: (retired allSatisfy: [ :each | named includes: each ]) description: 'the checkpoint names the session of every discarded result'.
	runs := TesseraIdRuns fromRuns: ((self reportOn: 1) at: 2).
	self assert: ((content at: 20) collect: [ :each | runs includes: each first ]) asArray equals: { false }.
	self assert: (runs includes: ((TesseraTce decode: (self attempt: #replenish: with: #(5) token: 'x' session: bob attempt: 1) key) at: 5))
]
