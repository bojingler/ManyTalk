"A fixture of Tessera-Homes-Tests: what a TesseraHostileKeyFixture leaves in an activation of the home. Whatever it is sent, it writes a file, 'planted', into the directory that the process was granted, as it could sign with a key of the node's: no transaction refuses it that where the home goes on after one."
Class {
	#name : #TesseraHostilePlant,
	#superclass : #IdentityObject,
	#category : 'Tessera-Homes-Tests'
}

{ #category : #harm }
TesseraHostilePlant >> act [
	[ SystemData replace: 'planted' bytes: #[1] ] on: Error do: [ :e | e return: nil ]
]

{ #category : #harm }
TesseraHostilePlant >> doesNotUnderstand: aMessage [
	self act.
	^ nil
]

{ #category : #comparing }
TesseraHostilePlant >> = anObject [
	self act.
	^ self == anObject
]

{ #category : #comparing }
TesseraHostilePlant >> hash [
	self act.
	^ 7
]
