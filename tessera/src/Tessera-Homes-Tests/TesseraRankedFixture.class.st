"A fixture of Tessera-Homes-Tests: an object that is equal to every other of the same rank, which it looks up in a register by its crate: its hash asks a Dictionary whose keys have a hash of their class's own (TesseraHomeTest >> testAHashThatLooksUpInARegisterIsTheSameAtARecoveredReplica)."
Class {
	#name : #TesseraRankedFixture,
	#superclass : #TesseraObject,
	#instVars : [ 'crate', 'ranks' ],
	#category : 'Tessera-Homes-Tests'
}

{ #category : #'instance creation' }
TesseraRankedFixture class >> crate: aCrate ranks: aDictionary [
	^ self new setCrate: aCrate ranks: aDictionary; yourself
]

{ #category : #comparing }
TesseraRankedFixture >> = anObject [
	^ (anObject isKindOf: TesseraRankedFixture) and: [ self rank = anObject rank ]
]

{ #category : #comparing }
TesseraRankedFixture >> hash [
	^ self rank hash
]

{ #category : #accessing }
TesseraRankedFixture >> rank [
	^ ranks at: crate ifAbsent: [ 'no rank' ]
]

{ #category : #initialization }
TesseraRankedFixture >> setCrate: aCrate ranks: aDictionary [
	crate := aCrate.
	ranks := aDictionary
]
