"I am the enrollment record that the issuer of a lineage keeps for one machine it may certify (TESSERA §6.5.3, 'The enrollment record'): the machine's identity, the roles its credentials carry, its provisioning number, whether its enrollment is enabled, the key certified for it, nil until its first enrollment under that number, and the mark that a request was refused which its secret verified ('What the issuer marks'). I hold no secret. A change is another record: over: certifies a key, excluded and contested and cleared set one flag. TesseraIssuerRecords keeps us and decides."
Class {
	#name : #TesseraEnrollmentRecord,
	#superclass : #ValueObject,
	#kind : #value,
	#fields : [ #machineId, #roles, #provisioning, #enabled, #certifiedKey, #contested ],
	#equalityKey : [ #machineId, #roles, #provisioning, #enabled, #certifiedKey, #contested ],
	#category : 'Tessera-Authority'
}

{ #category : #'instance creation' }
TesseraEnrollmentRecord class >> machine: aMachineId roles: someRoles provisioning: aNumber [
	"The record of a machine just provisioned: enabled, with no certified key and no mark."
	^ self basicNew setMachine: aMachineId roles: someRoles asReadOnlyCopy provisioning: aNumber; setEnabled: true key: nil contested: false; complete
]

{ #category : #accessing }
TesseraEnrollmentRecord >> certifiedKey [
	"The public key of every credential issued under my number since it was certified, or nil before the first enrollment."
	^ certifiedKey
]

{ #category : #changes }
TesseraEnrollmentRecord >> contested: aBoolean [
	^ self class basicNew setMachine: machineId roles: roles provisioning: provisioning; setEnabled: enabled key: certifiedKey contested: aBoolean; complete
]

{ #category : #changes }
TesseraEnrollmentRecord >> excluded [
	^ self class basicNew setMachine: machineId roles: roles provisioning: provisioning; setEnabled: false key: certifiedKey contested: contested; complete
]

{ #category : #testing }
TesseraEnrollmentRecord >> isContested [
	^ contested
]

{ #category : #testing }
TesseraEnrollmentRecord >> isEnabled [
	^ enabled
]

{ #category : #accessing }
TesseraEnrollmentRecord >> machineId [
	^ machineId
]

{ #category : #changes }
TesseraEnrollmentRecord >> over: aPublicKey [
	"Myself with aPublicKey as the certified key: at a first enrollment, or by a key rotation."
	^ self class basicNew setMachine: machineId roles: roles provisioning: provisioning; setEnabled: enabled key: aPublicKey contested: contested; complete
]

{ #category : #accessing }
TesseraEnrollmentRecord >> provisioning [
	"The provisioning number, 1 or more: each provisioning of the machine raises it and voids the secret before."
	^ provisioning
]

{ #category : #accessing }
TesseraEnrollmentRecord >> roles [
	^ roles
]

{ #category : #initialization }
TesseraEnrollmentRecord >> setEnabled: aBoolean key: aPublicKeyOrNil contested: anotherBoolean [
	enabled := aBoolean.
	certifiedKey := aPublicKeyOrNil.
	contested := anotherBoolean
]

{ #category : #initialization }
TesseraEnrollmentRecord >> setMachine: aMachineId roles: someRoles provisioning: aNumber [
	machineId := aMachineId.
	roles := someRoles.
	provisioning := aNumber
]
