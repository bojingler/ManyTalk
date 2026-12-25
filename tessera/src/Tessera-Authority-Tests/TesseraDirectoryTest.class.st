"The static directory of Phase 0 (TesseraDirectory; TESSERA §1.1.2, Appendix A, Homes; TM5's slice 5a3): a home is recorded once, in its group, at placement generation 1, and never moved; at most 64 homes are recorded."
Class {
	#name : #TesseraDirectoryTest,
	#superclass : #TestCase,
	#category : 'Tessera-Authority-Tests'
}

{ #category : #tests }
TesseraDirectoryTest >> testAHomeIsRecordedOnceInItsGroupAtGenerationOne [
	| directory group |
	directory := TesseraDirectory new.
	group := 'group-a' utf8Encoded.
	self assert: (directory groupOf: 7) isNil.
	self assert: (directory record: 7 group: group) equals: 1.
	self assert: (directory record: 3 group: 'group-b' utf8Encoded) equals: 1.
	self assert: (directory groupOf: 7) equals: group.
	self assert: (directory generationOf: 7) equals: 1.
	self assert: (directory generationOf: 9) isNil.
	self assert: directory homes asArray equals: #(7 3) asArray.
	self assert: (directory homesOf: group) asArray equals: #(7) asArray.
	self should: [ directory record: 7 group: 'group-b' utf8Encoded ] raise: TesseraDirectoryRefused.
	self assert: (directory groupOf: 7) equals: group.
	self assert: directory entries first asArray equals: { 7. group. 1 }
]

{ #category : #tests }
TesseraDirectoryTest >> testAtMostSixtyFourHomesAreRecorded [
	"Appendix A, Homes: at most 64."
	| directory |
	directory := TesseraDirectory new.
	1 to: TesseraProfile homesBound do: [ :each | directory record: each group: #[1] ].
	self assert: TesseraProfile homesBound equals: 64.
	self should: [ directory record: 65 group: #[1] ] raise: TesseraDirectoryRefused.
	self assert: directory homes size equals: 64.
	self assert: (directory groupOf: 65) isNil
]
