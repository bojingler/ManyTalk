"I am the records of what one machine keeps of its trust (TesseraTrustStore; TM7's slice 7e): TesseraAuthorityJournal's mechanism — each record appended and synced before it is acted on, all replayed in order, one writer at a time — over entries of group 'trust' and my superclass's type, in a TesseraFileStore under the prefix trust beside whatever else the machine's process keeps in its data directory (onDisk:), or in a TesseraMemoryStore (inMemory, the tests)."
Class {
	#name : #TesseraTrustJournal,
	#superclass : #TesseraAuthorityJournal,
	#category : 'Tessera-Node'
}

{ #category : #records }
TesseraTrustJournal class >> group [
	"The log identity of my entries."
	^ 'trust' utf8Encoded
]

{ #category : #'instance creation' }
TesseraTrustJournal class >> onDisk: aDisk [
	"The journal in aDisk, a process's data directory (SystemData) or a disk with its protocol."
	^ self on: (TesseraFileStore node: 0 disk: aDisk prefix: 'trust' segmentBytes: 8388608 quota: self quota) incarnation: 1
]
