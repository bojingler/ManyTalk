"Three real loops: a home's turn ends for want of memory once its entry is committed and before it is applied, and the next request waits in the home's mailbox already (TesseraHome commit:type:term:). It was evaluated on the state before, and every replica refused it, the home for good with it, until 2027-01-01."
Class {
	#name : #TesseraEndedTurnTest,
	#superclass : #TesseraSeveralHomesNodeLoopTest,
	#instVars : [ 'kinds' ],
	#category : 'Tessera-Node-Tests'
}

{ #category : #accessing }
TesseraEndedTurnTest class >> testSelectors [
	^ ((Behavior selectorsOf: self) select: [ :each | each asString beginsWith: 'test' ]) asArray
]

{ #category : #running }
TesseraEndedTurnTest >> prepareFrom: someFacts [
	"The second completion of home 1 is the one whose turn ends; home 2 loses none."
	super prepareFrom: someFacts.
	homes := (addresses collect: [ :address |
		(configurations collect: [ :each | {
			each home.
			TesseraHome spawnWith: each log: (TesseraEndedTurnAddress of: (address forHome: each home) at: (each home = (configurations at: 1) home ifTrue: [ 2 ] ifFalse: [ 1000 ])) } asReadOnlyCopy ]) asArray asReadOnlyCopy ]) asArray asReadOnlyCopy
]

{ #category : #helpers }
TesseraEndedTurnTest >> twoAt: anIndex [
	"Five widgets, then two requests for two of them, one right behind the other, and at last one more. Whether each node's replica refuses its log; kinds has the answers."
	| leader session root deliver cells last |
	self openAll.
	leader := self leader.
	root := ((self replicaOf: anIndex at: leader) request: #openIfLeading) observation value.
	session := self sessionOf: 'alice'.
	deliver := [ :selector :arguments :token | | cell |
		cell := SharedQueue new: 1.
		(self replicaOf: anIndex at: leader) send: #worldServe: withArguments: { { {
			Tessera attemptOn: (RemoteStandIn for: TesseraShopFixture oid: root oid timeline: 1) requestId: (session requestId: token) send: selector withArguments: arguments attempt: 1.
			#submit:.
			cell reference } asReadOnlyCopy } asReadOnlyCopy }.
		cell ].
	cells := OrderedCollection new.
	cells add: (deliver value: #stock:count: value: { 'widget'. 5 } value: 'a').
	self waitUntil: [ cells first isEmpty not ] millis: self patience.
	cells add: (deliver value: #reserve:of: value: { 2. 'widget' } value: 'b').
	cells add: (deliver value: #reserve:of: value: { 2. 'widget' } value: 'c').
	self waitUntil: [ cells allSatisfy: [ :each | each isEmpty not ] ] millis: 3000.
	last := deliver value: #stock:count: value: { 'widget'. 1 } value: 'd'.
	self waitUntil: [ last isEmpty not ] millis: 3000.
	cells add: last.
	kinds := (cells collect: [ :each | each isEmpty ifTrue: [ #nothing ] ifFalse: [ each next kind ] ]) asArray.
	^ ((1 to: 3) collect: [ :node | ((self replicaOf: anIndex at: node) request: #isQuarantined) observation value ]) asArray
]

{ #category : #tests }
TesseraEndedTurnTest >> testAHomeOutlivesATurnThatEndsBeforeItsEntryIsApplied [
	self assert: (self twoAt: 1) equals: { false. false. false }.
	self assert: (kinds at: 3) equals: #committed.
	self assert: kinds last equals: #committed
]

{ #category : #tests }
TesseraEndedTurnTest >> testTheControlWithoutALostTurn [
	self assert: (self twoAt: 2) equals: { false. false. false }.
	self assert: kinds equals: #(#committed #committed #committed #committed) asArray
]
