"I am one waiting group of a leader's attempt queue (TESSERA §6.2; TesseraAttemptQueue): kind #attempt (a request key's attempt in progress and the mutating deliveries joined to it), #lookup (a request key's status lookups, and the mutating deliveries of a key the applied state records) or #query (a query key's deliveries). head is the delivery whose request the leader keeps in full — { request. operation. delivery } — the attempt in progress, the group's first lookup, or the query; of every member, the head included, the leader keeps only { delivery. digest of its binding } (§6.2, 'What a member keeps'), in the order they were received."
Class {
	#name : #TesseraWaitingGroup,
	#superclass : #IdentityObject,
	#instVars : [ 'kind', 'keyDigest', 'head', 'members' ],
	#category : 'Tessera-Homes'
}

{ #category : #'instance creation' }
TesseraWaitingGroup class >> kind: aKind key: aDigest head: aDelivery [
	^ self new setKind: aKind key: aDigest head: aDelivery
]

{ #category : #accessing }
TesseraWaitingGroup >> add: aDelivery digest: aDigest [
	members add: { aDelivery. aDigest }
]

{ #category : #accessing }
TesseraWaitingGroup >> head [
	^ head
]

{ #category : #accessing }
TesseraWaitingGroup >> headDigest [
	"The digest of the head's binding: its first member's."
	^ members first last
]

{ #category : #accessing }
TesseraWaitingGroup >> keyDigest [
	^ keyDigest
]

{ #category : #accessing }
TesseraWaitingGroup >> kind [
	^ kind
]

{ #category : #accessing }
TesseraWaitingGroup >> members [
	"{ delivery. binding digest } of each member, in the order received."
	^ members
]

{ #category : #initialization }
TesseraWaitingGroup >> setKind: aKind key: aDigest head: aDelivery [
	kind := aKind.
	keyDigest := aDigest.
	head := aDelivery.
	members := OrderedCollection new
]

{ #category : #accessing }
TesseraWaitingGroup >> size [
	^ members size
]
