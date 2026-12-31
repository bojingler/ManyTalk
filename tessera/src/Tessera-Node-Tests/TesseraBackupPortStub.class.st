"I stand in for the port to a node's loop (TesseraNodeLogPort) where backups are kept (TesseraBackupKeeperTest): how far the log is committed, what the machine says of a backup, and what the identity authority answers, are what the test sets; I keep what I was asked to register."
Class {
	#name : #TesseraBackupPortStub,
	#superclass : #IdentityObject,
	#instVars : [ 'committed', 'word', 'answer', 'registered', 'gone' ],
	#category : 'Tessera-Node-Tests'
}

{ #category : #'instance creation' }
TesseraBackupPortStub class >> new [
	^ super new begin
]

{ #category : #initialization }
TesseraBackupPortStub >> begin [
	committed := 0.
	word := { #[1]. #[2] }.
	answer := #registered.
	registered := OrderedCollection new.
	gone := false
]

{ #category : #setting }
TesseraBackupPortStub >> committed: anIndex [
	committed := anIndex
]

{ #category : #setting }
TesseraBackupPortStub >> word: aPairOrNil [
	word := aPairOrNil
]

{ #category : #setting }
TesseraBackupPortStub >> answer: aSymbolOrString [
	answer := aSymbolOrString
]

{ #category : #setting }
TesseraBackupPortStub >> gone: aBoolean [
	gone := aBoolean
]

{ #category : #asking }
TesseraBackupPortStub >> committedIndex [
	^ committed
]

{ #category : #asking }
TesseraBackupPortStub >> wordOnBackup: someBytes [
	^ word
]

{ #category : #asking }
TesseraBackupPortStub >> registerBackup: someBytes [
	registered add: (TesseraBackupRecord fromBytes: someBytes).
	^ answer
]

{ #category : #asking }
TesseraBackupPortStub >> isGone [
	^ gone
]

{ #category : #accessing }
TesseraBackupPortStub >> registered [
	"What I was asked to register, each a TesseraBackupRecord."
	^ registered
]
