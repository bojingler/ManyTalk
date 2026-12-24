"I am the identity authority of a deployment with keys, in a process of its own (TESSERA §6.5.3; §7.1, 'Credentials in Phase 0a'; TM7's slice 7e): a TesseraAuthority whose machine holds the issuer's key too. I sign under the suite of my machine's trust (TesseraTrustStore). My statements carry its credential, in the role of the identity authority, and its own key; the issuer's key signs credentials and floors alone.

What the issuer signed and decided is kept by TesseraIssuerRecords, whose records 91 to 102 stand in my journal among my own and are replayed with them; its readings are my clock's.

beginWith: takes the issuer's certificate, which the trust root signed over the key that this machine holds, and certifies this machine first. admit:over:roles: certifies another machine out of band, at initialization: the machine's record and its credential are in my journal before I answer them. Each act takes up where a stopped one left off, and a start brings this machine's trust up to what my journal holds."
Class {
	#name : #TesseraIssuingAuthority,
	#superclass : #TesseraAuthority,
	#instVars : [ 'store', 'issuer' ],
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
	(aRecord first between: 91 and: 102) ifTrue: [ ^ issuer apply: aRecord ].
	^ super apply: aRecord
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
	(trust credential notNil and: [ trust credential signed = signed and: [ trust floor signed = issuer floor signed ] ]) ifTrue: [ ^ self ].
	store installIssuer: issuer signedIssuer floor: issuer floor signed credential: signed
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
	^ TesseraIssuerDesk trust: store trust records: issuer master: aMasterName
]

{ #category : #issuing }
TesseraIssuingAuthority >> contestedMachines [
	"The machines whose enrollment records are marked (§6.5.3, 'What the issuer marks')."
	^ issuer contestedMachines
]

{ #category : #issuing }
TesseraIssuingAuthority >> renewUnder: aCredentialRecord [
	"The answer to a machine that renews on a channel it opened under the credential of aCredentialRecord (§6.5.3, 'Renewal'): { the signed issuer. the newest signed floor. its signed credential at the present epoch. the identifiers of the unused rotation orders that name it }. TesseraAuthorityRefused where that credential stands no more at the issuer's floor or is not over the record's certified key."
	| answer |
	self checkAvailable; checkBegun.
	answer := issuer renew: aCredentialRecord machineId over: aCredentialRecord publicKey.
	answer isNil ifTrue: [ ^ TesseraAuthorityRefused new signal: 'the issuer renews no such credential' ].
	^ { issuer signedIssuer. issuer floor signed. answer first. (answer at: 2) asArray } asReadOnlyCopy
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
