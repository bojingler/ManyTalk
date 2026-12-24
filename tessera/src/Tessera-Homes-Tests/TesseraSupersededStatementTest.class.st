"A signed statement presented again after the identifier that fences it has been superseded (TESSERA §7.10, 'Replay'; §6.5.5, 'Fenced by the protocol's own identifiers'; TM7's slice 7z), at one home and a stager of its objects (TesseraSupplierTest), each judged by the home's state or by what the staging holds: the issuance of a session (type 1), whose session is closed since; a supplier's statement of objects (type 14), whose home has gone on since; and a code publisher's statement of a manifest (type 10), which no home of the port takes, the newest as little as an older one. The certifications of closed sessions (types 2 and 3) are TesseraSessionCloseTest's and TesseraUnsignedStatementTest's, a lease (type 13) TesseraLeaseHolderTest's."
Class {
	#name : #TesseraSupersededStatementTest,
	#superclass : #TesseraSupplierTest,
	#category : 'Tessera-Homes-Tests'
}

{ #category : #accessing }
TesseraSupersededStatementTest class >> testSelectors [
	"My own cases alone, not those of my superclass."
	^ #(#testAnIssuanceAfterItsSessionClosed #testACodeManifestIsTakenNowhere #testAStagedReplyAfterANewerOne)
]

{ #category : #helpers }
TesseraSupersededStatementTest >> digest [
	^ self ask: home to: #stateDigest
]

{ #category : #helpers }
TesseraSupersededStatementTest >> stateBesideItsRevision [
	"What the state digest covers but the revision and the blocks: the objects, the completions, the outbox, the session records, the closures and what became of them (TesseraHome stateDigest). The answer to a key under a closed session is an observation that the log records (§6.2), so that the revision moves."
	| content |
	content := TesseraTce decode: (self ask: home to: #checkpointBytes).
	^ TesseraTce encode: (#(10 11 12 13 14 19 20 21 22 23 26 27 28) collect: [ :each | content at: each ])
]

{ #category : #helpers }
TesseraSupersededStatementTest >> close: aSession by: aRequester statement: someBytes [
	^ self ask: home to: #closeSession: with: (TesseraSessionClose session: aSession requester: aRequester statement: someBytes)
]

{ #category : #helpers }
TesseraSupersededStatementTest >> certifiedClosed: aSession [
	"The authority's certification that caller-A's session aSession is closed there."
	^ (authority request: #closeSession:requestedBy: with: aSession with: caller) observation value
]

{ #category : #helpers }
TesseraSupersededStatementTest >> manifestAt: aRevision named: aName [
	"The signed statement of a code publisher (role 6) that it published the manifest of that name, its fence the home's revision aRevision."
	| issuer publisher |
	issuer := TesseraCredential fromSigned: configuration credential.
	publisher := TesseraCredential fromSigned: (TesseraOpenSuite open
		signRecord: (TesseraTrustRecords machineCredentialSuite: issuer suiteNumber deployment: issuer deployment lineage: issuer lineage epoch: issuer epoch machine: 'publisher' utf8Encoded roles: { TesseraTrustRecords codePublisher } publicKey: 'TS-0 publisher' utf8Encoded)
		key: TesseraTrustSuite issuerKeyName).
	^ TesseraOpenSuite open
		signRecord: (TesseraTrustRecords statementSuite: issuer suiteNumber deployment: issuer deployment lineage: issuer lineage type: 10 signer: publisher identity subject: { 1. configuration home. nil } fence: { 5. aRevision } body: (TesseraSha384 digestOf: aName utf8Encoded))
		key: 'publisher'
]

{ #category : #tests }
TesseraSupersededStatementTest >> testAnIssuanceAfterItsSessionClosed [
	"Type 1, fenced by the session's ID: once the home has closed the session, on the authority's certification, its issuance admits no request under it, whether the home had recorded the session or meets it now for the first time, and closes nothing anew."
	| recorded closed unused var before |
	recorded := session.
	self publishCatalogue.
	closed := self close: recorded by: caller statement: (self certifiedClosed: recorded).
	self assert: closed kind equals: #closed.
	before := self stateBesideItsRevision.
	self assert: (self submit: #publishCatalogue:of: with: #(3 8) token: 'again') kind equals: #closedSession.
	self assert: self stateBesideItsRevision equals: before.
	self assert: (self close: recorded by: caller statement: statement) revision equals: closed revision.
	statement := self ask: authority to: #issueSessionTo: with: caller.
	unused := (TesseraStatement fromSigned: statement) body first.
	self assert: (self close: unused by: nil statement: (self certifiedClosed: unused)) kind equals: #closed.
	session := unused.
	before := self stateBesideItsRevision.
	self assert: (self submit: #publishCatalogue:of: with: #(3 8) token: 'first') kind equals: #closedSession.
	self assert: self stateBesideItsRevision equals: before
]

{ #category : #tests }
TesseraSupersededStatementTest >> testACodeManifestIsTakenNowhere [
	"Type 10: the port has no code publisher, and a home's manifest is a digest of its configuration. Neither an older statement of one nor the newest is taken where a home takes a statement: with a request, to close a session, and with a supplier's answer."
	| older newest before bundle stager |
	older := self manifestAt: 1 named: 'manifest 1'.
	newest := self manifestAt: 2 named: 'manifest 2'.
	bundle := (self fetch: self publishCatalogue limit: TesseraProfile stagedBytes) signedBy: self replicaCredential group: 3 suite: TesseraOpenSuite open.
	stager := TesseraHome newActorBehaviour: { configuration. TesseraPlacingLog new }.
	self assert: (stager verifiedBundle: bundle staging: nil fetch: { bundle items first at: 2. #read }) notNil.
	before := self digest.
	session := session + 1.
	{ newest. older } do: [ :each | | var answer |
		statement := each.
		answer := self submit: #publishCatalogue:of: with: #(3 8) token: 'manifest'.
		self assert: answer text equals: #SessionUnverified.
		answer := self close: session by: caller statement: each.
		self assert: answer text equals: #SessionUnverified.
		self assert: (stager verifiedBundle: (bundle basicCopyWithStatement: each credential: bundle credential) staging: nil fetch: { bundle items first at: 2. #read }) isNil ].
	self assert: self digest equals: before.
	self assert: (home request: #revision) observation value equals: bundle revision
]

{ #category : #helpers }
TesseraSupersededStatementTest >> signed: aBundle [
	^ aBundle signedBy: self replicaCredential group: 3 suite: TesseraOpenSuite open
]

{ #category : #tests }
TesseraSupersededStatementTest >> testAStagedReplyAfterANewerOne [
	"Type 14, fenced by the home's revision: a stager that staged a catalogue on the supplier's statement at a newer revision is given the older statement of it again. It keeps the objects once, under the newer record, and counts no byte more; and a statement of the older revision says nothing of what was published after it. As the reply to a fetch that has ended it is not even read."
	| catalogue older newer stager staging later record used before discarded |
	catalogue := self publishCatalogue.
	older := self signed: (self fetch: catalogue limit: TesseraProfile stagedBytes).
	later := (self submit: #publishCatalogue:of: with: #(2 8) token: 'later') result oid.
	newer := self signed: (self fetch: catalogue limit: TesseraProfile stagedBytes).
	self assert: newer revision > older revision.
	stager := TesseraHome newActorBehaviour: { configuration. TesseraPlacingLog new }.
	staging := TesseraStaging work: { { catalogue. #read } } bound: TesseraProfile stagedBytes.
	self assert: (stager stage: newer fetch: { catalogue. #read } limit: TesseraProfile stagedBytes in: staging) isNil.
	record := staging recordOf: catalogue.
	used := staging remaining.
	self assert: record position equals: newer revision.
	self assert: staging memberCount equals: newer members size.
	self assert: (stager stage: older fetch: { catalogue. #read } limit: TesseraProfile stagedBytes in: staging) isNil.
	self assert: (staging recordOf: catalogue) == record.
	self assert: staging remaining equals: used.
	self assert: staging memberCount equals: newer members size.
	self deny: (stager stage: older fetch: { later. #read } limit: TesseraProfile stagedBytes in: staging) isNil.
	self deny: (staging isStagedOid: later).
	before := stager stateDigest.
	discarded := (stager instVarNamed: 'queue') discarded.
	#(1 2 3) do: [ :token | stager fetched: older token: token ].
	self assert: (stager instVarNamed: 'queue') discarded equals: discarded + 3.
	self assert: stager stateDigest equals: before
]
