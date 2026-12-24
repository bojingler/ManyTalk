"Who may speak on TESSERA's wires, and what (TesseraWireRoles; §6.5.3, 'Role confinement'): which openings each of the four paths admits, and, on channels opened as TesseraOpening opens them, each request of the authority's, the node's and the journal's wire, read from its bytes by the wire's own reader, from the peer that may make it and from those that may not."
Class {
	#name : #TesseraWireRolesTest,
	#superclass : #TesseraTrustTestCase,
	#category : 'Tessera-Node-Tests'
}

{ #category : #helpers }
TesseraWireRolesTest >> attemptOf: aCaller [
	"An attempt under a key of aCaller."
	^ TesseraAttempt key: (TesseraTce encode: { 1. 1. 5. aCaller utf8Encoded. 9. #[1 2] }) binding: #[128] statement: nil attempt: 1
]

{ #category : #helpers }
TesseraWireRolesTest >> authority: someBytes over: aChannel [
	^ TesseraWireRoles refusalOfAuthorityRequest: (TesseraAuthorityWire requestFrom: someBytes) over: aChannel group: 3
]

{ #category : #helpers }
TesseraWireRolesTest >> channelFrom: aMachine role: aRole to: anotherRole [
	"The responder's channel, opened by aMachine as aRole to a machine that holds anotherRole."
	| exporter one two |
	exporter := [ :context | TesseraSha384 digestOf: context ].
	one := TesseraOpening
		initiate: (self trustOf: aMachine roles: { aRole } floor: (self floor: 7 epoch: 3 revoked: #()))
		role: aRole
		to: 'node-2' utf8Encoded
		role: anotherRole
		exporter: exporter.
	two := TesseraOpening respond: (self trustOf: 'node-2' roles: { anotherRole } floor: (self floor: 7 epoch: 3 revoked: #())) admitting: [ :context | true ] exporter: exporter.
	two receive: (one message copyFrom: 5 to: one message size).
	^ two channel
]

{ #category : #helpers }
TesseraWireRolesTest >> contextFrom: aMachine role: aRole to: anotherRole [
	^ TesseraChannelContext of: (TesseraTrustRecords channelContextSuite: 1 profile: TesseraProfile channelProfile deployment: self deployment lineage: 1 initiator: { aMachine utf8Encoded. aRole } responder: { 'node-2' utf8Encoded. anotherRole })
]

{ #category : #helpers }
TesseraWireRolesTest >> node: someBytes over: aChannel [
	^ TesseraWireRoles refusalOfDelivery: (TesseraWire deliveryFrom: someBytes) over: aChannel
]

{ #category : #tests }
TesseraWireRolesTest >> testACallerAsksTheAuthorityForItself [
	| channel lease |
	channel := self channelFrom: 'shop-1' role: self caller to: TesseraTrustRecords identityAuthority.
	lease := { 'shop-1' utf8Encoded. 3. ByteArray new: 16 }.
	self assert: (self authority: TesseraAuthorityWire deploymentRequest over: channel) isNil.
	self assert: (self authority: (TesseraAuthorityWire sessionRequest: 'shop') over: channel) isNil.
	self assert: (self authority: (TesseraAuthorityWire sessionRequest: 'other') over: channel) equals: 'a session is issued to the caller that asks for it'.
	self assert: (self authority: (TesseraAuthorityWire closeRequest: 'shop' session: 4) over: channel) isNil.
	self assert: (self authority: (TesseraAuthorityWire closeRequest: 'other' session: 4) over: channel) equals: 'a session is closed by its own caller'.
	{ TesseraAuthorityWire leaseRequest: lease. TesseraAuthorityWire runsRequest: 1 limit: 8. TesseraAuthorityWire rangeRequest: { 5. 1. #oids. 2 } } do: [ :each |
		self assert: (self authority: each over: channel) equals: 'a request that only a replica of the group makes' ]
]

{ #category : #tests }
TesseraWireRolesTest >> testANodeTakesTheKeysOfItsCallerAlone [
	"§1.4: the callerIdentity of a key is the caller's authenticated identity."
	| channel voters |
	channel := self channelFrom: 'shop-1' role: self caller to: self voter.
	voters := self channelFrom: 'node-1' role: self voter to: self voter.
	self assert: (self node: (TesseraWire submit: (self attemptOf: 'shop')) over: channel) isNil.
	self assert: (self node: (TesseraWire lookUp: (self attemptOf: 'shop')) over: channel) isNil.
	self assert: (self node: (TesseraWire submit: (self attemptOf: 'other')) over: channel) equals: 'a key of another caller'.
	self assert: (self node: (TesseraWire lookUp: (self attemptOf: 'other')) over: channel) equals: 'a key of another caller'.
	self assert: (self node: (TesseraWire submit: (TesseraAttempt key: #[255] binding: #[128] statement: nil attempt: 1)) over: channel) equals: 'a key of another caller'.
	self assert: (self node: TesseraWire hello over: channel) isNil.
	self assert: (self node: (TesseraWire query: #[128] references: #()) over: channel) isNil.
	self assert: (self node: TesseraWire hello over: voters) equals: 'a delivery that only a caller makes'
]

{ #category : #tests }
TesseraWireRolesTest >> testAVoterAsksTheAuthorityForItsHomesAndItsOwnLease [
	| channel fourth |
	channel := self channelFrom: 'node-1' role: self voter to: TesseraTrustRecords identityAuthority.
	fourth := self channelFrom: 'node-1' role: (TesseraTrustRecords replicaOfGroup: 4) to: TesseraTrustRecords identityAuthority.
	self assert: (self authority: (TesseraAuthorityWire leaseRequest: { 'node-1' utf8Encoded. 3. ByteArray new: 16 }) over: channel) isNil.
	self assert: (self authority: (TesseraAuthorityWire leaseRequest: { 'node-3' utf8Encoded. 3. ByteArray new: 16 }) over: channel) equals: 'a lease is granted to the voter that asks for it'.
	self assert: (self authority: (TesseraAuthorityWire leaseRequest: { 'node-1' utf8Encoded. 4. ByteArray new: 16 }) over: channel) equals: 'a lease is granted to the voter that asks for it'.
	{ TesseraAuthorityWire runsRequest: 1 limit: 8. TesseraAuthorityWire rangeRequest: { 5. 1. #oids. 2 } } do: [ :each |
		self assert: (self authority: each over: channel) isNil.
		self assert: (self authority: each over: fourth) equals: 'a request that only a replica of the group makes' ].
	self assert: (self authority: (TesseraAuthorityWire sessionRequest: 'shop') over: channel) equals: 'a session is issued to the caller that asks for it'
]

{ #category : #tests }
TesseraWireRolesTest >> testAnyOtherMachineRenewsAtTheAuthorityAndNothingElse [
	"TM7's slice 7f: the journal's machine, whose role asks the authority for nothing, renews its credential there in that role (§6.5.3, 'Renewal')."
	| channel |
	channel := self channelFrom: 'journal-1' role: TesseraTrustRecords journal to: TesseraTrustRecords identityAuthority.
	self assert: (self authority: TesseraAuthorityWire renewalRequest over: channel) isNil.
	self assert: (self authority: TesseraAuthorityWire deploymentRequest over: channel) isNil.
	self assert: (self authority: (TesseraAuthorityWire sessionRequest: 'shop') over: channel) equals: 'a session is issued to the caller that asks for it'.
	self assert: (self authority: (TesseraAuthorityWire closeRequest: 'shop' session: 4) over: channel) equals: 'a session is closed by its own caller'.
	{ TesseraAuthorityWire leaseRequest: { 'journal-1' utf8Encoded. 3. ByteArray new: 16 }. TesseraAuthorityWire runsRequest: 1 limit: 8. TesseraAuthorityWire rangeRequest: { 5. 1. #oids. 2 } } do: [ :each |
		self assert: (self authority: each over: channel) equals: 'a request that only a replica of the group makes' ]
]

{ #category : #tests }
TesseraWireRolesTest >> testEachPathAdmitsItsRoles [
	| voters stranger toAuthority toNode fourth authority journal recipient |
	authority := TesseraTrustRecords identityAuthority.
	journal := TesseraTrustRecords journal.
	recipient := TesseraTrustRecords recipient.
	fourth := TesseraTrustRecords replicaOfGroup: 4.
	voters := self contextFrom: 'node-1' role: self voter to: self voter.
	stranger := self contextFrom: 'node-9' role: self voter to: self voter.
	toAuthority := self contextFrom: 'node-1' role: self caller to: authority.
	toNode := self contextFrom: 'node-1' role: self caller to: self voter.
	self assert: (TesseraWireRoles admitsVoter: voters group: 3 machines: { 'node-1' utf8Encoded. 'node-2' utf8Encoded }).
	self deny: (TesseraWireRoles admitsVoter: stranger group: 3 machines: { 'node-1' utf8Encoded. 'node-2' utf8Encoded }).
	self deny: (TesseraWireRoles admitsVoter: voters group: 4 machines: { 'node-1' utf8Encoded }).
	self deny: (TesseraWireRoles admitsVoter: toNode group: 3 machines: { 'node-1' utf8Encoded }).
	self assert: (TesseraWireRoles admitsAtAuthority: toAuthority group: 3).
	self assert: (TesseraWireRoles admitsAtAuthority: (self contextFrom: 'node-1' role: self voter to: authority) group: 3).
	self deny: (TesseraWireRoles admitsAtAuthority: (self contextFrom: 'node-1' role: fourth to: authority) group: 3).
	self assert: (TesseraWireRoles admitsAtAuthority: (self contextFrom: 'node-1' role: journal to: authority) group: 3).
	self deny: (TesseraWireRoles admitsAtAuthority: toNode group: 3).
	self assert: (TesseraWireRoles admitsAtNode: toNode group: 3).
	self deny: (TesseraWireRoles admitsAtNode: voters group: 3).
	self deny: (TesseraWireRoles admitsAtNode: toAuthority group: 3).
	self assert: (TesseraWireRoles admitsAtJournal: (self contextFrom: 'node-1' role: self voter to: journal)).
	self assert: (TesseraWireRoles admitsAtJournal: (self contextFrom: 'node-1' role: self voter to: recipient)).
	self assert: (TesseraWireRoles admitsAtJournal: (self contextFrom: 'node-1' role: self caller to: journal)).
	self deny: (TesseraWireRoles admitsAtJournal: (self contextFrom: 'node-1' role: self caller to: recipient)).
	self deny: (TesseraWireRoles admitsAtJournal: (self contextFrom: 'node-1' role: authority to: journal)).
	self deny: (TesseraWireRoles admitsAtJournal: voters)
]

{ #category : #tests }
TesseraWireRolesTest >> testTheJournalAndTheRecipientAreCalledApart [
	| toJournal toRecipient acknowledge deliver harness |
	toJournal := self channelFrom: 'node-1' role: self voter to: TesseraTrustRecords journal.
	toRecipient := self channelFrom: 'node-1' role: self voter to: TesseraTrustRecords recipient.
	acknowledge := { 5. #journal. #acknowledge:. #(1). 1 }.
	deliver := { 5. #recipient. #deliver:. #(1). 1 }.
	self assert: (TesseraWireRoles refusalOfCall: acknowledge over: toJournal) isNil.
	self assert: (TesseraWireRoles refusalOfCall: deliver over: toRecipient) isNil.
	self assert: (TesseraWireRoles refusalOfCall: deliver over: toJournal) equals: 'a call to a role that this channel was not opened to'.
	self assert: (TesseraWireRoles refusalOfCall: acknowledge over: toRecipient) equals: 'a call to a role that this channel was not opened to'.
	harness := self channelFrom: 'shop-1' role: self caller to: TesseraTrustRecords journal.
	self assert: (TesseraWireRoles refusalOfJournalRequest: { #call. acknowledge } over: harness) equals: 'a call that only a replica makes'.
	self assert: (TesseraWireRoles refusalOfJournalRequest: { #notes. 1 } over: harness) isNil.
	self assert: (TesseraWireRoles refusalOfJournalRequest: { #call. acknowledge } over: toJournal) isNil.
	self assert: (TesseraWireRoles refusalOfJournalRequest: { #notes. 1 } over: toJournal) equals: 'the notes, which only a caller asks for'
]
