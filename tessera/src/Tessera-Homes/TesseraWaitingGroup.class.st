"I am one waiting group of a leader's attempt queue (TESSERA §6.2; TesseraAttemptQueue): kind #attempt (a request key's attempt in progress and the mutating deliveries joined to it), #lookup (a request key's status lookups, and the mutating deliveries of a key the applied state records) or #query (a query key's deliveries). head is the delivery whose request the leader keeps in full — { request. operation. delivery } — the attempt in progress, the group's first lookup, or the query; of every member, the head included, the leader keeps only { delivery. digest of its binding } (§6.2, 'What a member keeps'), in the order they were received. staging is nil for a group that stages nothing — it is ready at once —, and for an attempt in progress that declares objects of other homes the staging of its head's declared dependencies (TesseraStaging; §1.2 rules 3 to 8, TM5's slice 5b3): the group waits at its position for a staging place, then stages, and is ready once its staging is complete (isReady, needsPlace, holdsPlace)."
Class {
	#name : #TesseraWaitingGroup,
	#superclass : #IdentityObject,
	#instVars : [ 'kind', 'keyDigest', 'head', 'members', 'staging' ],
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

{ #category : #staging }
TesseraWaitingGroup >> holdsPlace [
	"Whether the group holds a staging place, from the start of its staging until it leaves the queue to be evaluated or ends (§1.2 rule 8)."
	^ staging notNil and: [ staging hasPlace ]
]

{ #category : #staging }
TesseraWaitingGroup >> isReady [
	"Whether the group may be given the slot: it stages nothing, or its staging is complete (§2.5 claim 2: the slot goes to the ready attempt with the earliest position)."
	^ staging isNil or: [ staging isComplete ]
]

{ #category : #staging }
TesseraWaitingGroup >> needsPlace [
	"Whether the group waits for a staging place (§1.2 rule 8): an attempt shed early, its staging ended before it took one, waits for none (TM5's slice 5d2)."
	^ staging notNil and: [ staging hasPlace not and: [ staging isComplete not ] ]
]

{ #category : #staging }
TesseraWaitingGroup >> staging [
	"The staging of the head's declared dependencies of other homes, or nil where the group stages nothing."
	^ staging
]

{ #category : #staging }
TesseraWaitingGroup >> staging: aStaging [
	staging := aStaging
]
