"I identify a region (spec §4.11.2): a descriptor that names, but grants nothing. I may be
retained after the region's authority changes; retention preserves no authority. isSealed
answers the current sealing state (§4.17.1). I am an immutable-content identity object created
by the runtime; regionId is the stable numeric identity of the region within the image."
Class {
	#name : #RegionDescriptor,
	#superclass : #IdentityObject,
	#instVars : [ 'regionId' ],
	#category : 'Kernel-Ownership'
}

{ #category : #'instance creation' }
RegionDescriptor class >> new [
	^ self shouldNotImplement
]

{ #category : #accessing }
RegionDescriptor >> regionId [
	^ regionId
]

{ #category : #testing }
RegionDescriptor >> isSealed [
	"Whether a transfer unit currently seals the region (no allocation, no structural change)."
	<primitive: #regionIsSealed>
	self primitiveFailed
]

{ #category : #printing }
RegionDescriptor >> printOn: aStream [
	aStream nextPutAll: 'a RegionDescriptor('; print: regionId; nextPut: $)
]
