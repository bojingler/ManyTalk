"I hold what tests of the trust layer share and no test of my own: one deployment of the suite TesseraDigestSuite, whose trust root, issuer and machines have the key names 'root', 'issuer' and their own, its signed issuer, credentials and floors, and the trust of a machine as provisioning, a floor and a credential leave it (TesseraMachineTrust)."
Class {
	#name : #TesseraTrustTestCase,
	#superclass : #TestCase,
	#category : 'Tessera-Trust-Tests'
}

{ #category : #fixtures }
TesseraTrustTestCase >> caller [
	^ TesseraTrustRecords caller: 'shop' utf8Encoded
]

{ #category : #fixtures }
TesseraTrustTestCase >> credentialOf: aMachine roles: someRoles epoch: anEpoch by: anIssuerName [
	^ self suite
		signRecord: (TesseraTrustRecords machineCredentialSuite: 1 deployment: self deployment lineage: 1 epoch: anEpoch machine: aMachine utf8Encoded roles: someRoles publicKey: (TesseraDigestSuite publicKeyOf: aMachine))
		key: anIssuerName
]

{ #category : #fixtures }
TesseraTrustTestCase >> deployment [
	^ 'deployment-1' utf8Encoded
]

{ #category : #fixtures }
TesseraTrustTestCase >> floor: aSequence epoch: anEpoch revoked: someIdentities [
	^ self suite signRecord: (TesseraTrustRecords floorSuite: 1 deployment: self deployment lineage: 1 sequence: aSequence epoch: anEpoch revoked: someIdentities retiredSuites: #()) key: 'issuer'
]

{ #category : #fixtures }
TesseraTrustTestCase >> identityOf: aMachine roles: someRoles [
	"The identity of the machine's credential of epoch 4."
	^ (TesseraCredential fromSigned: (self credentialOf: aMachine roles: someRoles epoch: 4 by: 'issuer')) identity
]

{ #category : #fixtures }
TesseraTrustTestCase >> issuerSignedBy: aRootName [
	^ self suite signRecord: (TesseraTrustRecords issuerSuite: 1 deployment: self deployment lineage: 1 publicKey: (TesseraDigestSuite publicKeyOf: 'issuer')) key: aRootName
]

{ #category : #helpers }
TesseraTrustTestCase >> refusalOf: aBlock [
	"The words of the refusal that aBlock ends in, or nil where it is not refused."
	^ [ aBlock value. nil ] on: TesseraTrustRefused do: [ :e | e return: e messageText ]
]

{ #category : #fixtures }
TesseraTrustTestCase >> suite [
	^ TesseraDigestSuite new
]

{ #category : #fixtures }
TesseraTrustTestCase >> trustOf: aMachine roles: someRoles floor: signedFloor [
	"The trust of aMachine, provisioned, with signedFloor as its floor and a credential of epoch 4."
	| trust |
	trust := TesseraMachineTrust suite: self suite rootKey: (TesseraDigestSuite publicKeyOf: 'root') deployment: self deployment lineage: 1 machine: aMachine utf8Encoded.
	trust meetFloor: signedFloor issuer: (trust issuerFrom: (self issuerSignedBy: 'root')).
	trust installIssuer: (self issuerSignedBy: 'root') credential: (self credentialOf: aMachine roles: someRoles epoch: 4 by: 'issuer') key: aMachine.
	^ trust
]

{ #category : #fixtures }
TesseraTrustTestCase >> voter [
	"The role of a replica of group 3."
	^ TesseraTrustRecords replicaOfGroup: 3
]

{ #category : #fixtures }
TesseraTrustTestCase >> voterNamed: aMachine [
	^ self trustOf: aMachine roles: { self voter } floor: (self floor: 7 epoch: 3 revoked: #())
]
