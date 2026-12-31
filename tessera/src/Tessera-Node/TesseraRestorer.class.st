"I ask the identity authority for the steps of a restoration, on behalf of a deployment's operator (TESSERA §6.4.3; TM9's slice 9g1), as TesseraAdministrator asks for its acts: over a channel of the machine whose directories this process holds, in the role of a caller to whom the deployment gave the right (TesseraAuthorityMain; TesseraAuthority restoredBy:bodiesGivenUpBy:). An administrator has it not by being one.

In their order: standing says what there is, the usable backups with their digests among it; reserve:lineage: names the new groups, the machines of each and the backup it starts from, and answers which homes no backup holds; makeIssuer writes the request for the trust root on the authority's machine, and beginIssuer takes what the root certified there; endLineage:for: fences the present lineage. That cannot be taken back, so it names both lineages, as standing and reserve:lineage: gave them, and is refused where another was reserved since. It ends every channel, mine too: the authority provisions this machine for the new lineage in the same step, and its answer names the two files that are carried here (TesseraTrustSetup takeIn:) before anything else is asked.

Then, once the machines of the new groups have their backups and run, returnToService:accepting: declares the baseline, with the empty places by name; and at the end giveUpBodyOf:, by a right of its own, says that what the old voters retained is no longer kept.

Each answers lines for the operator, and may be asked again: a request's key is a digest of what it asks, and reserve:lineage: orders nothing where the very same is reserved (reserveAgain:lineage: does). What the authority refuses is signalled with its reason (TesseraAuthorityRefused)."
Class {
	#name : #TesseraRestorer,
	#superclass : #TesseraAdministrator,
	#category : 'Tessera-Node'
}

{ #category : #private }
TesseraRestorer >> step: aName argument: anArgument [
	"The answer to the step, under the digest of what it asks as its key."
	^ self step: aName argument: anArgument key: ((TesseraSha384 digestOf: (TesseraTce encode: { aName asString utf8Encoded. anArgument })) copyFrom: 1 to: 16)
]

{ #category : #private }
TesseraRestorer >> step: aName argument: anArgument key: aKey [
	^ self asking: [ :client | client step: aName argument: anArgument key: aKey within: TesseraProfile openingDeadlineMicros // 500 ]
]

{ #category : #steps }
TesseraRestorer >> standing [
	"What the authority records of the deployment's lineages, backups and places, in lines (TesseraAuthority standingOfLineages)."
	| what stream |
	what := self step: #standing argument: nil.
	stream := WriteStream on: String new.
	(what at: 3) do: [ :each | self putLineage: each of: what on: stream ].
	stream nextPutAll: 'usable backups: '; nextPutAll: (what at: 5) printString; cr.
	(what at: 4) do: [ :each |
		stream
			nextPutAll: '  '; nextPutAll: (TesseraTce hexOf: each first);
			nextPutAll: ((each at: 2) isNil ifTrue: [ ', recovered from what was kept' ] ifFalse: [ ', by ' , (each at: 2) utf8Decoded ]);
			nextPutAll: ', lineage '; nextPutAll: (each at: 3) printString;
			nextPutAll: ', group '; nextPutAll: (each at: 4) printString;
			nextPutAll: ', through entry '; nextPutAll: (each at: 5) printString;
			nextPutAll: ', homes '; nextPutAll: (self listOf: (each at: 6)); cr ].
	(what at: 7) isEmpty ifFalse: [ stream nextPutAll: 'homes that no usable backup holds: '; nextPutAll: (self listOf: (what at: 7)); cr ].
	(what at: 8) > 0 ifTrue: [ stream nextPutAll: 'a lease of a fenced lineage may last another '; nextPutAll: ((what at: 8) + 999999 // 1000000) printString; nextPutAll: ' s'; cr ].
	^ stream contents
]

{ #category : #private }
TesseraRestorer >> putLineage: aLineage of: aStanding on: aStream [
	| number |
	number := aLineage first.
	aStream nextPutAll: 'lineage '; nextPutAll: number printString.
	number = (aStanding at: 2)
		ifTrue: [ aStream nextPutAll: ', reserved' ]
		ifFalse: [
			(aLineage at: 3) isNil
				ifTrue: [ aStream nextPutAll: ((aLineage at: 4) ifTrue: [ ', in service' ] ifFalse: [ ', waiting for its baseline' ]) ]
				ifFalse: [
					aStream nextPutAll: ', fenced through session '; nextPutAll: (aLineage at: 3) printString.
					(aLineage at: 5) ifFalse: [ aStream nextPutAll: ', its body given up' ] ] ].
	aStream cr.
	(aLineage at: 6) do: [ :group |
		aStream nextPutAll: '  group '; nextPutAll: group first printString; nextPutAll: ' on '; nextPutAll: (self listOf: ((group at: 2) collect: [ :each | each utf8Decoded ])).
		group last isNil ifFalse: [ aStream nextPutAll: ', from '; nextPutAll: (TesseraTce hexOf: group last) ].
		number = aStanding first ifTrue: [ | empty |
			empty := ((aStanding at: 6) select: [ :each | each first = group first ]) collect: [ :each | each last utf8Decoded ].
			((aLineage at: 4) not and: [ empty notEmpty ]) ifTrue: [ aStream nextPutAll: '; not running yet: '; nextPutAll: (self listOf: empty) ] ].
		aStream cr ]
]

{ #category : #private }
TesseraRestorer >> listOf: someObjects [
	"With commas between them, or that there are none; a String as it is, a number as it prints."
	| words |
	words := someObjects asArray collect: [ :each | each isString ifTrue: [ each ] ifFalse: [ each printString ] ].
	words isEmpty ifTrue: [ ^ 'none' ].
	^ (2 to: words size) inject: words first into: [ :line :index | line , ', ' , (words at: index) ]
]

{ #category : #steps }
TesseraRestorer >> reserve: someGroups lineage: aLineage [
	"Reserve a lineage to take the place of aLineage, the present one: someGroups are its groups, { number. the names of its machines. the digest of its backup, in hexadecimal as standing gives it } each. Nothing changes for the present lineage; a later reservation takes the place of this one, under another number. The very same again orders nothing, unless a home was created since."
	| groups what same |
	groups := self groupsFrom: someGroups.
	what := self step: #standing argument: nil.
	same := (what at: 3) anySatisfy: [ :each | each first = (what at: 2) and: [ (TesseraTce encode: (each at: 6)) = (TesseraTce encode: groups) ] ].
	(same and: [ what first = aLineage and: [ what at: 9 ] ]) ifTrue: [ ^ 'lineage ' , (what at: 2) printString , ' is reserved so already (reserveAgain:lineage: takes another in its place)' ].
	^ self reserveAgain: someGroups lineage: aLineage
]

{ #category : #private }
TesseraRestorer >> groupsFrom: someGroups [
	^ someGroups asArray collect: [ :each | {
		each first.
		((each at: 2) asArray collect: [ :name | name utf8Encoded ]).
		TesseraTce bytesFromHex: each last } ]
]

{ #category : #steps }
TesseraRestorer >> reserveAgain: someGroups lineage: aLineage [
	"reserve:lineage: though the very same is reserved: another lineage takes its place, with an issuer of its own, which the trust root certifies anew. For a next issuer whose key pair was lost, since the root certifies no second key for one lineage."
	| groups random answer |
	groups := self groupsFrom: someGroups.
	random := Random new.
	answer := self step: #reserve argument: { aLineage. groups } key: (ByteArray withAll: ((1 to: 16) collect: [ :each | (random nextInt: 256) - 1 ])).
	^ 'lineage ' , answer first printString , ' is reserved to take the place of lineage ' , aLineage printString
		, (answer last isEmpty ifTrue: [ '; every home is in a backup named' ] ifFalse: [ '; IN NO BACKUP NAMED, AND LOST WITH IT: homes ' , (self listOf: answer last) ])
]

{ #category : #steps }
TesseraRestorer >> makeIssuer [
	"The request for the trust root, written on the authority's machine; the digests that the operator compares there."
	^ (self step: #makeIssuer argument: nil) utf8Decoded
]

{ #category : #steps }
TesseraRestorer >> beginIssuer [
	"What the trust root certified, carried back to the authority's machine, is taken in there."
	^ (self step: #beginIssuer argument: nil) utf8Decoded
]

{ #category : #steps }
TesseraRestorer >> endLineage: aLineage for: aReservedLineage [
	"End aLineage for good and begin aReservedLineage. Where the answer is lost with my channel nobody can ask again: the authority's own words, on its Transcript, tell which lineage it serves."
	| answer |
	answer := self step: #fence argument: { aLineage. aReservedLineage }.
	^ 'lineage ' , aLineage printString , ' has ended, and lineage ' , aReservedLineage printString , ' begun. ' , answer last utf8Decoded
]

{ #category : #steps }
TesseraRestorer >> returnToService: aLineage accepting: someNames [
	"Declare the baseline of aLineage; someNames are the machines whose empty places the deployment accepts, which have to be the very ones that standing names."
	| what places |
	what := self step: #standing argument: nil.
	places := OrderedCollection new.
	(what at: 3) do: [ :lineage | lineage first = aLineage ifTrue: [
		(lineage at: 6) do: [ :group | (group at: 2) do: [ :machine |
			(someNames includes: machine utf8Decoded) ifTrue: [ places add: { group first. machine } ] ] ] ] ].
	places size = someNames size ifFalse: [ ^ TesseraAuthorityRefused new signal: 'a name among them is of no machine of lineage ' , aLineage printString ].
	self step: #declare argument: { aLineage. places asArray }.
	^ 'lineage ' , aLineage printString , ' is in service'
]

{ #category : #steps }
TesseraRestorer >> giveUpBodyOf: aLineage [
	"What the voters of aLineage, a fenced one, retained counts as not kept from now on: what they could still have settled stays open for good."
	self step: #surrender argument: aLineage.
	^ 'the body of lineage ' , aLineage printString , ' is given up'
]

{ #category : #steps }
TesseraRestorer >> destroyed: aDigestInHex [
	"The backup of that digest was destroyed: no lineage starts from it any more."
	self step: #destroy argument: (TesseraTce bytesFromHex: aDigestInHex).
	^ 'the backup ' , aDigestInHex , ' counts as destroyed'
]
