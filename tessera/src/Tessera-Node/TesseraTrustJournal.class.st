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
	"The numbers of the lineages of which aDisk holds a journal of mine, ascending."
	| stem found |
	stem := 'trust.l'.
	found := OrderedCollection new.
	(aDisk list: '') do: [ :each |
		(each value and: [ each key = 'trust' ]) ifTrue: [ found add: 1 ].
		(each value and: [ (each key beginsWith: stem) and: [ each key size > stem size ] ]) ifTrue: [ | digits |
			digits := (each key copyFrom: stem size + 1 to: each key size) utf8Encoded.
			(digits allSatisfy: [ :byte | byte between: 48 and: 57 ]) ifTrue: [ | number |
				number := digits inject: 0 into: [ :sum :byte | sum * 10 + byte - 48 ].
				(self prefixOf: number) = each key ifTrue: [ found add: number ] ] ] ].
	^ (found asArray sorted: [ :a :b | a <= b ])
]
