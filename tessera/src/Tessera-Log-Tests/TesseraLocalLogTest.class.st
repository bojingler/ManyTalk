"TesseraLocalLog, a group's log as one replica in memory, against TESSERA §2.1 and §2.2; each test spawns its own log actor."
Class {
	#name : #TesseraLocalLogTest,
	#superclass : #TestCase,
	#category : 'Tessera-Log-Tests'
}

{ #category : #fixtures }
TesseraLocalLogTest >> ask: aLog to: aSelector with: someArguments [
	^ (aLog request: aSelector withArguments: someArguments) observation value
]

{ #category : #fixtures }
TesseraLocalLogTest >> newLog [
	"A log whose first term has begun, as a home's readiness begins it (§2.1)."
	| log |
	log := (Actor spawn: TesseraLocalLog with: (ActorSpec build: [ :spec | spec name: 'tessera log'; arguments: 'group-3' utf8Encoded ])) reference.
	self ask: log to: #beginTerm with: #().
	^ log
]

{ #category : #fixtures }
TesseraLocalLogTest >> propose: someBytes to: aLog [
	^ self ask: aLog to: #propose:home:payload: with: { #mutationCompletion. 7. someBytes }
]

{ #category : #tests }
TesseraLocalLogTest >> testADamagedEntryStopsTheReplica [
	| log |
	log := self newLog.
	self propose: #[1] to: log.
	self propose: #[2] to: log.
	self ask: log to: #damageEntry:payload: with: { 2. #[99] }.
	self should: [ self ask: log to: #entriesFrom: with: #(1) ] raise: TesseraLogFault.
	self assert: (self ask: log to: #isStopped with: #()).
	self should: [ self propose: #[3] to: log ] raise: TesseraLogFault.
	self should: [ self ask: log to: #committedIndex with: #() ] raise: TesseraLogFault
]

{ #category : #tests }
TesseraLocalLogTest >> testEveryEntryCarriesItsChecksum [
	| log entry |
	log := self newLog.
	self propose: #[42] to: log.
	entry := (self ask: log to: #entriesFrom: with: #(1)) first.
	self assert: entry isIntact.
	self assert: entry checksum size equals: 16.
	self assert: entry checksum = ((TesseraSha384 digestOf: (TesseraTce encode: { 'group-3' utf8Encoded. 1. 1. 7. 1. #[42] })) copyFrom: 1 to: 16)
]

{ #category : #tests }
TesseraLocalLogTest >> testProposalsCommitInOrder [
	| log entries |
	log := self newLog.
	self assert: (self propose: #[1] to: log) equals: #(1 1) asArray.
	self assert: (self propose: #[2] to: log) equals: #(2 1) asArray.
	self assert: (self propose: #[3] to: log) equals: #(3 1) asArray.
	self assert: (self ask: log to: #committedIndex with: #()) equals: 3.
	entries := self ask: log to: #entriesFrom: with: #(2).
	self assert: (entries collect: [ :entry | entry payload ]) asArray equals: { #[2]. #[3] }.
	self assert: (entries allSatisfy: [ :entry | entry home = 7 and: [ entry type = #mutationCompletion ] ])
]

{ #category : #tests }
TesseraLocalLogTest >> testEachEntryCarriesTheTermItWasProposedIn [
	"§2.1: a new term begins with each new leader, a restart of one included; an entry carries the term it was proposed in, and the terms only grow."
	| log |
	log := self newLog.
	self assert: (self propose: #[1] to: log) equals: #(1 1) asArray.
	self assert: (self ask: log to: #beginTerm with: #()) equals: 2.
	self assert: (self propose: #[2] to: log) equals: #(2 2) asArray.
	self assert: ((self ask: log to: #entriesFrom: with: #(1)) collect: [ :entry | entry term ]) asArray equals: #(1 2) asArray
]
