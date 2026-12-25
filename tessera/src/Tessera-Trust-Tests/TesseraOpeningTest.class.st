"The opening of a secure channel (TESSERA §6.5.4; edition 17 R9.4) without a socket: two TesseraOpenings exchange their messages over a stand-in of the carrier's exporter, under TesseraDigestSuite, whose signatures fail for a changed byte. The cases: a channel opened between two voters, and what each side then knows; the order of the two messages; a relay between two connections; altered contexts; roles that are not held, not admitted or not the credential's; another root, another issuer; floors met before the peer is judged, older ones ignored, false ones refused; malformed messages; every byte of a message that matters. And what an open channel is to a floor (TesseraChannel), and the two pools (TesseraChannelPools)."
Class {
	#name : #TesseraOpeningTest,
	#superclass : #TesseraTrustTestCase,
	#category : 'Tessera-Trust-Tests'
}

{ #category : #helpers }
TesseraOpeningTest >> body: aBody at: anIndex put: anElement [
	"aBody with another element at anIndex."
	| parts |
	parts := (TesseraTce decode: aBody) copy.
	parts at: anIndex put: anElement.
	^ TesseraTce encode: parts
]

{ #category : #helpers }
TesseraOpeningTest >> bodyOf: aMessage [
	"An opening message without the length before it, which must be its size."
	| body |
	body := aMessage copyFrom: 5 to: aMessage size.
	self assert: (TesseraTrustRecords openingLengthOf: (aMessage copyFrom: 1 to: 4)) equals: body size.
	^ body
]

{ #category : #helpers }
TesseraOpeningTest >> exporter: aConnection [
	"What stands for the exporter of the carrier connection named aConnection."
	^ [ :context | TesseraSha384 digestOf: aConnection utf8Encoded , context ]
]

{ #category : #helpers }
TesseraOpeningTest >> initiate: aTrust to: aMachine [
	^ TesseraOpening initiate: aTrust role: self voter to: aMachine utf8Encoded role: self voter exporter: (self exporter: 'one')
]

{ #category : #helpers }
TesseraOpeningTest >> partsOf: signedBytes [
	^ TesseraTrustRecords partsOfSigned: signedBytes
]

{ #category : #helpers }
TesseraOpeningTest >> respond: aTrust [
	"A responder on the path of voters."
	^ TesseraOpening respond: aTrust admitting: [ :context | context initiatorRole = self voter ] exporter: (self exporter: 'one')
]

{ #category : #tests }
TesseraOpeningTest >> testTwoMachinesOpenAChannel [
	"Each side proves its credential over the one binding, and each then knows the other's record and role. The responder's proof names the initiator's credential, the initiator's names none."
	| one two first second sent answered |
	one := self initiate: (self voterNamed: 'node-1') to: 'node-2'.
	two := self respond: (self voterNamed: 'node-2').
	self assert: one channel isNil.
	sent := self bodyOf: one message.
	two receive: sent.
	answered := self bodyOf: two message.
	one receive: answered.
	first := one channel.
	second := two channel.
	self assert: first context equals: second context.
	self assert: first peer equals: second own.
	self assert: first own equals: second peer.
	self assert: first peer machineId equals: 'node-2' utf8Encoded.
	self assert: second peer machineId equals: 'node-1' utf8Encoded.
	self assert: first peerRole equals: self voter.
	self assert: second ownRole equals: self voter.
	self assert: second peer publicKey equals: (TesseraDigestSuite publicKeyOf: 'node-1').
	self assert: (TesseraChannelProof fromSigned: (TesseraTce encode: ((TesseraTce decode: sent) at: 4))) peerCredential isNil.
	self assert: (TesseraChannelProof fromSigned: (TesseraTce encode: ((TesseraTce decode: answered) at: 4))) peerCredential equals: first own identity
]

{ #category : #tests }
TesseraOpeningTest >> testTheInitiatorOpensFirst [
	"R9.4, 'Opening message': the responder has nothing to send before it has judged the initiator's message, and neither side takes a second one."
	| one two sent |
	one := self initiate: (self voterNamed: 'node-1') to: 'node-2'.
	two := self respond: (self voterNamed: 'node-2').
	self assert: (self refusalOf: [ two message ]) equals: 'the initiator opens first'.
	sent := self bodyOf: one message.
	two receive: sent.
	self assert: (self refusalOf: [ two receive: sent ]) equals: 'a second opening message'
]

{ #category : #tests }
TesseraOpeningTest >> testARelayHasTwoBindings [
	"§7.10: a machine in the middle completes a carrier handshake with each side and relays the two openings. The connections have different exporters, so both sides refuse. The responder's answer to the initiator is made on the relay's second connection."
	| one two other answer |
	one := self initiate: (self voterNamed: 'node-1') to: 'node-2'.
	two := TesseraOpening respond: (self voterNamed: 'node-2') admitting: [ :context | true ] exporter: (self exporter: 'two').
	self assert: (self refusalOf: [ two receive: (self bodyOf: one message) ]) equals: 'a proof bound to another connection'.
	self assert: two channel isNil.
	other := TesseraOpening initiate: (self voterNamed: 'node-1') role: self voter to: 'node-2' utf8Encoded role: self voter exporter: (self exporter: 'two').
	answer := TesseraOpening respond: (self voterNamed: 'node-2') admitting: [ :context | true ] exporter: (self exporter: 'two').
	answer receive: (self bodyOf: other message).
	self assert: (self refusalOf: [ one receive: (self bodyOf: answer message) ]) equals: 'a proof bound to another connection'.
	self assert: one channel isNil
]

{ #category : #tests }
TesseraOpeningTest >> testAnAlteredContextIsRefused [
	"§7.10: another suite, profile version, deployment, lineage or identity in an opening. The responder refuses what it is not, and an identity or a role that it could take changes the binding or is not the credential's. The initiator takes back only the bytes it sent."
	| node1 node2 sent two |
	node1 := { 'node-1' utf8Encoded. self voter }.
	node2 := { 'node-2' utf8Encoded. self voter }.
	sent := self bodyOf: (self initiate: (self voterNamed: 'node-1') to: 'node-2') message.
	{ { 45. 0. 'MT-P0-1-v6' utf8Encoded. self deployment. 1. node1. node2 }.
	{ 45. 1. 'MT-P0-1-v5' utf8Encoded. self deployment. 1. node1. node2 }.
	{ 45. 1. 'MT-P0-1-v6' utf8Encoded. 'deployment-2' utf8Encoded. 1. node1. node2 }.
	{ 45. 1. 'MT-P0-1-v6' utf8Encoded. self deployment. 2. node1. node2 }.
	{ 45. 1. 'MT-P0-1-v6' utf8Encoded. self deployment. 1. { 'node-3' utf8Encoded. self voter }. node2 }.
	{ 45. 1. 'MT-P0-1-v6' utf8Encoded. self deployment. 1. node1. { 'node-3' utf8Encoded. self voter } }.
	{ 45. 1. 'MT-P0-1-v6' utf8Encoded. self deployment. 1. { 'node-1' utf8Encoded. TesseraTrustRecords enrollee }. { 'node-2' utf8Encoded. TesseraTrustRecords identityAuthority } } } do: [ :each |
		self
			should: [ (self respond: (self voterNamed: 'node-2')) receive: (self body: sent at: 3 put: (TesseraTce encode: each)) ]
			raise: TesseraTrustRefused ].
	two := self respond: (self voterNamed: 'node-2').
	two receive: sent.
	self assert: (self refusalOf: [ (self initiate: (self voterNamed: 'node-1') to: 'node-3') receive: (self bodyOf: two message) ]) equals: 'another context than the one sent'
]

{ #category : #tests }
TesseraOpeningTest >> testAuthorityDescendsFromTheRoot [
	"§6.5.3: an issuer that another root signed, a credential that another issuer signed, a credential of another machine, and a proof made with another key."
	| sent node2 |
	sent := self bodyOf: (self initiate: (self voterNamed: 'node-1') to: 'node-2') message.
	node2 := [ self respond: (self voterNamed: 'node-2') ].
	self assert: (self refusalOf: [ node2 value receive: (self body: sent at: 2 put: (self partsOf: (self issuerSignedBy: 'root-2'))) ]) equals: 'a signature that does not verify'.
	self
		assert: (self refusalOf: [ node2 value receive: (self body: sent at: 1 put: (self partsOf: (self credentialOf: 'node-1' roles: { self voter } epoch: 4 by: 'issuer-2'))) ])
		equals: 'a signature that does not verify'.
	self
		assert: (self refusalOf: [ node2 value receive: (self body: sent at: 1 put: (self partsOf: (self credentialOf: 'node-3' roles: { self voter } epoch: 4 by: 'issuer'))) ])
		equals: 'a credential of another machine than the context names'.
	self
		assert: (self refusalOf: [ node2 value receive: (self body: sent at: 4 put: { ((TesseraTce decode: sent) at: 4) first. (self suite sign: ((TesseraTce decode: sent) at: 4) first context: 'TESSERA-TS1:channel' key: 'node-3') }) ])
		equals: 'a signature that does not verify'
]

{ #category : #tests }
TesseraOpeningTest >> testAFloorIsMetBeforeThePeerIsJudged [
	"R9.4, 'Order of checks': the responder installs the higher floor of the initiator, tells those who watch, and judges under it; so it learns of a revocation from the opening of a third machine. A floor that refuses the initiator's own credential refuses the opening that carries it, and one that refuses the responder's own ends it too, each floor kept."
	| told node2 third |
	told := OrderedCollection new.
	third := self identityOf: 'node-3' roles: { self voter }.
	node2 := self voterNamed: 'node-2'.
	node2 whenFloorRises: [ :floor | told addLast: floor sequence ].
	(self respond: node2) receive: (self bodyOf: (self initiate: (self trustOf: 'node-1' roles: { self voter } floor: (self floor: 9 epoch: 3 revoked: { third })) to: 'node-2') message).
	self assert: told asArray equals: #(9) asArray.
	self assert: node2 floor sequence equals: 9.
	self
		assert: (self refusalOf: [ (self respond: node2) receive: (self bodyOf: (self initiate: (self voterNamed: 'node-3') to: 'node-2') message) ])
		equals: 'a credential that the floor refuses'.
	self
		assert: (self refusalOf: [ (self respond: node2) receive: (self body: (self bodyOf: (self initiate: (self voterNamed: 'node-1') to: 'node-2') message) at: 5 put: (self partsOf: (self floor: 10 epoch: 5 revoked: #()))) ])
		equals: 'a credential that the floor refuses'.
	self assert: node2 floor sequence equals: 10.
	self assert: (self refusalOf: [ self initiate: node2 to: 'node-1' ]) equals: 'this machine''s own credential does not stand'
]

{ #category : #tests }
TesseraOpeningTest >> testAFloorThatRefusesThisSideEndsTheOpening [
	"§6.5.4, 'Ending': the initiator's floor revokes the responder's own credential, which the responder had not seen. It installs the floor, sends nothing and opens nothing."
	| node2 two mine |
	mine := self identityOf: 'node-2' roles: { self voter }.
	node2 := self voterNamed: 'node-2'.
	two := self respond: node2.
	self
		assert: (self refusalOf: [ two receive: (self bodyOf: (self initiate: (self trustOf: 'node-1' roles: { self voter } floor: (self floor: 8 epoch: 3 revoked: { mine })) to: 'node-2') message) ])
		equals: 'this machine''s own credential does not stand'.
	self assert: node2 floor sequence equals: 8.
	self assert: two channel isNil.
	self should: [ two message ] raise: TesseraTrustRefused
]

{ #category : #tests }
TesseraOpeningTest >> testAnOlderFloorIsIgnoredAndAFalseOneRefused [
	"§6.5.3: a floor whose sequence is not higher changes nothing, and the opening goes on under the held one; one of a higher sequence that does not verify, or that withdraws a revocation, refuses the opening, and the held one stays."
	| node2 sent held |
	held := self floor: 7 epoch: 3 revoked: { self identityOf: 'node-3' roles: { self voter } }.
	node2 := self trustOf: 'node-2' roles: { self voter } floor: held.
	(self respond: node2) receive: (self bodyOf: (self initiate: (self trustOf: 'node-1' roles: { self voter } floor: (self floor: 5 epoch: 2 revoked: #())) to: 'node-2') message).
	self assert: node2 floor signed equals: held.
	sent := self bodyOf: (self initiate: (self voterNamed: 'node-1') to: 'node-2') message.
	self
		assert: (self refusalOf: [ (self respond: node2) receive: (self body: sent at: 5 put: { (self partsOf: (self floor: 8 epoch: 3 revoked: { self identityOf: 'node-3' roles: { self voter } })) first. #[1 2 3] }) ])
		equals: 'a signature that does not verify'.
	self
		assert: (self refusalOf: [ (self respond: node2) receive: (self body: sent at: 5 put: (self partsOf: (self floor: 8 epoch: 3 revoked: #()))) ])
		equals: 'a floor of a higher sequence that withdraws a revocation'.
	self assert: node2 floor signed equals: held
]

{ #category : #tests }
TesseraOpeningTest >> testAMalformedMessageIsRefused [
	"Four elements are a request's and six an answer's (R9.5); an element that is no signed object, a context that is not bytes; bytes that are no encoding; more than the opening bound."
	| sent parts node2 |
	sent := self bodyOf: (self initiate: (self voterNamed: 'node-1') to: 'node-2') message.
	parts := TesseraTce decode: sent.
	node2 := self voterNamed: 'node-2'.
	{ TesseraTce encode: (parts copyFrom: 1 to: 4). TesseraTce encode: (parts copyWith: parts first). TesseraTce encode: 5. #[]. #[255 0 1]. ByteArray new: TesseraProfile openingBound + 1 } do: [ :each |
		self should: [ (self respond: node2) receive: each ] raise: TesseraTrustRefused ].
	1 to: 5 do: [ :i |
		{ nil. 7. #[1 2]. { #[1]. #[2] }. { 1. 2 } } do: [ :each |
			self should: [ (self respond: node2) receive: (self body: sent at: i put: each) ] raise: TesseraTrustRefused ] ].
	(self respond: node2) receive: sent
]

{ #category : #tests }
TesseraOpeningTest >> testNoByteOfAMessageCanBeChanged [
	"One bit changed at every third byte of the initiator's message, at a responder whose floor is older, so that every element is verified: each is refused."
	| sent trust |
	sent := self bodyOf: (self initiate: (self voterNamed: 'node-1') to: 'node-2') message.
	trust := [ self trustOf: 'node-2' roles: { self voter } floor: (self floor: 2 epoch: 1 revoked: #()) ].
	1 to: sent size by: 3 do: [ :i | | changed |
		changed := sent asByteBuffer.
		changed at: i put: ((sent at: i) bitXor: 1).
		self should: [ (self respond: trust value) receive: changed asByteArray ] raise: TesseraTrustRefused ].
	(self respond: trust value) receive: sent
]

{ #category : #tests }
TesseraOpeningTest >> testAFloorEndsAChannelByEitherCredential [
	"§6.5.4, 'Ending': a channel ends under a floor that refuses the peer's credential or the machine's own, by a revocation or by the epoch, and stands under one that revokes a third machine's."
	| one two channel floorOf |
	one := self initiate: (self voterNamed: 'node-1') to: 'node-2'.
	two := self respond: (self voterNamed: 'node-2').
	two receive: (self bodyOf: one message).
	channel := two channel.
	floorOf := [ :revoked :epoch | TesseraFloor fromSigned: (self floor: 9 epoch: epoch revoked: revoked) ].
	self assert: (channel isRefusedBy: (floorOf value: { channel peer identity } value: 3)).
	self assert: (channel isRefusedBy: (floorOf value: { channel own identity } value: 3)).
	self assert: (channel isRefusedBy: (floorOf value: #() value: 5)).
	self deny: (channel isRefusedBy: (floorOf value: { self identityOf: 'node-3' roles: { self voter } } value: 4))
]

{ #category : #tests }
TesseraOpeningTest >> testThePoolsAreSeparate [
	"§6.5.4, 'Open channels': callers at their bound keep no voter out, a place given back serves the next caller, and the role is the one the context names, for a machine that holds both."
	| pools openAs asCaller asVoter |
	openAs := [ :role | | one two |
		one := TesseraOpening initiate: (self trustOf: 'node-1' roles: { self voter. self caller } floor: (self floor: 7 epoch: 3 revoked: #())) role: role to: 'node-2' utf8Encoded role: self voter exporter: (self exporter: 'one').
		two := TesseraOpening respond: (self voterNamed: 'node-2') admitting: [ :context | true ] exporter: (self exporter: 'one').
		two receive: (self bodyOf: one message).
		two channel ].
	asCaller := openAs value: self caller.
	asVoter := openAs value: self voter.
	pools := TesseraChannelPools callers: 2 others: 1.
	self assert: (pools admit: asCaller).
	self assert: (pools admit: asCaller).
	self deny: (pools admit: asCaller).
	self assert: (pools admit: asVoter).
	self deny: (pools admit: asVoter).
	pools leave: asCaller.
	self assert: (pools admit: asCaller).
	self assert: pools callers equals: 2.
	self assert: pools others equals: 1
]

{ #category : #tests }
TesseraOpeningTest >> testARoleIsHeldAndAdmitted [
	"§6.5.3, 'Role confinement': a machine opens in a role its own credential holds; the responder is asked in one it holds; the path admits the initiator's; and the credential presented holds the role the context claims, whatever the message says."
	| shop asCaller toJournal forged |
	shop := self trustOf: 'shop-1' roles: { self caller } floor: (self floor: 7 epoch: 3 revoked: #()).
	self assert: (self refusalOf: [ self initiate: shop to: 'node-2' ]) equals: 'a role this machine does not hold'.
	asCaller := self bodyOf: (TesseraOpening initiate: shop role: self caller to: 'node-2' utf8Encoded role: self voter exporter: (self exporter: 'one')) message.
	self assert: (self refusalOf: [ (self respond: (self voterNamed: 'node-2')) receive: asCaller ]) equals: 'a role that this path does not admit'.
	toJournal := self bodyOf: (TesseraOpening initiate: (self voterNamed: 'node-1') role: self voter to: 'node-2' utf8Encoded role: TesseraTrustRecords journal exporter: (self exporter: 'one')) message.
	self assert: (self refusalOf: [ (self respond: (self voterNamed: 'node-2')) receive: toJournal ]) equals: 'a role this machine does not hold'.
	forged := self
		body: asCaller
		at: 3
		put: (TesseraTce encode: { 45. 1. 'MT-P0-1-v6' utf8Encoded. self deployment. 1. { 'shop-1' utf8Encoded. self voter }. { 'node-2' utf8Encoded. self voter } }).
	self assert: (self refusalOf: [ (self respond: (self voterNamed: 'node-2')) receive: forged ]) equals: 'a role that the credential does not hold'
]

{ #category : #tests }
TesseraOpeningTest >> testAFirstContactAndOneAfterARenewal [
	"§7.10, 'Mutual': two machines that know nothing of each other's credential open a channel, either of them first, and again once the other has renewed, of which nobody told the first. The initiator's proof names its own credential alone: it cannot know the responder's. The responder's names both."
	| one two before |
	one := self voterNamed: 'node-1'.
	two := self voterNamed: 'node-2'.
	before := two credential identity.
	#(4 5) do: [ :epoch |
		epoch = 5 ifTrue: [ two installIssuer: (self issuerSignedBy: 'root') credential: (self credentialOf: 'node-2' roles: { self voter } epoch: 5 by: 'issuer') key: 'node-2' ].
		self assert: two credential identity = before equals: epoch = 4.
		{ { one. two }. { two. one } } do: [ :pair | | first second sent answered its theirs |
			first := self initiate: pair first to: (pair at: 2) machineId utf8Decoded.
			second := self respond: (pair at: 2).
			sent := self bodyOf: first message.
			second receive: sent.
			answered := self bodyOf: second message.
			first receive: answered.
			self assert: first channel peer identity equals: (pair at: 2) credential identity.
			self assert: second channel peer identity equals: pair first credential identity.
			its := TesseraChannelProof fromSigned: (TesseraTce encode: ((TesseraTce decode: sent) at: 4)).
			self assert: its ownCredential equals: pair first credential identity.
			self assert: its peerCredential isNil.
			theirs := TesseraChannelProof fromSigned: (TesseraTce encode: ((TesseraTce decode: answered) at: 4)).
			self assert: theirs ownCredential equals: (pair at: 2) credential identity.
			self assert: theirs peerCredential equals: pair first credential identity ] ]
]

{ #category : #tests }
TesseraOpeningTest >> testNoFalsificationIsTakenIll [
	"Whatever a stranger sends in place of an opening message, before anything of it is verified, either side refuses it with TesseraTrustRefused: the decoding, the context, the issuer, the floor, the credential and the proof, each read from bytes that nobody vouches for yet."
	| one two sent answered first |
	one := self voterNamed: 'node-1'.
	two := self voterNamed: 'node-2'.
	first := self initiate: one to: 'node-2'.
	sent := self bodyOf: first message.
	self
		assert: (TesseraFalsifier refutationsOf: { { 'sent'. sent } } refusing: { TesseraTrustRefused } do: [ :bytes | (self respond: two) receive: bytes ])
		equals: ''.
	answered := self respond: two.
	answered receive: sent.
	self
		assert: (TesseraFalsifier refutationsOf: { { 'answered'. self bodyOf: answered message } } refusing: { TesseraTrustRefused } do: [ :bytes | (self initiate: one to: 'node-2') receive: bytes ])
		equals: ''
]
