"I say who may speak on each of TESSERA's wires between processes, and what (§6.5.3, 'Role confinement': a message is accepted only from a credential that holds the role the protocol requires of its sender; the TESSERA session's TM7 design, slice 7d), class side only.

Two questions, asked at two moments. While a channel opens, a responder asks whether its path admits the opening's context (admitsVoter:group:machines:, admitsAtAuthority:group:, admitsAtNode:group:, admitsAtJournal:); a context names machines and roles, which the opening then holds against the credentials. On the open channel, each request is held against the one role in which the peer speaks there, and against its machine where the request names one: refusalOfAuthorityRequest:over:group:, refusalOfDelivery:over: and refusalOfJournalRequest:over: answer nil for a request the peer may make, or the words of the refusal.

A channel authenticates its peer to the machine at its other end and to no one else (§6.5.4), so nobody asks for another: a caller asks the identity authority for its own session, and no node relays the question; a voter asks for its own lease; a key's callerIdentity is the caller's of the channel it came on (§1.4, 'The session's caller, and no other'). In Phase 0 the lineage has one group, whose replicas alone act at the authority for its homes."
Class {
	#name : #TesseraWireRoles,
	#superclass : #IdentityObject,
	#category : 'Tessera-Net'
}

{ #category : #openings }
TesseraWireRoles class >> admitsAtAuthority: aContext group: aGroupNumber [
	"The identity authority's wire: a replica of the lineage's one group, a caller, or any other machine that renews its credential there in its own role; no replica of another group."
	^ aContext responderRole = TesseraTrustRecords identityAuthority
		and: [ (self isReplica: aContext initiatorRole) not or: [ aContext initiatorRole = (TesseraTrustRecords replicaOfGroup: aGroupNumber) ] ]
]

{ #category : #openings }
TesseraWireRoles class >> admitsAtJournal: aContext [
	"The journal's process: a replica of a group, to the journal or to the recipient; and a caller, to the journal, which a harness asks for its notes (TesseraJournalClient)."
	(self isReplica: aContext initiatorRole) ifTrue: [
		^ aContext responderRole = TesseraTrustRecords journal or: [ aContext responderRole = TesseraTrustRecords recipient ] ].
	^ aContext responderRole = TesseraTrustRecords journal and: [ self isCaller: aContext initiatorRole ]
]

{ #category : #openings }
TesseraWireRoles class >> admitsAtNode: aContext group: aGroupNumber [
	"A node's wire for callers: a caller, to a replica of the group."
	^ aContext responderRole = (TesseraTrustRecords replicaOfGroup: aGroupNumber) and: [ self isCaller: aContext initiatorRole ]
]

{ #category : #openings }
TesseraWireRoles class >> admitsVoter: aContext group: aGroupNumber machines: someMachineIds [
	"The voters' wire: a replica of the group, one of the voters that its configuration lists, to a replica of the group."
	| role |
	role := TesseraTrustRecords replicaOfGroup: aGroupNumber.
	^ aContext initiatorRole = role and: [ aContext responderRole = role and: [ someMachineIds includes: aContext initiator ] ]
]

{ #category : #roles }
TesseraWireRoles class >> callerOfKey: someBytes [
	"The callerIdentity of a request key (TesseraRecords; §1.4), or nil where someBytes are no key."
	| fields |
	fields := [ TesseraTce decode: someBytes ] on: TesseraEncodingError do: [ :e | e return: nil ].
	^ (fields isArray and: [ fields size >= 5 ]) ifTrue: [ fields at: 4 ] ifFalse: [ nil ]
]

{ #category : #roles }
TesseraWireRoles class >> isCaller: aRole [
	^ aRole first = 7
]

{ #category : #roles }
TesseraWireRoles class >> isReplica: aRole [
	^ aRole first = 1
]

{ #category : #requests }
TesseraWireRoles class >> refusalOfAuthorityRequest: aRequest over: aChannel group: aGroupNumber [
	"nil where the peer of aChannel may make aRequest, { selector. arguments } as TesseraAuthorityWire requestFrom: reads it, or why not: a session is asked for by the caller it is for, and closed and attested again for the caller it belongs to; an operator's act is asked by a caller, and whether by one that the deployment authorized is the authority's to say; a lease by the voter that will hold it, for the group of its role; everything a home needs, by a replica of the group. Every peer may ask for the deployment's facts, and renew the credential it opened the channel under."
	| selector argument role |
	selector := aRequest first.
	(selector = #deployment or: [ selector = #renew ]) ifTrue: [ ^ nil ].
	argument := (aRequest at: 2) first.
	role := aChannel peerRole.
	selector = #session: ifTrue: [ ^ (self role: role isCaller: argument) ifTrue: [ nil ] ifFalse: [ 'a session is issued to the caller that asks for it' ] ].
	selector = #close: ifTrue: [ ^ (self role: role isCaller: argument first) ifTrue: [ nil ] ifFalse: [ 'a session is closed by its own caller' ] ].
	selector = #attest: ifTrue: [ ^ (self role: role isCaller: argument first) ifTrue: [ nil ] ifFalse: [ 'a session is attested for its own caller' ] ].
	selector = #act: ifTrue: [ ^ (self isCaller: role) ifTrue: [ nil ] ifFalse: [ 'an act that only a caller asks for' ] ].
	selector = #step: ifTrue: [ ^ self refusalOfStep: argument by: role group: aGroupNumber ].
	role = (TesseraTrustRecords replicaOfGroup: aGroupNumber) ifFalse: [ ^ 'a request that only a replica of the group makes' ].
	(selector = #lease: and: [ argument first ~= aChannel peer machineId or: [ (argument at: 2) ~= aGroupNumber ] ]) ifTrue: [ ^ 'a lease is granted to the voter that asks for it' ].
	^ nil
]

{ #category : #requests }
TesseraWireRoles class >> refusalOfCall: aCall over: aChannel [
	"nil where the peer of aChannel, a replica, may make aCall, { home. target. operation. arguments. token }, or why not: the test journal is called on a channel to the journal, the test recipient on one to the recipient."
	| wanted |
	(self isReplica: aChannel peerRole) ifFalse: [ ^ 'a call that only a replica makes' ].
	wanted := (aCall at: 2) = #recipient ifTrue: [ TesseraTrustRecords recipient ] ifFalse: [ TesseraTrustRecords journal ].
	^ aChannel ownRole = wanted ifTrue: [ nil ] ifFalse: [ 'a call to a role that this channel was not opened to' ]
]

{ #category : #requests }
TesseraWireRoles class >> refusalOfDelivery: aDelivery over: aChannel [
	"nil where the peer of aChannel, a caller, may make aDelivery, { selector. arguments } as TesseraWire deliveryFrom: reads it, or why not: a request and a lookup carry a key, whose callerIdentity is the peer's."
	(self isCaller: aChannel peerRole) ifFalse: [ ^ 'a delivery that only a caller makes' ].
	(#(#submit: #lookUp:) includes: aDelivery first) ifFalse: [ ^ nil ].
	^ (self role: aChannel peerRole isCaller: (self callerOfKey: (aDelivery at: 2) first key))
		ifTrue: [ nil ]
		ifFalse: [ 'a key of another caller' ]
]

{ #category : #roles }
TesseraWireRoles class >> role: aRole isCaller: aCallerIdentity [
	^ aRole = (TesseraTrustRecords caller: aCallerIdentity)
]

{ #category : #requests }
TesseraWireRoles class >> refusalOfJournalRequest: aRequest over: aChannel [
	"nil where the peer of aChannel may make aRequest, { #call. call } or { #notes. index } as TesseraJournalWire requestFrom: reads it, or why not: the notes are asked by a caller, a call is made by a replica (refusalOfCall:over:)."
	aRequest first = #notes ifTrue: [ ^ (self isCaller: aChannel peerRole) ifTrue: [ nil ] ifFalse: [ 'the notes, which only a caller asks for' ] ].
	^ self refusalOfCall: (aRequest at: 2) over: aChannel
]

{ #category : #requests }
TesseraWireRoles class >> refusalOfStep: aStep by: aRole group: aGroupNumber [
	"nil where a peer in aRole may ask the identity authority for aStep of a restoration, { name. argument. key }, or why not: a replica of the group confirms its backup, shows its storage and fetches its homes' orders, for its own group; a backup is registered by a replica of the group, or brought by a caller, since the replicas of a fenced lineage have no channel; and every other step is a caller's. Which caller may is the authority's to say (TesseraAuthority restoredBy:bodiesGivenUpBy:)."
	| isReplica |
	isReplica := aRole = (TesseraTrustRecords replicaOfGroup: aGroupNumber).
	(#(#confirm #show #orders) includes: aStep first) ifTrue: [
		^ (isReplica and: [ (aStep at: 2) first = aGroupNumber ]) ifTrue: [ nil ] ifFalse: [ 'a step that only a machine of that group takes' ] ].
	(aStep first == #register and: [ isReplica ]) ifTrue: [ ^ nil ].
	^ (self isCaller: aRole) ifTrue: [ nil ] ifFalse: [ 'a step that only a caller asks for' ]
]
