"§7.6 L2703, 'the same revision twice' (TESSERA §6.4.1; TM9's slice 9d): the old lineage registered an effect at a revision after the backup, and the restored home commits another effect at the same revision. The two have identifiers of their own, from two allocation incarnations. The identifier that orders dispatches is not defined across a restoration, so that the restored home registers and dispatches nothing: its items stay pending, what the backup held among them."
Class {
	#name : #TesseraSameRevisionTwiceTest,
	#superclass : #TesseraRestorationCase,
	#category : 'Tessera-Simulation-Tests'
}

{ #category : #running }
TesseraSameRevisionTwiceTest >> configure: aConfiguration [
	^ super configure: (aConfiguration withDispatchMode: #nonProduction)
]

{ #category : #running }
TesseraSameRevisionTwiceTest >> prepareWorld [
	super prepareWorld.
	(world request: #useDispatch:seed: withArguments: { #idempotent. self seed } asReadOnlyCopy) observation value
]

{ #category : #helpers }
TesseraSameRevisionTwiceTest >> sell: aToken as: aSession [
	"{ the sale's revision. its effect ID }."
	| response |
	response := self submit: (self attempt: #sellOneFor: with: { aToken } token: aToken session: aSession attempt: 1) at: self leader.
	self assert: response isCommitted.
	^ { response revision. ((TesseraTce decode: response receipt) last first) last }
]

{ #category : #helpers }
TesseraSameRevisionTwiceTest >> journalRecordOf: anEffectId [
	^ (world request: #journalRecordOf: with: anEffectId) observation value first
]

{ #category : #tests }
TesseraSameRevisionTwiceTest >> testTwoEffectsOfOneRevisionStayApart [
	| before old dave var sold var pair |
	self assert: (self replenish: 90 token: 'stock' as: alice) isCommitted.
	before := self sell: 'before' as: alice.
	self backUp.
	old := (1 to: 12) collect: [ :i | self sell: 'old' , i printString as: alice ].
	self assert: (old allSatisfy: [ :each | (self journalRecordOf: each last) = #acknowledged ]).
	self restore.
	self activate.
	dave := self sessionOf: 'dave'.
	sold := OrderedCollection new.
	pair := nil.
	[ pair isNil and: [ sold size < 24 ] ] whileTrue: [
		sold add: (self sell: 'new' , sold size printString as: dave).
		pair := old detect: [ :each | each first = sold last first ] ifNone: [ nil ] ].
	self assert: pair notNil description: 'no revision came twice: ' , (old collect: [ :each | each first ]) asArray printString , ' and ' , (sold collect: [ :each | each first ]) asArray printString.
	self deny: pair last = sold last last.
	self assert: ((old , sold asArray) collect: [ :each | each last ]) asSet size equals: 12 + sold size.
	self runFor: (self minutes: 2).
	sold do: [ :each | self assert: (self journalRecordOf: each last) equals: #unknown ].
	self assert: (((self ask: #committedLog) select: [ :each | each type = #outboxControl ]) isEmpty).
	self assert: ((self outboxAt: self leader) select: [ :each | sold anySatisfy: [ :one | one last = each first ] ]) size equals: sold size.
	self inOld: [ self assert: { self journalRecordOf: pair last. self journalRecordOf: before last. self journalRecordOf: sold last last } equals: { #acknowledged. #acknowledged. #unknown } ].
	self assert: (self journalRecordOf: before last) equals: #unknown
]

{ #category : #tests }
TesseraSameRevisionTwiceTest >> testAnEffectKeepsItsTransitionInTheThirdLineage [
	"Lineage 2 begins from the backup and enqueues an effect; lineage 3 begins from the same backup and from what lineage 2's voters show. The effect's item names the log in which it was committed, as before: the journal knows it by its digest."
	| dave sold item |
	self assert: (self replenish: 90 token: 'stock' as: alice) isCommitted.
	self backUp.
	self assert: backup entries notEmpty.
	self restore.
	self activate.
	dave := self sessionOf: 'dave'.
	sold := self sell: 'b1' as: dave.
	self runFor: 20000.
	item := ((self outboxAt: self leader) detect: [ :each | each first = sold last ]) last.
	self restoreReading: #(1 2 3).
	self assert: reconciliation isWhole.
	self activate.
	self assert: ((self outboxAt: self leader) detect: [ :each | each first = sold last ]) last equals: item
]
