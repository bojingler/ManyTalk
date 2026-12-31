"I describe a backup of one group (TESSERA §6.5.5, 'Artifacts that outlive their group'; the record BKUP approved for the edition after 18; TM9's slice 9a2): [50, suite, profile, deployment, lineage, group, base, position, homes, H(TCE(entries))]. base is the position before the first entry of the backup, position the one where it ends, each [index, term] in the group's log; homes has [homeId, timelineId, cut, homeRevision, H(copy)] for each home of the group in each of its timelines, ascending by home and then timeline. Every position and revision of mine counts in the lineage I name and in no other.

I keep my canonical bytes, and my digest is H of them, which covers every copy and every entry: a replica signs it (statement type 11), the identity authority registers it and attests it (type 15), and a machine compares it with what it holds before it installs anything. fromBytes: refuses what is not well formed. Whether the copies and the entries are the ones I name is for whoever holds them to check."
Class {
	#name : #TesseraBackupRecord,
	#superclass : #ValueObject,
	#kind : #value,
	#fields : [ #bytes ],
	#equalityKey : [ #bytes ],
	#category : 'Tessera-Trust'
}

{ #category : #'instance creation' }
TesseraBackupRecord class >> fromBytes: someBytes [
	"The backup that someBytes describe, or TesseraTrustRefused where they are not a well-formed BKUP: positions of two unsigned integers, the end not before the base; the homes ascending, none twice in one timeline, each cut within the backup; digests of 48 bytes."
	| record base position |
	record := TesseraTrustRecords structureOf: someBytes elements: someBytes size.
	(record isArray and: [ record size = 10 and: [ record first = 50 ] ]) ifFalse: [ ^ self refuse: 'no record of a backup' ].
	((record at: 3) class == ByteArray and: [ (record at: 4) class == ByteArray and: [ #(2 5 6) allSatisfy: [ :i | TesseraTrustRecords isUnsigned: (record at: i) ] ] ])
		ifFalse: [ ^ self refuse: 'a backup without a suite, a profile, a deployment, a lineage or a group' ].
	base := record at: 7.
	position := record at: 8.
	((self isPosition: base) and: [ self isPosition: position ]) ifFalse: [ ^ self refuse: 'a backup without its two positions' ].
	(base = position or: [ base first < position first and: [ base last <= position last ] ]) ifFalse: [ ^ self refuse: 'a backup that ends before it begins' ].
	self checkHomes: (record at: 9) from: base first to: position first.
	(TesseraTrustRecords isIdentity: (record at: 10)) ifFalse: [ ^ self refuse: 'a backup without the digest of its entries' ].
	^ self basicNew setBytes: someBytes; complete
]

{ #category : #'instance creation' }
TesseraBackupRecord class >> suite: aSuite profile: aProfileVersion deployment: aDeployment lineage: aLineage group: aGroup base: aBase position: aPosition homes: someHomes entriesDigest: aDigest [
	"The description of a backup, checked as one that arrived is (fromBytes:); aProfileVersion is a String, which stands as ASCII bytes, as in CHCTX."
	^ self fromBytes: (TesseraTce encode: { 50. aSuite. aProfileVersion utf8Encoded. aDeployment. aLineage. aGroup. aBase. aPosition. someHomes. aDigest })
]

{ #category : #checking }
TesseraBackupRecord class >> checkHomes: someHomes from: aBaseIndex to: anEndIndex [
	| var previous |
	someHomes isArray ifFalse: [ ^ self refuse: 'a backup without its homes' ].
	previous := #(0 0).
	someHomes do: [ :each |
		(each isArray and: [ each size = 5 and: [ (each at: 5) class == ByteArray and: [ (each at: 5) size = 48
			and: [ (1 to: 4) allSatisfy: [ :i | TesseraTrustRecords isUnsigned: (each at: i) ] ] ] ] ])
			ifFalse: [ ^ self refuse: 'a backup with a home that is none' ].
		(each first > previous first or: [ each first = previous first and: [ (each at: 2) > (previous at: 2) ] ])
			ifFalse: [ ^ self refuse: 'homes of a backup not ascending, or one twice in one timeline' ].
		((each at: 3) between: aBaseIndex and: anEndIndex) ifFalse: [ ^ self refuse: 'a home cut outside the backup' ].
		previous := each ]
]

{ #category : #checking }
TesseraBackupRecord class >> isPosition: aValue [
	"Whether aValue is a position [index, term] in a group's log; [0, 0] is the one before its first entry, and the only one with a zero."
	(aValue isArray and: [ aValue size = 2 and: [ aValue allSatisfy: [ :each | TesseraTrustRecords isUnsigned: each ] ] ]) ifFalse: [ ^ false ].
	^ (aValue first = 0) = (aValue last = 0)
]

{ #category : #checking }
TesseraBackupRecord class >> refuse: aString [
	^ TesseraTrustRefused new signal: 'malformed: ' , aString
]

{ #category : #accessing }
TesseraBackupRecord >> base [
	"The position before my first entry, [index, term]."
	^ self record at: 7
]

{ #category : #accessing }
TesseraBackupRecord >> bytes [
	^ bytes
]

{ #category : #accessing }
TesseraBackupRecord >> deployment [
	^ self record at: 4
]

{ #category : #accessing }
TesseraBackupRecord >> digest [
	"The artifact's digest, H(TCE(BKUP))."
	^ TesseraSha384 digestOf: bytes
]

{ #category : #accessing }
TesseraBackupRecord >> entriesDigest [
	"H(TCE(entries)), the entries an array of byte strings."
	^ self record at: 10
]

{ #category : #accessing }
TesseraBackupRecord >> group [
	^ self record at: 6
]

{ #category : #accessing }
TesseraBackupRecord >> homes [
	"[homeId, timelineId, cut, homeRevision, H(copy)] for each home in each of its timelines, ascending."
	^ self record at: 9
]

{ #category : #accessing }
TesseraBackupRecord >> lineage [
	"The recovery lineage I was taken from."
	^ self record at: 5
]

{ #category : #accessing }
TesseraBackupRecord >> position [
	"The position at which I end, [index, term], which the replica that made me knew to be committed."
	^ self record at: 8
]

{ #category : #accessing }
TesseraBackupRecord >> record [
	^ TesseraTce decode: bytes
]

{ #category : #accessing }
TesseraBackupRecord >> suiteNumber [
	^ self record at: 2
]

{ #category : #registering }
TesseraBackupRecord >> wordBy: aCredential key: aKeyName epoch: aServingEpoch suite: aSuite [
	"What the replica that made the backup says about it, signed (statement type 11, for which the authority registers it): subject [null, null, group], fence [7, servingEpoch] of its lineage, body my digest."
	^ aSuite
		signRecord: (TesseraTrustRecords
			statementSuite: aSuite suiteNumber
			deployment: self deployment
			lineage: self lineage
			type: 11
			signer: aCredential identity
			subject: { nil. nil. self group }
			fence: { 7. aServingEpoch }
			body: self digest)
		key: aKeyName
]

{ #category : #initialization }
TesseraBackupRecord >> setBytes: someBytes [
	bytes := someBytes
]
