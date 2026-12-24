"I am what one machine keeps of its trust between its starts (TESSERA §6.5.3, 'Keys are not home state'; §7.1, 'Credentials in Phase 0a'; TM7's slice 7e): how it was provisioned, the names and public keys of the key pairs it made, the issuer, its credential and the floors it installed. Private keys and secrets are not here: they stay in the runtime's directories under their names (SystemTrust).

trust answers the machine's trust (TesseraMachineTrust), nil before the machine is provisioned. Opened on a journal (on:suite:) I rebuild it by judging every record again, in order, as a peer's message is judged: a disk is no better witness than a peer, and what does not verify under the trust root stops the start with TesseraTrustRefused. From then on I am the trust's recorder: a floor or a credential is my record before the machine holds it.

provisionRootKey:deployment:lineage:machine:issuerMachine:number: is what an operator gives a machine out of band; it is given once, and again only under a higher provisioning number, everything else unchanged. makeKey makes a key pair under a name that this machine never used and records it before anything can ask for it. installIssuer:floor:credential: takes what the issuer gave out for this machine, over a key that is one of mine.

enrollmentOver: is the request for this machine's credential in band (§6.5.3, 'Enrollment'; slice 7f), under the enrollment secret that the operator carried here, whose name is secretName, and over keyToEnroll: the pair of the last credential held under this provisioning number, or before the first enrollment one made for it. TesseraCredentialKeeper asks, when a process starts and as long as it runs.

My records: TPRV [110, suite, rootKey, deployment, lineage, machine, issuerMachine, provisioning]; TKEY [111, keyName, publicKey]; TISS [112, signedIssuer], before the first floor or credential under another issuer than the last; TFLR [113, signedFloor]; TCRE [114, signedCredential, keyName]; TAUT [115, signedCredential], a credential of the identity authority's machine, by which the authority's statements are verified (§6.5.5), whichever of its credentials signed them while the floor accepts it.

A floor is recorded whole, 54 KB at the bound of 1,024 revocations, so the journal grows with every statement that the issuer signs."
Class {
	#name : #TesseraTrustStore,
	#superclass : #IdentityObject,
	#instVars : [ 'journal', 'suite', 'facts', 'trust', 'keys', 'signedIssuer', 'firstKey', 'enrolledKey' ],
	#category : 'Tessera-Node'
}

{ #category : #'instance creation' }
TesseraTrustStore class >> on: aJournal suite: aSuite [
	"The store that aJournal (TesseraTrustJournal) holds, its records judged under aSuite."
	^ self new setJournal: aJournal suite: aSuite
]

{ #category : #private }
TesseraTrustStore >> apply: aRecord [
	"The change aRecord stands for, as it is made or replayed (my class comment lists the numbers)."
	| number |
	number := aRecord first.
	number = 110 ifTrue: [ ^ self applyProvisioning: aRecord ].
	number = 111 ifTrue: [ ^ keys addLast: { (aRecord at: 2) utf8Decoded. aRecord at: 3 } ].
	number = 112 ifTrue: [ ^ signedIssuer := aRecord at: 2 ].
	number = 113 ifTrue: [ ^ trust meetFloor: (aRecord at: 2) issuer: (trust issuerFrom: signedIssuer) ].
	number = 114 ifTrue: [
		enrolledKey := (aRecord at: 3) utf8Decoded.
		^ trust installIssuer: signedIssuer credential: (aRecord at: 2) key: (aRecord at: 3) utf8Decoded ].
	number = 115 ifTrue: [ ^ trust takeAuthority: (aRecord at: 2) issuer: (trust issuerFrom: signedIssuer) ].
	^ TesseraLogFault new signal: 'no record of a trust store ' , number printString
]

{ #category : #private }
TesseraTrustStore >> applyProvisioning: aRecord [
	(aRecord at: 2) = suite suiteNumber ifFalse: [ ^ TesseraTrustRefused new signal: 'a trust store of another suite' ].
	facts := aRecord.
	firstKey := keys size.
	enrolledKey := nil.
	trust isNil ifTrue: [ trust := TesseraMachineTrust suite: suite rootKey: (aRecord at: 3) deployment: (aRecord at: 4) lineage: (aRecord at: 5) machine: (aRecord at: 6) ]
]

{ #category : #'key pairs' }
TesseraTrustStore >> freeKeyName [
	"The machine's own name for its first key pair, then the name with a number. A pair that this machine holds and I have no record of was made just before a stop: nothing was asked for over it, and its name is passed over."
	| var number var name first |
	first := TesseraTrustSuite keyNameOfMachine: trust machineId.
	name := first.
	number := 1.
	[ (self publicKeyOf: name) notNil or: [ suite holdsKey: name ] ] whileTrue: [
		number := number + 1.
		name := first , '.' , number printString ].
	^ name
]

{ #category : #credential }
TesseraTrustStore >> installIssuer: itsIssuer floor: signedFloor credential: signedCredential [
	"Take what the issuer gave out for this machine, three signed objects: the issuer, its newest floor and the credential, each judged in this order as a peer's opening is, over a key pair of mine; TesseraTrustRefused otherwise, though a floor that verified stays."
	| public mine |
	trust meetFloor: signedFloor issuer: (trust issuerFrom: itsIssuer).
	public := (TesseraCredential fromSigned: signedCredential) publicKey.
	mine := keys detect: [ :each | (each at: 2) = public ] ifNone: [ ^ TesseraTrustRefused new signal: 'a credential over a key that this machine never made' ].
	trust installIssuer: itsIssuer credential: signedCredential key: mine first
]

{ #category : #credential }
TesseraTrustStore >> isCertified [
	"Whether the machine holds a credential that stands at the floor it holds: without one it opens no channel (§6.5.4)."
	^ trust notNil and: [ trust stands: trust credential ]
]

{ #category : #provisioning }
TesseraTrustStore >> isProvisioned [
	^ facts notNil
]

{ #category : #provisioning }
TesseraTrustStore >> issuerMachine [
	"The identity of the machine that holds the issuer's key (bytes): the port's reading, in which configuration names it (TM7, finding 6)."
	^ facts at: 7
]

{ #category : #private }
TesseraTrustStore >> keepRecording [
	"What the trust installs from now on is my record first; what a replay installs is one already."
	trust isNil ifFalse: [ trust recorder: [ :installed | self record: installed ] ]
]

{ #category : #'key pairs' }
TesseraTrustStore >> keyNames [
	"The names of the key pairs this machine made, in their order."
	^ keys collect: [ :each | each first ]
]

{ #category : #'key pairs' }
TesseraTrustStore >> makeKey [
	"Make a key pair of this machine, record its name and public key, and answer the name."
	| name public |
	name := self freeKeyName.
	public := suite makeKey: name.
	journal append: { 111. name utf8Encoded. public }.
	keys addLast: { name. public }.
	^ name
]

{ #category : #provisioning }
TesseraTrustStore >> provisionRootKey: aPublicKey deployment: aDeployment lineage: aLineage machine: aMachineId issuerMachine: anotherId number: aNumber [
	"What the operator gives this machine out of band (§6.5.3, 'Provisioning'): the trust root's public key, which the operator has compared, the deployment, the lineage, the machine's identity, that of the issuer's machine, and the provisioning number. The very same again changes nothing; TesseraTrustRefused for a lower or the same number with anything else, and for another root, deployment, lineage or machine under any number: that is another machine's store."
	| record |
	record := { 110. suite suiteNumber. aPublicKey. aDeployment. aLineage. aMachineId. anotherId. aNumber }.
	facts isNil ifFalse: [
		(TesseraTce encode: record) = (TesseraTce encode: facts) ifTrue: [ ^ self ].
		((TesseraTce encode: (record copyFrom: 1 to: 6)) = (TesseraTce encode: (facts copyFrom: 1 to: 6)) and: [ aNumber > self provisioning ])
			ifFalse: [ ^ TesseraTrustRefused new signal: 'this machine is provisioned otherwise' ] ].
	journal append: record.
	self applyProvisioning: record.
	self keepRecording
]

{ #category : #provisioning }
TesseraTrustStore >> provisioning [
	"The machine's provisioning number."
	^ facts at: 8
]

{ #category : #'key pairs' }
TesseraTrustStore >> publicKeyOf: aKeyName [
	"The public key of the pair I recorded under aKeyName, or nil."
	| found |
	found := keys detect: [ :each | each first = aKeyName ] ifNone: [ ^ nil ].
	^ found at: 2
]

{ #category : #private }
TesseraTrustStore >> record: installed [
	"Make durable what the trust is about to hold (TesseraMachineTrust, 'recorder'), its issuer before it where that is not the last I recorded."
	| its |
	its := installed at: 2.
	its = signedIssuer ifFalse: [
		journal append: { 112. its }.
		signedIssuer := its ].
	installed first == #floor ifTrue: [ ^ journal append: { 113. installed at: 3 } ].
	installed first == #authority ifTrue: [ ^ journal append: { 115. installed at: 3 } ].
	journal append: { 114. installed at: 3. (installed at: 4) utf8Encoded }.
	enrolledKey := installed at: 4
]

{ #category : #initialization }
TesseraTrustStore >> setJournal: aJournal suite: aSuite [
	journal := aJournal.
	suite := aSuite.
	keys := OrderedCollection new.
	firstKey := 0.
	journal records do: [ :each | self apply: each ].
	self keepRecording
]

{ #category : #accessing }
TesseraTrustStore >> trust [
	^ trust
]

{ #category : #'instance creation' }
TesseraTrustStore class >> standingOn: aDisk suite: aSuite [
	"The store that aDisk holds, for a process that opens channels; refused where it could open none (checkStanding)."
	^ (self on: (TesseraTrustJournal onDisk: aDisk) suite: aSuite) checkStanding
]

{ #category : #accessing }
TesseraTrustStore >> checkStanding [
	"Answer myself; TesseraTrustRefused where the machine was never provisioned, holds no credential that stands at its floor (§6.5.4), or where this process lacks the private key of the credential it holds. Such a process does not start: TesseraTrustSetup gives a machine its first credential."
	self isProvisioned ifFalse: [ ^ TesseraTrustRefused new signal: 'this machine is not provisioned' ].
	self isCertified ifFalse: [ ^ TesseraTrustRefused new signal: 'this machine holds no credential that stands' ].
	((suite holdsKey: trust keyName) and: [ (suite publicKeyOf: trust keyName) = trust credential publicKey ])
		ifFalse: [ ^ TesseraTrustRefused new signal: 'this process does not hold the key of the machine''s credential' ]
]

{ #category : #enrollment }
TesseraTrustStore >> secretName [
	"The name of this machine's enrollment secret in the runtime's directory of secrets, which the operator carried there (TesseraTrustSetup expect:roles:): the machine's identity and its provisioning number, so that a secret of an earlier provisioning is not taken for it."
	^ TesseraTrustSuite secretNameOfMachine: trust machineId provisioning: self provisioning
]

{ #category : #enrollment }
TesseraTrustStore >> keyToEnroll [
	"The name of the key pair to ask for (§6.5.3, 'Enrollment', step 1): that of the last credential held under this provisioning number; before the first enrollment the last pair made for it, or one made now, on the disk before anything asks for it. TesseraTrustRefused where the pair of the last credential is gone: no other key would be certified, and the machine is provisioned again."
	enrolledKey isNil ifTrue: [ ^ keys size > firstKey ifTrue: [ keys last first ] ifFalse: [ self makeKey ] ].
	([ (suite publicKeyOf: enrolledKey) = (self publicKeyOf: enrolledKey) ] on: TesseraTrustUnavailable do: [ :e | e return: false ]) ifFalse: [ ^ TesseraTrustRefused new signal: 'this machine has lost the key pair of its credential, and is to be provisioned again' ].
	^ enrolledKey
]

{ #category : #enrollment }
TesseraTrustStore >> enrollmentOver: anExporterBlock [
	"The request for a credential on the connection whose exporter anExporterBlock answers (TesseraConnections askAt:millis:with:); its answer is my record before the machine holds it."
	^ (TesseraKeyAsking for: trust provisioning: self provisioning secret: self secretName at: self issuerMachine exporter: anExporterBlock)
		toEnroll: self keyToEnroll;
		yourself
]
