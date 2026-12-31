"The towers of Hanoi with thirteen disks. Shows: recursion, and moving objects between linked lists.
Ported from Towers.som of ""Are We Fast Yet"" (MIT; LICENSES.md)."
Class {
	#name : #AwfyTowers,
	#superclass : #AwfyBenchmark,
	#instVars : [ #piles, #movesDone ],
	#category : 'AWFY-Micro'
}

{ #category : #describing }
AwfyTowers class >> benchmarkName [
	^ 'Towers'
]

{ #category : #describing }
AwfyTowers class >> measuredSize [
	^ 600
]

{ #category : #initialization }
AwfyTowers >> initialize [
	movesDone := 0
]

{ #category : #running }
AwfyTowers >> benchmark [
	piles := Array new: 3.
	self buildTowerAt: 1 disks: 13.
	movesDone := 0.
	self move: 13 disksFrom: 1 to: 2.
	^ movesDone
]

{ #category : #running }
AwfyTowers >> verifyResult: result [
	^ result = 8191 and: [
		(piles at: 1) isNil and: [
			(piles at: 2) notNil and: [
				(piles at: 2) pileSize = 13 and: [ (piles at: 3) isNil ] ] ] ]
]

{ #category : #private }
AwfyTowers >> pushDisk: disk onPile: pile [
	| top |
	top := piles at: pile.
	(top notNil and: [ disk size >= top size ])
		ifTrue: [ self error: 'Cannot put a big disk on a smaller one' ].
	disk next: top.
	piles at: pile put: disk
]

{ #category : #private }
AwfyTowers >> popDiskFrom: pile [
	| top |
	top := piles at: pile.
	top isNil ifTrue: [ self error: 'Attempting to remove a disk from an empty pile' ].
	piles at: pile put: top next.
	top next: nil.
	^ top
]

{ #category : #private }
AwfyTowers >> moveTopDiskFrom: fromPile to: toPile [
	self pushDisk: (self popDiskFrom: fromPile) onPile: toPile.
	movesDone := movesDone + 1
]

{ #category : #private }
AwfyTowers >> buildTowerAt: pile disks: disks [
	disks to: 1 by: -1 do: [ :i | self pushDisk: (AwfyTowersDisk new initialize: i) onPile: pile ]
]

{ #category : #private }
AwfyTowers >> move: disks disksFrom: fromPile to: toPile [
	disks = 1
		ifTrue: [ self moveTopDiskFrom: fromPile to: toPile ]
		ifFalse: [
			| otherPile |
			otherPile := 6 - fromPile - toPile.
			self move: disks - 1 disksFrom: fromPile to: otherPile.
			self moveTopDiskFrom: fromPile to: toPile.
			self move: disks - 1 disksFrom: otherPile to: toPile ]
]
