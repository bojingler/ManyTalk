"The journal's process and the floor (TESSERA §7.10, 'Rotation under backlog'; §6.4.5, §6.5.4, §6.5.5; TM7's slice 7z), over the deployment of TesseraKeyRotationTest: node-1 has an item to register that was committed while the journal's process was down, and the floor passes every credential of that time before the process is back. A registration carries no signature of its own in this port: the channel on which a replica offers it says who offers it, so that 'a signature made under a credential of the earlier epoch' is here the proof of an opening under one. TesseraRotationUnderBacklogTest has the home's side."
Class {
	#name : #TesseraJournalTrustTest,
	#superclass : #TesseraEnrollmentCasesTest,
	#instVars : [ 'journal', 'probe', 'token' ],
	#category : 'Tessera-Node-Tests'
}

{ #category : #accessing }
TesseraJournalTrustTest class >> testSelectors [
	"My own case alone, not those of my superclass."
	^ #(#testAnItemIsRegisteredByACurrentReplicaAlone)
]

{ #category : #running }
TesseraJournalTrustTest >> setUp [
	super setUp.
	probe := TesseraJournalLinkProbe new.
	token := 0
]

{ #category : #running }
TesseraJournalTrustTest >> tearDown [
	(journal isNil or: [ journal isStopped ]) ifFalse: [ journal stop ].
	super tearDown
]

{ #category : #helpers }
TesseraJournalTrustTest >> instruction [
	^ TesseraTce encode: { 'ship' utf8Encoded. 1 }
]

{ #category : #helpers }
TesseraJournalTrustTest >> registration [
	"The canonical bytes of the registration of one effect, ID 7, as the outbox item gives them (JREG)."
	^ TesseraTce encode: (TesseraRecords
		journalRegistrationKey: (TesseraRecords keyTimeline: 1 home: 1 caller: 'caller-A' utf8Encoded session: 1001 token: 't1' utf8Encoded)
		binding: #(1 1)
		transition: #(1 1 1 1 5)
		receipt: #(1 2 3)
		effects: { { 0. 7. self instruction } })
]

{ #category : #helpers }
TesseraJournalTrustTest >> linkOver: someConnections as: aRole port: aPort [
	^ TesseraJournalLink to: 'journal' utf8Encoded port: aPort role: self voter peerRole: aRole over: someConnections
]

{ #category : #helpers }
TesseraJournalTrustTest >> call: anOperation of: aTarget with: someArguments on: aLink [
	"What the home hears of that call."
	| count |
	count := probe answers size.
	token := token + 1.
	aLink want: { 1. aTarget. anOperation. someArguments. token } asReadOnlyCopy for: probe.
	self stepUntil: [
		(journal isNil or: [ journal isStopped ]) ifFalse: [ journal pass ].
		aLink readFor: probe.
		probe answers size > count ].
	^ probe answers last last
]

{ #category : #tests }
TesseraJournalTrustTest >> testAnItemIsRegisteredByACurrentReplicaAlone [
	| node store old var place var unheard var link item notes |
	node := self stayingKeeperOf: 'node-1'.
	self expect: 'journal' roles: { TesseraTrustRecords journal. TesseraTrustRecords recipient }.
	store := self storeOf: 'journal' number: 1.
	self assert: (self ask: store) isDone.
	journal := TesseraJournalLoop records: TesseraJournalRecords inMemory recipient: #idempotent connections: (TesseraFewPlaces trust: store trust).
	place := journal listenOn: 0.
	old := self copyOf: node named: 'node-1'.
	item := self registration.
	unheard := self linkOver: (self connectionsUnder: old) as: TesseraTrustRecords journal port: place.
	self assert: (self call: #lookup: of: #journal with: #(7) on: unheard) equals: #(#unknown) asArray.
	unheard close.
	link := self linkOver: node connections as: TesseraTrustRecords journal port: place.
	journal stop.
	self assert: (self call: #register: of: #journal with: { item } on: link) equals: #(#unavailable).
	link close.

	"The floor passes both machines' credentials; the replica goes on under its next one."
	self turnEpoch; turnEpoch.
	self stepUntil: [ node isStaying and: [ node trust floor epoch = 2 and: [ node trust credential epoch = authority epoch ] ] ].
	{ old. store trust } do: [ :each | self assert: (authority issuer floor refuses: each credential) ].

	"The journal's process is back, its machine enrolled again."
	self assert: (self ask: store) isDone.
	journal := TesseraJournalLoop records: TesseraJournalRecords inMemory recipient: #idempotent connections: (TesseraFewPlaces trust: store trust).
	place := journal listenOn: 0.
	unheard := self linkOver: (self connectionsUnder: old) as: TesseraTrustRecords journal port: place.
	self assert: (self call: #register: of: #journal with: { item } on: unheard) equals: #(#unavailable).
	self assert: journal notes isEmpty.
	link := self linkOver: node connections as: TesseraTrustRecords journal port: place.
	2 timesRepeat: [ self assert: (self call: #register: of: #journal with: { item } on: link) first equals: #registered ].
	self assert: (self call: #authorize: of: #journal with: #(7) on: link) equals: #(#authorized 1) asArray.
	unheard := self linkOver: (self connectionsUnder: old) as: TesseraTrustRecords recipient port: place.
	notes := journal notes size.
	self assert: (self call: #deliver: of: #recipient with: { 7. self instruction. #(1 5 0) } on: unheard) equals: #(#unavailable).
	self assert: journal notes size equals: notes.
	self assert: journal recipient orderCount equals: 0.
	self assert: (self call: #deliver: of: #recipient with: { 7. self instruction. #(1 5 0) } on: (self linkOver: node connections as: TesseraTrustRecords recipient port: place)) first equals: #created.
	self assert: (self call: #report:attempt:outcome:evidence: of: #journal with: { 7. 1. #created. #[5] } on: link) equals: #(#resolved) asArray.
	self assert: (self call: #acknowledge: of: #journal with: #(7) on: link) first equals: #acknowledged.
	self assert: journal recipient orderCount equals: 1
]
