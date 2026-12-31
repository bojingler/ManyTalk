"I begin the voter's store of a node whose group begins from a backup (TESSERA §6.4.3, step 3; TM9's slice 9g3), before the node runs. What the group begins from the deployment's facts name, by its digest: a registered backup, or the state that a reconciliation recovered in its place. The operator puts its file (TesseraBackupFile) into the data directory of each machine.

A store whose log has an entry, in it or let go before it, has begun, in this lineage, since each lineage has a store of its own (TesseraNodeMain storePathIn:), and is left alone. So is one that its peers rebuild, and one that has stopped, which the node's loop says as in the first lineage. Into an empty one I put the state as of the backup's end (TesseraBackup copiesAtMyEndFor:, install:in:by:), after the identity authority said that this machine may, on this storage, and to no other (confirmBackupTo:in:storage:), and after what it says was compared with the file. It says so once, so I ask only when all else is in order. A node never begins empty where its group did not: without the file, or with another one, its process ends and says why.

The store keeps the group's log from then on. A process that ends while I work begins again where it ended."
Class {
	#name : #TesseraRestoredStore,
	#superclass : #IdentityObject,
	#instVars : [ 'store', 'facts', 'trust' ],
	#category : 'Tessera-Node'
}

{ #category : #'instance creation' }
TesseraRestoredStore class >> store: aStore facts: someFacts trust: aTrust [
	"aStore is the voter's, open; someFacts are the deployment's, judged by aTrust, what its machine trusts."
	^ self new setStore: aStore facts: someFacts trust: aTrust
]

{ #category : #beginning }
TesseraRestoredStore >> beginFrom: aFileOrNil homes: someConfigurations asking: aBlock [
	"aBlock asks the identity authority for a step, given its name and argument, and answers what it says, or signals TesseraAuthorityRefused. Answers whether anything was to do."
	| origin backup word copies |
	origin := self origin.
	origin isNil ifTrue: [ ^ false ].
	(store isStopped or: [ store isRestoring or: [ store lastIndex > 0 ] ]) ifTrue: [ ^ false ].
	backup := self backupIn: aFileOrNil.
	copies := backup copiesAtMyEndFor: someConfigurations.
	word := aBlock value: #confirm value: { facts at: 8. store storageId }.
	backup
		checkRegistration: (word at: 1)
		fences: (word at: 2)
		group: (facts at: 8)
		lineage: trust lineage
		signer: trust authorities first
		floor: trust floor
		suite: trust suite.
	store attach: #restoring.
	backup install: copies in: store by: #restoring.
	store detach: #restoring.
	^ true
]

{ #category : #private }
TesseraRestoredStore >> origin [
	"The digest of what the group begins from, nil where it begins empty, as in the first lineage."
	^ facts size = 13 ifTrue: [ (facts last at: 4) ifNotNil: [ :origin | origin last ] ] ifFalse: [ nil ]
]

{ #category : #private }
TesseraRestoredStore >> backupIn: aFileOrNil [
	"What aFileOrNil holds, compared with the description of what the group begins from, by its digest."
	| digest |
	aFileOrNil isNil ifTrue: [
		^ TesseraStoreRefused new signal: 'this node''s group begins from the backup ' , (self wordsFor: self origin) , ', and the node was not told where its file is (beginningFrom:)' ].
	digest := aFileOrNil description digest.
	digest = self origin ifFalse: [
		^ TesseraStoreRefused new signal: 'the file ' , aFileOrNil path , ' is the backup ' , (self wordsFor: digest) , ', and the group begins from the backup ' , (self wordsFor: self origin) ].
	^ aFileOrNil backup
]

{ #category : #private }
TesseraRestoredStore >> wordsFor: aDigest [
	"The first sixteen digits of aDigest in hex, by which an operator tells it from the others that TesseraRestorer standing lists."
	^ (TesseraTce hexOf: aDigest) copyFrom: 1 to: 16
]

{ #category : #initialization }
TesseraRestoredStore >> setStore: aStore facts: someFacts trust: aTrust [
	store := aStore.
	facts := someFacts.
	trust := aTrust
]
