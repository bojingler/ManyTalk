"I am a TesseraMemoryDisk whose process ends in its n-th change (endAfter:mode:part:): before it, within it, a part of an append or the temporary file of a replace written, or after it. And the power can fail (powerLoss:): a deletion stands only once its directory was synced, as an append that makes a file and a replace do, and until then it can be undone, the file as it was deleted. TesseraStoreByChanceTest runs over me; TesseraEndingDisk is the simpler one, for each point of one operation."
Class {
	#name : #TesseraFailingDisk,
	#superclass : #TesseraMemoryDisk,
	#instVars : [ 'left', 'mode', 'undone', 'part' ],
	#category : 'Tessera-Store-Tests'
}

{ #category : #faults }
TesseraFailingDisk >> endAfter: anIntegerOrNil mode: aSymbol part: aNumber [
	"mode #before, #within or #after; aNumber 0 to 99 says how much of an append is written."
	left := anIntegerOrNil.
	mode := aSymbol.
	part := aNumber
]

{ #category : #faults }
TesseraFailingDisk >> isArmed [
	^ left notNil
]

{ #category : #faults }
TesseraFailingDisk >> powerLoss: aBlock [
	"Of the deletions not synced those come back for which aBlock answers true, given the path."
	undone ifNil: [ ^ self ].
	undone keysAndValuesDo: [ :path :bytes |
		((files includesKey: path) not and: [ aBlock value: path ]) ifTrue: [
			files at: path put: bytes.
			durable at: path put: bytes ] ].
	undone := nil
]

{ #category : #private }
TesseraFailingDisk >> directoryOf: aPath [
	| names |
	names := self namesOf: aPath.
	names removeLast.
	^ names inject: '' into: [ :a :b | a , b , '/' ]
]

{ #category : #private }
TesseraFailingDisk >> synced: aPath [
	| directory |
	undone ifNil: [ ^ self ].
	directory := self directoryOf: aPath.
	undone := (undone keys asArray select: [ :each | (self directoryOf: each) ~= directory ]) inject: Dictionary new into: [ :all :each |
		all at: each put: (undone at: each).
		all ]
]

{ #category : #private }
TesseraFailingDisk >> ended: aText [
	left := 0.
	mode := #before.
	^ Error signal: 'the process ended at ' , aText
]

{ #category : #private }
TesseraFailingDisk >> change: aText within: aPartBlock do: aBlock [
	| answer |
	left isNil ifTrue: [ ^ aBlock value ].
	left > 0 ifTrue: [
		left := left - 1.
		^ aBlock value ].
	mode = #before ifTrue: [ ^ self ended: aText ].
	mode = #within ifTrue: [
		aPartBlock value.
		^ self ended: aText ].
	answer := aBlock value.
	^ self ended: aText
]

{ #category : #files }
TesseraFailingDisk >> append: aPath bytes: someBytes sync: aBoolean [
	^ self
		change: 'append ' , aPath
		within: [ super append: aPath bytes: (someBytes copyFrom: 1 to: someBytes size * part // 100) sync: true ]
		do: [
			(self sizeOf: aPath) isNil ifTrue: [ self synced: aPath ].
			super append: aPath bytes: someBytes sync: aBoolean ]
]

{ #category : #files }
TesseraFailingDisk >> delete: aPath [
	^ self
		change: 'delete ' , aPath
		within: [ ]
		do: [
			(self sizeOf: aPath) notNil ifTrue: [
				undone ifNil: [ undone := Dictionary new ].
				undone at: aPath put: (files at: aPath) ].
			super delete: aPath ]
]

{ #category : #files }
TesseraFailingDisk >> replace: aPath bytes: someBytes [
	^ self
		change: 'replace ' , aPath
		within: [ | directory names |
			names := self namesOf: aPath.
			directory := self directoryOf: aPath.
			super replace: directory , '.' , names last , '.replacing-7-1' bytes: (someBytes copyFrom: 1 to: someBytes size * part // 100) ]
		do: [ | answer |
			answer := super replace: aPath bytes: someBytes.
			self synced: aPath.
			answer ]
]

{ #category : #files }
TesseraFailingDisk >> truncate: aPath to: aSize [
	^ self change: 'truncate ' , aPath within: [ ] do: [ super truncate: aPath to: aSize ]
]
