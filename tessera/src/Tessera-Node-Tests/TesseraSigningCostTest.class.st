"What the requests of the identity authority's wire cost it, in signatures and verifications (TESSERA §6.3; the decision T65; TM7's slice 7i), counted under TesseraCountingSuite, which the authority alone holds; the machines that ask have the suite of the other tests.

The cases: a run of closed sessions is certified once, whoever asks and however often, and once again when it grew, when the authority's credential is another, and after a start; a run cut at an ID that the caller names does not exist; what expires is signed for nobody; a session's issuance is stated anew once under a credential, and a lease's grant once; and over the wire (testTheCostOfEveryRequest) every request that a caller or a voter may make, asked again, costs no signature, but the issue of a session, which is another session each time; a connection costs one proof, and a stranger's none. A home verifies a certification once under a floor."
Class {
	#name : #TesseraSigningCostTest,
	#superclass : #TesseraIssuerTestCase,
	#instVars : [ 'counting' ],
	#category : 'Tessera-Node-Tests'
}

{ #category : #fixtures }
TesseraSigningCostTest >> authority [
	"The authority of TesseraTestDeployment's deployment 'shop', over the suite that counts."
	| store made |
	store := TesseraTrustStore on: TesseraTrustJournal inMemory suite: counting.
	self provision: store as: 'authority' number: 1.
	made := TesseraIssuingAuthority store: store machines: TesseraTestDeployment voters lease: 4000000 journal: TesseraAuthorityJournal inMemory.
	made beginWith: (self suite
		signRecord: (TesseraTrustRecords issuerSuite: 1 deployment: 'shop' utf8Encoded lineage: 1 publicKey: (self suite publicKeyOf: 'issuer'))
		key: 'root').
	made ensureGenesisHomes: 1.
	^ made
]

{ #category : #helpers }
TesseraSigningCostTest >> bodyOf: aStatement [
	^ (TesseraStatement fromSigned: aStatement) body asArray
]

{ #category : #helpers }
TesseraSigningCostTest >> closed: someSessions [
	someSessions do: [ :each | authority closeSession: each requestedBy: 'shop' utf8Encoded ]
]

{ #category : #helpers }
TesseraSigningCostTest >> runs [
	"The certifications of every closed run."
	^ (authority closedRunsFrom: 1001 limit: 64) first
]

{ #category : #helpers }
TesseraSigningCostTest >> sessions: aCount [
	"So many sessions of the caller shop, open."
	^ ((1 to: aCount) collect: [ :each | (self bodyOf: (authority issueSessionTo: 'shop' utf8Encoded)) first ]) asArray
]

{ #category : #running }
TesseraSigningCostTest >> setUp [
	super setUp.
	loop stop.
	counting := TesseraCountingSuite new.
	authority := self authority.
	self serve: [ :each | each enrollingWith: TesseraTrustSuite masterSecretName announcing: [ :line | lines add: line ] ]
]

{ #category : #helpers }
TesseraSigningCostTest >> signaturesOf: aBlock [
	"How many signatures the authority made while aBlock ran."
	^ (counting costOf: aBlock) first
]

{ #category : #tests }
TesseraSigningCostTest >> testARunIsCertifiedOnce [
	"§1.5 L829; T65: 'answer with the existing signed certification of the run that holds the session instead of signing one per request, so that no caller can make the authority produce composite signatures on demand'."
	| ids var first |
	ids := self sessions: 6.
	self assert: (self signaturesOf: [ self closed: { ids first. ids at: 2 } ]) equals: 2.
	first := self runs.
	self assert: (first collect: [ :each | self bodyOf: each ]) asArray equals: { { ids first. ids at: 2 } }.
	self assert: (self signaturesOf: [
		10 timesRepeat: [
			self assert: self runs equals: first.
			{ ids first. ids at: 2 } do: [ :each | #('shop' 'eve') do: [ :name |
				self assert: (authority closeSession: each requestedBy: name utf8Encoded) equals: first first ] ] ] ]) equals: 0.
	"Another run, and then the session between them: one run, one signature, and the two before are gone."
	self assert: (self signaturesOf: [ self closed: { ids at: 4. ids at: 5 } ]) equals: 2.
	self assert: self runs size equals: 2.
	self assert: (self signaturesOf: [ self closed: { ids at: 3 } ]) equals: 1.
	self assert: (self signaturesOf: [ self runs ]) equals: 0.
	self assert: (self runs collect: [ :each | self bodyOf: each ]) asArray equals: { { ids first. ids at: 5 } }
]

{ #category : #tests }
TesseraSigningCostTest >> testARunIsNotCutWhereACallerNames [
	"Every ID of a run named as the lower end gets the one certification of the whole run; nothing at or above the first ID not issued."
	| ids |
	ids := self sessions: 5.
	self closed: ids.
	self assert: (self signaturesOf: [
		ids do: [ :each | self assert: (self bodyOf: (authority closedRunsFrom: each limit: 1) first first) equals: { ids first. ids last } ].
		self assert: (authority closedRunsFrom: ids last + 1 limit: 1) first isEmpty ]) equals: 0
]

{ #category : #tests }
TesseraSigningCostTest >> testARunIsCertifiedAnewUnderAnotherCredential [
	"§6.5.5: a statement under an earlier credential verifies as long as the floor lets that credential stand; the authority gives out none but its present one's. A start forgets what was signed, once."
	| ids before after |
	ids := self sessions: 3.
	self closed: ids.
	before := self runs first.
	self turnEpoch.
	self assert: (self signaturesOf: [ 3 timesRepeat: [ self runs. self closed: ids ] ]) equals: 1.
	after := self runs first.
	self assert: (self bodyOf: after) equals: (self bodyOf: before).
	self assert: (TesseraStatement fromSigned: after) signerIdentity equals: authority credential identity.
	self deny: (TesseraStatement fromSigned: before) signerIdentity = authority credential identity.
	loop stop.
	authority restart.
	self assert: (self signaturesOf: [ 3 timesRepeat: [ self runs. self closed: ids ] ]) equals: 1.
	self assert: self runs first equals: after
]

{ #category : #tests }
TesseraSigningCostTest >> testWhatExpiresIsSignedForNobody [
	"§1.5 L819: the authority closes a session whose lifetime ended whether or not anybody asks. Its certification is signed when somebody does."
	| ids |
	authority closeExpiredAt: loop reading.
	ids := self sessions: 4.
	authority sessionLifetime: 60000000.
	self assert: (self signaturesOf: [
		self assert: (authority closeExpiredAt: loop reading + 61000000) equals: { { ids first. ids last } } ]) equals: 0.
	self assert: authority openSessionCount equals: 0.
	self assert: (self signaturesOf: [ 2 timesRepeat: [ self runs ] ]) equals: 1
]

{ #category : #tests }
TesseraSigningCostTest >> testAnIssuanceIsStatedAnewOnce [
	"§6.5.5, 'Re-attestation': once for a session and a credential, for as long as the session is open."
	| session before after |
	session := (self sessions: 1) first.
	self assert: (self signaturesOf: [ 5 timesRepeat: [ authority attestSession: session for: 'shop' utf8Encoded ] ]) equals: 1.
	before := authority attestSession: session for: 'shop' utf8Encoded.
	self turnEpoch.
	self assert: (self signaturesOf: [ 5 timesRepeat: [ authority attestSession: session for: 'shop' utf8Encoded ] ]) equals: 1.
	after := authority attestSession: session for: 'shop' utf8Encoded.
	self assert: (self bodyOf: after) equals: (self bodyOf: before).
	self deny: after = before.
	self should: [ authority attestSession: session for: 'eve' utf8Encoded ] raise: TesseraAuthorityRefused.
	self closed: { session }.
	self should: [ authority attestSession: session for: 'shop' utf8Encoded ] raise: TesseraAuthorityRefused
]

{ #category : #tests }
TesseraSigningCostTest >> testAGrantIsSignedOnce [
	"§6.4.3 L1714: a repeat of a request already granted gets the recorded grant's statement, the same bytes, until Δ_guard has passed; then it is refused, and the statement forgotten with the next grant."
	| ask var first later |
	ask := [ :id :at | authority requestLease: { 'node-1' utf8Encoded. 1. (ByteArray new: 15) , (ByteArray with: id) } at: at ].
	self assert: (ask value: 1 value: 1000000) equals: #waiting.
	self assert: (self signaturesOf: [ first := (authority commitGrants: (authority proposeGrantsAt: 1000000) at: 1000000) first at: 3 ]) equals: 1.
	self assert: (self signaturesOf: [ 5 timesRepeat: [ self assert: (ask value: 1 value: 1500000) equals: first ] ]) equals: 0.
	later := 1500000 + authority leaseGuard.
	self should: [ ask value: 1 value: later ] raise: TesseraAuthorityRefused.
	self assert: (ask value: 2 value: later) equals: #waiting.
	self assert: (self signaturesOf: [ authority commitGrants: (authority proposeGrantsAt: later) at: later ]) equals: 1
]

{ #category : #helpers }
TesseraSigningCostTest >> ask: someBytes on: aLink [
	"The answer to a request on aLink, as the wire reads it."
	| var payload |
	payload := nil.
	aLink write: someBytes.
	self stepUntil: [ (payload := aLink nextPayload) notNil ].
	^ TesseraAuthorityWire answerFrom: payload
]

{ #category : #helpers }
TesseraSigningCostTest >> costOf: someBytes on: aLink answering: aKind [
	"What the request someBytes costs the authority the first time and again, { signatures. verifications } each, answered both times as aKind."
	^ ((1 to: 2) collect: [ :each |
		counting costOf: [ self assert: (self ask: someBytes on: aLink) first equals: aKind ] ]) asArray
]

{ #category : #helpers }
TesseraSigningCostTest >> enrolled: aName roles: someRoles [
	"The store of a machine of that name, enrolled in band."
	| store |
	self expect: aName roles: someRoles.
	store := self storeOf: aName number: 1.
	self assert: (self ask: store) isDone.
	^ store
]

{ #category : #tests }
TesseraSigningCostTest >> testTheCostOfEveryRequest [
	"§6.3; T65: each request that the wire takes, over a true channel, the first time and again. A signature is made for a session issued, for a session closed that was open, for a session's statement anew and a lease's grant the first time, and for what an operator revokes; never for asking again. A request on an open channel makes the authority verify nothing, but the floor that it signed itself, and its own credential under it, which its machine's trust takes as any other's."
	| shop voter operator open node session free signs revoked |
	open := TesseraTrustRecords caller: 'shop' utf8Encoded.
	shop := self channelOf: (self enrolled: 'shop' roles: { open }).
	node := self enrolled: 'node-1' roles: { self voter }.
	voter := self channelOf: node.
	operator := self channelOf: (self enrolled: 'keeper' roles: { TesseraTrustRecords caller: 'keeper' utf8Encoded }).
	authority obeying: #('keeper').
	free := { { 0. 0 }. { 0. 0 } }.
	signs := { { 1. 0 }. { 0. 0 } }.
	self assert: (self costOf: TesseraAuthorityWire deploymentRequest on: shop answering: #facts) equals: free.
	self assert: (self costOf: (TesseraAuthorityWire sessionRequest: 'shop') on: shop answering: #session) equals: { { 1. 0 }. { 1. 0 } }.
	session := (self bodyOf: (self ask: (TesseraAuthorityWire sessionRequest: 'shop') on: shop) last) first.
	self assert: (self costOf: (TesseraAuthorityWire attestRequest: 'shop' session: session) on: shop answering: #session) equals: signs.
	self assert: (self costOf: (TesseraAuthorityWire closeRequest: 'shop' session: session) on: shop answering: #closed) equals: signs.
	self assert: (self costOf: (TesseraAuthorityWire closeRequest: 'shop' session: session - 1) on: shop answering: #closed) equals: signs.
	self assert: (self costOf: (TesseraAuthorityWire runsRequest: 1001 limit: 64) on: voter answering: #runs) equals: free.
	self assert: (self costOf: (TesseraAuthorityWire leaseRequest: { 'node-1' utf8Encoded. 1. ByteArray new: 16 }) on: voter answering: #grant) equals: signs.
	self assert: (self costOf: (TesseraAuthorityWire rangeRequest: { 1. 1. #oids. 2 }) on: voter answering: #range) equals: free.
	self assert: (self costOf: (TesseraAuthorityWire lookUpRequest: { 1. 1. { TesseraOids oidOfHome: 1 serial: 1 } }) on: voter answering: #lookedUp) equals: free.
	self assert: (self costOf: TesseraAuthorityWire renewalRequest on: voter answering: #renewed) equals: free.
	revoked := node trust credential identity.
	self assert: (self costOf: (TesseraAuthorityWire actRequest: #account argument: 'node-1' utf8Encoded key: #[]) on: operator answering: #account) equals: free.
	self assert: (self costOf: (TesseraAuthorityWire actRequest: #exclude argument: 'node-1' utf8Encoded key: #[]) on: operator answering: #account) equals: free.
	self assert: (self costOf: (TesseraAuthorityWire actRequest: #revoke argument: revoked key: revoked) on: operator answering: #account) equals: { { 1. 2 }. { 0. 0 } }.
	"At another epoch each machine's renewal is one signature, once, and what is asked for again is signed once under the authority's new credential."
	self turnEpoch.
	self assert: (self costOf: TesseraAuthorityWire renewalRequest on: shop answering: #renewed) equals: signs.
	self assert: (self costOf: (TesseraAuthorityWire closeRequest: 'shop' session: session) on: shop answering: #closed) equals: signs
]

{ #category : #tests }
TesseraSigningCostTest >> testTheCostOfAConnection [
	"§6.5.3, §6.5.4: what a connection costs the authority before any request. It signs nothing for a stranger: an enrollment's code is judged first and costs nothing where it fails, and an opening's proof is judged before the authority makes its own. A machine that enrolls costs the authority's proof and the credential, once; asked again, or by an opening, the proof alone, one to a connection."
	| store other |
	self expect: 'node-4'.
	other := self storeOf: 'node-4' number: 2.
	self assert: (counting costOf: [ self deny: (self ask: other) isDone ]) equals: { 0. 0 }.
	store := self storeOf: 'node-4' number: 1.
	self assert: (counting costOf: [ self assert: (self ask: store) isDone ]) equals: { 2. 1 }.
	self assert: (counting costOf: [ self assert: (self ask: store) isDone ]) equals: { 1. 1 }.
	self assert: (counting costOf: [ self channelOf: store ]) equals: { 1. 2 }.
	self assert: (counting costOf: [ self channelOf: store ]) equals: { 1. 2 }
]

{ #category : #helpers }
TesseraSigningCostTest >> homeUnder: aSuite [
	"An open home of the deployment 'shop', over a log of one replica, that verifies under aSuite."
	| configuration ranges log home |
	ranges := authority rangesOf: 1.
	configuration := TesseraHomeConfiguration
		home: 1
		timeline: 1
		group: 'group-1' utf8Encoded
		root: #TesseraStock
		classes: #(#TesseraStock)
		serials: ranges first
		effects: (ranges at: 2)
		manifest: (TesseraSha384 digestOf: #[])
		credential: authority credentialBytes
		floor: authority floorBytes.
	log := (Actor spawn: TesseraLocalLog with: (ActorSpec build: [ :spec | spec name: 'log'; arguments: 'group-1' utf8Encoded ])) reference.
	home := TesseraHome spawnWith: (configuration withSuite: aSuite issuerKey: (self suite publicKeyOf: 'issuer')) log: log.
	(home request: #open) observation value.
	^ home
]

{ #category : #tests }
TesseraSigningCostTest >> testAHomeVerifiesACertificationOnce [
	"§1.5 L879: a home asks for the runs above a pin at every interval, and gets again those that it has closed; and anyone may present a certification at a home as often as they like. Its signature is verified once under a floor."
	| ids home homes page var close first verified |
	ids := self sessions: 6.
	self closed: { ids at: 2. ids at: 3. ids at: 5 }.
	homes := TesseraCountingSuite new.
	home := self homeUnder: homes.
	verified := [ :block | (homes costOf: block) at: 2 ].
	page := self runs.
	self assert: page size equals: 2.
	first := verified value: [ (home request: #certified: with: { 1. page. true } asReadOnlyCopy) observation value ].
	self assert: first equals: 2.
	self assert: (home request: #coverageReport) observation value first equals: { { ids at: 2. ids at: 3 }. { ids at: 5. ids at: 5 } }.
	self assert: (verified value: [ (home request: #certified: with: { 2. page. true } asReadOnlyCopy) observation value ]) equals: 0.
	close := TesseraSessionClose session: (ids at: 3) requester: 'eve' utf8Encoded statement: page first.
	self assert: (verified value: [
		5 timesRepeat: [ self assert: (home request: #closeSession: with: close) observation value kind equals: #closed ] ]) equals: 0.
	"A run that grew is another certification."
	self closed: { ids at: 4 }.
	self assert: (verified value: [ (home request: #certified: with: { 3. self runs. true } asReadOnlyCopy) observation value ]) equals: 1.
	self assert: (home request: #coverageReport) observation value first equals: { { ids at: 2. ids at: 5 } }.
	"A forged one is none, however often it comes."
	close := TesseraSessionClose session: ids first requester: 'eve' utf8Encoded statement: (self forged: self runs first naming: ids first).
	2 timesRepeat: [ self assert: (home request: #closeSession: with: close) observation value text equals: #SessionUnverified ].
	"Under another floor nothing counts as verified."
	self turnEpoch; turnEpoch.
	(home request: #raiseFloor: with: authority issuer floor) observation value.
	close := TesseraSessionClose session: (ids at: 3) requester: 'eve' utf8Encoded statement: page first.
	self assert: (home request: #closeSession: with: close) observation value text equals: #SessionUnverified
]

{ #category : #helpers }
TesseraSigningCostTest >> forged: aStatement naming: aSession [
	"aStatement's signature behind a body that names aSession."
	| parts record |
	parts := TesseraTrustRecords partsOfSigned: aStatement.
	record := (TesseraTce decode: parts first) asArray copy.
	record at: record size put: { aSession. aSession }.
	^ TesseraTrustRecords signed: (TesseraTce encode: record) signature: (parts at: 2)
]

{ #category : #tests }
TesseraSigningCostTest >> testARequestPastTheSessionRateCostsNoSignature [
	"§1.5 L821, §7.3 L2552 (TM7's slice 7o), over true channels: the deployment's rate is one session a minute here. A caller's second request is answered with LimitExceeded(sessionRate), signs nothing and records nothing, however often it is made; another caller has its session meanwhile; a minute later the first caller has one again."
	| shop other request refused size |
	authority sessionRate: 1.
	shop := self channelOf: (self enrolled: 'shop' roles: { TesseraTrustRecords caller: 'shop' utf8Encoded }).
	other := self channelOf: (self enrolled: 'other' roles: { TesseraTrustRecords caller: 'other' utf8Encoded }).
	request := TesseraAuthorityWire sessionRequest: 'shop'.
	self assert: (self ask: request on: shop) first equals: #session.
	size := authority journal size.
	self assert: (self costOf: request on: shop answering: #refused) equals: { { 0. 0 }. { 0. 0 } }.
	refused := self ask: request on: shop.
	self assert: ((refused at: 3) beginsWith: 'LimitExceeded(sessionRate)').
	self assert: authority journal size equals: size.
	self assert: (self ask: (TesseraAuthorityWire sessionRequest: 'other') on: other) first equals: #session.
	loop letPass: 60000000.
	self assert: (self ask: request on: shop) first equals: #session
]
