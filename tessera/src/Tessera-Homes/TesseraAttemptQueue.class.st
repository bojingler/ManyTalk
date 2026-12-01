"I am a leader's attempt queue with its waiting groups (TESSERA §6.2, 'Retries are entries, so attempts are coalesced by key'): a request key has at most two groups, its attempt in progress and its status lookups, a query key one; each group holds one position, in the order the groups were formed, and at most positionBound positions are held (P0-default-22: 1,024); a group holds at most groupBound members (64). join:digest:kind:key:head: places a delivery: it joins its group (#joined), forms one with a position of its own (#formed), or finds no room (#groupFull, #queueFull), which the home answers as §6.2 says. In Phase 0a nothing is staged, so every group is ready at once and the first position is served first (next); no attempt awaits another machine, so a full queue refuses the delivery itself. The home decides which group a delivery joins (TesseraHome receive:), since that depends on its applied state."
Class {
	#name : #TesseraAttemptQueue,
	#superclass : #IdentityObject,
	#instVars : [ 'positions', 'groups', 'positionBound', 'groupBound' ],
	#category : 'Tessera-Homes'
}

{ #category : #'instance creation' }
TesseraAttemptQueue class >> positions: aPositionBound groupsOf: aGroupBound [
	^ self new setPositions: aPositionBound groupsOf: aGroupBound
]

{ #category : #accessing }
TesseraAttemptQueue >> groupAt: aKind key: aDigest [
	^ groups at: (self slotOf: aKind key: aDigest) ifAbsent: [ nil ]
]

{ #category : #serving }
TesseraAttemptQueue >> hasReady [
	^ positions notEmpty
]

{ #category : #placing }
TesseraAttemptQueue >> join: aDelivery digest: aDigest kind: aKind key: aKeyDigest head: aRequestDelivery [
	"Place a delivery in the group aKind of its key: #joined, #formed (a new group, holding the next position, with aRequestDelivery as its head), #groupFull or #queueFull."
	| found group |
	found := self groupAt: aKind key: aKeyDigest.
	found ifNotNil: [
		found size >= groupBound ifTrue: [ ^ #groupFull ].
		found add: aDelivery digest: aDigest.
		^ #joined ].
	positions size >= positionBound ifTrue: [ ^ #queueFull ].
	group := TesseraWaitingGroup kind: aKind key: aKeyDigest head: aRequestDelivery.
	group add: aDelivery digest: aDigest.
	groups at: (self slotOf: aKind key: aKeyDigest) put: group.
	positions add: group.
	^ #formed
]

{ #category : #serving }
TesseraAttemptQueue >> next [
	"The group to serve next, or nil: the first position (everything is ready at once in Phase 0a)."
	^ positions isEmpty ifTrue: [ nil ] ifFalse: [ positions first ]
]

{ #category : #serving }
TesseraAttemptQueue >> remove: aGroup [
	"aGroup leaves the queue, giving up its position, once it is taken to be served."
	positions remove: aGroup ifAbsent: [ nil ].
	groups removeKey: (self slotOf: aGroup kind key: aGroup keyDigest) ifAbsent: [ nil ]
]

{ #category : #initialization }
TesseraAttemptQueue >> setPositions: aPositionBound groupsOf: aGroupBound [
	positionBound := aPositionBound.
	groupBound := aGroupBound.
	positions := OrderedCollection new.
	groups := Dictionary new
]

{ #category : #accessing }
TesseraAttemptQueue >> size [
	"The positions held."
	^ positions size
]

{ #category : #accessing }
TesseraAttemptQueue >> slotOf: aKind key: aDigest [
	"The dictionary key of a group: its kind's name and its key's digest, as one ByteArray, which compares by its bytes as the request table's digests do."
	^ aKind asString utf8Encoded , #[0] , aDigest
]
