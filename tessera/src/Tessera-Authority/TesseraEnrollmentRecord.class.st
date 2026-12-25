"I am the enrollment record that the issuer of a lineage keeps for one machine it may certify (TESSERA §6.5.3, 'The enrollment record'): the machine's identity, the roles its credentials carry, its provisioning number, whether its enrollment is enabled, the key certified for it, nil from its provisioning to its first enrollment and only then, and the mark that a request was refused which its secret verified ('What the issuer marks'). I hold no secret. A change is another record: over: certifies a key, excluded and contested: set one flag, and withNewSecret raises the number and nothing else ('A new secret'): so the number says which secret the machine asks under, and never whether it has enrolled. firstNumber is the number under which it was provisioned last, by which the issuer finds the records that a new secret has raised since. TesseraIssuerRecords keeps us and decides."
Class {
	#name : #TesseraEnrollmentRecord,
	#superclass : #ValueObject,
	#kind : #value,
	#fields : [ #machineId, #roles, #provisioning, #firstNumber, #enabled, #certifiedKey, #contested ],
	#equalityKey : [ #machineId, #roles, #provisioning, #firstNumber, #enabled, #certifiedKey, #contested ],
	#category : 'Tessera-Authority'
}

{ #category : #'instance creation' }
TesseraEnrollmentRecord class >> machine: aMachineId roles: someRoles provisioning: aNumber [
	"The record of a machine just provisioned: enabled, with no certified key and no mark."
	^ self basicNew setMachine: aMachineId roles: someRoles asReadOnlyCopy provisioning: aNumber since: aNumber; setEnabled: true key: nil contested: false; complete
]

{ #category : #accessing }
TesseraEnrollmentRecord >> certifiedKey [
	"The public key of every credential issued to the machine since it was certified, or nil from the machine's provisioning to its first enrollment."
	^ certifiedKey
]

{ #category : #changes }
TesseraEnrollmentRecord >> contested: aBoolean [
	^ self class basicNew setMachine: machineId roles: roles provisioning: provisioning since: firstNumber; setEnabled: enabled key: certifiedKey contested: aBoolean; complete
]

{ #category : #changes }
TesseraEnrollmentRecord >> excluded [
	^ self class basicNew setMachine: machineId roles: roles provisioning: provisioning since: firstNumber; setEnabled: false key: certifiedKey contested: contested; complete
]

{ #category : #accessing }
TesseraEnrollmentRecord >> firstNumber [
	"The number under which the machine was provisioned last: provisioning itself, or less where new secrets have raised that since (withNewSecret). Every number before that provisioning was lower."
	^ firstNumber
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
	^ self class basicNew setMachine: machineId roles: roles provisioning: provisioning since: firstNumber; setEnabled: enabled key: aPublicKey contested: contested; complete
]

{ #category : #accessing }
TesseraEnrollmentRecord >> provisioning [
	"The provisioning number, 1 or more: each provisioning of the machine and each new secret raises it, and voids the secret before."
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
TesseraEnrollmentRecord >> setMachine: aMachineId roles: someRoles provisioning: aNumber since: anotherNumber [
	machineId := aMachineId.
	roles := someRoles.
	provisioning := aNumber.
	firstNumber := anotherNumber
]

{ #category : #changes }
TesseraEnrollmentRecord >> withNewSecret [
	"Myself under the next number (§6.5.3, 'A new secret'): my roles, my certified key, my mark and whether I am enabled stay."
	^ self class basicNew setMachine: machineId roles: roles provisioning: provisioning + 1 since: firstNumber; setEnabled: enabled key: certifiedKey contested: contested; complete
]
