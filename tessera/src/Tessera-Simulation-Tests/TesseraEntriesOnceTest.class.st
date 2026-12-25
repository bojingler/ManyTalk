"TesseraRaftNodeTest's cases again with voters as a TESSERA node runs them, over channels that keep the order (TesseraRaftNode isToldOfLosses:; TM7's slice 7p): a leader sends each entry once, whatever number of heartbeats passes before the peer has acknowledged it, and a heartbeat meanwhile is an append of nothing after the last entry sent. A peer that has not got them refuses it, and gets them again."
Class {
	#name : #TesseraEntriesOnceTest,
	#superclass : #TesseraRaftNodeTest,
	#category : 'Tessera-Simulation-Tests'
}

{ #category : #helpers }
TesseraEntriesOnceTest >> nodeAt: anId incarnation: anIncarnation [
	^ (super nodeAt: anId incarnation: anIncarnation) isToldOfLosses: true; yourself
]

{ #category : #helpers }
TesseraEntriesOnceTest >> letThreeRefuse [
	"The leader learns what node 3 lacks when that refuses the heartbeat which waits for it."
	self deliverTo: 3.
	self deliverAllBut: 3
]

{ #category : #helpers }
TesseraEntriesOnceTest >> roundsOfFurtherCopies [
	"None: by the clock alone a checkpoint goes again after 56 heartbeats."
	^ Array new: 0
]

{ #category : #helpers }
TesseraEntriesOnceTest >> entriesIn: someMessages [
	"The indices of the entries in the appends among someMessages, in their order."
	| indices |
	indices := OrderedCollection new.
	someMessages do: [ :each | each first = #append ifTrue: [ (each at: 6) do: [ :entry | indices add: entry index ] ] ].
	^ indices asArray
]

{ #category : #tests }
TesseraEntriesOnceTest >> testEachEntryGoesOnceOverASlowPath [
	"What is sent to node 3 takes long: five entries are proposed with a heartbeat after each, and ten more heartbeats pass. Each entry was sent to it once, and every heartbeat names the last one sent and carries nothing. When all of it arrives node 3 has them, and nothing goes again."
	| var sent |
	self elect: 1.
	self timeout: 1; deliverAll.
	1 to: 5 do: [ :i |
		self propose: (ByteArray withAll: { i }) at: 1.
		self timeout: 1.
		self deliverAllBut: 3 ].
	10 timesRepeat: [ self timeout: 1. self deliverAllBut: 3 ].
	self assert: (nodes at: 1) commitIndex equals: 5.
	sent := ((pending select: [ :each | (each at: 2) = 3 ]) collect: [ :each | each at: 3 ]) asArray.
	self assert: sent size equals: 20.
	self assert: (self entriesIn: sent) equals: #(1 2 3 4 5) asArray.
	self assert: ((sent copyFrom: 11 to: 20) allSatisfy: [ :each | each = #(#append 1 1 5 1 #() 5) asArray ]).
	self deliverAll.
	self assert: (stores at: 3) lastIndex equals: 5.
	self timeout: 1.
	self assert: (self entriesIn: (self takeSentTo: 3)) isEmpty.
	self assert: (nodes at: 3) commitIndex equals: 5
]

{ #category : #tests }
TesseraEntriesOnceTest >> testEntriesThatDidNotArriveGoAgain [
	"The channel to node 3 ends with two entries on it. It refuses the next heartbeat, which names an entry that it has not got, and gets both at once, each once; one that arrived before goes no more."
	self elect: 1.
	self propose: #[1] at: 1.
	self deliverAll.
	self propose: #[2] at: 1.
	self propose: #[3] at: 1.
	self assert: (self entriesIn: (self takeSentTo: 3)) equals: #(2 3) asArray.
	self deliverAll.
	self timeout: 1.
	self assert: (self entriesIn: ((pending select: [ :each | (each at: 2) = 3 ]) collect: [ :each | each at: 3 ])) isEmpty.
	self deliverAllBut: 1.
	self deliverAllBut: 3.
	self assert: (self entriesIn: ((pending select: [ :each | (each at: 2) = 3 ]) collect: [ :each | each at: 3 ])) equals: #(2 3) asArray.
	self deliverAll.
	self assert: (stores at: 3) lastIndex equals: 3.
	self timeout: 1.
	self deliverAll.
	self assert: (nodes at: 3) commitIndex equals: 3
]

{ #category : #tests }
TesseraEntriesOnceTest >> testAVoterFarBehindHasOneBatchOnItsWay [
	"Node 3 missed 100 entries and what is sent to it takes long: one batch of 64 is on its way at a time, whatever number of heartbeats passes, and the next goes when it has acknowledged the one before."
	| batches |
	self elect: 1.
	down add: 3.
	1 to: 80 do: [ :each | self propose: #[1 2 3] at: 1. self deliverAll ].
	down remove: 3.
	self timeout: 1.
	self deliverAll.
	self assert: (stores at: 3) lastIndex equals: 80.
	down add: 3.
	1 to: 100 do: [ :each | self propose: #[1 2 3] at: 1. self deliverAll ].
	down remove: 3.
	self timeout: 1.
	batches := OrderedCollection new.
	4 timesRepeat: [ | sent |
		5 timesRepeat: [ self timeout: 1. self deliverAllBut: 3 ].
		sent := ((pending select: [ :each | (each at: 2) = 3 ]) collect: [ :each | each at: 3 ]) asArray.
		batches add: (self entriesIn: sent) size.
		self deliverTo: 3.
		self deliverAllBut: 3 ].
	self assert: batches asArray equals: #(0 64 36 0) asArray.
	self assert: (stores at: 3) lastIndex equals: 180
]

{ #category : #helpers }
TesseraEntriesOnceTest >> deliverTo: anId [
	"What waits for anId now arrives, in its order; its answers wait."
	(self takeSentTo: anId) do: [ :message | | actions |
		actions := OrderedCollection new.
		(nodes at: anId) receive: message from: 1 at: time random: random into: actions.
		self dispatch: actions from: anId ]
]

{ #category : #tests }
TesseraEntriesOnceTest >> testALeaderOfBeforeLosesWhatNobodyElseHas [
	"Node 1 leads, is cut off with five entries that nobody else has, and comes back while node 3 leads in a later term with twenty entries of its own. Its log is longer than what it shares with node 3's, so that it refuses the batch that follows its last entry, too; that refusal names where the batch begins, and the leader goes back an entry at a time until the logs meet. Every entry of node 3 then stands in node 1's log."
	self elect: 1.
	self propose: #[1] at: 1.
	self deliverAll.
	down add: 1.
	2 to: 6 do: [ :i | self propose: (ByteArray withAll: { i }) at: 1 ].
	self deliverAll.
	self elect: 3.
	1 to: 20 do: [ :i | self propose: (ByteArray withAll: { 100 + i }) at: 3. self deliverAll ].
	self assert: (stores at: 1) lastIndex equals: 6.
	down remove: 1.
	self timeout: 3.
	self deliverAll.
	self assert: (stores at: 1) lastIndex equals: (stores at: 3) lastIndex.
	2 to: (stores at: 3) lastIndex do: [ :i |
		self assert: ((stores at: 1) entryAt: i) payload equals: ((stores at: 3) entryAt: i) payload ].
	self timeout: 3.
	self deliverAll.
	self assert: (nodes at: 1) commitIndex equals: (nodes at: 3) commitIndex
]

{ #category : #tests }
TesseraEntriesOnceTest >> testTheLogsMeetAgainAfterAnyCuts [
	"Forty schedules drawn from their seeds, each of 300 steps: a message arrives, the oldest of its channel; a channel ends with all that is on it, and its sender is told; a leader sends its heartbeat; a deadline passes at any voter, so that leaders change and entries are left that nobody else has; a leader is given an entry; a voter takes a checkpoint and drops the log before it. What is committed anywhere stays what it is. Then nothing is cut any more: within 40 rounds every voter has the same log, and all of it is committed. With batches of four, so that a voter that lacks more gets several."
	| var longest |
	longest := 0.
	1 to: 40 do: [ :seed | longest := longest max: (self roundsUntilTheLogsMeetAfter: 300 seed: seed) ].
	Transcript show: 'entries once: after any cuts the logs met within ' , longest printString , ' rounds'; cr
]

{ #category : #helpers }
TesseraEntriesOnceTest >> roundsUntilTheLogsMeetAfter: aCount seed: aSeed [
	"Play aCount steps of the schedule of aSeed over fresh voters, and answer how many rounds of the leader's it took afterwards."
	| var rounds committed |
	self setUp.
	random := TesseraSeededRandom seed: aSeed.
	nodes := ((1 to: 3) collect: [ :i | (TesseraRaftNode id: i peers: ((1 to: 3) reject: [ :each | each = i ]) group: 'group-r' utf8Encoded store: (stores at: i) incarnation: 1 timing: #(150 300 50 4)) isToldOfLosses: true; yourself ]) asOrderedCollection.
	committed := Dictionary new.
	aCount timesRepeat: [ self stepAtRandom. self noteCommitted: committed seed: aSeed ].
	rounds := 0.
	[ self logsAreOne ] whileFalse: [ | leader |
		rounds := rounds + 1.
		self assert: rounds <= 40 description: 'seed ' , aSeed printString , ': the logs do not meet: ' , ((1 to: 3) collect: [ :i | { (nodes at: i) role. (nodes at: i) term. (stores at: i) base. (stores at: i) lastIndex. (nodes at: i) commitIndex } ]) asArray printString.
		self deliverAll.
		leader := self leaderOfTheLatestTerm.
		leader isNil
			ifTrue: [ self timeout: rounds \\ 3 + 1 ]
			ifFalse: [
				((stores at: leader) termAt: (stores at: leader) lastIndex) = (nodes at: leader) term ifFalse: [ self propose: #[0] at: leader ].
				self timeout: leader ].
		self deliverAll.
		self noteCommitted: committed seed: aSeed ].
	^ rounds
]

{ #category : #helpers }
TesseraEntriesOnceTest >> leaderOfTheLatestTerm [
	"The voter that leads in the latest term of all, nil where none does."
	| latest |
	latest := (nodes collect: [ :each | each term ]) inject: 0 into: [ :most :each | most max: each ].
	^ (1 to: 3) detect: [ :i | (nodes at: i) isLeader and: [ (nodes at: i) term = latest ] ] ifNone: [ nil ]
]

{ #category : #helpers }
TesseraEntriesOnceTest >> logsAreOne [
	"Whether a leader has committed all it holds, and every voter has the same last entry, and has committed as much."
	| leader last |
	leader := self leaderOfTheLatestTerm.
	leader isNil ifTrue: [ ^ false ].
	last := (stores at: leader) lastIndex.
	^ (1 to: 3) allSatisfy: [ :i | (stores at: i) lastIndex = last and: [ (nodes at: i) commitIndex = last and: [ ((stores at: i) termAt: last) = ((stores at: leader) termAt: last) ] ] ]
]

{ #category : #helpers }
TesseraEntriesOnceTest >> noteCommitted: aDictionary seed: aSeed [
	"What a voter has committed since I looked last goes into aDictionary, by index; where another committed that index before, it is the same entry."
	1 to: 3 do: [ :i |
		(stores at: i) base + 1 to: (nodes at: i) commitIndex do: [ :index | | payload |
			payload := ((stores at: i) entryAt: index) payload.
			self assert: (aDictionary at: index ifAbsentPut: [ payload ]) = payload description: 'seed ' , aSeed printString , ': two entries are committed at ' , index printString ] ]
]

{ #category : #helpers }
TesseraEntriesOnceTest >> stepAtRandom [
	"One step of a schedule (testTheLogsMeetAgainAfterAnyCuts)."
	| dice voter other |
	dice := (random nextBelow: 100) + 1.
	voter := (random nextBelow: 3) + 1.
	other := voter \\ 3 + 1.
	dice <= 55 ifTrue: [ ^ self deliverOldestFrom: voter ].
	dice <= 60 ifTrue: [
		pending := pending reject: [ :each | each first = voter and: [ (each at: 2) = other ] ].
		^ (nodes at: voter) checkpointLostTo: other ].
	dice <= 63 ifTrue: [ ^ self timeout: voter ].
	dice <= 76 ifTrue: [ ^ (nodes at: voter) isLeader ifTrue: [ self timeout: voter ] ].
	dice <= 97 ifTrue: [
		(nodes at: voter) isLeader ifFalse: [ ^ self ].
		^ self propose: (ByteArray withAll: { voter. pending size \\ 256. (stores at: voter) lastIndex }) at: voter ].
	(nodes at: voter) commitIndex > (stores at: voter) base ifFalse: [ ^ self ].
	(stores at: voter) putCheckpoint: #[1 2 3] home: 2 cut: (nodes at: voter) commitIndex by: 1.
	(stores at: voter) compactThrough: (nodes at: voter) commitIndex by: 1
]

{ #category : #helpers }
TesseraEntriesOnceTest >> deliverOldestFrom: anId [
	"The oldest message that anId sent and that did not arrive yet arrives. A voter's two channels keep the order each; I take the older of their first messages."
	| message actions |
	message := pending detect: [ :each | each first = anId ] ifNone: [ ^ self ].
	pending remove: message.
	actions := OrderedCollection new.
	(nodes at: (message at: 2)) receive: (message at: 3) from: anId at: time random: random into: actions.
	self dispatch: actions from: (message at: 2)
]
