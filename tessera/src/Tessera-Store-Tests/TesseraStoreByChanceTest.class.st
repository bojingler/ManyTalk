"One voter's file store under operations drawn by chance, those that a Raft voter makes beside a committed log (line, the term of each entry): appending, validating, truncating, compacting, installing a leader's checkpoints, a new term, a rebuild. The process ends in one change of the disk or another (TesseraFailingDisk), also while the store opens again, and now and then the power fails. After each end the store opens; its log holds all that was validated of the committed line; its record of eligibility names only what was validated or is committed; its commit position is not above what is known, nor below what was recorded; and its term never fell. By an independent reader of TM9's first slices, who found nothing with it; without the repair of a checkpoint that ends at the eligible entry it finds that fault."
Class {
	#name : #TesseraStoreByChanceTest,
	#superclass : #TestCase,
	#instVars : [ 'disk', 'store', 'line', 'dice', 'known', 'valid', 'recorded', 'term', 'vote', 'said', 'ends' ],
	#category : 'Tessera-Store-Tests'
}

{ #category : #helpers }
TesseraStoreByChanceTest >> entry: anIndex term: aTerm [
	^ TesseraLogEntry group: #[7 7] term: aTerm index: anIndex home: 2 type: #noOp payload: (ByteArray withAll: { anIndex. aTerm. 1 })
]

{ #category : #helpers }
TesseraStoreByChanceTest >> openStore [
	| opened |
	opened := TesseraFileStore node: 1 disk: disk prefix: 'raft' segmentBytes: 330 quota: 1000000.
	opened homes: #(2 3).
	^ opened
]

{ #category : #helpers }
TesseraStoreByChanceTest >> aligned [
	"The last index through which the store's log is the committed line's."
	| var last |
	last := store base.
	[ last < store lastIndex and: [ (store termAt: last + 1) = (line at: last + 1) ] ] whileTrue: [ last := last + 1 ].
	^ last
]

{ #category : #helpers }
TesseraStoreByChanceTest >> copyOf: aHome cut: aCut [
	| bytes |
	bytes := ByteArray withAll: { aHome. aCut. line at: aCut }.
	^ { aHome. aCut. (TesseraSha384 digestOf: bytes) copyFrom: 1 to: 16. bytes }
]

{ #category : #operations }
TesseraStoreByChanceTest >> validate [
	| last |
	last := store lastIndex.
	said add: 'validate ' , last printString , ' known ' , known printString.
	known := known max: (self aligned min: known + (dice nextBelow: 4)).
	valid := (store base + 1 to: last) inject: Dictionary new into: [ :all :i | all at: i put: (store termAt: i). all ].
	store recordEligibility: { last. store lastTerm. store termAndVote first. store termAndVote last } committed: (known min: last) by: #w.
	recorded := recorded max: (known min: last)
]

{ #category : #operations }
TesseraStoreByChanceTest >> operate [
	| op last same |
	op := dice nextBelow: 100.
	last := store lastIndex.
	same := self aligned.
	op < 30 ifTrue: [ | next aTerm |
		last >= 60 ifTrue: [ ^ self ].
		next := last + 1.
		aTerm := (same = last and: [ (dice nextBelow: 10) < 7 ]) ifTrue: [ line at: next ] ifFalse: [ (store lastTerm max: 1) + (dice nextBelow: 2) max: 1 ].
		aTerm < store lastTerm ifTrue: [ ^ self ].
		(same < last and: [ aTerm = (line at: next) ]) ifTrue: [ ^ self ].
		said add: 'append ' , next printString , '.' , aTerm printString.
		term < aTerm ifTrue: [
			store setTerm: aTerm vote: 2 by: #w.
			term := aTerm.
			vote := 2 ].
		store append: (self entry: next term: aTerm) acceptedIn: term by: #w.
		^ (dice nextBelow: 3) > 0 ifTrue: [ self validate ] ].
	op < 45 ifTrue: [ ^ self validate ].
	op < 55 ifTrue: [
		same < last ifFalse: [ ^ self ].
		said add: 'truncate ' , (same + 1) printString.
		store truncateFrom: same + 1 by: #w.
		valid := valid keys inject: Dictionary new into: [ :all :i | i <= same ifTrue: [ all at: i put: (valid at: i) ]. all ].
		store append: (self entry: same + 1 term: (line at: same + 1)) acceptedIn: (term max: (line at: same + 1)) by: #w.
		^ (dice nextBelow: 2) = 0 ifTrue: [ self validate ] ].
	op < 72 ifTrue: [ | cut home |
		known > store base ifFalse: [ ^ self ].
		cut := known min: same.
		cut > store base ifFalse: [ ^ self ].
		home := 2 + (dice nextBelow: 2).
		said add: 'compact ' , cut printString.
		store putCheckpoint: (self copyOf: home cut: cut) last home: home cut: cut by: #w.
		(dice nextBelow: 3) > 0 ifTrue: [ store putCheckpoint: (self copyOf: 5 - home cut: cut) last home: 5 - home cut: cut by: #w ].
		store compactThrough: cut home: home by: #w.
		^ self ].
	op < 92 ifTrue: [ | cut |
		cut := (dice nextBelow: 2) = 0 ifTrue: [ last ] ifFalse: [ last - 3 + (dice nextBelow: 8) ].
		(cut > (known max: store base) and: [ cut <= 60 ]) ifFalse: [ ^ self ].
		said add: 'install ' , cut printString , '.' , (line at: cut) printString.
		store installSnapshot: { self copyOf: 2 cut: cut + (dice nextBelow: 2). self copyOf: 3 cut: cut + (dice nextBelow: 2) } cut: cut term: (line at: cut) by: #w.
		known := cut.
		^ (dice nextBelow: 2) = 0 ifTrue: [ self validate ] ].
	op < 97 ifTrue: [
		said add: 'term ' , (term + 1) printString.
		store setTerm: term + 1 vote: 3 by: #w.
		term := term + 1.
		vote := 3.
		^ self ].
	said add: 'rebuild'.
	store rebuild.
	self forget.
	store attach: #w.
	store endRestoring: #w.
	said add: 'restored'
]

{ #category : #operations }
TesseraStoreByChanceTest >> forget [
	recorded := 0.
	valid := Dictionary new.
	known := 0
]

{ #category : #operations }
TesseraStoreByChanceTest >> makeOlder [
	"Now and then the record of eligibility is one of a version before TM9: four fields."
	| size held |
	(dice nextBelow: 3) = 0 ifFalse: [ ^ self ].
	size := disk sizeOf: 'raft/eligible'.
	size isNil ifTrue: [ ^ self ].
	held := TesseraFileStore eligibilityOfRecord: (disk read: 'raft/eligible' from: 0 count: size).
	held isNil ifTrue: [ ^ self ].
	disk replace: 'raft/eligible' bytes: (TesseraFileStore recordOf: (TesseraFileStore bodyOfEligibility: (held copyFrom: 1 to: 4) committed: 0)).
	recorded := 0
]

{ #category : #checks }
TesseraStoreByChanceTest >> check: aPlace [
	| held oldTerm |
	self deny: store isStopped description: aPlace , ': ' , (store fault ifNil: [ '' ]).
	(store isRestoring and: [ said last = 'rebuild' ]) ifTrue: [ self forget ].
	oldTerm := store termAndVote first.
	self assert: oldTerm >= term description: aPlace , ': the term fell'.
	held := store eligibility.
	valid keysAndValuesDo: [ :i :t |
		(t = (line at: i) and: [ store isRestoring not ]) ifTrue: [
			self assert: (i <= store base or: [ i <= store lastIndex and: [ (store termAt: i) = t ] ]) description: aPlace , ': entry ' , i printString , ' of the committed line was validated and is gone' ] ].
	(held isNil or: [ held first < store base and: [ aPlace endsWith: ' ' ] ]) ifFalse: [
		self assert: (held first between: store base and: store lastIndex) description: aPlace , ': eligible ' , held printString.
		self assert: (store termAt: held first) = (held at: 2) description: aPlace , ': eligible in another term'.
		store base + 1 to: held first do: [ :i |
			self assert: ((valid at: i ifAbsent: [ nil ]) = (store termAt: i)) description: aPlace , ': entry ' , i printString , ' is eligible and was never validated' ] ].
	self assert: store commitPosition <= (known max: store base) description: aPlace , ': committed ' , store commitPosition printString , ' known ' , known printString.
	store isRestoring ifFalse: [ self assert: store commitPosition >= recorded description: aPlace , ': committed ' , store commitPosition printString , ' where ' , recorded printString , ' was recorded' ].
	self assert: (store base = 0 or: [ (store termAt: store base) = (line at: store base) ]) description: aPlace , ': the base has another term'.
	self assert: store commitPosition <= self aligned description: aPlace , ': committed beyond the line'
]

{ #category : #running }
TesseraStoreByChanceTest >> isEnd: anError [
	^ (anError messageText ifNil: [ '' ]) startsWith: 'the process ended'
]

{ #category : #running }
TesseraStoreByChanceTest >> arm: aBound [
	disk endAfter: (dice nextBelow: aBound) mode: (#(#before #within #after) at: (dice nextBelow: 3) + 1) part: (dice nextBelow: 100)
]

{ #category : #running }
TesseraStoreByChanceTest >> disarm [
	disk endAfter: nil mode: #before part: 0.
	(dice nextBelow: 3) = 0 ifTrue: [ disk powerLoss: [ :path | (dice nextBelow: 2) = 0 ] ]
]

{ #category : #running }
TesseraStoreByChanceTest >> run: aSeed steps: aCount [
	| var last var ended |
	dice := TesseraSeededRandom seed: aSeed.
	last := 1.
	line := (1 to: 70) collect: [ :i | last := last + ((dice nextBelow: 4) = 0 ifTrue: [ 1 ] ifFalse: [ 0 ]) ].
	disk := TesseraFailingDisk empty.
	known := 0.
	recorded := 0.
	valid := Dictionary new.
	term := 0.
	vote := nil.
	said := OrderedCollection new.
	store := self openStore.
	store attach: #w.
	1 to: aCount do: [ :step | | place |
		(dice nextBelow: 2) = 0 ifTrue: [ self arm: ((dice nextBelow: 3) = 0 ifTrue: [ 14 ] ifFalse: [ 4 ]) ].
		ended := [ self operate. nil ] on: Error do: [ :e |
			(self isEnd: e) ifFalse: [ self fail: 'seed ' , aSeed printString , ' ' , said asArray printString , ': ' , e class name , ' ' , (e messageText ifNil: [ '' ]) ].
			e return: e messageText ].
		place := 'seed ' , aSeed printString , ' ' , said asArray printString , ' ' , (ended ifNil: [ '' ]).
		ended isNil
			ifTrue: [
				disk isArmed ifTrue: [ disk endAfter: nil mode: #before part: 0 ].
				self check: place ]
			ifFalse: [
				ends := ends + 1.
				self disarm.
				(dice nextBelow: 3) timesRepeat: [
					self arm: 9.
					[ self openStore ] on: Error do: [ :e |
						(self isEnd: e) ifFalse: [ self fail: place , ': ' , (e messageText ifNil: [ '' ]) ].
						e return: nil ].
					self disarm ].
				self makeOlder.
				store := self openStore.
				self check: place.
				store attach: #x.
				store detach: #x.
				store attach: #w.
				store isRestoring ifTrue: [ store endRestoring: #w ].
				known := store commitPosition.
				said add: 'opened ' , store base printString , '..' , store lastIndex printString ] ]
]

{ #category : #running }
TesseraStoreByChanceTest >> seeds: someSeeds [
	ends := 0.
	someSeeds do: [ :seed | self run: seed steps: 30 ].
	self assert: ends > someSeeds size description: 'the processes ended ' , ends printString , ' times'
]

{ #category : #tests }
TesseraStoreByChanceTest >> testSequencesA [
	self seeds: (1 to: 40)
]

{ #category : #tests }
TesseraStoreByChanceTest >> testSequencesB [
	self seeds: (41 to: 80)
]

{ #category : #tests }
TesseraStoreByChanceTest >> testSequencesC [
	self seeds: (81 to: 120)
]

{ #category : #tests }
TesseraStoreByChanceTest >> testSequencesD [
	self seeds: (121 to: 160)
]

{ #category : #tests }
TesseraStoreByChanceTest >> testSequencesE [
	self seeds: (161 to: 200)
]

{ #category : #tests }
TesseraStoreByChanceTest >> testSequencesF [
	self seeds: (201 to: 240)
]
