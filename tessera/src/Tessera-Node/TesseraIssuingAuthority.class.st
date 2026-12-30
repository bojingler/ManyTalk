"I am the identity authority of a deployment with keys, in a process of its own (TESSERA §6.5.3; §7.1, 'Credentials in Phase 0a'; TM7's slice 7e): a TesseraAuthority whose machine holds the issuer's key too. I sign under the suite of my machine's trust (TesseraTrustStore). My statements carry its credential, in the role of the identity authority, and its own key; the issuer's key signs credentials and floors alone.

What the issuer signed and decided is kept by TesseraIssuerRecords, whose records 91 to 104 stand in my journal among my own and are replayed with them; its readings are my clock's.

beginWith: takes the issuer's certificate, which the trust root signed over the key that this machine holds, and certifies this machine first. admit:over:roles: certifies another machine out of band, at initialization: the machine's record and its credential are in my journal before I answer them. Each act takes up where a stopped one left off, and a start brings this machine's trust up to what my journal holds.

While I serve (slice 7g), turn moves the epoch and the floor on by the rotation period and renews this machine's own credential, and standingNow says what every machine is to hear of when it changes. An operator's acts (administration) are obeyed for the callers named by obeying: alone, none unless told: a credential revoked, a machine excluded, a mark cleared; each answers what stands of the machine then.

A rotation order is placed and withdrawn so, too (slice 7h). A machine that an order names asks my desk for its next key (§6.5.3, 'Key rotation'). This machine holds the issuer's key and needs no connection for its own: turn begins the rotation in its trust store, makes it in my journal, and takes the credential over the new key; a stop at any point is completed by the next turn or start. What this machine signed before is then refused, and stated anew as after a rise of the floor."
Class {
	#name : #TesseraIssuingAuthority,
	#superclass : #TesseraAuthority,
	#instVars : [ 'store', 'issuer', 'administrators', 'holding', 'keyWords' ],
	#category : 'Tessera-Node'
}

{ #category : #'instance creation' }
TesseraIssuingAuthority class >> store: aTrustStore machines: someMachineIds lease: aDurationMicros journal: aJournal [
	"The authority of the deployment for which aTrustStore's machine is provisioned, over aJournal (setDeployment:machines:lease:journal:). It issues nothing until beginWith:."
	^ self new
		setStore: aTrustStore;
		setDeployment: aTrustStore trust deployment machines: someMachineIds lease: aDurationMicros journal: aJournal;
		yourself
]

{ #category : #issuing }
TesseraIssuingAuthority >> admit: aMachineId over: aPublicKey roles: someRoles [
	"Certify the machine out of band, at initialization (§7.1): its record is made with someRoles where it has none, and the answer is what it installs, { the signed issuer. the newest signed floor. its signed credential }. Refused, and the record marked, for another key than the one certified; refused for other roles than the record's, and for a machine that was excluded."
	| machine signed |
	self checkAvailable; checkBegun.
	(TesseraTrustRecords isPublicKey: aPublicKey) ifFalse: [ ^ TesseraAuthorityRefused new signal: 'that is no public key' ].
	machine := issuer enrollmentOf: aMachineId.
	machine isNil
		ifTrue: [ issuer provision: aMachineId roles: someRoles ]
		ifFalse: [
			(TesseraTce encode: machine roles) = (TesseraTce encode: (TesseraTrustRecords sortedByEncoding: someRoles))
				ifFalse: [ ^ TesseraAuthorityRefused new signal: 'the machine is enrolled for other roles' ] ].
	signed := issuer certify: aMachineId over: aPublicKey how: 5.
	signed isNil ifTrue: [ ^ TesseraAuthorityRefused new signal: 'the machine''s record refuses that key' ].
	^ { issuer signedIssuer. issuer floor signed. signed } asReadOnlyCopy
]

{ #category : #journal }
TesseraIssuingAuthority >> apply: aRecord [
	"A record of the issuer's is its own to apply. The reading at which an epoch began is a reading of my clock too (observe:), so that after a restart my clock is not behind the epoch it issues at, and that epoch's period no longer than it need be."
	(aRecord first between: 91 and: 104) ifFalse: [ ^ super apply: aRecord ].
	issuer apply: aRecord.
	aRecord first = 99 ifTrue: [ self observe: (aRecord at: 3) ]
]

{ #category : #issuing }
TesseraIssuingAuthority >> beginWith: signedIssuer [
	"Begin as the issuer that signedIssuer certifies: under the trust root for which this machine is provisioned, over the issuer's key that it holds. The first floor is signed and recorded, and this machine certified in the role of the identity authority. The same again completes what a stop cut short, and changes nothing else."
	self checkAvailable.
	(store trust issuerFrom: signedIssuer) publicKey = (suite publicKeyOf: TesseraTrustSuite issuerKeyName)
		ifFalse: [ ^ TesseraAuthorityRefused new signal: 'the certificate is over another key than the issuer''s here' ].
	self isBegun ifFalse: [ issuer beginWith: signedIssuer ].
	issuer signedIssuer = signedIssuer ifFalse: [ ^ TesseraAuthorityRefused new signal: 'an issuer begins once' ].
	self certifyMyself
]

{ #category : #issuing }
TesseraIssuingAuthority >> certifyMyself [
	"This machine's enrollment record, its credential at the present epoch and the newest floor, each made where it is not yet, and held by its trust: whatever a stop cut short, the next start completes."
	| signed trust own |
	trust := store trust.
	own := trust machineId.
	(issuer enrollmentOf: own) isNil ifTrue: [ issuer provision: own roles: { TesseraTrustRecords identityAuthority } ].
	signed := issuer certifyHere: own over: self ownKey.
	signed isNil ifTrue: [ ^ TesseraAuthorityRefused new signal: 'the authority''s own machine is not certified by its record' ].
	(trust credential notNil and: [ trust credential signed = signed and: [ trust floor signed = issuer floor signed ] ]) ifFalse: [
		store installIssuer: issuer signedIssuer floor: issuer floor signed credential: signed ].
	store destroyRetiredKeys
]

{ #category : #issuing }
TesseraIssuingAuthority >> checkBegun [
	self isBegun ifFalse: [ ^ TesseraAuthorityRefused new signal: 'the issuer has not begun' ]
]

{ #category : #trust }
TesseraIssuingAuthority >> credential [
	"This machine's credential; refused before the issuer has begun, since I have nothing to sign under."
	| its |
	its := store trust credential.
	its isNil ifTrue: [ ^ TesseraAuthorityRefused new signal: 'the issuer has not begun' ].
	^ its
]

{ #category : #trust }
TesseraIssuingAuthority >> floorBytes [
	"The newest floor that the issuer signed."
	self checkBegun.
	^ issuer floor signed
]

{ #category : #issuing }
TesseraIssuingAuthority >> isBegun [
	^ issuer signedIssuer notNil
]

{ #category : #trust }
TesseraIssuingAuthority >> issueCredentialFor: aMachineId roles: someRoles publicKey: aPublicKey [
	"No credential without a record of it: admit:over:roles: is the way."
	^ TesseraAuthorityRefused new signal: 'a credential is issued from the enrollment records'
]

{ #category : #issuing }
TesseraIssuingAuthority >> issuer [
	"What the issuer signed and decided (TesseraIssuerRecords)."
	^ issuer
]

{ #category : #trust }
TesseraIssuingAuthority >> keyName [
	^ store trust keyName
]

{ #category : #trust }
TesseraIssuingAuthority >> openCredential [
	"None: this machine is certified by beginWith:."
	^ nil
]

{ #category : #issuing }
TesseraIssuingAuthority >> ownKey [
	"This machine's public key: the one its record certified; before that, of the last pair it made, made now where it made none."
	| machine |
	machine := issuer enrollmentOf: store trust machineId.
	(machine notNil and: [ machine certifiedKey notNil ]) ifTrue: [ ^ machine certifiedKey ].
	store keyNames isEmpty ifTrue: [ store makeKey ].
	^ store publicKeyOf: store keyNames last
]

{ #category : #trust }
TesseraIssuingAuthority >> ownSuite [
	^ store trust suite
]

{ #category : #initialization }
TesseraIssuingAuthority >> setDeployment: aDeployment machines: someMachineIds lease: aDurationMicros journal: aJournal [
	"The issuer's records are rebuilt with me, from the same journal."
	issuer := TesseraIssuerRecords
		suite: self ownSuite
		deployment: aDeployment
		lineage: store trust lineage
		key: TesseraTrustSuite issuerKeyName
		clock: [ self clock ]
		recorder: [ :each | self journal append: each ].
	^ super setDeployment: aDeployment machines: someMachineIds lease: aDurationMicros journal: aJournal
]

{ #category : #initialization }
TesseraIssuingAuthority >> setStore: aTrustStore [
	store := aTrustStore
]

{ #category : #journal }
TesseraIssuingAuthority >> start [
	"What a stop between my journal and this machine's trust left undone is done now, and this machine's credential renewed where the epoch went on."
	super start.
	self isBegun ifTrue: [ self certifyMyself ]
]

{ #category : #sessions }
TesseraIssuingAuthority >> issueSessionTo: aCallerIdentity [
	"Refused before the issuer began, with no session recorded: its statement could not be signed."
	self checkBegun.
	^ super issueSessionTo: aCallerIdentity
]

{ #category : #trust }
TesseraIssuingAuthority >> trust [
	"What this machine trusts and shows for itself, for its connections (TesseraConnections)."
	^ store trust
]

{ #category : #issuing }
TesseraIssuingAuthority >> checkStanding [
	"Refuse to serve before the issuer has begun, where this machine's credential does not stand, or where the process lacks the key of either: every opening and every statement would fail."
	self checkBegun.
	store checkStanding.
	(suite holdsKey: TesseraTrustSuite issuerKeyName) ifFalse: [ ^ TesseraTrustRefused new signal: 'this process does not hold the issuer''s key' ]
]

{ #category : #issuing }
TesseraIssuingAuthority >> deskWith: aMasterName [
	"Who answers the requests of machines to certify a key (TesseraIssuerDesk), under the enrollment master secret named aMasterName."
	self checkBegun.
	^ (TesseraIssuerDesk trust: store trust records: issuer master: aMasterName) holdingRises: [ :machine | self holdsRotationOf: machine ]; yourself
]

{ #category : #issuing }
TesseraIssuingAuthority >> contestedMachines [
	"The machines whose enrollment records are marked (§6.5.3, 'What the issuer marks')."
	^ issuer contestedMachines
]

{ #category : #issuing }
TesseraIssuingAuthority >> renewUnder: aCredentialRecord [
	"The answer to a machine that renews on a channel it opened under the credential of aCredentialRecord (§6.5.3, 'Renewal'): { the signed issuer. the newest signed floor. its signed credential at the present epoch. the identifiers of the unused rotation orders that name it. this machine's own signed credential, under which the authority's statements are signed }. TesseraAuthorityRefused where that credential stands no more at the issuer's floor or is not over the record's certified key."
	| answer |
	self checkAvailable; checkBegun.
	answer := issuer renew: aCredentialRecord machineId over: aCredentialRecord publicKey.
	answer isNil ifTrue: [ ^ TesseraAuthorityRefused new signal: 'the issuer renews no such credential' ].
	^ { issuer signedIssuer. issuer floor signed. answer first. (answer at: 2) asArray. self credential signed } asReadOnlyCopy
]

{ #category : #issuing }
TesseraIssuingAuthority >> expect: aMachineId roles: someRoles [
	"Provision the machine for an enrollment in band (§6.5.3, 'Provisioning'), and answer its provisioning number: that of its record, where it has not enrolled yet and the roles are the same; a first or a higher one otherwise (TesseraIssuerRecords provision:roles:, which refuses a machine that is enrolled and not excluded)."
	| machine |
	self checkAvailable; checkBegun.
	machine := issuer enrollmentOf: aMachineId.
	(machine notNil and: [ machine isEnabled and: [ machine certifiedKey isNil
		and: [ (TesseraTce encode: machine roles) = (TesseraTce encode: (TesseraTrustRecords sortedByEncoding: someRoles)) ] ] ])
		ifTrue: [ ^ machine provisioning ].
	^ issuer provision: aMachineId roles: someRoles
]

{ #category : #'epoch and floor' }
TesseraIssuingAuthority >> turn [
	"What the rotation period asks for by now (TesseraIssuerRecords turnEpochs), and this machine's own credential after it, for the authority's loop to call, its clock moved on first."
	self checkAvailable.
	self isBegun ifFalse: [ ^ self ].
	issuer turnEpochs.
	self certifyMyself.
	self rotateMyKey
]

{ #category : #'epoch and floor' }
TesseraIssuingAuthority >> standingNow [
	"What every machine is to hear of when it changes: { the newest signed floor. the epoch the issuer issues at. this machine's signed credential }."
	^ { issuer floor signed. issuer epoch. self credential signed }
]

{ #category : #'epoch and floor' }
TesseraIssuingAuthority >> epoch [
	"The epoch at which credentials are issued now."
	^ issuer epoch
]

{ #category : #'epoch and floor' }
TesseraIssuingAuthority >> period: aDurationMicros bound: aCount [
	"A run's rotation period, no less than the 60 seconds to which Appendix A lets a gate run scale it, and the revocations that a floor lists; reported by the run."
	aDurationMicros >= 60000000 ifFalse: [ ^ TesseraAuthorityRefused new signal: 'a rotation period is scaled to no less than 60 seconds' ].
	issuer period: aDurationMicros bound: aCount
]

{ #category : #administration }
TesseraIssuingAuthority >> obeying: someCallerNames [
	"The callers whom the deployment authorizes to revoke, exclude and provision (§6.3; §7.10, 'Revocation is an act of §6.3'): none unless told."
	administrators := (someCallerNames collect: [ :each | each utf8Encoded ]) asArray
]

{ #category : #administration }
TesseraIssuingAuthority >> checkAdministrator: aCallerIdentity [
	((administrators ifNil: [ #() ]) includes: aCallerIdentity)
		ifFalse: [ ^ TesseraAuthorityRefused new signal: 'this caller is not authorized for the acts of an operator' ]
]

{ #category : #administration }
TesseraIssuingAuthority >> raisesFloorBy: anAct caller: aCallerIdentity [
	"Whether the revocation anAct, { name. argument. key }, asked by that caller, will force the floor up, so that every machine in reach gets its credential at the present epoch first (§6.5.3, 'The size of a floor statement'); the epoch is moved on where the rise needs it, and the machine excluded at once, so that it gets none. false for one that was carried out before; TesseraAuthorityRefused, and nothing done, where the key names another act (§6.3)."
	| machine |
	anAct first == #revoke ifFalse: [ ^ false ].
	self checkAvailable; checkBegun.
	(issuer isDone: { #revoke. anAct at: 2 } caller: aCallerIdentity key: (anAct at: 3)) ifTrue: [ ^ false ].
	machine := issuer machineOfCredential: (anAct at: 2).
	(machine isNil or: [ machine = store trust machineId ]) ifTrue: [ ^ false ].
	issuer prepareRise ifFalse: [ ^ false ].
	issuer exclude: machine.
	self certifyMyself.
	^ true
]

{ #category : #administration }
TesseraIssuingAuthority >> revoke: aCredentialIdentity caller: aCallerIdentity key: aKey [
	"Revoke that credential by the caller's keyed request (TesseraIssuerRecords revoke:caller:key:), and hold the floor that says so; the account of its machine, which was excluded with it. This machine's own credential is not revoked so: without one it opens no channel and signs nothing that anybody accepts. A key rotation replaces it (slice 7h)."
	| machine |
	self checkAdministrator: aCallerIdentity.
	machine := issuer machineOfCredential: aCredentialIdentity.
	machine = store trust machineId ifTrue: [ ^ TesseraAuthorityRefused new signal: 'the authority''s own credential is replaced by a key rotation, not revoked' ].
	issuer revoke: aCredentialIdentity caller: aCallerIdentity key: aKey.
	self certifyMyself.
	^ self accountOf: machine words: 'revoked'
]

{ #category : #administration }
TesseraIssuingAuthority >> exclude: aMachineId caller: aCallerIdentity [
	"Disable the machine's enrollment (TesseraIssuerRecords exclude:): a departure in good order, or the first step before it is provisioned again."
	self checkAdministrator: aCallerIdentity.
	aMachineId = store trust machineId ifTrue: [ ^ TesseraAuthorityRefused new signal: 'the authority''s own machine is not excluded' ].
	issuer exclude: aMachineId.
	^ self accountOf: aMachineId words: 'excluded'
]

{ #category : #administration }
TesseraIssuingAuthority >> clearMarkOf: aMachineId caller: aCallerIdentity [
	self checkAdministrator: aCallerIdentity.
	issuer clearMarkOf: aMachineId.
	^ self accountOf: aMachineId words: 'cleared'
]

{ #category : #administration }
TesseraIssuingAuthority >> accountOf: aMachineIdOrNil words: aString [
	"What an operator is told of a machine, after an act of which aString says what was done: { machine. provisioning number. whether its enrollment is enabled. whether it is contested. { identity. epoch. how } of each credential that stands. the floor's sequence. its epoch. the epoch issued at. the words. the identifiers of the unused rotation orders that name it }, the machine nil where there is none to speak of."
	| machine |
	machine := aMachineIdOrNil isNil ifTrue: [ nil ] ifFalse: [ issuer enrollmentOf: aMachineIdOrNil ].
	(aMachineIdOrNil notNil and: [ machine isNil ]) ifTrue: [ ^ TesseraAuthorityRefused new signal: 'no machine of that identity' ].
	^ {
		aMachineIdOrNil.
		machine isNil ifTrue: [ nil ] ifFalse: [ machine provisioning ].
		machine notNil and: [ machine isEnabled ].
		machine notNil and: [ machine isContested ].
		(machine isNil ifTrue: [ #() ] ifFalse: [ issuer standingOf: aMachineIdOrNil ]) asArray collect: [ :each | { each first. each at: 2. each at: 5 } ].
		issuer floor sequence.
		issuer floor epoch.
		issuer epoch.
		aString utf8Encoded.
		machine isNil ifTrue: [ #() ] ifFalse: [ (issuer ordersOf: aMachineIdOrNil) asReadOnlyCopy ] } asReadOnlyCopy
]

{ #category : #administration }
TesseraIssuingAuthority >> issuesTo: aMachineId [
	"Whether the issuer would issue anything to the machine: its record is enabled."
	| machine |
	machine := issuer enrollmentOf: aMachineId.
	^ machine notNil and: [ machine isEnabled ]
]

{ #category : #'key rotation' }
TesseraIssuingAuthority >> holdingRises: aBlock [
	"What decides whether a key rotation that forces the floor up waits for the machines in reach: aBlock is given the machine whose key it is. None waits unless told."
	holding := aBlock
]

{ #category : #'key rotation' }
TesseraIssuingAuthority >> holdsRotationOf: aMachineId [
	"Whether the rotation of the machine's key, which could be made now, must wait: it would force the floor up, so that every machine in reach gets its credential at the present epoch first (§6.5.3, 'The size of a floor statement'); the epoch is moved on where the rise needs it, and this machine's credential with it."
	(issuer prepareRiseFor: aMachineId) ifFalse: [ ^ false ].
	self certifyMyself.
	^ holding notNil and: [ holding value: aMachineId ]
]

{ #category : #administration }
TesseraIssuingAuthority >> order: aMachineId caller: aCallerIdentity key: aKey [
	"Place a rotation order for the machine by the caller's keyed request (TesseraIssuerRecords order:caller:key:), and answer its account, which names the order while it is unused."
	self checkAdministrator: aCallerIdentity.
	issuer order: aMachineId caller: aCallerIdentity key: aKey.
	^ self accountOf: aMachineId words: 'ordered'
]

{ #category : #'key rotation' }
TesseraIssuingAuthority >> renewInPlaceUnder: aCredentialRecord [
	"The answer to a machine that rotates its key in place of the renewal it asks for, where an order names it (§6.5.3, 'Key rotation' 3): the credential it has and the orders (TesseraIssuerRecords keep:over:); renewUnder:'s answer otherwise."
	| answer |
	self checkAvailable; checkBegun.
	answer := issuer keep: aCredentialRecord machineId over: aCredentialRecord publicKey.
	answer isNil ifTrue: [ ^ self renewUnder: aCredentialRecord ].
	^ { issuer signedIssuer. issuer floor signed. answer first. (answer at: 2) asArray. self credential signed } asReadOnlyCopy
]

{ #category : #'key rotation' }
TesseraIssuingAuthority >> keyWords [
	"What my last turn did about this machine's key pair, for its operator, or nil: that it was changed, or why it could not be."
	^ keyWords
]

{ #category : #'key rotation' }
TesseraIssuingAuthority >> rotateMyKey [
	"Where an unused order names this machine, change its key (changeMyKey). A directory of keys that fails does not end my process, since nothing but this order needs it: the order waits, and my next turn tries again. A failure of my journal ends the process as ever."
	keyWords := [ self changeMyKey ]
		on: TesseraTrustUnavailable
		do: [ :e | e return: 'this machine''s key is not changed yet: ' , (e messageText ifNil: [ e class name ]) ]
]

{ #category : #'key rotation' }
TesseraIssuingAuthority >> changeMyKey [
	"On an unused order that names this machine: the new pair and the order in its trust store first, then the one transition in my journal, then the floor and the credential in its trust, and the old pair destroyed; what is to be said of it, or nil. What a stop left under way goes on here with the same pair; where the transition was recorded, certifyMyself has completed it by now."
	| own signed under old new |
	own := store trust machineId.
	store isRotating ifFalse: [ | order |
		order := (issuer ordersOf: own) detect: [ :each | (store isAnswered: each) not ] ifNone: [ ^ nil ].
		store beginRotation: order ].
	under := store rotation.
	old := store publicKeyOf: (under at: 2).
	new := store publicKeyOf: (under at: 3).
	((issuer canRotate: (issuer enrollmentOf: own) from: old to: new order: under first) and: [ self holdsRotationOf: own ]) ifTrue: [ ^ nil ].
	signed := issuer rotateHere: own from: old to: new order: under first.
	signed isNil ifTrue: [ ^ TesseraAuthorityRefused new signal: 'the authority''s own machine is not certified by its record' ].
	store installIssuer: issuer signedIssuer floor: issuer floor signed credential: signed.
	store isRotating ifTrue: [ store endRotation ].
	^ store destroyRetiredKeys ifNil: [
		store trust credential publicKey = new
			ifTrue: [ 'this machine''s key was changed on the order ' , (TesseraTce hexOf: under first) ]
			ifFalse: [ 'this machine''s key stays as it was: no rotation is made on the order ' , (TesseraTce hexOf: under first) ] ]
]

{ #category : #administration }
TesseraIssuingAuthority >> withdraw: anOrder caller: aCallerIdentity key: aKey [
	"Withdraw that unused rotation order by the caller's keyed request; the account of the machine it named."
	| machine |
	self checkAdministrator: aCallerIdentity.
	issuer withdraw: anOrder caller: aCallerIdentity key: aKey.
	machine := issuer machineOfOrder: anOrder.
	^ self accountOf: machine words: 'withdrawn'
]

{ #category : #restoring }
TesseraIssuingAuthority >> checkRestores [
	"Refused: a new lineage needs an issuer that the trust root certifies for it, under which every machine is enrolled again (§6.5.3), and nothing makes one yet (TM9's slice 9g)."
	^ TesseraAuthorityRefused new signal: 'an authority with keys restores nothing yet'
]

{ #category : #restoring }
TesseraIssuingAuthority >> replicaOf: signedCredential lineage: aLineage [
	"The machine credential that signedCredential is, once my issuer's key verifies it and the floor I hold accepts it."
	^ store trust judge: signedCredential issuer: store trust issuer
]

{ #category : #trust }
TesseraIssuingAuthority >> floorBytesOf: aLineage [
	"The newest floor of my lineage's issuer; none of another."
	aLineage = self lineage ifFalse: [ ^ TesseraAuthorityRefused new signal: 'no issuer of lineage ' , aLineage printString , ' here' ].
	^ self floorBytes
]
