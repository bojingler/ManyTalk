"I am the behaviour of the actor that is TESSERA's identity authority in Phase 0 (§1.1.1, §6.4.1), a single instance; each request is one of my turns, answered with integers, byte strings and read-only arrays. I issue home IDs that are never reused (createHome), each home's allocation incarnations (incarnationOf:, abandonIncarnationOf: for a clone or a restore), and ranges of OID serials and effect-ID serials to a home and its current incarnation (reserveOidsFor:incarnation:, reserveEffectIdsFor:incarnation:): a reservation is recorded before it is answered and is never withdrawn, shrunk, moved or given out again, so the set of reserved ranges only grows (§1.1.1, 'Reservations are monotone'), and homeOfOid: answers the home whose reserved range holds an OID, or nil when none does. I issue sessions (issueSessionTo:) and close them at their caller's request (closeSession:requestedBy:), each by a statement I sign as the authority through the trust seam (edition 16, R9.3, types 1 and 2); and as the issuer I certify machine credentials out of band, at initialization (Phase 0a), with the floor that accepts them. My records are in memory (the storage seam comes in TM3); my lineage and timeline are 1, the production timeline of Phase 0."
Class {
	#name : #TesseraAuthority,
	#superclass : #IdentityObject,
	#instVars : [ 'deployment', 'lineage', 'timeline', 'suite', 'issuerKey', 'credential', 'nextHome', 'incarnations', 'reservations', 'nextSerials', 'nextSession', 'sessions' ],
	#category : 'Tessera-Authority'
}

{ #category : #'instance creation' }
TesseraAuthority class >> newActorBehaviour: aDeployment [
	^ self new setDeployment: aDeployment
]

{ #category : #homes }
TesseraAuthority >> abandonIncarnationOf: aHome [
	"A clone or a restore: what the old incarnation did not give out stays reserved to it, and burned."
	| next |
	next := (self incarnationOf: aHome) + 1.
	incarnations at: aHome put: next.
	^ next
]

{ #category : #sessions }
TesseraAuthority >> closeSession: aSession requestedBy: aCallerIdentity [
	"Closed at the authority at its caller's request, by its statement (type 2): body [sessionId]."
	| record |
	record := sessions at: aSession ifAbsent: [ ^ TesseraAuthorityRefused new signal: 'no session ' , aSession printString ].
	(record at: 1) = aCallerIdentity ifFalse: [ ^ TesseraAuthorityRefused new signal: 'session ' , aSession printString , ' is another caller''s' ].
	sessions at: aSession put: { record at: 1. #closed }.
	^ self statementOfType: 2 fence: { 2. aSession } body: { aSession }
]

{ #category : #homes }
TesseraAuthority >> createHome [
	"A home ID never issued before, with its first allocation incarnation."
	| home |
	home := nextHome.
	nextHome := nextHome + 1.
	incarnations at: home put: 1.
	^ home
]

{ #category : #trust }
TesseraAuthority >> credentialBytes [
	"My own credential, by which my statements verify."
	^ credential signed
]

{ #category : #trust }
TesseraAuthority >> floorBytes [
	"The issuer's floor: epoch 1, nothing revoked, no suite retired."
	^ suite
		signRecord: (TesseraTrustRecords floorSuite: suite suiteNumber deployment: deployment lineage: lineage sequence: 1 epoch: 1 revoked: #() retiredSuites: #())
		privateKey: #[]
]

{ #category : #reservations }
TesseraAuthority >> homeOfOid: anOid [
	"The home whose reserved range holds anOid, or nil when no range does."
	| home serial |
	home := TesseraOids homeOf: anOid.
	serial := TesseraOids serialOf: anOid.
	^ (reservations anySatisfy: [ :range |
		(range at: 1) = #oids and: [ (range at: 2) = home and: [ serial between: (range at: 4) and: (range at: 5) ] ] ])
			ifTrue: [ home ]
			ifFalse: [ nil ]
]

{ #category : #homes }
TesseraAuthority >> incarnationOf: aHome [
	^ incarnations at: aHome ifAbsent: [ TesseraAuthorityRefused new signal: 'no home ' , aHome printString ]
]

{ #category : #trust }
TesseraAuthority >> issueCredentialFor: aMachineId roles: someRoles publicKey: aPublicKey [
	"As the issuer, out of band at initialization (Phase 0a): a machine credential of epoch 1."
	^ suite
		signRecord: (TesseraTrustRecords machineCredentialSuite: suite suiteNumber deployment: deployment lineage: lineage epoch: 1 machine: aMachineId roles: someRoles publicKey: aPublicKey)
		privateKey: #[]
]

{ #category : #sessions }
TesseraAuthority >> issueSessionTo: aCallerIdentity [
	"A new session of aCallerIdentity, by its statement of issuance (type 1): body [sessionId, callerIdentity]."
	| session |
	session := nextSession.
	nextSession := nextSession + 1.
	sessions at: session put: { aCallerIdentity. #open }.
	^ self statementOfType: 1 fence: { 2. session } body: { session. aCallerIdentity }
]

{ #category : #trust }
TesseraAuthority >> issuerKey [
	^ issuerKey
]

{ #category : #reservations }
TesseraAuthority >> reservationCount [
	^ reservations size
]

{ #category : #reservations }
TesseraAuthority >> reserve: aKind size: aSize for: aHome incarnation: anIncarnation [
	"Record the range before answering it: [kind, home, incarnation, low, high], serials of the home."
	| key low range |
	(self incarnationOf: aHome) = anIncarnation ifFalse: [ ^ TesseraAuthorityRefused new signal: 'incarnation ' , anIncarnation printString , ' is not the current one of home ' , aHome printString ].
	key := { aKind. aHome } asReadOnlyCopy.
	low := nextSerials at: key ifAbsent: [ 1 ].
	range := { aKind. aHome. anIncarnation. low. low + aSize - 1 } asReadOnlyCopy.
	reservations add: range.
	nextSerials at: key put: low + aSize.
	^ { low. low + aSize - 1 } asReadOnlyCopy
]

{ #category : #reservations }
TesseraAuthority >> reserveEffectIdsFor: aHome incarnation: anIncarnation [
	^ self reserve: #effectIds size: TesseraProfile effectIdReservation for: aHome incarnation: anIncarnation
]

{ #category : #reservations }
TesseraAuthority >> reserveOidsFor: aHome incarnation: anIncarnation [
	^ self reserve: #oids size: TesseraProfile oidReservation for: aHome incarnation: anIncarnation
]

{ #category : #initialization }
TesseraAuthority >> setDeployment: aDeployment [
	deployment := aDeployment.
	lineage := 1.
	timeline := 1.
	suite := TesseraOpenSuite open.
	issuerKey := 'TS-0 issuer' utf8Encoded.
	nextHome := 1.
	incarnations := Dictionary new.
	reservations := OrderedCollection new.
	nextSerials := Dictionary new.
	nextSession := 1001.
	sessions := Dictionary new.
	credential := TesseraCredential fromSigned: (self issueCredentialFor: 'authority-1' utf8Encoded roles: { TesseraTrustRecords identityAuthority } publicKey: 'TS-0 authority' utf8Encoded)
]

{ #category : #sessions }
TesseraAuthority >> stateOfSession: aSession [
	^ (sessions at: aSession ifAbsent: [ ^ #unknown ]) at: 2
]

{ #category : #trust }
TesseraAuthority >> statementOfType: aType fence: aFence body: aBody [
	^ suite
		signRecord: (TesseraTrustRecords statementSuite: suite suiteNumber deployment: deployment lineage: lineage type: aType signer: credential identity subject: { timeline. nil. nil } fence: aFence body: aBody)
		privateKey: #[]
]
