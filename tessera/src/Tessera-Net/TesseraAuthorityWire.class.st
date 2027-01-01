"I am the wire form of what a node says to the identity authority's process and what it answers (TM4's slice 4f4; Phase 0's single authority, §6.4.1, reached across processes), class side only: canonical encodings (TCE-1) of the port's own arrays, each a frame's payload (TesseraFrames). A request is [1] for the deployment's facts, [2, caller] for a session issued to a caller (its name's UTF-8 bytes), [3, caller, session] for a close of the caller's session at the authority, [4, low, limit] for the runs of sessions closed at the authority at or above low, at most limit of them (TM6's slice 6b, §1.5), or [4, low, limit, home, token] for a home's request for them (TM6's slice 6c), [5, holder, group, request] for a voter's lease (§6.4.3; holder a machine ID, request its 16-byte request ID), [8, home, incarnation, kind, number] for a further range of a home's reservations by its number (kind 1 OIDs, 2 effect IDs; TM4's slice 4f5, §1.1.1), [9, home, token, oids] for a staging leader's lookup (TM5's slice 5i2), [10] to renew the credential of the channel (TM7's slice 7f), or [10, true] to be told on this channel from then on whenever there is another (slice 7g), or [10, stays, true] where the machine rotates its key in place of the renewal (rotatingRequest:; slice 7h), [11, caller, session] for a session's issuance stated anew, or [12, act, argument, key] for an act of an operator (acts). An answer is [1, deployment, timeline, home, [oidLow, oidHigh], [effectLow, effectHigh], credential, floor, groupNumber, servingEpoch, machines, leaseMillis] for the facts every node of the deployment builds its home's configuration and its lease holder from; [2, statement] for a session (type 1); [3, statement] for a close, the authority's certification of the closed run that holds the session (type 3); [4, statements, more] for the closed runs, each its own type-3 statement, in order, and whether more remain past the last, with the home and token of a home's request as fourth and fifth fields, so that a node whose homes share its one connection to the authority sends the answer to the home that asked; [6, request, statement] for a lease the authority granted (type 13), which may come on the connection long after its request, since a request waits for a transition; [8, kind, number, low, high] for a further range, with the home it is for as a sixth field where it names it (TM5's slice 5i1); [9, home, token, pairs] for a lookup; [10, issuer, floor, credential, orders, authority] for a renewal, which may come unasked; [12, machine, provisioning, enabled, contested, credentials, floor sequence, floor epoch, epoch, words, orders] for an operator's act; or [7, request or null, text] for a refusal, the lease request it refuses or null, and the authority's reason as UTF-8 bytes. What is decoded is read-only at every level (readOnly:), so that it crosses to an actor; a payload that is none of these, or whose fields are not of their kinds, is a TesseraFrameError."
Class {
	#name : #TesseraAuthorityWire,
	#superclass : #IdentityObject,
	#category : 'Tessera-Net'
}

{ #category : #answers }
TesseraAuthorityWire class >> answerFrom: someBytes [
	"What an answer says, read-only at every level: { #facts. facts } (the eleven or twelve fields factsBytes: takes), { #session. statement }, { #closed. statement } for a close at the authority (closedBytes:; TM6's slice 6b), { #runs. statements. more } for the runs closed at the authority, with the home and token of the request as fourth and fifth elements where it named them (runsBytes:more:, runsBytes:more:home:token:; TM6's slices 6b and 6c), { #grant. request. statement }, { #range. kind. number. { low. high } }, with the home it is for as a fifth element where the answer names it (rangeBytes:number:range:home:; TM5's slice 5i1), { #lookedUp. home. token. { { oid. { home. low. high } or nil } } } (lookedUpBytes:token:answers:; TM5's slice 5i2, the range record since TESSERA v1.6's slice 5m), or { #refused. request or nil. text (a String) }."
	| structure |
	structure := self structureOf: someBytes.
	(structure first = 1 and: [ structure size between: 12 and: 14 ]) ifTrue: [ ^ self readOnly: { #facts. self factsFrom: structure allButFirst } ].
	(structure first = 2 and: [ structure size = 2 and: [ (structure at: 2) class == ByteArray ] ]) ifTrue: [ ^ self readOnly: { #session. structure at: 2 } ].
	(structure first = 3 and: [ structure size = 2 and: [ (structure at: 2) class == ByteArray ] ]) ifTrue: [ ^ self readOnly: { #closed. structure at: 2 } ].
	(structure first = 4 and: [ (structure size = 3 or: [ structure size = 5 and: [ (structure at: 4) isInteger and: [ (structure at: 5) isInteger ] ] ]) and: [ (structure at: 2) isArray and: [ ((structure at: 2) allSatisfy: [ :each | each class == ByteArray ]) and: [ (structure at: 3) == true or: [ (structure at: 3) == false ] ] ] ] ]) ifTrue: [
		^ self readOnly: { #runs } , structure allButFirst ].
	(structure first = 6 and: [ structure size = 3 and: [ (structure at: 2) class == ByteArray and: [ (structure at: 3) class == ByteArray ] ] ]) ifTrue: [ ^ self readOnly: { #grant. structure at: 2. structure at: 3 } ].
	(structure first = 8 and: [ (structure size = 5 or: [ structure size = 6 and: [ (structure at: 6) isInteger ] ]) and: [ (#(1 2) includes: (structure at: 2)) and: [ (structure at: 3) isInteger and: [ self isRange: { structure at: 4. structure at: 5 } ] ] ] ]) ifTrue: [
		^ self readOnly: { #range. #(#oids #effectIds) at: (structure at: 2). structure at: 3. { structure at: 4. structure at: 5 } } , (structure size = 6 ifTrue: [ { structure at: 6 } ] ifFalse: [ #() ]) ].
	(structure first = 9 and: [ structure size = 4 and: [ (structure at: 2) isInteger and: [ (structure at: 3) isInteger and: [ self isLookupPairs: (structure at: 4) ] ] ] ]) ifTrue: [
		^ self readOnly: { #lookedUp. structure at: 2. structure at: 3. structure at: 4 } ].
	(structure first = 7 and: [ structure size = 3 and: [ ((structure at: 2) isNil or: [ (structure at: 2) class == ByteArray ]) and: [ (structure at: 3) class == ByteArray ] ] ]) ifTrue: [ ^ self readOnly: { #refused. structure at: 2. (structure at: 3) utf8Decoded } ].
	(structure first = 10 and: [ self isRenewal: structure ]) ifTrue: [ ^ self readOnly: { #renewed. structure allButFirst } ].
	(structure first = 12 and: [ self isAccount: structure ]) ifTrue: [ ^ self readOnly: { #account. structure allButFirst } ].
	(structure first = 13 and: [ structure size = 3 and: [ (structure at: 2) isInteger and: [ (structure at: 2) between: 1 and: self steps size ] ] ]) ifTrue: [
		^ self readOnly: { #step. self steps at: (structure at: 2). structure at: 3 } ].
	^ self refuse: 'no answer of the authority''s wire'
]

{ #category : #structures }
TesseraAuthorityWire class >> bytesOf: aName [
	^ aName class == ByteArray ifTrue: [ aName ] ifFalse: [ aName asString utf8Encoded ]
]

{ #category : #requests }
TesseraAuthorityWire class >> deploymentRequest [
	"A node's question for the deployment's facts."
	^ TesseraTce encode: #(1)
]

{ #category : #requests }
TesseraAuthorityWire class >> deploymentRequestIn: aLineage [
	"The same from a machine whose trust is of recovery lineage aLineage: in the first the question that every version knows, and in a later one [1, 2], whose answer has a thirteenth field (TesseraAuthority lineageFactsOf:; TM9's slice 9g3). A machine that asked the first in a later lineage would begin its homes empty, and is refused."
	^ aLineage = 1 ifTrue: [ self deploymentRequest ] ifFalse: [ TesseraTce encode: #(1 2) ]
]

{ #category : #answers }
TesseraAuthorityWire class >> factsBytes: someFacts [
	"The answer to a deployment request: someFacts are { deployment. timeline. home. oidRange. effectRange. credential. floor. groupNumber. servingEpoch. machines. leaseMillis }, with a twelfth field, the deployment's further homes { home. oidRange. effectRange }, where it has several (TesseraAuthority deploymentFactsOf:; TM5's slice 5i1), or, for a machine in a later lineage, with that field in any case and a thirteenth (lineageFactsOf:; TM9's slice 9g3)."
	(someFacts size between: 11 and: 13) ifFalse: [ ^ self refuse: 'facts that are not eleven, twelve or thirteen fields' ].
	^ TesseraTce encode: { 1 } , someFacts asArray
]

{ #category : #structures }
TesseraAuthorityWire class >> factsFrom: someFields [
	"The eleven fields of the facts, each of its kind, with the twelfth where the deployment has further homes (a non-empty Array of { home. oidRange. effectRange }; TM5's slice 5i1), or a TesseraFrameError."
	| var ok |
	ok := (someFields at: 1) class == ByteArray
		and: [ (someFields at: 2) isInteger
		and: [ (someFields at: 3) isInteger
		and: [ (self isRange: (someFields at: 4))
		and: [ (self isRange: (someFields at: 5))
		and: [ (someFields at: 6) class == ByteArray
		and: [ (someFields at: 7) class == ByteArray
		and: [ (someFields at: 8) isInteger
		and: [ (someFields at: 9) isInteger
		and: [ ((someFields at: 10) isArray and: [ (someFields at: 10) allSatisfy: [ :each | each class == ByteArray ] ])
		and: [ (someFields at: 11) isInteger and: [ (someFields at: 11) > 0 ] ] ] ] ] ] ] ] ] ] ].
	(ok and: [ someFields size > 11 ]) ifTrue: [
		ok := (someFields at: 12) isArray
			and: [ ((someFields at: 12) notEmpty or: [ someFields size = 13 ])
			and: [ (someFields at: 12) allSatisfy: [ :each |
				each isArray and: [ each size = 3 and: [ each first isInteger and: [ (self isRange: (each at: 2)) and: [ self isRange: (each at: 3) ] ] ] ] ] ] ] ].
	(ok and: [ someFields size = 13 ]) ifTrue: [ ok := self isLineageFacts: (someFields at: 13) homes: (someFields at: 12) size + 1 ].
	ok ifFalse: [ ^ self refuse: 'facts whose fields are not of their kinds' ].
	^ someFields
]

{ #category : #answers }
TesseraAuthorityWire class >> isLineageFacts: aField homes: aCount [
	"Whether aField is { lineage. mechanisms. the incarnation of each of aCount homes. nil, or { lineage. group. digest } of what the group begins from }, that lineage an earlier one."
	| origin |
	(aField isArray and: [ aField size = 4 and: [ (TesseraTrustRecords isUnsigned: aField first) and: [ aField first > 0 ] ] ]) ifFalse: [ ^ false ].
	((aField at: 2) isArray and: [ (aField at: 2) notEmpty and: [ (aField at: 2) allSatisfy: [ :each | TesseraTrustRecords isUnsigned: each ] ] ]) ifFalse: [ ^ false ].
	((aField at: 3) isArray and: [ (aField at: 3) size = aCount and: [ (aField at: 3) allSatisfy: [ :each | (TesseraTrustRecords isUnsigned: each) and: [ each > 0 ] ] ] ]) ifFalse: [ ^ false ].
	origin := aField at: 4.
	origin isNil ifTrue: [ ^ true ].
	^ origin isArray and: [ origin size = 3 and: [ (TesseraTrustRecords isUnsigned: origin first) and: [ (origin first between: 1 and: aField first - 1) and: [ (TesseraTrustRecords isUnsigned: (origin at: 2)) and: [ TesseraTrustRecords isIdentity: origin last ] ] ] ] ]
]

{ #category : #answers }
TesseraAuthorityWire class >> grantBytes: aRequest statement: aStatement [
	"A lease granted: the request ID it answers and the authority's statement (type 13)."
	^ TesseraTce encode: { 6. aRequest. aStatement }
]

{ #category : #structures }
TesseraAuthorityWire class >> isRange: aStructure [
	^ aStructure isArray and: [ aStructure size = 2 and: [ aStructure first isInteger and: [ (aStructure at: 2) isInteger and: [ aStructure first <= (aStructure at: 2) ] ] ] ]
]

{ #category : #requests }
TesseraAuthorityWire class >> leaseRequest: aRequest [
	"A voter's lease request { holder. group. request }, or with its storage's identity as the fourth (TesseraAuthority requestLease:at:)."
	^ TesseraTce encode: ({ 5 } , aRequest) asArray
]

{ #category : #structures }
TesseraAuthorityWire class >> readOnly: aStructure [
	"aStructure with every array in it a read-only copy, at every level (asReadOnlyCopy alone is shallow)."
	aStructure isArray ifFalse: [ ^ aStructure ].
	^ (aStructure collect: [ :each | self readOnly: each ]) asArray asReadOnlyCopy
]

{ #category : #structures }
TesseraAuthorityWire class >> refuse: aString [
	^ TesseraFrameError new signal: aString
]

{ #category : #answers }
TesseraAuthorityWire class >> refusedBytes: aRequestOrNil text: aString [
	"A refusal: the lease request it refuses, or nil for another question, and the reason."
	^ TesseraTce encode: { 7. aRequestOrNil. self bytesOf: aString }
]

{ #category : #requests }
TesseraAuthorityWire class >> requestFrom: someBytes [
	"{ selector. its arguments } of a request, read-only: #deployment with none, #session: with the caller's bytes, #close: with { caller. session } (closeRequest:session:; TM6's slice 6b), #runs: with { low. limit } or { low. limit. home. token } (runsRequest:limit:, runsRequest:limit:home:token:; TM6's slices 6b and 6c), #lease: with { holder. group. request }, #range: with { home. incarnation. kind. number } (kind #oids or #effectIds), #lookUp: with { home. token. oids } (lookUpRequest:; TM5's slice 5i2), #renew with true from a machine that stays, and with whether it stays and true from one that rotates its key in place of the renewal where an order names it (rotatingRequest:; slice 7h), #attest: with { caller. session }, #act: with { act's name. argument. key } (TM7's slice 7g)."
	| structure |
	structure := self structureOf: someBytes.
	(structure first = 1 and: [ structure size = 1 ]) ifTrue: [ ^ #(#deployment #()) ].
	(structure first = 1 and: [ structure size = 2 and: [ (structure at: 2) = 2 ] ]) ifTrue: [ ^ #(#deployment #(2)) ].
	(structure first = 2 and: [ structure size = 2 and: [ (structure at: 2) class == ByteArray ] ]) ifTrue: [ ^ self readOnly: { #session:. { structure at: 2 } } ].
	(structure first = 3 and: [ structure size = 3 and: [ (structure at: 2) class == ByteArray and: [ (TesseraTrustRecords isUnsigned: (structure at: 3)) ] ] ]) ifTrue: [
		^ self readOnly: { #close:. { { structure at: 2. structure at: 3 } } } ].
	(structure first = 4 and: [ (structure size = 3 or: [ structure size = 5 ]) and: [ structure allButFirst allSatisfy: [ :each | TesseraTrustRecords isUnsigned: each ] ] ]) ifTrue: [
		^ self readOnly: { #runs:. { structure allButFirst } } ].
	(structure first = 5 and: [ (structure size = 4 or: [ structure size = 5 and: [ (structure at: 5) class == ByteArray and: [ (structure at: 5) size = 16 ] ] ]) and: [ (structure at: 2) class == ByteArray and: [ (TesseraTrustRecords isUnsigned: (structure at: 3)) and: [ (structure at: 4) class == ByteArray ] ] ] ]) ifTrue: [
		^ self readOnly: { #lease:. { structure allButFirst } } ].
	(structure first = 8 and: [ structure size = 5 and: [ (structure allButFirst allSatisfy: [ :each | TesseraTrustRecords isUnsigned: each ]) and: [ #(1 2) includes: (structure at: 4) ] ] ]) ifTrue: [
		^ self readOnly: { #range:. { { structure at: 2. structure at: 3. #(#oids #effectIds) at: (structure at: 4). structure at: 5 } } } ].
	(structure first = 9 and: [ structure size = 4 and: [ (TesseraTrustRecords isUnsigned: (structure at: 2)) and: [ (TesseraTrustRecords isUnsigned: (structure at: 3)) and: [ self isOidList: (structure at: 4) ] ] ] ]) ifTrue: [
		^ self readOnly: { #lookUp:. { { structure at: 2. structure at: 3. structure at: 4 } } } ].
	(structure first = 10 and: [ structure size = 1 ]) ifTrue: [ ^ #(#renew #()) ].
	(structure first = 10 and: [ structure size = 2 and: [ (structure at: 2) == true ] ]) ifTrue: [ ^ self readOnly: { #renew. { true } } ].
	(structure first = 10 and: [ structure size = 3 and: [ (structure at: 3) == true and: [ (structure at: 2) == true or: [ (structure at: 2) == false ] ] ] ]) ifTrue: [
		^ self readOnly: { #renew. { structure at: 2. true } } ].
	(structure first = 11 and: [ structure size = 3 and: [ (structure at: 2) class == ByteArray and: [ (TesseraTrustRecords isUnsigned: (structure at: 3)) ] ] ]) ifTrue: [
		^ self readOnly: { #attest:. { { structure at: 2. structure at: 3 } } } ].
	(structure first = 12 and: [ self isAct: structure ]) ifTrue: [
		^ self readOnly: { #act:. { { self acts at: (structure at: 2). structure at: 3. structure at: 4 } } } ].
	(structure first = 13 and: [ self isStep: structure ]) ifTrue: [
		^ self readOnly: { #step:. { { self steps at: (structure at: 2). structure at: 3. structure at: 4 } } } ].
	^ self refuse: 'no request of the authority''s wire'
]

{ #category : #answers }
TesseraAuthorityWire class >> sessionBytes: aStatement [
	^ TesseraTce encode: { 2. aStatement }
]

{ #category : #requests }
TesseraAuthorityWire class >> sessionRequest: aCallerName [
	"A question for a session issued to aCallerName (a String, or its UTF-8 bytes)."
	^ TesseraTce encode: { 2. self bytesOf: aCallerName }
]

{ #category : #structures }
TesseraAuthorityWire class >> structureOf: someBytes [
	"The decoded array of a payload, not empty and tagged by an integer, or a TesseraFrameError."
	| structure |
	structure := [ TesseraTce decode: someBytes ] on: TesseraEncodingError do: [ :e | e return: nil ].
	(structure isArray and: [ structure notEmpty and: [ structure first isInteger ] ]) ifFalse: [ ^ self refuse: 'not a form of the authority''s wire' ].
	^ structure
]

{ #category : #requests }
TesseraAuthorityWire class >> rangeRequest: aRequest [
	"A home's request for a further range, { home. incarnation. kind. number } (kind #oids or #effectIds; TM4's slice 4f5)."
	^ TesseraTce encode: { 8. aRequest first. aRequest at: 2. #(#oids #effectIds) indexOf: (aRequest at: 3). aRequest at: 4 }
]

{ #category : #answers }
TesseraAuthorityWire class >> rangeBytes: aKind number: aNumber range: aRange [
	"A further range the authority answered: [8, kind, number, low, high]."
	^ TesseraTce encode: { 8. #(#oids #effectIds) indexOf: aKind. aNumber. aRange first. aRange last }
]

{ #category : #answers }
TesseraAuthorityWire class >> rangeBytes: aKind number: aNumber range: aRange home: aHome [
	"A further range the authority answered for aHome: [8, kind, number, low, high, home], so that a node of several homes hands it to that home's replica (TM5's slice 5i1)."
	^ TesseraTce encode: { 8. #(#oids #effectIds) indexOf: aKind. aNumber. aRange first. aRange last. aHome }
]

{ #category : #requests }
TesseraAuthorityWire class >> lookUpRequest: aRequest [
	"A staging leader's lookup that its node sends to the identity authority (§1.2 rule 5, 'The lookup'; TM5's slice 5i2), aRequest { home. token. oids }: the home whose leader asked and its token, which the answer repeats so that the node hands it to that home, and the OIDs to look up, a non-empty Array of OIDs (isOid:)."
	(aRequest size = 3 and: [ aRequest first isInteger and: [ (aRequest at: 2) isInteger and: [ self isOidList: (aRequest at: 3) ] ] ]) ifFalse: [ ^ self refuse: 'a lookup that is not { home. token. oids }' ].
	^ TesseraTce encode: { 9. aRequest first. aRequest at: 2. (aRequest at: 3) asArray }
]

{ #category : #structures }
TesseraAuthorityWire class >> isOidList: aStructure [
	"Whether aStructure is a lookup's OIDs: a non-empty Array of OIDs (isOid:)."
	^ aStructure isArray and: [ aStructure notEmpty and: [ aStructure allSatisfy: [ :each | self isOid: each ] ] ]
]

{ #category : #structures }
TesseraAuthorityWire class >> isLookupPairs: aStructure [
	"Whether aStructure is a lookup's answers: a non-empty Array of { oid. range }, the OID as isOid: takes it, the range nil or the record { home. low. high } of three Integers, low not above high (TESSERA v1.6, slice 5m)."
	^ aStructure isArray and: [ aStructure notEmpty and: [ aStructure allSatisfy: [ :each |
		each isArray and: [ each size = 2 and: [ (self isOid: each first) and: [ each last isNil or: [ self isRangeRecord: each last ] ] ] ] ] ] ]
]

{ #category : #structures }
TesseraAuthorityWire class >> isOid: anObject [
	"Whether anObject is an OID as the port writes one: 16 bytes, the home's 64 bits and the serial's (TesseraOids oidOfHome:serial:; §1.1.1)."
	^ anObject class == ByteArray and: [ anObject size = 16 ]
]

{ #category : #structures }
TesseraAuthorityWire class >> isRangeRecord: aStructure [
	"Whether aStructure is the record of a reservation a lookup answers, { home. low. high }: three Integers, the serials low to high of that home's OIDs (TesseraAuthority rangeOfOid:; TESSERA v1.6, slice 5m)."
	^ aStructure isArray and: [ aStructure size = 3 and: [ (aStructure allSatisfy: [ :each | each isInteger ]) and: [ (aStructure at: 2) <= (aStructure at: 3) ] ] ]
]

{ #category : #requests }
TesseraAuthorityWire class >> closeRequest: aCallerName session: aSession [
	"A request that the authority close aSession at the authority at its caller's request (§1.5; TM6's slice 6b): [3, caller, session], the caller's name as UTF-8 bytes, as a session request names it (sessionRequest:). Answered with its certification (closedBytes:), or refused."
	^ TesseraTce encode: { 3. self bytesOf: aCallerName. aSession }
]

{ #category : #requests }
TesseraAuthorityWire class >> runsRequest: aLow limit: aCount [
	"A request for the runs of sessions closed at the authority at or above aLow, at most aCount of them (§1.5; TM6's slices 6b and 6c): [4, low, limit]. Answered with their type-3 statements and whether more remain (runsBytes:more:), or refused; the authority's loop answers no more than TesseraProfile certifiedRunsPerAnswer."
	^ TesseraTce encode: { 4. aLow. aCount }
]

{ #category : #answers }
TesseraAuthorityWire class >> closedBytes: aStatement [
	"The answer to a close at the authority: [3, statement], the authority's certification of the closed run that holds the session (type 3; TM6's slice 6b; one signature for a run since TM7's slice 7i)."
	^ TesseraTce encode: { 3. aStatement }
]

{ #category : #answers }
TesseraAuthorityWire class >> runsBytes: someStatements more: aBoolean [
	"The answer to a request for closed runs: [4, statements, more], each statement the authority's certification of one run (type 3), in order, and whether more runs remain past the last (TM6's slice 6b)."
	^ TesseraTce encode: { 4. someStatements asArray. aBoolean }
]

{ #category : #requests }
TesseraAuthorityWire class >> runsRequest: aLow limit: aCount home: aHome token: aToken [
	"A home's request for the runs closed at the authority at or above aLow, at most aCount of them (TM6's slice 6c): [4, low, limit, home, token]; the answer names the home and the token again (runsBytes:more:home:token:), so that a node whose homes share its one connection to the authority sends it to the home that asked, and that home to the request it answers."
	^ TesseraTce encode: { 4. aLow. aCount. aHome. aToken }
]

{ #category : #answers }
TesseraAuthorityWire class >> runsBytes: someStatements more: aBoolean home: aHome token: aToken [
	"The answer to a home's request for closed runs: [4, statements, more, home, token], the home and token its request named (runsRequest:limit:home:token:; TM6's slice 6c)."
	^ TesseraTce encode: { 4. someStatements asArray. aBoolean. aHome. aToken }
]

{ #category : #lookups }
TesseraAuthorityWire class >> lookedUpBytes: aHome token: aToken answers: somePairs [
	"The answer to a lookup (lookUpRequest:; TM5's slice 5i2): the home and token it repeats, and for each OID asked { oid. range } in the request's order, range the record of the reservation whose range holds it, { home. low. high }, or nil (TesseraAuthority rangeOfOid:; TESSERA v1.6, slice 5m). It names no machine: who answered, the channel says (§1.2 rule 5, 'The lookup')."
	^ TesseraTce encode: { 9. aHome. aToken. (somePairs collect: [ :each | { each first. each last } ]) asArray }
]

{ #category : #requests }
TesseraAuthorityWire class >> renewalRequest [
	"A machine's request to renew the credential it opened the channel under, and for the rotation orders that name it (§6.5.3, 'Renewal'): [10]. It names nobody, since the channel does."
	^ TesseraTce encode: #(10)
]

{ #category : #answers }
TesseraAuthorityWire class >> renewalBytes: aRenewal [
	"The answer to a renewal: [10, issuer, floor, credential, orders, authority], the first three and the last signed objects, orders the 16-byte identifiers of the machine's unused rotation orders, authority the credential of the issuer's own machine, under which it signs its statements (TesseraIssuingAuthority renewUnder:)."
	^ TesseraTce encode: { 10 } , aRenewal
]

{ #category : #structures }
TesseraAuthorityWire class >> isRenewal: aStructure [
	^ aStructure size = 6
		and: [ (#(2 3 4 6) allSatisfy: [ :i | (aStructure at: i) class == ByteArray ])
		and: [ self isOrderList: (aStructure at: 5) ] ]
]

{ #category : #requests }
TesseraAuthorityWire class >> stayingRequest [
	"A renewal request of a machine that stays on the channel: [10, true]. The issuer's machine answers it, and sends another answer to a renewal, unasked, whenever its floor, its epoch or its own credential changed (TM7's slice 7g)."
	^ TesseraTce encode: { 10. true }
]

{ #category : #requests }
TesseraAuthorityWire class >> attestRequest: aCallerName session: aSession [
	"A caller's request that the authority state anew that it issued aSession to it (§6.5.5, 'Re-attestation'): [11, caller, session], answered as a request for a session is."
	^ TesseraTce encode: { 11. self bytesOf: aCallerName. aSession }
]

{ #category : #requests }
TesseraAuthorityWire class >> acts [
	"The acts that an operator asks of the identity authority (§6.5.3, 'Exclusion' and 'Provisioning'; §6.3), by their numbers on the wire: a credential revoked, a machine excluded, a machine provisioned to enroll, the mark of a contested one cleared, what stands of a machine told; and a key rotation ordered, and an unused order withdrawn (§6.5.3, 'Key rotation'; slice 7h)."
	^ #(#revoke #exclude #expect #clearMark #account #order #withdraw)
]

{ #category : #requests }
TesseraAuthorityWire class >> actRequest: aName argument: anArgument key: aKey [
	"An operator's request for the act aName (acts) under its key: [12, act, argument, key], argument a credential's identity for a revocation, { machine. roles } for a provisioning, an order's identifier for a withdrawal, and a machine's identity otherwise. The channel names who asks."
	^ TesseraTce encode: { 12. self acts indexOf: aName. anArgument. aKey }
]

{ #category : #answers }
TesseraAuthorityWire class >> accountBytes: anAccount [
	"The answer to an operator's act: [12, machine, provisioning, enabled, contested, credentials, floor sequence, floor epoch, epoch, words, orders], credentials being [identity, epoch, how] for each that stands, and orders the identifiers of the machine's unused rotation orders (TesseraIssuingAuthority accountOf:words:). The machine is nil where the act named a credential that no machine holds any more."
	^ TesseraTce encode: { 12 } , anAccount
]

{ #category : #structures }
TesseraAuthorityWire class >> isAccount: aStructure [
	^ aStructure size = 11
		and: [ ((aStructure at: 2) isNil or: [ (aStructure at: 2) class == ByteArray ])
		and: [ ((aStructure at: 3) isNil or: [ (aStructure at: 3) isInteger ])
		and: [ (#(4 5) allSatisfy: [ :i | (aStructure at: i) == true or: [ (aStructure at: i) == false ] ])
		and: [ ((aStructure at: 6) isArray and: [ (aStructure at: 6) allSatisfy: [ :each |
			each isArray and: [ each size = 3 and: [ each first class == ByteArray and: [ (each at: 2) isInteger and: [ (each at: 3) isInteger ] ] ] ] ] ])
		and: [ (#(7 8 9) allSatisfy: [ :i | (aStructure at: i) isInteger ])
		and: [ (aStructure at: 10) class == ByteArray
		and: [ self isOrderList: (aStructure at: 11) ] ] ] ] ] ] ]
]

{ #category : #structures }
TesseraAuthorityWire class >> isAct: aStructure [
	(aStructure size = 4 and: [ (aStructure at: 2) isInteger and: [ ((aStructure at: 2) between: 1 and: self acts size) and: [ (aStructure at: 4) class == ByteArray ] ] ])
		ifFalse: [ ^ false ].
	(self acts at: (aStructure at: 2)) == #expect ifFalse: [ ^ (aStructure at: 3) class == ByteArray ].
	^ (aStructure at: 3) isArray
		and: [ (aStructure at: 3) size = 2
		and: [ (aStructure at: 3) first class == ByteArray
		and: [ ((aStructure at: 3) at: 2) isArray
		and: [ ((aStructure at: 3) at: 2) allSatisfy: [ :each | TesseraTrustRecords isRole: each ] ] ] ] ]
]

{ #category : #structures }
TesseraAuthorityWire class >> isOrderList: aStructure [
	"Whether aStructure is a list of rotation orders' identifiers, 16 bytes each."
	^ aStructure isArray and: [ aStructure allSatisfy: [ :each | each class == ByteArray and: [ each size = 16 ] ] ]
]

{ #category : #requests }
TesseraAuthorityWire class >> rotatingRequest: aBoolean [
	"A renewal request of a machine that will rotate its key in place of the renewal where an order names it (§6.5.3, 'Key rotation' 3; TM7's slice 7h): [10, stays, true], aBoolean saying whether it stays on the channel. Where an unused order names it, the answer brings the credential that it has, and none is issued at a newer epoch; a machine that could not rotate asks without this."
	^ TesseraTce encode: { 10. aBoolean. true }
]

{ #category : #restoring }
TesseraAuthorityWire class >> steps [
	"What a restoration asks of the identity authority (§6.4.3; TM9's slice 9g1), by their numbers on the wire. By an operator: a lineage reserved, or its reservation withdrawn, its issuer made and begun (TesseraTrustSetup), the present lineage fenced, a group begun from a recovered state, the baseline declared, a body given up, a backup said to be destroyed, or all that one can stand in for, what stands told, what is kept of an old voter recorded, and a home ordered to commit what was found out. By a machine of the new group: its backup confirmed, its storage shown, and the orders for its homes fetched, the results of earlier ones with that. By either: a backup registered."
	^ #(#register #reserve #makeIssuer #beginIssuer #fence #recover #confirm #show #declare #surrender #destroy #standing #keep #settle #orders #unreserve #decisions #destroyOlder)
]

{ #category : #restoring }
TesseraAuthorityWire class >> nameOfStep: aName [
	"What the refusal of a step names in the place of a request's ID (refusedBytes:text:), so that a node that asked for several knows which was refused."
	^ aName asString utf8Encoded
]

{ #category : #restoring }
TesseraAuthorityWire class >> stepRequest: aName argument: anArgument key: aKey [
	"[13, step, argument, key]. The argument: { description. statement. credential } of a backup for register; { lineage. groups } for reserve, each group { number. machines. digest }; { lineage. the one reserved } for fence; { group. lineage. description. the old lineage whose voters were read. a digest of what was said of them then } for recover; { group. storage } for confirm and show, whose machine the channel names; { lineage. places } for declare, each place { group. machine }; { lineage. whether its body is given up whatever is open } for surrender, answered with what that leaves (TesseraLineages leftBy:); a lineage for unreserve; a digest for destroy and destroyOlder; { lineage. group. machine. kind. digest or nil } for keep; { group. home. the order's bytes. what tells this asking from another } for settle, answered with the home's result or nil; { group. nil, or { home. the order's digest. its result's bytes } } for orders, answered with { home. the next order's bytes } or nil; { home. n } for decisions, those about its requests among the orders from the n-th on; nil for the others. The key is an operator's (§6.3), and empty where a machine asks."
	^ TesseraTce encode: { 13. self steps indexOf: aName. anArgument. aKey }
]

{ #category : #restoring }
TesseraAuthorityWire class >> isResult: aStructure [
	^ aStructure isArray and: [ aStructure size = 3 and: [
		(TesseraTrustRecords isUnsigned: aStructure first) and: [
			((aStructure at: 2) class == ByteArray and: [ (aStructure at: 2) size = 48 ]) and: [ aStructure last class == ByteArray ] ] ] ]
]

{ #category : #restoring }
TesseraAuthorityWire class >> stepBytes: aName result: aStructure [
	"The answer to a step: [13, step, result], as TesseraRestorationDesk makes it."
	^ TesseraTce encode: { 13. self steps indexOf: aName. aStructure }
]

{ #category : #restoring }
TesseraAuthorityWire class >> isStep: aStructure [
	| name argument |
	(aStructure size = 4 and: [ (aStructure at: 2) isInteger and: [ ((aStructure at: 2) between: 1 and: self steps size) and: [ (aStructure at: 4) class == ByteArray ] ] ]) ifFalse: [ ^ false ].
	name := self steps at: (aStructure at: 2).
	argument := aStructure at: 3.
	(#(#makeIssuer #beginIssuer #standing) includes: name) ifTrue: [ ^ argument isNil ].
	name == #unreserve ifTrue: [ ^ TesseraTrustRecords isUnsigned: argument ].
	(name == #destroy or: [ name == #destroyOlder ]) ifTrue: [ ^ argument class == ByteArray ].
	name == #keep ifTrue: [
		^ argument isArray and: [ argument size = 5 and: [
			((argument at: 3) class == ByteArray) and: [
				(#(1 2 4) allSatisfy: [ :each | TesseraTrustRecords isUnsigned: (argument at: each) ]) and: [
					argument last isNil or: [ argument last class == ByteArray ] ] ] ] ] ].
	(argument isArray and: [ argument size = (name == #recover ifTrue: [ 5 ] ifFalse: [ name == #settle ifTrue: [ 4 ] ifFalse: [ name == #register ifTrue: [ 3 ] ifFalse: [ 2 ] ] ]) ]) ifFalse: [ ^ false ].
	name == #register ifTrue: [ ^ argument allSatisfy: [ :each | each class == ByteArray ] ].
	(TesseraTrustRecords isUnsigned: argument first) ifFalse: [ ^ false ].
	name == #surrender ifTrue: [ ^ argument last == true or: [ argument last == false ] ].
	name == #orders ifTrue: [ ^ argument last isNil or: [ self isResult: argument last ] ].
	(#(#recover #settle) includes: name) ifTrue: [
		((TesseraTrustRecords isUnsigned: (argument at: 2)) and: [ (argument at: 3) class == ByteArray ]) ifFalse: [ ^ false ].
		^ argument last class == ByteArray and: [ name == #settle or: [ TesseraTrustRecords isUnsigned: (argument at: 4) ] ] ].
	(name == #fence or: [ name == #decisions ]) ifTrue: [ ^ TesseraTrustRecords isUnsigned: argument last ].
	(#(#confirm #show) includes: name) ifTrue: [ ^ argument last class == ByteArray and: [ argument last size = 16 ] ].
	argument last isArray ifFalse: [ ^ false ].
	name == #declare ifTrue: [ ^ argument last allSatisfy: [ :each | each isArray and: [ each size = 2 and: [ (TesseraTrustRecords isUnsigned: each first) and: [ each last class == ByteArray ] ] ] ] ].
	^ argument last allSatisfy: [ :each | each isArray and: [ each size = 3 and: [ (TesseraTrustRecords isUnsigned: each first) and: [ each last class == ByteArray and: [ (each at: 2) isArray and: [ (each at: 2) allSatisfy: [ :one | one class == ByteArray ] ] ] ] ] ] ]
]
