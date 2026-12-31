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
	"The journal of the first lineage in aDisk, a process's data directory (SystemData) or a disk with its protocol."
	^ self onDisk: aDisk lineage: 1
]

{ #category : #'instance creation' }
TesseraTrustJournal class >> onDisk: aDisk lineage: aLineage [
	"The journal of what the machine of aDisk keeps of its trust in aLineage: one for each lineage, since a machine is provisioned for one and nothing it holds there serves another (§6.5.3)."
	^ self on: (TesseraFileStore node: 0 disk: aDisk prefix: (self prefixOf: aLineage) segmentBytes: 8388608 quota: self quota) incarnation: 1
]

{ #category : #lineages }
TesseraTrustJournal class >> prefixOf: aLineage [
	^ 'trust' , (TesseraTrustSuite suffixOf: aLineage)
]

{ #category : #lineages }
TesseraTrustJournal class >> lineagesOn: aDisk [
	"The numbers of the lineages of which aDisk holds a journal of mine, or the file that says that one was begun there (TesseraFileStore begunPath), ascending: a journal whose directory is lost stops the machine that opens it, and is not passed over."
	| found |
	found := Set new.
	(aDisk list: '') do: [ :each | | name |
		name := each value ifTrue: [ each key ] ifFalse: [ self nameBegunBy: each key ].
		(name isNil ifTrue: [ nil ] ifFalse: [ self lineageOf: name ]) ifNotNil: [ :number | found add: number ] ].
	^ found asArray sorted: [ :a :b | a <= b ]
]

{ #category : #lineages }
TesseraTrustJournal class >> nameBegunBy: aFileName [
	"The directory of which the file aFileName says that a store began there, or nil."
	^ (aFileName endsWith: '-begun') ifTrue: [ aFileName copyFrom: 1 to: aFileName size - 6 ] ifFalse: [ nil ]
]

{ #category : #lineages }
TesseraTrustJournal class >> lineageOf: aDirectoryName [
	"The number of the lineage whose journal has that directory (prefixOf:), or nil."
	| stem digits number |
	aDirectoryName = 'trust' ifTrue: [ ^ 1 ].
	stem := 'trust.l'.
	((aDirectoryName beginsWith: stem) and: [ aDirectoryName size > stem size ]) ifFalse: [ ^ nil ].
	digits := (aDirectoryName copyFrom: stem size + 1 to: aDirectoryName size) utf8Encoded.
	(digits allSatisfy: [ :byte | byte between: 48 and: 57 ]) ifFalse: [ ^ nil ].
	number := digits inject: 0 into: [ :sum :byte | sum * 10 + byte - 48 ].
	^ (self prefixOf: number) = aDirectoryName ifTrue: [ number ] ifFalse: [ nil ]
]
