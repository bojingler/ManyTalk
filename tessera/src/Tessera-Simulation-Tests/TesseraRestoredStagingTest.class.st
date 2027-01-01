"A restored home still takes its own objects of before the backup for its own (TesseraHome ownRangeOf:; TESSERA §1.2 rule 5, §1.1.1; TM9's slice 9g3, an independent reader's cases): a request that declares one is staged as before, needs no answer of the identity authority, and an old OID with nothing under it is spent."
Class {
	#name : #TesseraRestoredStagingTest,
	#superclass : #TesseraRestorationCase,
	#category : 'Tessera-Simulation-Tests'
}

{ #category : #running }
TesseraRestoredStagingTest >> classNames [
	^ #(#TesseraShopFixture #TesseraItemFixture #TesseraShelfFixture #TesseraCrateFixture)
]

{ #category : #running }
TesseraRestoredStagingTest >> rootClass [
	^ #TesseraShopFixture
]

{ #category : #running }
TesseraRestoredStagingTest >> homeCount [
	^ 2
]

{ #category : #helpers }
TesseraRestoredStagingTest >> shelf: anOid [
	^ RemoteStandIn for: (Smalltalk at: #TesseraShelfFixture) oid: anOid timeline: 1
]

{ #category : #helpers }
TesseraRestoredStagingTest >> send: aSelector with: someArguments reading: someReads token: aToken as: aSession home: anIndex [
	| replies |
	replies := SharedQueue new: 4.
	(world request: #invoke:operation:node:home:at:replyTo: withArguments: { Tessera attemptOn: (targets at: anIndex) reading: someReads testing: #() requestId: (aSession requestId: aToken) send: aSelector withArguments: someArguments attempt: 1. #submit:. self leader. (configurations at: anIndex) home. self now. replies reference } asReadOnlyCopy) observation value.
	self runFor: 20000.
	^ self responseOn: replies
]

{ #category : #helpers }
TesseraRestoredStagingTest >> prepareShelves [
	"{ a leaf of home 1. a shelf of home 1 that holds a leaf of home 2 }"
	| leaf far holder |
	leaf := (self send: #publishChainOf: with: #(1) reading: #() token: 'leaf' as: alice home: 1) result oid.
	far := (self send: #publishChainOf: with: #(1) reading: #() token: 'far' as: alice home: 2) result oid.
	holder := (self send: #publishShelfHolding: with: { self shelf: far } reading: { self shelf: far } token: 'holder' as: alice home: 1) result oid.
	^ { leaf. holder }
]

{ #category : #tests }
TesseraRestoredStagingTest >> testBeforeARestorationBothAreAdmitted [
	| shelves leaf holder before |
	shelves := self prepareShelves.
	before := (self ask: #lookupLog) size.
	leaf := self send: #labelOf: with: { self shelf: shelves first } reading: { self shelf: shelves first } token: 'k1' as: alice home: 1.
	holder := self send: #stock:count: with: { 'a'. 1 } reading: { self shelf: shelves last } token: 'k2' as: alice home: 1.
	self assert: { leaf kind. holder kind. (self ask: #lookupLog) size - before } equals: { #committed. #committed. 0 }
]

{ #category : #tests }
TesseraRestoredStagingTest >> testAfterARestorationTheLeafIsAdmitted [
	| shelves dave leaf before |
	shelves := self prepareShelves.
	self backUp.
	self restore.
	self activate.
	dave := self sessionOf: 'dave'.
	before := (self ask: #lookupLog) size.
	leaf := self send: #labelOf: with: { self shelf: shelves first } reading: { self shelf: shelves first } token: 'k1' as: dave home: 1.
	self assert: { leaf kind. leaf text. (self ask: #lookupLog) size - before } equals: { #committed. nil. 0 }
]

{ #category : #tests }
TesseraRestoredStagingTest >> testAfterARestorationTheHolderIsAdmitted [
	| shelves dave answers |
	shelves := self prepareShelves.
	self backUp.
	self restore.
	self activate.
	dave := self sessionOf: 'dave'.
	answers := (1 to: 3) collect: [ :i | | answer |
		answer := self send: #stock:count: with: { 'a'. 1 } reading: { self shelf: shelves last } token: 'k2' as: dave home: 1.
		answer isNil ifTrue: [ nil ] ifFalse: [ { answer kind. answer text } ] ].
	self assert: (answers last notNil and: [ answers last first = #committed ]) description: answers printString
]

{ #category : #tests }
TesseraRestoredStagingTest >> testAfterARestorationTheLeafNeedsNoAuthority [
	| shelves dave leaf |
	shelves := self prepareShelves.
	self backUp.
	self restore.
	self activate.
	dave := self sessionOf: 'dave'.
	self fault: { #authority. #stop } asReadOnlyCopy.
	leaf := self send: #labelOf: with: { self shelf: shelves first } reading: { self shelf: shelves first } token: 'k1' as: dave home: 1.
	self assert: (leaf notNil and: [ leaf kind = #committed ]) description: (leaf isNil ifTrue: [ 'no answer in 20 s' ] ifFalse: [ { leaf kind. leaf text } printString ])
]

{ #category : #tests }
TesseraRestoredStagingTest >> testAnOldOidThatNothingWasPublishedUnderIsGone [
	"Every serial of the old allocation incarnation is spent (TesseraHome isSpent:), so that nothing can ever be published under it."
	| old dave answer |
	old := TesseraOids oidOfHome: (configurations at: 1) home serial: (configurations at: 1) highSerial.
	self prepareShelves.
	self backUp.
	self restore.
	self activate.
	dave := self sessionOf: 'dave'.
	answer := self send: #labelOf: with: { self shelf: old } reading: { self shelf: old } token: 'k1' as: dave home: 1.
	self assert: { answer isRejected. (TesseraTce decode: answer outcome) at: 2 } equals: { true. 11 }
]

{ #category : #tests }
TesseraRestoredStagingTest >> testBeforeARestorationTheLeafNeedsNoAuthority [
	"The control of testAfterARestorationTheLeafNeedsNoAuthority: the same with nothing restored."
	| shelves leaf |
	shelves := self prepareShelves.
	self fault: { #authority. #stop } asReadOnlyCopy.
	leaf := self send: #labelOf: with: { self shelf: shelves first } reading: { self shelf: shelves first } token: 'k1' as: alice home: 1.
	self assert: (leaf notNil and: [ leaf kind = #committed ])
]

{ #category : #tests }
TesseraRestoredStagingTest >> testAfterARestorationANewLeafNeedsNoAuthority [
	"The group commits with the authority stopped, and an object published after the restoration needs no lookup: what fails above is the old object alone."
	| dave made leaf |
	self prepareShelves.
	self backUp.
	self restore.
	self activate.
	dave := self sessionOf: 'dave'.
	made := (self send: #publishChainOf: with: #(1) reading: #() token: 'new' as: dave home: 1) result oid.
	self fault: { #authority. #stop } asReadOnlyCopy.
	leaf := self send: #labelOf: with: { self shelf: made } reading: { self shelf: made } token: 'k1' as: dave home: 1.
	self assert: (leaf notNil and: [ leaf kind = #committed ])
]

{ #category : #helpers }
TesseraRestoredStagingTest >> stage: aSelector with: someArguments reading: someReads token: aToken as: aSession [
	"What home 1 answers within a second to a request that declares someReads, its kind alone, and nil where nothing came."
	| replies answer |
	replies := SharedQueue new: 4.
	(world request: #invoke:operation:node:home:at:replyTo: withArguments: { Tessera attemptOn: targets first reading: someReads testing: #() requestId: (aSession requestId: aToken) send: aSelector withArguments: someArguments attempt: 1. #submit:. self leader. configurations first home. self now. replies reference } asReadOnlyCopy) observation value.
	self runFor: 1000.
	answer := self responseOn: replies.
	^ answer ifNotNil: [ answer kind ]
]

{ #category : #tests }
TesseraRestoredStagingTest >> testNothingStagesUnderAnIncompleteSession [
	"§7.6 L2693, with room in the queue. Under alice's old session: a request that declares an object of home 2, which would have to be fetched; one that declares an object of a home that nobody knows; and two that present one key with different bindings, of which one was committed after the backup. Each is unknown within a second, and home 1 asked nobody for anything. A key that the backup holds is answered by its completion, and as a conflict with another binding. The control: the same declaration under a new session stages."
	| shelves far unknown dave placed lookups |
	shelves := self prepareShelves.
	far := (self send: #publishChainOf: with: #(1) reading: #() token: 'far2' as: alice home: 2) result oid.
	unknown := TesseraOids oidOfHome: 99 serial: 5.
	self assert: (self send: #labelOf: with: { self shelf: shelves first } reading: { self shelf: shelves first } token: 'known' as: alice home: 1) isCommitted.
	self backUp.
	self assert: (self send: #labelOf: with: { self shelf: far } reading: { self shelf: far } token: 'after' as: alice home: 1) isCommitted.
	self restore.
	self activate.
	dave := self sessionOf: 'dave'.
	placed := [ (((world request: #homeOf:home: with: self leader with: configurations first home) observation value request: #placeHolds) observation value) size ].
	lookups := (self ask: #lookupLog) size.
	self assert: placed value equals: 0.
	self assert: {
		self stage: #labelOf: with: { self shelf: far } reading: { self shelf: far } token: 'far' as: alice.
		self stage: #labelOf: with: { self shelf: unknown } reading: { self shelf: unknown } token: 'nobody' as: alice.
		self stage: #labelOf: with: { self shelf: far } reading: { self shelf: far } token: 'after' as: alice.
		self stage: #labelOf: with: { self shelf: unknown } reading: { self shelf: unknown } token: 'after' as: alice.
		self stage: #labelOf: with: { self shelf: shelves first } reading: { self shelf: shelves first } token: 'known' as: alice.
		self stage: #labelOf: with: { self shelf: far } reading: { self shelf: far } token: 'known' as: alice }
		equals: #(#outcomeUnknown #outcomeUnknown #outcomeUnknown #outcomeUnknown #committed #requestIdConflict) asArray.
	self assert: { placed value. (self ask: #lookupLog) size - lookups } equals: { 0. 0 }.
	self assert: (self send: #labelOf: with: { self shelf: far } reading: { self shelf: far } token: 'far' as: dave home: 1) isCommitted.
	self assert: placed value equals: 1
]

{ #category : #tests }
TesseraRestoredStagingTest >> testAHomesWordCountsInTheGroupsLog [
	"Finding 53 (T109). Two homes share the group's log, and each has fewer entries than that. The index that a home tells with its word about the requests of before (TesseraHome carryOut:) is the log's, as the position is where a backup ends, and not its own revision."
	| result |
	self prepareShelves.
	self backUp.
	self restore.
	self activate.
	(world request: #order:by: withArguments: { 1. TesseraTce encode: { 0. #[]. 1 } } asReadOnlyCopy) observation value.
	self runFor: 10000.
	result := TesseraTce decode: (world request: #settled) observation value last last.
	self assert: result last > ((self homeOf: self leader) request: #revision) observation value description: result last printString , ', and the home has as many revisions or more by now'.
	self assert: result last <= (world request: #committedLog) observation value last index
]
