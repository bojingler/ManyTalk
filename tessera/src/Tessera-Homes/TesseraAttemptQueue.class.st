"I am a leader's attempt queue with its waiting groups (TESSERA §6.2, 'Retries are entries, so attempts are coalesced by key'): a request key has at most two groups, its attempt in progress and its status lookups, a query key one; each group holds one position, in the order the groups were formed, and at most positionBound positions are held (P0-default-22: 1,024); a group holds at most groupBound members (64). join:digest:kind:key:head: places a delivery: it joins its group (#joined), forms one with a position of its own (#formed), or finds no room (#groupFull, #queueFull), which the home answers as §6.2 says. A group that stages nothing is ready at once; an attempt that declares objects of other homes waits at its position for a staging place, stages, and is ready once its staging is complete (TesseraWaitingGroup staging; §1.2 rules 3 to 8, TM5's slice 5b3). placesFor: gives the free places to the groups that wait for one in the order of their positions (rule 8), and next is the ready group with the earliest position (§2.5 claim 2: an attempt that stages does not hold up the ready ones behind it). A fetch is named by a token of mine (nextToken), unique for the queue's life, so that a reply to a fetch of a group that has gone, or of an earlier attempt of the same key, finds no staging that waits for it and is discarded (stagingOf:); so is a staging's pass, which the wake of its deadline names, so that a wake for a pass that has gone finds none (stagingOfPass:; TM5's slice 5b3b). No attempt awaits another machine in the slot, so a full queue refuses the delivery itself. The home decides which group a delivery joins (TesseraHome receive:), since that depends on its applied state."
Class {
	#name : #TesseraAttemptQueue,
	#superclass : #IdentityObject,
	#instVars : [ 'positions', 'groups', 'positionBound', 'groupBound', 'tokens' ],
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
	^ positions anySatisfy: [ :each | each isReady ]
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
	"The group to serve next, or nil: the ready group with the earliest position (§2.5 claim 2)."
	^ positions detect: [ :each | each isReady ] ifNone: [ nil ]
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

{ #category : #staging }
TesseraAttemptQueue >> placesFor: aPlaceCount [
	"The groups that may take a staging place now, of aPlaceCount places in all: those that wait for one, in the order of their positions, as many as the places the others do not hold (§1.2 rule 8: places are given in the order of positions, and not taken back from a pass that holds one)."
	| free waiting |
	free := aPlaceCount - (positions count: [ :each | each holdsPlace ]).
	free <= 0 ifTrue: [ ^ #() ].
	waiting := (positions select: [ :each | each needsPlace ]) asArray.
	^ waiting copyFrom: 1 to: (free min: waiting size)
]

{ #category : #staging }
TesseraAttemptQueue >> stagingGroups [
	"The groups that stage or wait to, in the order of their positions."
	^ (positions select: [ :each | each staging notNil ]) asArray
]

{ #category : #serving }
TesseraAttemptQueue >> groupsInOrder [
	"Every group, in the order of its position."
	^ positions asArray
]

{ #category : #staging }
TesseraAttemptQueue >> nextToken [
	"A token for a stager's fetch, unique for my life."
	tokens := (tokens ifNil: [ 0 ]) + 1.
	^ tokens
]

{ #category : #staging }
TesseraAttemptQueue >> stagingOf: aToken [
	"The staging that waits for the fetch named aToken, or nil where none does."
	^ (positions detect: [ :each | each staging notNil and: [ each staging awaits: aToken ] ] ifNone: [ nil ]) ifNotNil: [ :group | group staging ]
]

{ #category : #staging }
TesseraAttemptQueue >> stagingOfPass: aPass [
	"The staging whose pass is numbered aPass (a token of mine, TesseraStaging takePlace:), or nil where none is: its group has gone, or another pass of its key has begun."
	^ (positions detect: [ :each | each staging notNil and: [ each staging isPass: aPass ] ] ifNone: [ nil ]) ifNotNil: [ :group | group staging ]
]
