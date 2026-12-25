"A machine stops while it installs the largest floor statement that the profile allows, 1,024 revocations (TESSERA §7.10, 'A floor installed whole'; §6.5.3, 'Epoch and floor'; TM7's slice 7z), over the store of TesseraTrustStoreTest: before the disk takes the record, and with the record cut at places from its first byte to its last but one, as a stop in the middle of a write leaves it."
Class {
	#name : #TesseraLargestFloorTest,
	#superclass : #TesseraTrustStoreTest,
	#category : 'Tessera-Node-Tests'
}

{ #category : #accessing }
TesseraLargestFloorTest class >> testSelectors [
	"My own case alone, not those of my superclass."
	^ #(#testAStopWhileTheLargestFloorIsInstalled)
]

{ #category : #tests }
TesseraLargestFloorTest >> testAStopWhileTheLargestFloorIsInstalled [
	"The next start holds the earlier statement whole or the new one whole: the bytes that the issuer signed, never a sequence without its revocations. Whatever it holds, the floor can be installed again. The journal counts the statement only once it is there (TesseraAuthorityJournal markHeld)."
	| path disk var store earlier many largest size whole starts counted |
	path := 'trust/log/000000000001'.
	disk := TesseraStoppingDisk empty.
	self live: (self storeOn: disk).
	many := (1 to: TesseraProfile revocationsBound) collect: [ :i | TesseraSha384 digestOf: i printString utf8Encoded ].
	largest := self floor: 9 epoch: 4 revoked: many.
	self assert: largest size > 50000.
	store := self storeOn: disk.
	earlier := store trust floor signed.
	size := disk sizeOf: path.

	"Before the first change of the disk."
	disk changesLeft: 0.
	self should: [ store trust meetFloor: largest issuer: store trust issuer ] raise: TesseraAuthorityUnavailable.
	self assert: store trust floor signed equals: earlier.
	disk changesLeft: nil.
	disk powerLoss.
	self assert: (self storeOn: disk) trust floor signed equals: earlier.

	store := self storeOn: disk.
	counted := disk bytesOf: 'trust/eligible'.
	store trust meetFloor: largest issuer: store trust issuer.
	whole := disk bytesOf: path.
	self assert: whole size > (size + largest size).
	starts := [ :count | | again |
		again := TesseraMemoryDisk empty.
		#('trust/' 'trust/log/') do: [ :directory |
			(disk list: (directory copyFrom: 1 to: directory size - 1)) do: [ :each |
				each value ifFalse: [ again replace: directory , each key bytes: (disk bytesOf: directory , each key) ] ] ].
		again replace: path bytes: (whole copyFrom: 1 to: count).
		again replace: 'trust/eligible' bytes: counted.
		again ].
	self assert: (self storeOn: (starts value: whole size)) trust floor signed equals: largest.
	{ size + 1. size + 8. size + 100. size + 25000. whole size - 48. whole size - 1 } do: [ :count | | again next |
		again := starts value: count.
		next := self storeOn: again.
		self assert: next trust floor signed equals: earlier.
		self assert: next trust floor sequence equals: 8.
		next trust meetFloor: largest issuer: next trust issuer.
		self assert: (self storeOn: again) trust floor signed equals: largest ]
]
