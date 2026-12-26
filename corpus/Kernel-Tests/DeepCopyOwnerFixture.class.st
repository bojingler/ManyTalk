"Fixture of RemoteStandInTest: an owner, equal to another by its account, whose table has a key that names the
owner. The table's slot comes before the account's, so that a deep copy stores the key's copy while the
owner's has no account of its own yet."
Class {
	#name : #DeepCopyOwnerFixture,
	#superclass : #IdentityObject,
	#instVars : [ 'table', 'account' ],
	#category : 'Kernel-Tests'
}

{ #category : #accessing }
DeepCopyOwnerFixture >> table [
	^ table
]

{ #category : #accessing }
DeepCopyOwnerFixture >> account [
	^ account
]

{ #category : #accessing }
DeepCopyOwnerFixture >> account: anObject [
	account := anObject.
	table := Dictionary new at: { self. 1 } put: 'first'; yourself
]

{ #category : #comparing }
DeepCopyOwnerFixture >> = anObject [
	^ (Behavior classOf: anObject) == DeepCopyOwnerFixture and: [ account = anObject account ]
]

{ #category : #comparing }
DeepCopyOwnerFixture >> hash [
	^ account hash
]
