"TesseraVerdicts over what a real group leaves behind (TESSERA §6.4.4, §7.6 L2733; TM9's slice 9e1): a home on a simulated group of three under leases takes requests, some of them compacted behind a checkpoint, one only in its leader's log when the leader stops. The three stores are then read as a restoration reads them. Every key whose caller was answered is shown completed, also from one voter alone; the one that its leader alone held is proved not admitted from all three, and from the two others, and stays open where the leader and one other are read, since the third may have held it too; a key that was never sent is proved so from any two; and the entries after a backup's position can be replayed."
Class {
	#name : #TesseraRetainedGroupTest,
	#superclass : #TesseraGroupCase,
	#category : 'Tessera-Recovery-Tests'
}

{ #category : #running }
TesseraRetainedGroupTest >> configure: aConfiguration [
	^ aConfiguration withTicksOf: 6400000 rateBound: 101 / 100
]

{ #category : #helpers }
TesseraRetainedGroupTest >> keyOf: aToken [
	"The KEY that alice's request with aToken has."
	^ TesseraTce decode: (self attempt: #replenish: with: #(1) token: aToken session: alice attempt: 1) key
]

{ #category : #helpers }
TesseraRetainedGroupTest >> replenish: aToken [
	| response |
	response := self submit: (self attempt: #replenish: with: #(1) token: aToken session: alice attempt: 1) at: self leader.
	self assert: response isCommitted
]

{ #category : #helpers }
TesseraRetainedGroupTest >> verdictsReading: someNodes [
	^ TesseraVerdicts
		of: ((self ask: #retainedVoters) collect: [ :each | (someNodes includes: each node) ifTrue: [ each ] ifFalse: [ TesseraRetainedVoter node: each node unread: #notRetained ] ])
		mechanism: 3
]

{ #category : #tests }
TesseraRetainedGroupTest >> testEveryAnsweredKeyIsShownCompleted [
	| leader others bound whole replayed |
	#('one' 'two') do: [ :each | self replenish: each ].
	self checkpointAt: self leader.
	self runFor: 3000.
	#('three' 'four') do: [ :each | self replenish: each ].
	self runFor: 1000.
	leader := self leader.
	others := (#(1 2 3) reject: [ :each | each = leader ]) asArray.
	self fault: { #partition. { { leader } asReadOnlyCopy. others asReadOnlyCopy } asReadOnlyCopy } asReadOnlyCopy.
	bound := self deliver: (self attempt: #replenish: with: #(1) token: 'cut off' session: alice attempt: 1) operation: #submit: at: leader after: 1.
	self runFor: 20.
	self assert: (self responseOn: bound) isNil.
	self assert: ((self ask: #retainedVoters) anySatisfy: [ :each | each base > 0 ]) description: 'the first requests lie in a checkpoint alone'.
	whole := self verdictsReading: #(1 2 3).
	replayed := whole committedEntriesAfter: ((self ask: #retainedVoters) inject: 0 into: [ :high :each | high max: each base ]).
	self assert: replayed last index equals: whole committedThrough.
	self assert: (replayed count: [ :each | each type = #mutationCompletion ]) equals: 2.
	#(#(1 2 3) #(1 2) #(1 3) #(2 3) #(1) #(2) #(3)) do: [ :nodes | | verdicts |
		verdicts := self verdictsReading: nodes.
		#('one' 'two' 'three' 'four') do: [ :each |
			self assert: (verdicts verdictOnKey: (self keyOf: each)) equals: #completed ].
		self assert: (verdicts verdictOnKey: (self keyOf: 'cut off')) equals: ((nodes size = 3 or: [ nodes size = 2 and: [ (nodes includes: leader) not ] ]) ifTrue: [ #notAdmitted ] ifFalse: [ #open ]).
		self assert: (verdicts verdictOnKey: (self keyOf: 'never sent')) equals: (nodes size >= 2 ifTrue: [ #notAdmitted ] ifFalse: [ #open ]) ].
	self fault: #(#heal) asReadOnlyCopy.
	self runFor: 3000
]
