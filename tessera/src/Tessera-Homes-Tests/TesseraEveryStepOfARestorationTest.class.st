"The search of TesseraEveryStepTest in the work of a home that was restored from a backup (TESSERA §6.4.3, §6.4.4): its fence, its baseline, and what a reconciliation settles, finds and decides. My home is the one that TesseraHomeUnderAFenceTest prepares."
Class {
	#name : #TesseraEveryStepOfARestorationTest,
	#superclass : #TesseraEveryStepTest,
	#instVars : [ 'fixture', 'last', 'decided', 'word' ],
	#category : 'Tessera-Homes-Tests'
}

{ #category : #running }
TesseraEveryStepOfARestorationTest >> setUp [
	fixture := TesseraHomeUnderAFenceTest new.
	fixture setUp.
	word := nil.
	self take
]

{ #category : #running }
TesseraEveryStepOfARestorationTest >> take [
	authority := fixture instVarNamed: 'authority'.
	log := fixture instVarNamed: 'log'.
	home := fixture instVarNamed: 'home'.
	configuration := fixture instVarNamed: 'configuration'.
	rootRef := fixture instVarNamed: 'rootRef'
]

{ #category : #running }
TesseraEveryStepOfARestorationTest >> kinds [
	^ #(#lead #end)
]

{ #category : #running }
TesseraEveryStepOfARestorationTest >> look [
	^ #()
]

{ #category : #running }
TesseraEveryStepOfARestorationTest >> expectedErrors [
	"A home refuses what its state contradicts."
	^ super expectedErrors , #(#TesseraTrustRefused)
]

{ #category : #running }
TesseraEveryStepOfARestorationTest >> beginLastSession [
	last := fixture sessionOf: 'last'.
	self tell: first all: { self fence. self baseline }
]

{ #category : #running }
TesseraEveryStepOfARestorationTest >> submitLast [
	^ self ask: first to: #submit: with: (fixture attempt: #stock:count: with: { 'last'. 1 } token: 'last' as: last)
]

{ #category : #judging }
TesseraEveryStepOfARestorationTest >> whatIsWrong [
	decided := Set new.
	^ super whatIsWrong
]

{ #category : #judging }
TesseraEveryStepOfARestorationTest >> whyNot: anEntry before: aReplica [
	"RCN [107, home, lineage, kind, issuer, content, evidence]: no proof that a key never ran stands beside a finding that it did, neither for the key (kind 1) nor for its whole session (kind 2); a finding is recorded once (kind 3), and decided once (kind 4)."
	| kind content known |
	anEntry first = 107 ifFalse: [ ^ super whyNot: anEntry before: aReplica ].
	kind := anEntry at: 4.
	content := anEntry at: 6.
	known := [ :digest | (aReplica records: digest) or: [ (aReplica recovery lateOf: digest) notNil ] ].
	kind = 1 ifTrue: [ ^ (known value: content last) ifTrue: [ 'a proof that a key never ran, beside a finding that it did' ] ifFalse: [ nil ] ].
	kind = 2 ifTrue: [ ^ self whyNotSettle: content before: aReplica ].
	kind = 3 ifTrue: [ ^ (known value: (TesseraRecords digestOf: content first)) ifTrue: [ 'a second finding of one key' ] ifFalse: [ nil ] ].
	(decided includes: (TesseraTce encode: content)) ifTrue: [ ^ 'a second decision about a finding' ].
	decided add: (TesseraTce encode: content).
	^ nil
]

{ #category : #judging }
TesseraEveryStepOfARestorationTest >> whyNotSettle: someRuns before: aReplica [
	"No report of mine names a key of the session that it settles."
	^ (aReplica lateReport anySatisfy: [ :row | | session |
		session := ((TesseraTce decode: row first) at: 2) at: 5.
		someRuns anySatisfy: [ :run | session between: run first and: run last ] ])
			ifTrue: [ 'a session settled as if nothing of it ran, beside a finding that something did' ]
			ifFalse: [ nil ]
]

{ #category : #work }
TesseraEveryStepOfARestorationTest >> fence [
	^ { #installFence:. { fixture instVarNamed: 'fence' } }
]

{ #category : #work }
TesseraEveryStepOfARestorationTest >> baseline [
	"The identity authority says it once."
	word ifNil: [ word := fixture inService ].
	^ { #declareBaseline:. { word } }
]

{ #category : #work }
TesseraEveryStepOfARestorationTest >> serve [
	self tell: home all: { self fence. self baseline }
]

{ #category : #work }
TesseraEveryStepOfARestorationTest >> carol [
	^ fixture instVarNamed: 'carol'
]

{ #category : #work }
TesseraEveryStepOfARestorationTest >> order: aStructure [
	^ { #carryOut:. { TesseraTce encode: aStructure } }
]

{ #category : #work }
TesseraEveryStepOfARestorationTest >> report: someRuns keys: someKeys findings: someFindings [
	^ self order: { 1. { 1. someRuns. someKeys. fixture evidence. someFindings. #() } }
]

{ #category : #work }
TesseraEveryStepOfARestorationTest >> finding [
	^ fixture findingOf: #ship:of: with: { 2. 'widget' } token: 'order' as: self carol
]

{ #category : #work }
TesseraEveryStepOfARestorationTest >> found [
	^ { #recordLate:issuedIn:evidence:. { self finding. 1. fixture evidence } }
]

{ #category : #tests }
TesseraEveryStepOfARestorationTest >> testTheFence [
	self everyStepFrom: [ ] before: [ #() ] turns: [ { self fence } ] others: [ { self fence } ]
]

{ #category : #tests }
TesseraEveryStepOfARestorationTest >> testTheBaseline [
	self
		everyStepFrom: [ self tell: home all: { self fence } ]
		before: [ #() ]
		turns: [ { self baseline } ]
		others: [ { self baseline } ]
]

{ #category : #tests }
TesseraEveryStepOfARestorationTest >> testASessionThatIsSettled [
	"Another leader learns meanwhile, from another report, that something ran under it."
	self
		everyStepFrom: [ self serve ]
		before: [ #() ]
		turns: [ { self report: { { self carol last. self carol last } } keys: #() findings: #() } ]
		others: [ { self found } ]
]

{ #category : #tests }
TesseraEveryStepOfARestorationTest >> testAKeyThatNeverRan [
	self
		everyStepFrom: [ self serve ]
		before: [ #() ]
		turns: [ { self report: #() keys: { fixture key: 'order' as: self carol } findings: #() } ]
		others: [ { self found } ]
]

{ #category : #tests }
TesseraEveryStepOfARestorationTest >> testAFinding [
	"Another leader records it too, or has a proof that the key never ran."
	{ [ { self found } ]. [ { self report: #() keys: { fixture key: 'order' as: self carol } findings: #() } ] } do: [ :others |
		self
			everyStepFrom: [ self serve ]
			before: [ #() ]
			turns: [ { self report: #() keys: #() findings: { self finding } } ]
			others: others ]
]

{ #category : #tests }
TesseraEveryStepOfARestorationTest >> testADecisionAboutAFinding [
	self
		everyStepFrom: [
			self serve.
			self tell: home all: { self found } ]
		before: [ #() ]
		turns: [ { self order: { 2. fixture key: 'order' as: self carol. fixture evidence } } ]
		others: [ { { #decideLate:evidence:. { fixture key: 'order' as: self carol. TesseraSha384 digestOf: #[9] } } } ]
]

{ #category : #tests }
TesseraEveryStepOfARestorationTest >> testARequestAtARestoredHome [
	"Of a session that the backup does not know whole, and of one of the new lineage."
	self
		everyStepFrom: [ self serve ]
		before: [ #() ]
		turns: [ { { #submit:. { fixture attempt: #reserve:of: with: { 2. 'widget' } token: 't' as: (fixture instVarNamed: 'dave') } } } ]
		others: [ { { #submit:. { fixture attempt: #reserve:of: with: { 2. 'widget' } token: 't' as: (fixture instVarNamed: 'dave') } }. self found } ]
]
