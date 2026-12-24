"What speaks for the identity authority carries its signature, whichever way it comes, and one of today's (TESSERA §7.10, 'Role and path': relayed without signatures, 'Direct and unsigned', the role of a signer; 'Rotation under backlog', the old certification; §6.5.5; TM7's slice 7z), over the deployment of TesseraRisingFloorTest and a home under its authority (homeNamed:), as TesseraFloorFaultsTest has them. A home and a machine's trust are given bytes and never by whom, so that a case here stands for the authority's own channel and for a relay alike; the floor and the renewal go over a true channel.

unsigned: makes of a signed object the ways to leave its signature out: empty, absent, and another object's."
Class {
	#name : #TesseraUnsignedStatementTest,
	#superclass : #TesseraFloorFaultsTest,
	#category : 'Tessera-Node-Tests'
}

{ #category : #accessing }
TesseraUnsignedStatementTest class >> testSelectors [
	"My own cases alone, not those of my superclass."
	^ #(#testAHomeTakesNoUnsignedStatement #testAMachineTakesNoUnsignedFloorOnTheAuthoritysChannel #testAVoterTakesNoUnsignedGrant #testASignerNeedsTheRole #testAnOldCertificationIsRefusedAndANewOneTaken)
]

{ #category : #helpers }
TesseraUnsignedStatementTest >> unsigned: aSignedObject [
	| parts other |
	parts := TesseraTrustRecords partsOfSigned: aSignedObject.
	other := (TesseraTrustRecords partsOfSigned: authority issuer signedIssuer) at: 2.
	^ { TesseraTce encode: { parts first. #[] }.
		parts first.
		TesseraTce encode: { parts first. other } }
]

{ #category : #helpers }
TesseraUnsignedStatementTest >> homeNamed: aName [
	"An open home of the deployment under its authority, over a log of one replica."
	| configuration log home |
	configuration := TesseraNodeMain configurationFromFacts: (authority deploymentFactsOf: 1) index: 1 root: #TesseraStock classes: #(#TesseraStock) trust: (TesseraTestDeployment trustOf: 'node-1' deployment: 'shop').
	log := (Actor spawn: TesseraLocalLog with: (ActorSpec build: [ :spec | spec name: aName , ' log'; arguments: configuration group ])) reference.
	home := (Actor spawn: TesseraCopiedHome with: (ActorSpec build: [ :spec | spec name: aName; arguments: { configuration. log } asReadOnlyCopy ])) reference.
	(home request: #open) observation value.
	^ home
]

{ #category : #helpers }
TesseraUnsignedStatementTest >> answerOf: aHome toCloseOf: aSession with: aStatement [
	"What aHome answers somebody who presents aStatement as the authority's word that aSession is closed: a revision, or the words of the refusal."
	| answer |
	answer := (aHome request: #closeSession: with: (TesseraSessionClose session: aSession requester: 'bob' utf8Encoded statement: aStatement)) observation value.
	^ answer kind = #closed ifTrue: [ answer revision ] ifFalse: [ answer text ]
]

{ #category : #helpers }
TesseraUnsignedStatementTest >> sessionOf: aStatement [
	^ (TesseraStatement fromSigned: aStatement) body first
]

{ #category : #tests }
TesseraUnsignedStatementTest >> testAHomeTakesNoUnsignedStatement [
	"§7.10, 'Role and path': an issuance and a certification of the authority without its signature, then the same facts signed, whoever brings them."
	| home issuance certification |
	home := self homeNamed: 'unsigned home'.
	issuance := authority issueSessionTo: 'alice' utf8Encoded.
	(self unsigned: issuance) do: [ :each | self deny: (self askHome: home to: #verifies: with: { each }) ].
	self assert: (self askHome: home to: #verifies: with: { issuance }).
	certification := authority closeSession: (self sessionOf: issuance) requestedBy: 'alice' utf8Encoded.
	(self unsigned: certification) do: [ :each |
		self assert: (self answerOf: home toCloseOf: (self sessionOf: issuance) with: each) equals: #SessionUnverified ].
	self assert: (self answerOf: home toCloseOf: (self sessionOf: issuance) with: certification) isInteger
]

{ #category : #tests }
TesseraUnsignedStatementTest >> testAMachineTakesNoUnsignedFloorOnTheAuthoritysChannel [
	"§7.10, 'Direct and unsigned': on the channel where the machine stays, the authority itself sends what it tells a machine of a new epoch, the floor in it without its signature. The machine keeps the floor it has and ends the channel; it opens another, on which the same floor, signed, is taken. Nor is a credential taken so, its own or the authority's."
	| keeper trust renewal before link spare |
	keeper := self stayingKeeperOf: 'node-4'.
	trust := keeper trust.
	before := trust floor signed.
	keepers remove: keeper.
	link := loop connections accepted first.
	spare := self spare: 'spare-1'.
	authority obeying: #('ops').
	self turnEpoch.
	authority revoke: spare caller: 'ops' utf8Encoded key: spare.
	renewal := authority renewUnder: trust credential.
	self deny: (renewal at: 2) = before.
	(self unsigned: (renewal at: 2)) do: [ :each | self should: [ trust meetFloor: each issuer: trust issuer ] raise: TesseraTrustRefused ].
	(self unsigned: (renewal at: 3)) do: [ :each | self should: [ trust installIssuer: renewal first credential: each key: trust keyName ] raise: TesseraTrustRefused ].
	(self unsigned: (renewal at: 5)) do: [ :each | self should: [ trust takeAuthority: each issuer: trust issuer ] raise: TesseraTrustRefused ].
	self assert: trust floor signed equals: before.
	self assert: trust credential epoch equals: 1.
	self assert: (loop connections write: (TesseraAuthorityWire renewalBytes: { renewal first. (self unsigned: (renewal at: 2)) first. renewal at: 3. renewal at: 4. renewal at: 5 } asReadOnlyCopy) to: link).
	keepers add: keeper.
	self stepUntil: [ lines notEmpty ].
	self assert: trust floor signed equals: before.
	self stepUntil: [ keeper isStaying and: [ trust floor signed = authority issuer floor signed ] ].
	self assert: trust credential epoch equals: 2
]

{ #category : #tests }
TesseraUnsignedStatementTest >> testAVoterTakesNoUnsignedGrant [
	"The grant of a lease, which the authority sends to the voter that asked, on that voter's channel."
	| holder request grant |
	holder := TesseraLeaseHolder machine: 'node-1' utf8Encoded group: 1 servingEpoch: 1 suite: self suite credential: authority credentialBytes floor: authority floorBytes bootNonce: 7.
	request := holder requestDue.
	authority closeExpiredAt: loop reading.
	authority requestLease: request at: loop reading.
	grant := (authority commitGrants: (authority proposeGrantsAt: loop reading) at: loop reading) first at: 3.
	(self unsigned: grant) do: [ :each | self deny: (holder take: each) ].
	self deny: holder isLive.
	self assert: (holder take: grant).
	self assert: holder isLive
]

{ #category : #helpers }
TesseraUnsignedStatementTest >> machineWithRoles: someRoles [
	"A credential of the issuer's for node-4 in someRoles."
	^ TesseraCredential fromSigned: (self suite
		signRecord: (TesseraTrustRecords machineCredentialSuite: 1 deployment: 'shop' utf8Encoded lineage: 1 epoch: 1 machine: 'node-4' utf8Encoded roles: (TesseraTrustRecords sortedByEncoding: someRoles) publicKey: (self suite publicKeyOf: 'node-4'))
		key: TesseraTrustSuite issuerKeyName)
]

{ #category : #tests }
TesseraUnsignedStatementTest >> testASignerNeedsTheRole [
	"§7.10, 'Role and path': a replica issues a certification that the identity authority alone may issue, over its own credential, its signature true. Refused, and for the role alone: under a credential that has the authority's role beside the replica's, the same machine's is taken."
	| certification fields verified |
	certification := authority closeSession: (self sessionOf: (authority issueSessionTo: 'alice' utf8Encoded)) requestedBy: 'alice' utf8Encoded.
	fields := (TesseraTce decode: (TesseraTrustRecords partsOfSigned: certification) first) asArray.
	verified := [ :signer | | mine |
		mine := (fields collect: [ :each | each = authority credential identity ifTrue: [ signer identity ] ifFalse: [ each ] ]) asArray.
		self refusalOf: [
			(TesseraStatement fromSigned: (self suite signRecord: mine key: 'node-4'))
				verifiedWith: self suite
				signer: signer
				floor: authority issuer floor
				roleKind: 2 ] ].
	self assert: (verified value: (self machineWithRoles: { self voter })) equals: 'a signer without the role 2'.
	self assert: (verified value: (self machineWithRoles: { self voter. TesseraTrustRecords identityAuthority })) isNil
]

{ #category : #tests }
TesseraUnsignedStatementTest >> testAnOldCertificationIsRefusedAndANewOneTaken [
	"§7.10, 'Rotation under backlog': a certification that the authority signed is held back until the floor has passed its signer. The home, though it was told of that signer's credential too, refuses it and stays as it is, and commits on the one that the authority signs for the same run now; the old one is refused still."
	| home first second earlier later signer |
	signer := authority credentialBytes.
	home := self homeNamed: 'home of a late word'.
	first := self sessionOf: (authority issueSessionTo: 'alice' utf8Encoded).
	second := self sessionOf: (authority issueSessionTo: 'alice' utf8Encoded).
	earlier := authority closeSession: first requestedBy: 'alice' utf8Encoded.
	self turnEpoch; turnEpoch.
	self assert: ((self askHome: home to: #toldOf: with: { { authority floorBytes. { authority credentialBytes. signer } asReadOnlyCopy } asReadOnlyCopy }) at: 2) equals: 2.
	self assert: (self answerOf: home toCloseOf: first with: earlier) equals: #SessionUnverified.
	later := authority closeSession: first requestedBy: 'alice' utf8Encoded.
	self assert: (TesseraStatement fromSigned: later) body = (TesseraStatement fromSigned: earlier) body.
	self assert: (self answerOf: home toCloseOf: first with: later) isInteger.
	self assert: (self answerOf: home toCloseOf: second with: earlier) equals: #SessionUnverified
]
