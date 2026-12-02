"I am the behaviour of the actor that is TESSERA's identity authority in Phase 0 (§1.1.1, §6.4.1), a single instance; each request is one of my turns, answered with integers, byte strings and read-only arrays. I issue home IDs that are never reused (createHome), each home's allocation incarnations (incarnationOf:, abandonIncarnationOf: for a clone or a restore), and ranges of OID serials and effect-ID serials to a home and its current incarnation (reserveOidsFor:incarnation:, reserveEffectIdsFor:incarnation:): a reservation is recorded before it is answered and is never withdrawn, shrunk, moved or given out again, so the set of reserved ranges only grows (§1.1.1, 'Reservations are monotone'), and homeOfOid: answers the home whose reserved range holds an OID, or nil when none does. I issue sessions (issueSessionTo:) and close them at their caller's request (closeSession:requestedBy:), each by a statement I sign as the authority through the trust seam (edition 16, R9.3, types 1 and 2); and as the issuer I certify machine credentials out of band, at initialization (Phase 0a), with the floor that accepts them. Every session is issued with the maximum open lifetime T_session (§1.5 'Session lifetime'; TesseraProfile sessionLifetimeMicros, 7 days, which a gate run scales to no less than 60 seconds with sessionLifetime: and reports), measured on my own clock from its issuance; I close a session when its lifetime ends (closeExpiredAt:, which reads my clock), and my statement that a session is closed at the authority (type 2; certificationOf:) is the certification on which every home closes it, recorded there or not (TM4's slice 4d). My clock is a monotonic reading in microseconds that only grows: on a simulated group the test reads it from the world's time; across processes the authority's process reads its own timer. My records are in memory (the storage seam comes in TM3); my lineage and timeline are 1, the production timeline of Phase 0."
Class {
	#name : #TesseraAuthority,
	#superclass : #IdentityObject,
	#instVars : [ 'deployment', 'lineage', 'timeline', 'suite', 'issuerKey', 'credential', 'nextHome', 'incarnations', 'reservations', 'nextSerials', 'nextSession', 'sessions', 'clock', 'sessionLifetime' ],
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
	"Closed at the authority at its caller's request (§1.5), answered with my certification that it is closed (type 2, certificationOf:), on which every home closes it."
	| record |
	record := sessions at: aSession ifAbsent: [ ^ TesseraAuthorityRefused new signal: 'no session ' , aSession printString ].
	(record at: 1) = aCallerIdentity ifFalse: [ ^ TesseraAuthorityRefused new signal: 'session ' , aSession printString , ' is another caller''s' ].
	sessions at: aSession put: { record at: 1. #closed. record at: 3 }.
	^ self certificationOf: aSession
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
	"A new session of aCallerIdentity, by its statement of issuance (type 1): body [sessionId, callerIdentity]. It is open for T_session from now on my clock (§1.5 'Session lifetime')."
	| session |
	session := nextSession.
	nextSession := nextSession + 1.
	sessions at: session put: { aCallerIdentity. #open. clock }.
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
	clock := 0.
	sessionLifetime := TesseraProfile sessionLifetimeMicros.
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

{ #category : #sessions }
TesseraAuthority >> certificationOf: aSession [
	"My statement that aSession is closed at the authority (type 2, R9.3): body [sessionId], fence [2, sessionId]. It serves whoever presents it to a home, and the home closes the session on it, recorded there or not (§1.5 'On the identity authority's certification'). Refused while the session is open, or was never issued."
	| record |
	record := sessions at: aSession ifAbsent: [ ^ TesseraAuthorityRefused new signal: 'no session ' , aSession printString ].
	(record at: 2) = #closed ifFalse: [ ^ TesseraAuthorityRefused new signal: 'session ' , aSession printString , ' is open at the authority' ].
	^ self statementOfType: 2 fence: { 2. aSession } body: { aSession }
]

{ #category : #sessions }
TesseraAuthority >> closeExpiredAt: aMicros [
	"My clock reads aMicros (a monotonic reading: an earlier one is ignored). Close every open session whose T_session has ended, measured on my clock from its issuance (§1.5 'Session lifetime': the authority closes the session at the authority when that lifetime ends), and answer my certification of each (certificationOf:), in the order of their IDs, for the homes."
	| expired |
	clock := clock max: aMicros.
	expired := (sessions keys select: [ :each | | record |
		record := sessions at: each.
		(record at: 2) = #open and: [ (record at: 3) + sessionLifetime <= clock ] ]) asArray sorted: [ :a :b | a <= b ].
	expired do: [ :each | | record |
		record := sessions at: each.
		sessions at: each put: { record at: 1. #closed. record at: 3 } ].
	^ (expired collect: [ :each | self certificationOf: each ]) asArray asReadOnlyCopy
]

{ #category : #sessions }
TesseraAuthority >> sessionLifetime: aMicros [
	"A gate run's T_session, in microseconds, for the sessions issued from now on and those open (Appendix A: at most 7 days; a gate run may scale it to no less than 60 seconds and must report the value used). Answers it."
	aMicros < 60000000 ifTrue: [ ^ TesseraAuthorityRefused new signal: 'T_session is scaled to no less than 60 seconds' ].
	sessionLifetime := aMicros.
	^ sessionLifetime
]
