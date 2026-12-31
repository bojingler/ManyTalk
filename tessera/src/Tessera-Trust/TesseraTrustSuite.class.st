"I am the seam of TESSERA's trust suite (§6.5.2; ADR-T01 H): what every caller signs, verifies and digests through, so that the suite can be replaced without changing them. digest: is H (SHA-384 under TS-1 and here, R0) and checksum: its first 16 bytes, C; sign:context:key: and verify:of:context:publicKey: are the suite's own, with the context string of the record's kind (R9.2), the message never hashed before it is signed; signRecord:key: answers a signed object [tbs, signature] and recordOfSigned:publicKey: the record it verifies, or TesseraTrustRefused. A private key has a name here and never a value (TM7's slice 7b): the image names the key that signs, and the key stays in the directory the runtime keeps it in, so that no log, checkpoint, dump or inspector can hold one. My class side gives the names the port uses: the issuer's key and a machine's first. So has an enrollment secret (§6.5.3; slice 7f): codeOf:secret: and isCode:of:secret:info: make and check the code of a request, and makeSecret:, deriveSecret:from:info:, keepsSecrets, holdsSecret: and destroySecret: are the operator's. My subclasses: TesseraSignedSuite (TS-1) and TesseraOpenSuite (TS-0, the stub of the simulated worlds)."
Class {
	#name : #TesseraTrustSuite,
	#superclass : #ValueObject,
	#kind : #abstract,
	#category : 'Tessera-Trust'
}

{ #category : #digests }
TesseraTrustSuite >> checksum: aByteArray [
	"C (R0): the first 16 bytes of H, which detects faults and carries no authenticity."
	^ (self digest: aByteArray) copyFrom: 1 to: 16
]

{ #category : #digests }
TesseraTrustSuite >> digest: aByteArray [
	"H (R0)."
	^ TesseraSha384 digestOf: aByteArray
]

{ #category : #'signed objects' }
TesseraTrustSuite >> recordOfSigned: someBytes publicKey: aPublicKey [
	"The record a signed object carries, once its signature verifies under aPublicKey; TesseraTrustRefused otherwise."
	| parts record |
	parts := TesseraTrustRecords partsOfSigned: someBytes.
	record := [ TesseraTce decode: parts first ] on: TesseraEncodingError do: [ :e | e return: nil ].
	(record isArray and: [ record notEmpty ]) ifFalse: [ ^ TesseraTrustRefused new signal: 'malformed: a tbs that is no record' ].
	(self verify: (parts at: 2) of: parts first context: (TesseraTrustRecords contextOfType: record first) publicKey: aPublicKey)
		ifFalse: [ ^ TesseraTrustRefused new signal: 'a signature that does not verify' ].
	^ record
]

{ #category : #identity }
TesseraTrustSuite >> suiteNumber [
	^ self subclassResponsibility
]

{ #category : #signatures }
TesseraTrustSuite >> verify: aSignature of: aTbs context: aContextString publicKey: aPublicKey [
	^ self subclassResponsibility
]

{ #category : #signatures }
TesseraTrustSuite >> sign: aTbs context: aContextString key: aKeyName [
	"The signature over aTbs, with aContextString as the scheme's context, by the private key named aKeyName, which stays where it is kept."
	^ self subclassResponsibility
]

{ #category : #'signed objects' }
TesseraTrustSuite >> signRecord: aStructure key: aKeyName [
	"The signed object of a record of R9.3 or of a CHPROOF (R9.2), signed by the private key named aKeyName. A key has a name and never a value here, so that no log, dump or inspector of an image can hold one (§6.5.2; TM7's slice 7b): anything but a name is refused."
	| tbs |
	(aKeyName class == String and: [ aKeyName notEmpty ]) ifFalse: [ ^ TesseraTrustRefused new signal: 'a key is named, never given' ].
	tbs := TesseraTce encode: aStructure.
	^ TesseraTrustRecords
		signed: tbs
		signature: (self sign: tbs context: (TesseraTrustRecords contextOfType: aStructure first) key: aKeyName)
]

{ #category : #'key names' }
TesseraTrustSuite class >> issuerKeyName [
	"The name of the key of a lineage's issuer, which the identity authority's machine holds in Phase 0 (§6.5.3)."
	^ 'issuer'
]

{ #category : #'key names' }
TesseraTrustSuite class >> keyNameOfMachine: aMachineId [
	"The name of the first key of the machine aMachineId (bytes): the machine's own name. A key that a rotation makes has another (TM7's slice 7h)."
	^ aMachineId utf8Decoded
]

{ #category : #'enrollment codes' }
TesseraTrustSuite >> codeOf: someBytes secret: aSecretName [
	"The message authentication code of someBytes, 48 bytes, under the machine's enrollment secret named aSecretName, which stays where it is kept (R9.5, 'Request'). A suite under which no machine enrolls has none."
	^ TesseraTrustRefused new signal: 'a suite without enrollment codes'
]

{ #category : #'enrollment codes' }
TesseraTrustSuite >> isCode: aCode of: someBytes secret: aMasterName info: moreBytes [
	"Whether aCode is the code of someBytes under the enrollment secret that moreBytes, TCE(ESEC), derive from the issuer's master secret named aMasterName (R9.5, 'Enrollment secret'), compared in the same time whatever the bytes."
	^ TesseraTrustRefused new signal: 'a suite without enrollment codes'
]

{ #category : #signatures }
TesseraTrustSuite >> publicKeyOf: aKeyName [
	"The public key of the key pair named aKeyName, which this machine holds."
	^ self subclassResponsibility
]

{ #category : #'key pairs' }
TesseraTrustSuite >> makeKey: aKeyName [
	"Make a machine's or an issuer's key pair under aKeyName, which must be free, and answer its public key. A suite without key pairs has none to make."
	^ TesseraTrustRefused new signal: 'a suite without key pairs'
]

{ #category : #'key pairs' }
TesseraTrustSuite >> makeRootKey: aKeyName [
	"Make a trust root's key pair under aKeyName, as makeKey: does; its scheme signs issuers alone (§6.5.2)."
	^ TesseraTrustRefused new signal: 'a suite without key pairs'
]

{ #category : #'key pairs' }
TesseraTrustSuite >> holdsKey: aKeyName [
	"Whether this machine holds a key pair under aKeyName."
	^ false
]

{ #category : #'key pairs' }
TesseraTrustSuite >> destroyKey: aKeyName [
	"Destroy the key pair under aKeyName for good, if there is one (§6.5.3, 'Key rotation')."
]

{ #category : #'key names' }
TesseraTrustSuite class >> secretNameOfMachine: aMachineId provisioning: aNumber lineage: aLineage [
	"The name of the enrollment secret of aMachineId in aLineage under the provisioning number aNumber, on the issuer's machine, which derives it, and on its own. Each lineage counts from 1 again (§6.5.3: a secret serves one lineage), so a name without the lineage would find the old lineage's secret in its place."
	^ (self keyNameOfMachine: aMachineId) , '.p' , aNumber printString , (self suffixOf: aLineage)
]

{ #category : #'key names' }
TesseraTrustSuite class >> masterSecretName [
	"The name of the enrollment master secret on the issuer's machine (§6.5.3, 'The enrollment record')."
	^ 'enrollment'
]

{ #category : #'enrollment codes' }
TesseraTrustSuite >> holdsSecret: aSecretName [
	"Whether this process holds a secret of that name."
	^ false
]

{ #category : #'enrollment codes' }
TesseraTrustSuite >> makeSecret: aMasterName [
	"Make a master secret under that name: 48 random bytes that stay in the runtime's directory."
	^ self subclassResponsibility
]

{ #category : #'enrollment codes' }
TesseraTrustSuite >> deriveSecret: aSecretName from: aMasterName info: someBytes [
	"Derive the secret that someBytes name from the master secret aMasterName, and keep it under aSecretName for an operator to carry to its machine (R9.5)."
	^ self subclassResponsibility
]

{ #category : #'enrollment codes' }
TesseraTrustSuite >> destroySecret: aSecretName [
	^ self subclassResponsibility
]

{ #category : #'enrollment codes' }
TesseraTrustSuite >> keepsSecrets [
	"Whether this process has a directory of secrets, in which one that holdsSecret: does not find is missing."
	^ false
]

{ #category : #'key names' }
TesseraTrustSuite class >> suffixOf: aLineage [
	"What the names of a lineage's keys, secrets and files end in: nothing in the first lineage, .l and its number in a later one. A machine's name may hold the same characters, but no name of the first lineage ends so where one of a later lineage does: a machine's secret ends in .p and a number there."
	^ aLineage = 1 ifTrue: [ '' ] ifFalse: [ '.l' , aLineage printString ]
]

{ #category : #'key names' }
TesseraTrustSuite class >> issuerKeyNameOf: aLineage [
	"The name of the key of aLineage's issuer: each lineage has one issuer, which signs for no other (§6.5.3)."
	^ self issuerKeyName , (self suffixOf: aLineage)
]

{ #category : #'key names' }
TesseraTrustSuite class >> masterSecretNameOf: aLineage [
	"The name of the enrollment master secret of aLineage's issuer."
	^ self masterSecretName , (self suffixOf: aLineage)
]

{ #category : #'key names' }
TesseraTrustSuite class >> isMasterSecretName: aString [
	"Whether aString names the enrollment master secret of some lineage, which stays on the issuer's machine."
	| stem |
	aString = self masterSecretName ifTrue: [ ^ true ].
	stem := self masterSecretName , '.l'.
	^ (aString beginsWith: stem) and: [ aString size > stem size and: [ (aString copyFrom: stem size + 1 to: aString size) allSatisfy: [ :each | each isDigit ] ] ]
]
