"I am what one machine keeps of its trust between its starts (TESSERA §6.5.3, 'Keys are not home state'; §7.1, 'Credentials in Phase 0a'; TM7's slice 7e): how it was provisioned, the names and public keys of the key pairs it made, the issuer, its credential and the floors it installed. Private keys and secrets are not here: they stay in the runtime's directories under their names (SystemTrust).

trust answers the machine's trust (TesseraMachineTrust), nil before the machine is provisioned. Opened on a journal (on:suite:) I rebuild it by judging every record again, in order, as a peer's message is judged: a disk is no better witness than a peer, and what does not verify under the trust root stops the start with TesseraTrustRefused. From then on I am the trust's recorder: a floor or a credential is my record before the machine holds it.

provisionRootKey:deployment:lineage:machine:issuerMachine:number: is what an operator gives a machine out of band; it is given once, and again only under a higher provisioning number, everything else unchanged: the machine then takes a new key. takeNumber:of: is what a new secret brings after the issuer lost its master secret, where the issuer's record holds a key of this machine (§6.5.3, 'A new secret'; slices 7o and 7r): the number alone, by which the machine names its secret, while its key pair and a key rotation under way stay as they are. Where the record holds none, the machine is provisioned under the new number. makeKey makes a key pair under a name that this machine never used and records it before anything can ask for it. installIssuer:floor:credential: takes what the issuer gave out for this machine, over a key that is one of mine.

enrollmentOver: is the request for this machine's credential in band (§6.5.3, 'Enrollment'; slice 7f), under the enrollment secret that the operator carried here, whose name is secretName, and over keyToEnroll: the pair of the last credential held since the machine was provisioned, or before the first enrollment one made for it. TesseraCredentialKeeper asks, when a process starts and as long as it runs.

beginRotation: makes the pair that is to replace the credential's on a rotation order (§6.5.3, 'Key rotation'; slice 7h). The new pair and the order's identifier are one record, on the disk before anything asks for them, so that a machine that stops asks again with the same order and the same two keys (rotationOver:), whatever became of the first request. rotation is what is under way, never more than one. It ends with a credential over the new key, or with the word that the key stays (endRotation); the pair that is in use no more is retired, and destroyRetiredKeys destroys it, again at each start until it is gone. A pair is never retired before my records say what took its place.

My records: TPRV [110, suite, rootKey, deployment, lineage, machine, issuerMachine, provisioning]; TKEY [111, keyName, publicKey]; TISS [112, signedIssuer], before the first floor or credential under another issuer than the last; TFLR [113, signedFloor]; TCRE [114, signedCredential, keyName]; TAUT [115, signedCredential], a credential of the identity authority's machine, by which the authority's statements are verified (§6.5.5), whichever of its credentials signed them while the floor accepts it; TROT [116, order, newKeyName, newPublicKey, oldKeyName], a key rotation begun; TEND [117, order], one ended with the key as it was; TNUM [118, number], a new secret. A rotation that is made ends with the TCRE over its new key.

A floor is recorded whole, 54 KB at the bound of 1,024 revocations, so the journal grows with every statement that the issuer signs."
Class {
	#name : #TesseraTrustStore,
	#superclass : #IdentityObject,
	#instVars : [ 'journal', 'suite', 'facts', 'trust', 'keys', 'signedIssuer', 'firstKey', 'enrolledKey', 'rotation', 'answered', 'retired', 'number' ],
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
	| type |
	type := aRecord first.
	type = 110 ifTrue: [ ^ self applyProvisioning: aRecord ].
	type = 111 ifTrue: [ ^ keys addLast: { (aRecord at: 2) utf8Decoded. aRecord at: 3 } ].
	type = 112 ifTrue: [ ^ signedIssuer := aRecord at: 2 ].
	type = 113 ifTrue: [ ^ trust meetFloor: (aRecord at: 2) issuer: (trust issuerFrom: signedIssuer) ].
	type = 114 ifTrue: [
		trust installIssuer: signedIssuer credential: (aRecord at: 2) key: (aRecord at: 3) utf8Decoded.
		^ self holdCredentialOver: (aRecord at: 3) utf8Decoded ].
	type = 115 ifTrue: [ ^ trust takeAuthority: (aRecord at: 2) issuer: (trust issuerFrom: signedIssuer) ].
	type = 116 ifTrue: [ ^ self applyRotation: aRecord ].
	type = 117 ifTrue: [ ^ self retire: (rotation at: 3) ].
	type = 118 ifTrue: [ ^ number := aRecord at: 2 ].
	^ TesseraLogFault new signal: 'no record of a trust store ' , type printString
]

{ #category : #private }
TesseraTrustStore >> applyProvisioning: aRecord [
	(aRecord at: 2) = suite suiteNumber ifFalse: [ ^ TesseraTrustRefused new signal: 'a trust store of another suite' ].
	facts := aRecord.
	number := aRecord at: 8.
	firstKey := keys size.
	enrolledKey := nil.
	rotation isNil ifFalse: [ self retire: (rotation at: 3) ].
	trust isNil ifTrue: [ trust := TesseraMachineTrust suite: suite rootKey: (aRecord at: 3) deployment: (aRecord at: 4) lineage: (aRecord at: 5) machine: (aRecord at: 6) ]
]

{ #category : #'key pairs' }
TesseraTrustStore >> freeKeyName [
	"The machine's own name for its first key pair, in a later lineage with the lineage's suffix, then that name with a number: a pair that a rotation replaced is destroyed at every start by its name (destroyRetiredKeys), so no store may use a name that another lineage's has retired. A pair that this machine holds and I have no record of was made just before a stop: nothing was asked for over it, and its name is passed over."
	| var count var name first |
	first := (TesseraTrustSuite keyNameOfMachine: trust machineId) , (TesseraTrustSuite suffixOf: trust lineage).
	name := first.
	count := 1.
	[ (self publicKeyOf: name) notNil or: [ suite holdsKey: name ] ] whileTrue: [
		count := count + 1.
		name := first , '.' , count printString ].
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
	"The identity of the machine that holds the issuer's key (bytes), which the context of an enrollment names (R9.5): configuration, given with what provisioning gives, which confers no role (§6.5.3, 'Provisioning')."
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
	"What the operator gives this machine out of band (§6.5.3, 'Provisioning'): the trust root's public key, which the operator has compared, the deployment, the lineage, the machine's identity, that of the issuer's machine, and the provisioning number. The very same again changes nothing, unless a new secret has raised my number since; TesseraTrustRefused for a lower or the same number with anything else, and for another root, deployment, lineage or machine under any number: that is another machine's store. TesseraTrustRefused, too, for a deployment's identity over its bound (Appendix A, Credentials), so that no machine is made for such a deployment, the authority's among them, where one begins."
	| record |
	aDeployment size <= TesseraProfile deploymentBound
		ifFalse: [ ^ TesseraTrustRefused new signal: 'a deployment whose identity takes more than ' , TesseraProfile deploymentBound printString , ' bytes' ].
	record := { 110. suite suiteNumber. aPublicKey. aDeployment. aLineage. aMachineId. anotherId. aNumber }.
	facts isNil ifFalse: [
		(aNumber = number and: [ (TesseraTce encode: record) = (TesseraTce encode: facts) ]) ifTrue: [ ^ self ].
		((TesseraTce encode: (record copyFrom: 1 to: 6)) = (TesseraTce encode: (facts copyFrom: 1 to: 6)) and: [ aNumber > self provisioning ])
			ifFalse: [ ^ TesseraTrustRefused new signal: 'this machine is provisioned otherwise' ] ].
	journal append: record.
	self applyProvisioning: record.
	self keepRecording
]

{ #category : #provisioning }
TesseraTrustStore >> provisioning [
	"The machine's provisioning number, which names its secret: that of its last provisioning, or of the last new secret since."
	^ number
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
	self holdCredentialOver: (installed at: 4)
]

{ #category : #initialization }
TesseraTrustStore >> setJournal: aJournal suite: aSuite [
	journal := aJournal.
	suite := aSuite.
	keys := OrderedCollection new.
	firstKey := 0.
	answered := Set new.
	retired := OrderedCollection new.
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
	^ (self newestOn: aDisk suite: aSuite) checkStanding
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
	"The name of this machine's enrollment secret in the runtime's directory of secrets, which the operator carried there (TesseraTrustSetup expect:roles:): the machine's identity, its provisioning number and its lineage, so that a secret of an earlier provisioning, or of a lineage before, is not taken for it."
	^ TesseraTrustSuite secretNameOfMachine: trust machineId provisioning: self provisioning lineage: trust lineage
]

{ #category : #enrollment }
TesseraTrustStore >> keyToEnroll [
	"The name of the key pair to ask for (§6.5.3, 'Enrollment', step 1): that of the last credential held since the machine was provisioned, whatever new secret came since; before the first enrollment the last pair made for it, or one made now, on the disk before anything asks for it. TesseraTrustRefused where the pair of the last credential is gone: no other key would be certified, and the machine is provisioned again."
	enrolledKey isNil ifTrue: [ ^ keys size > firstKey ifTrue: [ keys last first ] ifFalse: [ self makeKey ] ].
	([ (suite publicKeyOf: enrolledKey) = (self publicKeyOf: enrolledKey) ] on: TesseraTrustUnavailable do: [ :e | e return: false ]) ifFalse: [ ^ TesseraTrustRefused new signal: 'this machine has lost the key pair of its credential, and is to be provisioned again' ].
	^ enrolledKey
]

{ #category : #enrollment }
TesseraTrustStore >> enrollmentOver: anExporterBlock [
	"The request for a credential on the connection whose exporter anExporterBlock answers (TesseraConnections askAt:millis:with:); its answer is my record before the machine holds it. TesseraTrustRefused while a key rotation is under way: whichever key it named, the issuer's record may hold the other."
	rotation isNil ifFalse: [ ^ TesseraTrustRefused new signal: 'a key rotation is under way' ].
	^ (TesseraKeyAsking for: trust provisioning: self provisioning secret: self secretName at: self issuerMachine exporter: anExporterBlock)
		toEnroll: self keyToEnroll;
		yourself
]

{ #category : #'key rotation' }
TesseraTrustStore >> applyRotation: aRecord [
	| name |
	name := (aRecord at: 3) utf8Decoded.
	keys addLast: { name. aRecord at: 4 }.
	rotation := { aRecord at: 2. (aRecord at: 5) utf8Decoded. name } asReadOnlyCopy
]

{ #category : #'key rotation' }
TesseraTrustStore >> beginRotation: anOrder [
	"A new pair for the rotation order of that identifier, recorded with it beside the pair that it is to replace (§6.5.3, 'Key rotation' 3): what is under way then (rotation). One that is under way already stays as it is, whatever its order: this machine asks with one new pair until it has an answer. TesseraTrustRefused for an order that was answered before, and where this machine holds no key pair to replace."
	| old name public record |
	rotation isNil ifFalse: [ ^ rotation ].
	(self isAnswered: anOrder) ifTrue: [ ^ TesseraTrustRefused new signal: 'a rotation order that was answered before' ].
	enrolledKey isNil ifTrue: [ ^ TesseraTrustRefused new signal: 'this machine holds no certified key to replace' ].
	old := self keyToEnroll.
	name := self freeKeyName.
	public := suite makeKey: name.
	record := { 116. anOrder. name utf8Encoded. public. old utf8Encoded }.
	journal append: record.
	self applyRotation: record.
	^ rotation
]

{ #category : #'key rotation' }
TesseraTrustStore >> destroyRetiredKeys [
	"Destroy the pairs that a key rotation left without use (§6.5.3, 'Key rotation' 6). My records name them for ever, so that a start after a stop finds what is left to destroy, and what could not be destroyed; answers why one could not, or nil."
	| var why |
	retired asArray do: [ :each |
		[ (suite holdsKey: each) ifTrue: [ suite destroyKey: each ] ] on: TesseraTrustUnavailable do: [ :e |
			why := 'the replaced key pair ' , each , ' is not destroyed: ' , (e messageText ifNil: [ e class name ]).
			e return: nil ].
		retired remove: each ].
	^ why
]

{ #category : #'key rotation' }
TesseraTrustStore >> endRotation [
	"The issuer's answer was a credential over the old key: no rotation is made on that order, and the new pair is of no use. The credential was my record before."
	journal append: { 117. rotation first }.
	self retire: (rotation at: 3)
]

{ #category : #'key rotation' }
TesseraTrustStore >> hasRetiredKeys [
	"Whether a pair waits to be destroyed (destroyRetiredKeys)."
	^ retired notEmpty
]

{ #category : #'key rotation' }
TesseraTrustStore >> holdCredentialOver: aKeyName [
	"The machine's credential is over that pair from now on. Where it is the new one of a rotation under way, the rotation was made. A renewal over the old one meanwhile ends nothing."
	enrolledKey := aKeyName.
	(rotation notNil and: [ (rotation at: 3) = aKeyName ]) ifTrue: [ self retire: (rotation at: 2) ]
]

{ #category : #'key rotation' }
TesseraTrustStore >> isAnswered: anOrder [
	"Whether a rotation on that order ended here, well or not: it begins no second one, even where a word of the issuer's that is older than its answer still names it."
	^ answered includes: anOrder
]

{ #category : #'key rotation' }
TesseraTrustStore >> isRotating [
	"Whether this machine asked, or is about to ask, for another key and has no answer yet: it does not know which key the issuer's record holds, and enrolls over neither (§6.5.3, 'Key rotation' 7)."
	^ rotation notNil
]

{ #category : #'key rotation' }
TesseraTrustStore >> retire: aKeyName [
	"The rotation under way is over, and that pair of it is of no further use."
	answered add: rotation first.
	retired add: aKeyName.
	rotation := nil
]

{ #category : #'key rotation' }
TesseraTrustStore >> rotation [
	"{ the order's identifier. the name of the pair in use. the name of the new pair } of the key rotation under way, or nil."
	^ rotation
]

{ #category : #'key rotation' }
TesseraTrustStore >> rotationOver: anExporterBlock [
	"The request of the rotation under way (R9.6), on the connection whose exporter anExporterBlock answers, as enrollmentOver: is an enrollment's; the same order and the same two keys each time. A credential over either key is my record before the machine holds it."
	^ (TesseraKeyAsking for: trust provisioning: self provisioning secret: self secretName at: self issuerMachine exporter: anExporterBlock)
		toRotateFrom: (rotation at: 2) to: (rotation at: 3) order: rotation first;
		yourself
]

{ #category : #provisioning }
TesseraTrustStore >> takeNumber: aNumber of: someFacts [
	"What a new secret brings this machine, a key of which the issuer's record holds (§6.5.3, 'A new secret'): the number under which it asks from now on, and by which it finds the secret that the operator carried here. Its key pairs and a key rotation under way stay. The same number again changes nothing; TesseraTrustRefused for a lower one, which a later secret has voided, where this machine was never provisioned and so holds no such key, and where someFacts, { root key. deployment. lineage. machine. issuer's machine }, are not those that I was provisioned with."
	facts isNil ifTrue: [ ^ TesseraTrustRefused new signal: 'the issuer has certified a key that this machine does not hold: it is to be excluded and provisioned again' ].
	(TesseraTce encode: someFacts) = (TesseraTce encode: (facts copyFrom: 3 to: 7)) ifFalse: [ ^ TesseraTrustRefused new signal: 'this machine is provisioned otherwise' ].
	aNumber = number ifTrue: [ ^ self ].
	aNumber > number ifFalse: [ ^ TesseraTrustRefused new signal: 'a secret of an earlier number than this machine''s' ].
	journal append: { 118. aNumber }.
	number := aNumber
]

{ #category : #'instance creation' }
TesseraTrustStore class >> on: aDisk lineage: aLineage suite: aSuite [
	"What the machine of aDisk keeps of its trust in aLineage; nothing is written before it is provisioned for it."
	^ self on: (TesseraTrustJournal onDisk: aDisk lineage: aLineage) suite: aSuite
]

{ #category : #'instance creation' }
TesseraTrustStore class >> newestOn: aDisk suite: aSuite [
	"The store of the last lineage for which the machine of aDisk was provisioned, the first lineage's where it never was. A machine is provisioned for a later lineage once that one has taken the place of the one before (§6.4.3), in which nobody speaks to it any more. The identity authority's own machine is certified before that, and its journal says which lineage it serves (TesseraIssuingAuthority)."
	(TesseraTrustJournal lineagesOn: aDisk) reverseDo: [ :each | | store |
		store := self on: aDisk lineage: each suite: aSuite.
		store isProvisioned ifTrue: [ ^ store ] ].
	^ self on: aDisk lineage: 1 suite: aSuite
]
