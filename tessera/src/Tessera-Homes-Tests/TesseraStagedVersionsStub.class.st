"I stand in for what was staged for a turn (TesseraTurn staging:) where a test needs the versions alone."
Class {
	#name : #TesseraStagedVersionsStub,
	#superclass : #IdentityObject,
	#instVars : [ 'versions' ],
	#category : 'Tessera-Homes-Tests'
}

{ #category : #'instance creation' }
TesseraStagedVersionsStub class >> of: someVersions [
	^ self new versions: someVersions; yourself
]

{ #category : #initialization }
TesseraStagedVersionsStub >> versions: someVersions [
	versions := someVersions
]

{ #category : #accessing }
TesseraStagedVersionsStub >> memberVersions [
	^ versions
]
