"A disk of Towers, with the one below it.
Ported from TowersDisk.som of ""Are We Fast Yet"" (MIT; LICENSES.md)."
Class {
	#name : #AwfyTowersDisk,
	#superclass : #IdentityObject,
	#instVars : [ #size, #next ],
	#category : 'AWFY-Micro'
}

{ #category : #initialization }
AwfyTowersDisk >> initialize: anInteger [
	size := anInteger
]

{ #category : #accessing }
AwfyTowersDisk >> size [
	^ size
]

{ #category : #accessing }
AwfyTowersDisk >> next [
	^ next
]

{ #category : #accessing }
AwfyTowersDisk >> next: aDisk [
	next := aDisk
]

{ #category : #accessing }
AwfyTowersDisk >> pileSize [
	^ next isNil ifTrue: [ 1 ] ifFalse: [ 1 + next pileSize ]
]
