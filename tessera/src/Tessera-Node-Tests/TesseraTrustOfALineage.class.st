"What a node asks of its machine's trust as it begins from a backup (TesseraRestoredStore), held by a test: the lineage, the authority's credential and the floor."
Class {
	#name : #TesseraTrustOfALineage,
	#superclass : #IdentityObject,
	#instVars : [ 'lineage', 'credential', 'floor' ],
	#category : 'Tessera-Node-Tests'
}

{ #category : #'instance creation' }
TesseraTrustOfALineage class >> lineage: aNumber credential: someCredentialBytes floor: someFloorBytes [
	^ self new setLineage: aNumber credential: (TesseraCredential fromSigned: someCredentialBytes) floor: (TesseraFloor fromSigned: someFloorBytes)
]

{ #category : #accessing }
TesseraTrustOfALineage >> lineage [
	^ lineage
]

{ #category : #accessing }
TesseraTrustOfALineage >> authorities [
	^ { credential }
]

{ #category : #accessing }
TesseraTrustOfALineage >> floor [
	^ floor
]

{ #category : #accessing }
TesseraTrustOfALineage >> suite [
	^ TesseraOpenSuite open
]

{ #category : #initialization }
TesseraTrustOfALineage >> setLineage: aNumber credential: aCredential floor: aFloor [
	lineage := aNumber.
	credential := aCredential.
	floor := aFloor
]
