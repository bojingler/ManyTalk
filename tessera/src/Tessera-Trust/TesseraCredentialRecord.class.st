"I am what a machine keeps of a credential that it has verified (TESSERA §6.5.4, 'Credential records'): the credential's identity, its suite and epoch, its machine and roles, and its public key, without the issuer's signature. A machine holds one for the peer of each channel it has open, and may keep others for signers whose statements it expects again; it drops one when its floor refuses the credential (TesseraFloor refusesCredentialRecord:). I am memory and no state of a home, encoded nowhere. The roles are their canonical encoding, a value's one field. The suite is not among the specification's fields of a credential record; I keep its number because a floor may retire it, as TesseraVerificationRecord does."
Class {
	#name : #TesseraCredentialRecord,
	#superclass : #ValueObject,
	#kind : #value,
	#fields : [ #identity, #suite, #epoch, #machineId, #roles, #publicKey ],
	#equalityKey : [ #identity ],
	#category : 'Tessera-Trust'
}

{ #category : #'instance creation' }
TesseraCredentialRecord class >> of: aCredential [
	"The record of aCredential, which the caller has verified."
	| record |
	record := aCredential record.
	^ self basicNew
		setIdentity: aCredential identity
		suite: (record at: 2)
		epoch: (record at: 5)
		machine: (record at: 6)
		roles: (TesseraTce encode: (record at: 7))
		publicKey: (record at: 8);
		complete
]

{ #category : #accessing }
TesseraCredentialRecord >> epoch [
	^ epoch
]

{ #category : #accessing }
TesseraCredentialRecord >> identity [
	^ identity
]

{ #category : #accessing }
TesseraCredentialRecord >> machineId [
	^ machineId
]

{ #category : #accessing }
TesseraCredentialRecord >> publicKey [
	^ publicKey
]

{ #category : #accessing }
TesseraCredentialRecord >> roles [
	"[role, scope] of each role of the credential, as R9.3 orders them."
	^ TesseraTce decode: roles
]

{ #category : #initialization }
TesseraCredentialRecord >> setIdentity: anIdentity suite: aNumber epoch: anEpoch machine: aMachineId roles: someBytes publicKey: aPublicKey [
	identity := anIdentity.
	suite := aNumber.
	epoch := anEpoch.
	machineId := aMachineId.
	roles := someBytes.
	publicKey := aPublicKey
]

{ #category : #accessing }
TesseraCredentialRecord >> suiteNumber [
	^ suite
]

{ #category : #testing }
TesseraCredentialRecord >> hasRole: aRole [
	"Whether the credential holds aRole, [role, scope] (TesseraTrustRecords)."
	^ self roles includes: aRole
]
