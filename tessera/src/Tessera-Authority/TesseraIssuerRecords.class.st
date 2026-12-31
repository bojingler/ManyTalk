"I am what the issuer of a recovery lineage has signed and decided (TESSERA §6.5.3; §6.4.1 item 8; TM7's slices 7e to 7h), kept by the identity authority: the enrollment records (TesseraEnrollmentRecord), the credentials that stand, the epoch at which credentials are issued, the newest floor statement with its revocations, the rotation orders, and the digest of every key ever certified. I judge and sign; who asked, on which connection, with which code and signatures, is checked before I am asked (R9.5 and R9.6, checks 1, 2, 4 and 5), and the private key is one that the suite knows by keyName.

Every act is one record, given to recorder, which makes it durable, before I apply it and before anything of it is answered; replaying the records with apply: rebuilds me. A crash therefore leaves each act whole or not at all. The records, numbered on from TesseraAuthority's: AISS [91, reading, signedIssuer, signedFloor], my beginning; AENR [92, machine, roles, provisioning]; AEXC [93, machine], an exclusion; ACRE [94, machine, how, signedCredential], how 1 by enrollment, 2 by renewal, 3 after a key rotation, 4 at the issuer's own machine, 5 out of band at initialization (§7.1); AROT [95, machine, order, oldKey, newKey, signedCredential, signedFloor], the one transition of a key rotation; AREV [96, machine, identity, caller, key, signedFloor], a revocation, which disables the machine's record in the same step; AORD [97, order, machine, caller, key] and AWDR [98, order, caller, key], a rotation order placed and withdrawn; AEPO [99, epoch, reading, early], a new epoch; AFLR [100, signedFloor], a rise of the floor after a rotation period; AMRK [101, machine] and ACLR [102, machine], the contested mark set and cleared; ASEC [103], new secrets after the master secret was lost, by which the number of every record that is enabled then goes up by one.

The rules. One certified key: where the record holds one, a request is granted over it alone; it holds none from a provisioning to the first enrollment, and that names a key that I never certified, for this machine or another (R9.5's check 6). The provisioning number decides nothing of this: a new secret raises it and leaves the key (giveNewSecrets). One holder: while a credential of the machine stands, only its key is granted. A request refused under either sets the contested mark, once. A repeated request is answered with the credential that stands at the present epoch. A machine is provisioned again once it is excluded and none of its credentials stands. The epoch advances each rotation period, and early, once for each floor, when a floor statement lists half of bound; the floor follows a period behind, or at once to the present epoch where a revocation would pass bound, the forced rise. A key rotation revokes one credential or more, and is held to the bound as a revocation is (prepareRiseFor:; slice 7h). Epochs and periods are measured on clock, the authority's own timer in microseconds.

A revocation, an order and a withdrawal are keyed requests of a caller (§6.3): the repeat of one has no further effect and the same answer. Whether the caller may make them is the authority's to decide."
Class {
	#name : #TesseraIssuerRecords,
	#superclass : #IdentityObject,
	#instVars : [ 'suite', 'deployment', 'lineage', 'keyName', 'period', 'bound', 'clock', 'recorder', 'issuer', 'floor', 'epoch', 'starts', 'early', 'records', 'standing', 'revocations', 'knownKeys', 'orders', 'acts', 'gaveSecrets' ],
	#category : 'Tessera-Authority'
}

{ #category : #'instance creation' }
TesseraIssuerRecords class >> suite: aSuite deployment: aDeployment lineage: aLineage key: aKeyName clock: aBlock recorder: anotherBlock [
	"An issuer that has recorded nothing yet, which signs by the key aKeyName of aSuite; aBlock answers the authority's reading, and anotherBlock makes a record durable. It begins with beginWith:, or replays its records with apply:."
	^ self new setSuite: aSuite deployment: aDeployment lineage: aLineage key: aKeyName clock: aBlock recorder: anotherBlock
]

{ #category : #issuing }
TesseraIssuerRecords >> admits: aMachineId provisioning: aNumber [
	"R9.5's check 3, before any code is computed: whether the machine's record exists, is enabled and holds aNumber."
	| machine |
	machine := self enrollmentOf: aMachineId.
	^ machine notNil and: [ machine isEnabled and: [ machine provisioning = aNumber ] ]
]

{ #category : #journal }
TesseraIssuerRecords >> apply: aRecord [
	"The change aRecord stands for, as it is made or replayed (my class comment lists the numbers)."
	| number |
	number := aRecord first.
	number = 91 ifTrue: [ ^ self applyBeginning: aRecord ].
	number = 92 ifTrue: [ ^ records at: (aRecord at: 2) put: (TesseraEnrollmentRecord machine: (aRecord at: 2) roles: (aRecord at: 3) provisioning: (aRecord at: 4)) ].
	number = 93 ifTrue: [ ^ records at: (aRecord at: 2) put: (records at: (aRecord at: 2)) excluded ].
	number = 94 ifTrue: [ ^ self applyCredential: (aRecord at: 4) of: (aRecord at: 2) how: (aRecord at: 3) ].
	number = 95 ifTrue: [ ^ self applyRotation: aRecord ].
	number = 96 ifTrue: [ ^ self applyRevocation: aRecord ].
	number = 97 ifTrue: [ ^ self applyOrder: aRecord ].
	number = 98 ifTrue: [ ^ self applyWithdrawal: aRecord ].
	number = 99 ifTrue: [ epoch := aRecord at: 2. starts at: epoch put: (aRecord at: 3). early := early or: [ aRecord at: 4 ]. ^ self ].
	number = 100 ifTrue: [ ^ self applyFloor: (aRecord at: 2) revoking: #() ].
	number = 103 ifTrue: [ ^ self applyNewSecrets ].
	(number = 101 or: [ number = 102 ]) ifTrue: [ ^ records at: (aRecord at: 2) put: ((records at: (aRecord at: 2)) contested: number = 101) ].
	^ TesseraLogFault new signal: 'no record of an issuer ' , number printString
]

{ #category : #journal }
TesseraIssuerRecords >> applyBeginning: aRecord [
	issuer := aRecord at: 3.
	floor := TesseraFloor fromSigned: (aRecord at: 4).
	epoch := floor epoch.
	starts at: epoch put: (aRecord at: 2)
]

{ #category : #journal }
TesseraIssuerRecords >> applyCredential: signedCredential of: aMachineId how: aNumber [
	"A credential that stands from now on; its key is the record's and known."
	| credential entry |
	credential := TesseraCredential fromSigned: signedCredential.
	entry := { credential identity. credential epoch. credential publicKey. signedCredential. aNumber } asReadOnlyCopy.
	standing at: aMachineId put: (self standingOf: aMachineId) , { entry }.
	knownKeys add: (suite digest: credential publicKey).
	records at: aMachineId put: ((records at: aMachineId) over: credential publicKey).
	aNumber = 1 ifTrue: [ gaveSecrets := true ]
]

{ #category : #journal }
TesseraIssuerRecords >> applyFloor: signedFloor revoking: someEntries [
	"The floor I hold from now on, someEntries revoked by it: what it lists keeps its epoch, what it refuses stands no more, and a risen floor lets the epoch advance early again."
	| next epochs |
	next := TesseraFloor fromSigned: signedFloor.
	epochs := Dictionary new.
	revocations keysAndValuesDo: [ :identity :itsEpoch | epochs at: identity put: itsEpoch ].
	someEntries do: [ :each | epochs at: each first put: (each at: 2) ].
	revocations := Dictionary new.
	next revoked do: [ :each | revocations at: each put: (epochs at: each) ].
	next epoch > floor epoch ifTrue: [
		early := false.
		starts keys do: [ :each | each < next epoch ifTrue: [ starts removeKey: each ] ] ].
	floor := next.
	standing keys do: [ :machine | self dropRefusedOf: machine ]
]

{ #category : #journal }
TesseraIssuerRecords >> applyOrder: aRecord [
	orders at: (aRecord at: 2) put: { aRecord at: 3. #unused. aRecord at: 4. aRecord at: 5 } asReadOnlyCopy.
	self noteAct: { #order. aRecord at: 3 } caller: (aRecord at: 4) key: (aRecord at: 5)
]

{ #category : #journal }
TesseraIssuerRecords >> applyRevocation: aRecord [
	| machine |
	machine := aRecord at: 2.
	self applyFloor: (aRecord at: 6) revoking: ((self standingOf: machine) select: [ :each | each first = (aRecord at: 3) ]).
	records at: machine put: (records at: machine) excluded.
	self noteAct: { #revoke. aRecord at: 3 } caller: (aRecord at: 4) key: (aRecord at: 5)
]

{ #category : #journal }
TesseraIssuerRecords >> applyRotation: aRecord [
	| machine order |
	machine := aRecord at: 2.
	self applyFloor: (aRecord at: 7) revoking: (self standingOf: machine).
	self applyCredential: (aRecord at: 6) of: machine how: 3.
	order := orders at: (aRecord at: 3).
	orders at: (aRecord at: 3) put: { order first. { aRecord at: 4. aRecord at: 5 }. order at: 3. order at: 4 } asReadOnlyCopy
]

{ #category : #journal }
TesseraIssuerRecords >> applyWithdrawal: aRecord [
	| order |
	order := orders at: (aRecord at: 2).
	orders at: (aRecord at: 2) put: { order first. #withdrawn. order at: 3. order at: 4 } asReadOnlyCopy.
	self noteAct: { #withdraw. aRecord at: 2 } caller: (aRecord at: 3) key: (aRecord at: 4)
]

{ #category : #initialization }
TesseraIssuerRecords >> beginWith: signedIssuer [
	"My first record: the issuer as the trust root signed it, and the first floor, of sequence 1 and epoch 1, with nothing revoked. I issue at epoch 1 from now on."
	issuer isNil ifFalse: [ ^ TesseraAuthorityRefused new signal: 'an issuer begins once' ].
	self record: { 91. clock value. signedIssuer. suite signRecord: (TesseraTrustRecords floorSuite: suite suiteNumber deployment: deployment lineage: lineage sequence: 1 epoch: 1 revoked: #() retiredSuites: #()) key: keyName }
]

{ #category : #issuing }
TesseraIssuerRecords >> certify: aMachineId over: aPublicKey how: aNumber [
	| machine |
	machine := self enrollmentOf: aMachineId.
	(machine notNil and: [ machine isEnabled ]) ifFalse: [ ^ nil ].
	((self isKey: aPublicKey certifiedFor: machine) and: [ self isKey: aPublicKey holderOf: aMachineId ]) ifFalse: [
		self mark: machine.
		^ nil ].
	^ self credentialOf: machine over: aPublicKey how: aNumber
]

{ #category : #issuing }
TesseraIssuerRecords >> certifyHere: aMachineId over: aPublicKey [
	"A credential of a machine that holds the issuer's key and needs no connection to it, under its own record and the same rules (§6.5.3, 'Enrollment')."
	^ self certify: aMachineId over: aPublicKey how: 4
]

{ #category : #checking }
TesseraIssuerRecords >> checkBegun [
	issuer isNil ifTrue: [ ^ TesseraAuthorityRefused new signal: 'the issuer has not begun' ]
]

{ #category : #provisioning }
TesseraIssuerRecords >> clearMarkOf: aMachineId [
	"An operator has seen the mark (§6.5.3, 'What the issuer marks')."
	| machine |
	machine := self enrollmentOf: aMachineId.
	(machine notNil and: [ machine isContested ]) ifTrue: [ self record: { 102. aMachineId } ]
]

{ #category : #accessing }
TesseraIssuerRecords >> contestedMachines [
	"The machines whose records are marked, for an operator to see (§6.5.3: a deployment must bring the mark to an operator's attention)."
	^ (records values select: [ :each | each isContested ]) collect: [ :each | each machineId ]
]

{ #category : #issuing }
TesseraIssuerRecords >> credentialOf: anEnrollmentRecord over: aPublicKey how: aNumber [
	"The credential of the machine over aPublicKey at the present epoch, with its record's roles: the one that stands, or one signed and recorded now. nil where the floor revokes it: I sign no such credential."
	| structure identity found signed |
	structure := TesseraTrustRecords machineCredentialSuite: suite suiteNumber deployment: deployment lineage: lineage epoch: epoch machine: anEnrollmentRecord machineId roles: anEnrollmentRecord roles publicKey: aPublicKey.
	identity := suite digest: (TesseraTce encode: structure).
	found := (self standingOf: anEnrollmentRecord machineId) detect: [ :each | each first = identity ] ifNone: [ nil ].
	found isNil ifFalse: [ ^ found at: 4 ].
	(revocations includesKey: identity) ifTrue: [ ^ nil ].
	signed := suite signRecord: structure key: keyName.
	self record: { 94. anEnrollmentRecord machineId. aNumber. signed }.
	^ signed
]

{ #category : #journal }
TesseraIssuerRecords >> dropRefusedOf: aMachineId [
	| kept |
	kept := (self standingOf: aMachineId) reject: [ :each | (each at: 2) < floor epoch or: [ revocations includesKey: each first ] ].
	kept isEmpty
		ifTrue: [ standing removeKey: aMachineId ]
		ifFalse: [ standing at: aMachineId put: kept ]
]

{ #category : #issuing }
TesseraIssuerRecords >> enroll: aMachineId over: aPublicKey [
	"The signed credential that answers an enrollment whose checks 1 to 5 passed, or nil where it is refused (R9.5, checks 6 and 7)."
	^ self certify: aMachineId over: aPublicKey how: 1
]

{ #category : #accessing }
TesseraIssuerRecords >> enrollmentOf: aMachineId [
	"The machine's enrollment record, or nil."
	^ records at: aMachineId ifAbsent: [ nil ]
]

{ #category : #accessing }
TesseraIssuerRecords >> epoch [
	"The epoch at which I issue."
	^ epoch
]

{ #category : #provisioning }
TesseraIssuerRecords >> exclude: aMachineId [
	"Disable the machine's enrollment: nothing more is issued to it (§6.5.3, 'Exclusion'). Its credentials that stand are left to fall below the floor, as for a departure in good order; revoke:caller:key: is for one whose key may still be used."
	| machine |
	machine := self enrollmentOf: aMachineId.
	machine isNil ifTrue: [ ^ TesseraAuthorityRefused new signal: 'no machine of that identity' ].
	machine isEnabled ifTrue: [ self record: { 93. aMachineId } ]
]

{ #category : #accessing }
TesseraIssuerRecords >> floor [
	"The floor statement of highest sequence that I signed, a TesseraFloor."
	^ floor
]

{ #category : #revoking }
TesseraIssuerRecords >> forcesRise: aCount [
	"Whether aCount further revocations would pass the bound and force the floor up to the present epoch, before which the issuer issues to every machine it reaches (§6.5.3, 'The size of a floor statement')."
	^ revocations size + aCount > bound
]

{ #category : #checking }
TesseraIssuerRecords >> isDone: anAct caller: aCallerIdentity key: aKey [
	"Whether the caller's request under aKey was carried out before, as anAct; one that carried out another act is refused (§6.3: a keyed request)."
	| done |
	self checkBegun.
	done := acts at: { aCallerIdentity. aKey } ifAbsent: [ ^ false ].
	done = anAct ifTrue: [ ^ true ].
	^ TesseraAuthorityRefused new signal: 'the key names another request'
]

{ #category : #issuing }
TesseraIssuerRecords >> isKey: aPublicKey certifiedFor: anEnrollmentRecord [
	"The rule of a certified key (R9.5's check 6): the record's own key, or, where the record holds none yet, one that I never certified, for this machine or another."
	^ anEnrollmentRecord certifiedKey isNil
		ifTrue: [ (self isKnown: aPublicKey) not ]
		ifFalse: [ anEnrollmentRecord certifiedKey = aPublicKey ]
]

{ #category : #issuing }
TesseraIssuerRecords >> isKey: aPublicKey holderOf: aMachineId [
	"The rule of one holder (R9.5's check 7): no credential of the machine stands, or one that stands is over aPublicKey."
	| entries |
	entries := self standingOf: aMachineId.
	^ entries isEmpty or: [ entries anySatisfy: [ :each | (each at: 3) = aPublicKey ] ]
]

{ #category : #issuing }
TesseraIssuerRecords >> isKnown: aPublicKey [
	"Whether I ever certified aPublicKey."
	^ knownKeys includes: (suite digest: aPublicKey)
]

{ #category : #revoking }
TesseraIssuerRecords >> machineOfCredential: aCredentialIdentity [
	"The machine whose standing credential has that identity, or nil."
	standing keysAndValuesDo: [ :machine :entries | (entries anySatisfy: [ :each | each first = aCredentialIdentity ]) ifTrue: [ ^ machine ] ].
	^ nil
]

{ #category : #issuing }
TesseraIssuerRecords >> mark: anEnrollmentRecord [
	"Set the contested mark, once (§6.5.3, 'What the issuer marks'). It tells of three things that I cannot tell apart: the machine has lost its key pair, a second party holds its secret, or a request of the machine came late, over a key that it has replaced since."
	anEnrollmentRecord isContested ifFalse: [ self record: { 101. anEnrollmentRecord machineId } ]
]

{ #category : #epochs }
TesseraIssuerRecords >> nextTurnAt [
	"The reading at which turnEpochs has something to do: a period after the first epoch above the floor's began, or after the present one did."
	| var least |
	least := starts at: epoch.
	starts keysAndValuesDo: [ :each :reading | each > floor epoch ifTrue: [ least := least min: reading ] ].
	^ least + period
]

{ #category : #checking }
TesseraIssuerRecords >> noteAct: anAct caller: aCallerIdentity key: aKey [
	acts at: { aCallerIdentity. aKey } asReadOnlyCopy put: anAct asReadOnlyCopy
]

{ #category : #'rotating keys' }
TesseraIssuerRecords >> order: aMachineId caller: aCallerIdentity key: aKey [
	"Place a rotation order for the machine, by a keyed request (§6.5.3, 'Key rotation' 1), and answer its identifier: 16 bytes of a digest over the lineage, the caller and the key, so that the repeat of a request finds the same one."
	| identifier act |
	(self enrollmentOf: aMachineId) isNil ifTrue: [ ^ TesseraAuthorityRefused new signal: 'no machine of that identity' ].
	identifier := suite checksum: (TesseraTce encode: { lineage. aCallerIdentity. aKey }).
	act := { #order. aMachineId }.
	(self isDone: act caller: aCallerIdentity key: aKey) ifFalse: [ self record: { 97. identifier. aMachineId. aCallerIdentity. aKey } ].
	^ identifier
]

{ #category : #accessing }
TesseraIssuerRecords >> ordersOf: aMachineId [
	"The identifiers of the unused rotation orders that name the machine, which it is told of (§6.5.3, 'Key rotation' 2)."
	| found |
	found := OrderedCollection new.
	orders keysAndValuesDo: [ :id :order | (order first = aMachineId and: [ (order at: 2) == #unused ]) ifTrue: [ found add: id ] ].
	^ found asArray
]

{ #category : #initialization }
TesseraIssuerRecords >> period: aDurationMicros bound: aCount [
	"The rotation period and the revocations a floor lists, for a run that scales the period and reports it (Appendix A, Credentials), and for tests of the bound. Not less than two revocations: a key rotation adds as many."
	aCount >= 2 ifFalse: [ ^ TesseraAuthorityRefused new signal: 'a floor lists at least two revocations' ].
	period := aDurationMicros.
	bound := aCount
]

{ #category : #provisioning }
TesseraIssuerRecords >> provision: aMachineId roles: someRoles [
	"Provision the machine: enable its enrollment for credentials with someRoles, and answer the provisioning number, under which its secret is derived. A machine provisioned before is excluded first, and its number is raised; and none of its credentials stands any more, each being revoked or below my floor, since the new key that it must take would be refused beside one, and the machine marked (§6.5.3, 'Exclusion'). An operator who will not wait for the floor revokes them. Its identity and roles take at most TesseraProfile machineBound bytes (Appendix A, Credentials)."
	| before number |
	self checkBegun.
	(TesseraTce encode: { aMachineId. someRoles asArray }) size <= TesseraProfile machineBound
		ifFalse: [ ^ TesseraAuthorityRefused new signal: 'a machine whose identity and roles take more than ' , TesseraProfile machineBound printString , ' bytes' ].
	before := self enrollmentOf: aMachineId.
	(before notNil and: [ before isEnabled ]) ifTrue: [ ^ TesseraAuthorityRefused new signal: 'a machine is excluded before it is provisioned again' ].
	(self standingOf: aMachineId) isEmpty ifFalse: [ ^ TesseraAuthorityRefused new signal: 'a machine is provisioned again once none of its credentials stands' ].
	number := before isNil ifTrue: [ 1 ] ifFalse: [ before provisioning + 1 ].
	self record: { 92. aMachineId. (TesseraTrustRecords sortedByEncoding: someRoles). number }.
	^ number
]

{ #category : #epochs }
TesseraIssuerRecords >> raiseFloorTo: anEpoch [
	| kept |
	kept := OrderedCollection new.
	revocations keysAndValuesDo: [ :identity :itsEpoch | itsEpoch >= anEpoch ifTrue: [ kept add: identity ] ].
	self record: { 100. self signedFloorAt: anEpoch revoked: kept }
]

{ #category : #journal }
TesseraIssuerRecords >> record: aRecord [
	"Make aRecord durable, then apply it: nothing of an act is known to anyone before."
	recorder value: aRecord.
	self apply: aRecord
]

{ #category : #issuing }
TesseraIssuerRecords >> renew: aMachineId over: aPublicKey [
	"The answer to a renewal, asked on a secure channel under a credential over aPublicKey: { the signed credential at the present epoch. the unused orders that name the machine }, or nil: the record is enabled, a credential of the machine over that key stands, and a renewal keeps the key (§6.5.3, 'Renewal')."
	| machine signed |
	machine := self enrollmentOf: aMachineId.
	(machine notNil and: [ machine isEnabled and: [ machine certifiedKey = aPublicKey ] ]) ifFalse: [ ^ nil ].
	((self standingOf: aMachineId) anySatisfy: [ :each | (each at: 3) = aPublicKey ]) ifFalse: [ ^ nil ].
	signed := self credentialOf: machine over: aPublicKey how: 2.
	signed isNil ifTrue: [ ^ nil ].
	^ { signed. self ordersOf: aMachineId }
]

{ #category : #revoking }
TesseraIssuerRecords >> revoke: aCredentialIdentity caller: aCallerIdentity key: aKey [
	"Revoke the credential of that identity, which stands, by a keyed request that names it (§6.5.3, 'Exclusion'; §6.3): the next floor lists it, and in the same step its machine's enrollment is disabled. Other credentials of the machine stand until each is revoked or falls below the floor."
	| machine entry |
	(self isDone: { #revoke. aCredentialIdentity } caller: aCallerIdentity key: aKey) ifTrue: [ ^ self ].
	machine := self machineOfCredential: aCredentialIdentity.
	machine isNil ifTrue: [ ^ TesseraAuthorityRefused new signal: 'no credential of that identity stands' ].
	entry := (self standingOf: machine) detect: [ :each | each first = aCredentialIdentity ].
	self record: { 96. machine. aCredentialIdentity. aCallerIdentity. aKey. self signedFloorRevoking: { entry } }.
	self settle
]

{ #category : #'rotating keys' }
TesseraIssuerRecords >> rotate: aRotation [
	"The signed credential that answers aRotation, a TesseraRotation whose checks 1 to 5 passed, or nil where it is refused (R9.6, 'Judging it'): over the new key where the rotation was committed before or is committed now, over the old one where that is still the record's and no rotation can be made."
	| machine order old new |
	machine := self enrollmentOf: aRotation machineId.
	(machine notNil and: [ machine isEnabled ]) ifFalse: [ ^ nil ].
	old := aRotation oldPublicKey.
	new := aRotation newPublicKey.
	order := orders at: aRotation order ifAbsent: [ nil ].
	(order notNil and: [ order first = machine machineId and: [ (order at: 2) = { old. new } and: [ machine certifiedKey = new ] ] ])
		ifTrue: [ ^ self credentialOf: machine over: new how: 3 ].
	machine certifiedKey = old ifFalse: [
		self mark: machine.
		^ nil ].
	(self canRotate: machine from: old to: new order: aRotation order) ifFalse: [ ^ self credentialOf: machine over: old how: 3 ].
	^ self rotate: machine from: old to: new order: aRotation order
]

{ #category : #'rotating keys' }
TesseraIssuerRecords >> rotate: anEnrollmentRecord from: anOldKey to: aNewKey order: anOrder [
	"The transition (§6.5.3, 'Key rotation' 5), one record: every credential of the machine that stands is revoked, the new key certified and the order used, with the credential over the new key and the next floor signed in it. Where the floor's list would pass the bound, an epoch begins before (prepareRiseFor:). Where the transition itself makes the epoch advance early, the answer is the credential at the epoch that is current then ('At the current epoch')."
	| signed |
	self prepareRiseFor: anEnrollmentRecord machineId.
	signed := suite
		signRecord: (TesseraTrustRecords machineCredentialSuite: suite suiteNumber deployment: deployment lineage: lineage epoch: epoch machine: anEnrollmentRecord machineId roles: anEnrollmentRecord roles publicKey: aNewKey)
		key: keyName.
	self record: { 95. anEnrollmentRecord machineId. anOrder. anOldKey. aNewKey. signed. self signedFloorRevoking: (self standingOf: anEnrollmentRecord machineId) }.
	self settle.
	^ self credentialOf: (self enrollmentOf: anEnrollmentRecord machineId) over: aNewKey how: 3
]

{ #category : #initialization }
TesseraIssuerRecords >> setSuite: aSuite deployment: aDeployment lineage: aLineage key: aKeyName clock: aBlock recorder: anotherBlock [
	suite := aSuite.
	deployment := aDeployment.
	lineage := aLineage.
	keyName := aKeyName.
	clock := aBlock.
	recorder := anotherBlock.
	period := TesseraProfile credentialRotationMicros.
	bound := TesseraProfile revocationsBound.
	early := false.
	gaveSecrets := false.
	starts := Dictionary new.
	records := Dictionary new.
	standing := Dictionary new.
	revocations := Dictionary new.
	knownKeys := Set new.
	orders := Dictionary new.
	acts := Dictionary new
]

{ #category : #epochs }
TesseraIssuerRecords >> settle [
	"Advance the epoch at once where the floor lists half of the bound, once for each floor (§6.5.3, 'Advancing early'). A crash between a revocation and this leaves it due, and the next act or turn makes it."
	(early not and: [ revocations size >= (bound // 2) ]) ifTrue: [ self record: { 99. epoch + 1. clock value. true } ]
]

{ #category : #revoking }
TesseraIssuerRecords >> signedFloorAt: anEpoch revoked: someIdentities [
	^ suite
		signRecord: (TesseraTrustRecords floorSuite: suite suiteNumber deployment: deployment lineage: lineage sequence: floor sequence + 1 epoch: anEpoch revoked: someIdentities retiredSuites: floor retiredSuites)
		key: keyName
]

{ #category : #revoking }
TesseraIssuerRecords >> signedFloorRevoking: someEntries [
	"The next floor statement, which revokes the credentials of someEntries too: at the epoch of the last one, or, where the list would pass the bound, at the epoch I issue at, with what is revoked at that epoch alone."
	| all |
	all := OrderedCollection new.
	revocations keysAndValuesDo: [ :identity :itsEpoch | all add: { identity. itsEpoch } ].
	someEntries do: [ :each | all add: { each first. each at: 2 } ].
	all size <= bound ifTrue: [ ^ self signedFloorAt: floor epoch revoked: (all collect: [ :each | each first ]) ].
	^ self signedFloorAt: epoch revoked: ((all select: [ :each | (each at: 2) >= epoch ]) collect: [ :each | each first ])
]

{ #category : #accessing }
TesseraIssuerRecords >> signedIssuer [
	"The issuer's credential, as the trust root signed it."
	^ issuer
]

{ #category : #accessing }
TesseraIssuerRecords >> standingOf: aMachineId [
	"The machine's credentials that stand at my floor, at most one for each epoch and set of roles, each { identity. epoch. publicKey. signed. how }."
	^ standing at: aMachineId ifAbsent: [ #() ]
]

{ #category : #epochs }
TesseraIssuerRecords >> turnEpochs [
	"What the rotation period asks for by now, for the authority's loop to call (§6.5.3, 'Epoch and floor'): the floor rises to an epoch once a period has passed since I began to issue at it, and I begin the next epoch a period after the present one began, early or not, the floor having risen first, so that three epochs stand at most. Answers whether anything was due."
	| now risen |
	self checkBegun.
	now := clock value.
	risen := (starts keys select: [ :each | (starts at: each) + period <= now ]) inject: floor epoch into: [ :highest :each | highest max: each ].
	risen > floor epoch ifTrue: [ self raiseFloorTo: risen ].
	(starts at: epoch) + period <= now ifTrue: [
		self record: { 99. epoch + 1. now. false }.
		self settle.
		^ true ].
	self settle.
	^ false
]

{ #category : #'rotating keys' }
TesseraIssuerRecords >> withdraw: anOrder caller: aCallerIdentity key: aKey [
	"Withdraw an unused order, by a keyed request."
	| order |
	(self isDone: { #withdraw. anOrder } caller: aCallerIdentity key: aKey) ifTrue: [ ^ self ].
	order := orders at: anOrder ifAbsent: [ nil ].
	(order notNil and: [ (order at: 2) == #unused ]) ifFalse: [ ^ TesseraAuthorityRefused new signal: 'no unused order of that identifier' ].
	self record: { 98. anOrder. aCallerIdentity. aKey }
]

{ #category : #epochs }
TesseraIssuerRecords >> prepareRise [
	"A further revocation may be about to pass the bound. Where what is revoked at the present epoch alone fills the list, a rise to that epoch would drop too little, and I must sign no longer list (§6.5.3, 'The size of a floor statement'): begin the next epoch first. Answers whether the next revocation raises the floor, before which I issue at the present epoch to every machine that is reached."
	^ self prepareRiseOf: 1 present: 1
]

{ #category : #'rotating keys' }
TesseraIssuerRecords >> canRotate: anEnrollmentRecord from: anOldKey to: aNewKey order: anOrder [
	"Whether a rotation is to be made (§6.5.3, 'To rotate'): the old key is the record's certified key, an unused order of that identifier names the machine, and I never certified the new key, for any machine."
	| order |
	order := orders at: anOrder ifAbsent: [ ^ false ].
	^ anEnrollmentRecord isEnabled
		and: [ anEnrollmentRecord certifiedKey = anOldKey
		and: [ order first = anEnrollmentRecord machineId
		and: [ (order at: 2) == #unused
		and: [ (self isKnown: aNewKey) not ] ] ] ]
]

{ #category : #'rotating keys' }
TesseraIssuerRecords >> isToRotate: aRotation [
	"Whether rotate: would make a rotation of aRotation now, and so revoke what stands of its machine; nothing is recorded."
	| machine |
	machine := self enrollmentOf: aRotation machineId.
	^ machine notNil and: [ self canRotate: machine from: aRotation oldPublicKey to: aRotation newPublicKey order: aRotation order ]
]

{ #category : #'rotating keys' }
TesseraIssuerRecords >> keep: aMachineId over: aPublicKey [
	"The answer to a renewal of a machine that rotates its key in its place, where an unused order names it (§6.5.3, 'Key rotation' 3): { its newest signed credential that stands. the orders }, as renew:over: has them, and none issued, so that the rotation revokes one credential and not two ('The floor's list'). nil where no order names the machine, and where a renewal would be refused."
	| machine entries found |
	machine := self enrollmentOf: aMachineId.
	entries := (self standingOf: aMachineId) select: [ :each | (each at: 3) = aPublicKey ].
	found := self ordersOf: aMachineId.
	(found notEmpty and: [ entries notEmpty and: [ machine isEnabled and: [ machine certifiedKey = aPublicKey ] ] ]) ifFalse: [ ^ nil ].
	^ { (entries inject: entries first into: [ :newest :each | (each at: 2) > (newest at: 2) ifTrue: [ each ] ifFalse: [ newest ] ]) at: 4. found }
]

{ #category : #epochs }
TesseraIssuerRecords >> prepareRiseFor: aMachineId [
	"prepareRise for a key rotation of the machine, which revokes every credential of it that stands: whether it raises the floor."
	| entries |
	entries := self standingOf: aMachineId.
	^ self prepareRiseOf: entries size present: (entries count: [ :each | (each at: 2) >= epoch ])
]

{ #category : #epochs }
TesseraIssuerRecords >> prepareRiseOf: aCount present: anotherCount [
	"Whether aCount further revocations, of which anotherCount are of credentials at the present epoch, force the floor up; the next epoch is begun where those at the present one alone would pass the bound."
	(self forcesRise: aCount) ifFalse: [ ^ false ].
	(revocations inject: anotherCount into: [ :sum :each | each >= epoch ifTrue: [ sum + 1 ] ifFalse: [ sum ] ]) > bound
		ifTrue: [ self record: { 99. epoch + 1. clock value. true } ].
	^ true
]

{ #category : #'rotating keys' }
TesseraIssuerRecords >> rotateHere: aMachineId from: anOldKey to: aNewKey order: anOrder [
	"rotate: for the machine that holds the issuer's key, on an order and by the same transition, without a connection (§6.5.3, after 'Key rotation' 7): its signed credential, over the new key where the rotation was made before or is made now, over the old one where that order allows none; nil where the record refuses."
	| machine |
	machine := self enrollmentOf: aMachineId.
	machine certifiedKey = aNewKey ifTrue: [ ^ self credentialOf: machine over: aNewKey how: 3 ].
	(self canRotate: machine from: anOldKey to: aNewKey order: anOrder) ifFalse: [ ^ self certifyHere: aMachineId over: anOldKey ].
	^ self rotate: machine from: anOldKey to: aNewKey order: anOrder
]

{ #category : #accessing }
TesseraIssuerRecords >> machineOfOrder: anOrder [
	"The machine that the rotation order of that identifier names, or nil."
	^ (orders at: anOrder ifAbsent: [ ^ nil ]) first
]

{ #category : #journal }
TesseraIssuerRecords >> applyNewSecrets [
	"The number of each record that is enabled goes up by one, and nothing else of it changes."
	records keys do: [ :each | | machine |
		machine := records at: each.
		machine isEnabled ifTrue: [ records at: each put: machine withNewSecret ] ].
	gaveSecrets := true
]

{ #category : #provisioning }
TesseraIssuerRecords >> giveNewSecrets [
	"The enrollment master secret was lost, and not disclosed (§6.5.3, 'A new secret'): in one record of mine the provisioning number of every enabled record is raised, so that each machine's next secret has a name that no secret under the lost master had, and what was derived from that one is void. A record keeps its roles, its certified key, its mark and its orders; credentials stand and are renewed as before; and one that is disabled keeps its number, since only provisioning the machine again enables it. The record of my own machine goes up with the others, though that machine enrolls over no connection and has no secret."
	self checkBegun.
	self record: { 103 }
]

{ #category : #provisioning }
TesseraIssuerRecords >> hasGivenSecrets [
	"Whether a machine may hold an enrollment secret that was derived from a master secret: one enrolled in band, was given a new secret, or was provisioned and has not enrolled yet. A master secret that is missing then was lost, and was not still to be made."
	^ gaveSecrets or: [ records values anySatisfy: [ :each | each certifiedKey isNil ] ]
]

{ #category : #provisioning }
TesseraIssuerRecords >> machinesWithNewSecrets [
	"The enabled records whose number a new secret raised since their machine was provisioned, by the machines' names."
	^ ((records values select: [ :each | each isEnabled and: [ each provisioning > each firstNumber ] ])
		asSortedCollection: [ :one :other | one machineId utf8Decoded <= other machineId utf8Decoded ]) asArray
]

{ #category : #accessing }
TesseraIssuerRecords >> period [
	"The rotation period, in microseconds."
	^ period
]

{ #category : #accessing }
TesseraIssuerRecords >> bound [
	"How many revocations a floor lists at most."
	^ bound
]

{ #category : #initialization }
TesseraIssuerRecords >> scaledAs: anotherIssuer [
	"The issuer of a further lineage in the same process measures as the one before it did (period:bound:)."
	period := anotherIssuer period.
	bound := anotherIssuer bound
]
