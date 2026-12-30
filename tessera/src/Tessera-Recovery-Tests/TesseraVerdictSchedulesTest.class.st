"TesseraVerdicts against what really happened (TESSERA §6.4.4; TM9's slice 9e1): random schedules of three voters (TesseraRaftNodeTest's ground) in which messages arrive in any order or are lost, voters stand for election, stop and start again, compact their logs, lose their lease and get another, stall between a durable write and its validation, and, in half of the schedules, are rebuilt from their peers. At every fifth step the schedule is taken to stop for good there: the three stores are read as they are, once all three and once with each voter and each two of them unread, and judged. The run itself knows what each voter ever held as committed (truth). Never may an entry be shown not committed that was, or committed that was not, and no evidence may be taken for a contradiction; and where all three are read and none was ever rebuilt, everything that was committed is shown so, or lies in a checkpoint, since a voter's store holds its record of eligibility before the voter reports. The same under mechanism 2, with no lease and no record."
Class {
	#name : #TesseraVerdictSchedulesTest,
	#superclass : #TesseraRaftNodeTest,
	#instVars : [ 'fences', 'truth', 'claims', 'counts' ],
	#category : 'Tessera-Recovery-Tests'
}

{ #category : #accessing }
TesseraVerdictSchedulesTest class >> testSelectors [
	"My own; TesseraRaftNodeTest's run there."
	^ super testSelectors select: [ :each | self includesSelector: each ]
]

{ #category : #tests }
TesseraVerdictSchedulesTest >> testNoVerdictContradictsWhatHappened [
	"Under leases: the first half of the schedules without a rebuild, each a judgement of its own."
	self runAll: (1 to: 20) asArray steps: 300 leased: true.
	self assert: (counts at: #committed) > 5000 description: 'only ' , (counts at: #committed) printString , ' entries shown committed'.
	self assert: (counts at: #notCommitted) > 50 description: 'only ' , (counts at: #notCommitted) printString , ' entries shown not committed'.
	self assert: (counts at: #open) > 200 description: 'only ' , (counts at: #open) printString , ' entries left open'
]

{ #category : #tests }
TesseraVerdictSchedulesTest >> testNoVerdictUnderDecommissioningContradictsWhatHappened [
	self runAll: (31 to: 40) asArray steps: 300 leased: false.
	self assert: (counts at: #committed) > 500 description: 'only ' , (counts at: #committed) printString , ' entries shown committed'.
	self assert: (counts at: #notCommitted) > 20 description: 'only ' , (counts at: #notCommitted) printString , ' entries shown not committed'
]

{ #category : #running }
TesseraVerdictSchedulesTest >> runAll: someSeeds steps: aCount leased: aBoolean [
	counts := Dictionary new.
	#(#committed #notCommitted #open) do: [ :each | counts at: each put: 0 ].
	someSeeds withIndexDo: [ :seed :i |
		fences := aBoolean ifTrue: [ Dictionary new ] ifFalse: [ nil ].
		self setUp.
		self run: seed steps: aCount rebuilds: i > (someSeeds size // 2) ]
]

{ #category : #running }
TesseraVerdictSchedulesTest >> run: aSeed steps: aCount rebuilds: aBoolean [
	"One schedule, judged at every fifth step; then all voters up until the group commits again, and what was shown committed held against the log that they agree on."
	| dice incarnations var rebuilt restart |
	dice := TesseraSeededRandom seed: aSeed.
	truth := Dictionary new.
	claims := Dictionary new.
	rebuilt := false.
	incarnations := Dictionary new.
	(1 to: 3) do: [ :id | incarnations at: id put: 1 ].
	restart := [ :id :again |
		down remove: id ifAbsent: [ nil ].
		again value.
		incarnations at: id put: (stores at: id) epoch * 100 + time ].
	1 to: aCount do: [ :step | | id act |
		id := (dice nextBelow: 3) + 1.
		act := dice nextBelow: 100.
		(act < 60 and: [ pending notEmpty ]) ifTrue: [ self deliverOne: (dice nextBelow: pending size) + 1 lost: (dice nextBelow: 10) = 0 ].
		(act >= 60 and: [ act < 65 and: [ (down includes: id) not ] ]) ifTrue: [ self timeout: id ].
		(act >= 65 and: [ act < 82 and: [ (down includes: id) not ] ]) ifTrue: [ self propose: (ByteArray withAll: { aSeed \\ 256. step \\ 256 }) at: id ].
		(act >= 82 and: [ act < 85 and: [ down isEmpty ] ]) ifTrue: [ down add: id ].
		(act >= 85 and: [ act < 88 and: [ down includes: id ] ]) ifTrue: [ restart value: id value: [ self restart: id ] ].
		(act >= 88 and: [ act < 90 and: [ aBoolean and: [ ((1 to: 3) reject: [ :each | each = id ]) allSatisfy: [ :each | (stores at: each) isRestoring not ] ] ] ]) ifTrue: [
			restart value: id value: [ self rebuild: id ].
			rebuilt := true ].
		(act >= 90 and: [ act < 92 and: [ (down includes: id) not and: [ (nodes at: id) commitIndex > (stores at: id) base ] ] ]) ifTrue: [
			(stores at: id) putCheckpoint: #[1 2 3] home: 2 cut: (nodes at: id) commitIndex by: (incarnations at: id).
			(stores at: id) compactThrough: (nodes at: id) commitIndex by: (incarnations at: id) ].
		(act >= 92 and: [ fences notNil and: [ (down includes: id) not ] ]) ifTrue: [ self disturb: id by: act ].
		self noteTruth.
		step \\ 5 = 0 ifTrue: [ self judgeAt: 'seed ' , aSeed printString , ', step ' , step printString whole: rebuilt not ] ].
	down copy do: [ :id | restart value: id value: [ self restart: id ] ].
	fences ifNotNil: [ (1 to: 3) do: [ :id |
		(fences at: id) live: true.
		(nodes at: id) deferValidation: false ] ].
	1 to: 40 do: [ :round |
		self timeout: round \\ 3 + 1.
		self deliverAll.
		(1 to: 3) do: [ :id | (nodes at: id) isLeader ifTrue: [ self propose: #[1] at: id ] ].
		self deliverAll.
		self noteTruth ].
	claims keysAndValuesDo: [ :index :shown |
		self assert: (truth at: index ifAbsent: [ nil ]) = shown first description: shown last , ': entry ' , index printString , ' was shown committed in term ' , shown first printString , ' and is not' ]
]

{ #category : #running }
TesseraVerdictSchedulesTest >> disturb: anId by: anAct [
	"A lease that runs out or is granted anew; a validation that stalls or goes on."
	anAct < 94 ifTrue: [ ^ (fences at: anId) live: false ].
	anAct < 96 ifTrue: [
		(fences at: anId) live: true.
		^ (nodes at: anId) revalidate ].
	anAct < 98 ifTrue: [ ^ (nodes at: anId) deferValidation: true ].
	(nodes at: anId) deferValidation: false.
	(nodes at: anId) revalidate
]

{ #category : #running }
TesseraVerdictSchedulesTest >> nodeAt: anId incarnation: anIncarnation [
	"Under leases a voter with a fence of its own, live, given anew to every incarnation."
	| node |
	node := super nodeAt: anId incarnation: anIncarnation.
	fences ifNotNil: [
		fences at: anId put: TesseraFenceStub live.
		node fence: (fences at: anId) ].
	^ node
]

{ #category : #judging }
TesseraVerdictSchedulesTest >> noteTruth [
	"Enter in truth, the term by index, what each voter that is up has as committed."
	(1 to: 3) do: [ :id | | node store |
		node := nodes at: id.
		store := stores at: id.
		(down includes: id) ifFalse: [
			(store base max: 1) to: node commitIndex do: [ :index |
				(truth includesKey: index) ifFalse: [ truth at: index put: (store termAt: index) ] ] ] ]
]

{ #category : #judging }
TesseraVerdictSchedulesTest >> judgeAt: aPlace whole: aBoolean [
	"The three stores as they are, read by every set of one to three voters; aBoolean where none was ever rebuilt. An index that a voter compacted is shown committed, and which entry stood there only where a log that is shown so still holds it: a voter that fell behind may hold it, or one that was replaced."
	| read |
	read := (1 to: 3) collect: [ :id | TesseraRetainedVoter node: id store: (stores at: id) ].
	1 to: 7 do: [ :mask | | voters verdicts |
		voters := ((1 to: 3) collect: [ :id | (mask bitAt: id) = 1 ifTrue: [ read at: id ] ifFalse: [ TesseraRetainedVoter node: id unread: #notRetained ] ]) asArray.
		verdicts := TesseraVerdicts of: voters mechanism: (fences ifNil: [ 2 ] ifNotNil: [ 3 ]).
		self check: verdicts at: aPlace , ', read ' , mask printString.
		(mask = 7 and: [ aBoolean ]) ifTrue: [
			truth keysAndValuesDo: [ :index :term |
				self assert: (index <= verdicts committedThrough and: [ (voters anySatisfy: [ :each | each coveredThrough >= index ]) or: [ (verdicts verdictAt: index term: term) = #committed ] ]) description: aPlace , ': the committed entry ' , index printString , ' is not shown so by all three' ] ] ]
]

{ #category : #judging }
TesseraVerdictSchedulesTest >> check: someVerdicts at: aPlace [
	someVerdicts voters do: [ :voter |
		voter base + 1 to: voter lastIndex do: [ :index | | term verdict |
			term := voter termAt: index.
			verdict := someVerdicts verdictAt: index term: term.
			counts at: verdict put: (counts at: verdict) + 1.
			verdict = #committed ifTrue: [ claims at: index put: { term. aPlace } ].
			verdict = #notCommitted ifTrue: [ self assert: (truth at: index ifAbsent: [ nil ]) ~= term description: aPlace , ': entry ' , index printString , ' of term ' , term printString , ' was committed and is shown not to be' ] ] ]
]
