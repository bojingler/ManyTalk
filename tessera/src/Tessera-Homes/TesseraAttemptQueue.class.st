"I am a leader's attempt queue with its waiting groups (TESSERA §6.2, 'Retries are entries, so attempts are coalesced by key'): a request key has at most two groups, its attempt in progress and its status lookups, a query key one; each group holds one position, in the order the groups were formed, and at most positionBound positions are held (P0-default-22: 1,024); a group holds at most groupBound members (64). join:digest:kind:key:head: places a delivery: it joins its group (#joined), forms one with a position of its own (#formed), or finds no room (#groupFull, #queueFull), which the home answers as §6.2 says. A group that stages nothing is ready at once; an attempt that declares objects of other homes waits at its position for a staging place, stages, and is ready once its staging is complete (TesseraWaitingGroup staging; §1.2 rules 3 to 8, TM5's slice 5b3). placesFor: gives the free places to the groups that wait for one in the order of their positions (rule 8), and next is the ready group with the earliest position (§2.5 claim 2: an attempt that stages does not hold up the ready ones behind it). A fetch is named by a token of mine (nextToken), unique for the queue's life, so that a reply to a fetch of a group that has gone, or of an earlier attempt of the same key, finds no staging that waits for it and is discarded (stagingOf:); so is a staging's pass, which the wake of its deadline names, so that a wake for a pass that has gone finds none (groupOfPass:, stagingOfPass:; TM5's slice 5b3b), and a probe (TM5's slice 5d2). No attempt awaits another machine in the slot, so a full queue refuses the delivery itself, unless an attempt waits at its position for another home's observation holding no place: then the one of those with the latest position gives way (latestAwaiting; TesseraHome giveWay; §6.2, 'A full queue'; TM5's slice 5e3b). An attempt whose session closes before it proposes leaves its group to the key's lookups, joining their group or becoming it at its position (convertToLookup:; §6.2, 'When a session closes'; TM5's slice 5e3c). The home decides which group a delivery joins (TesseraHome receive:), since that depends on its applied state.

What the places did (TM5's slice 5d1), leader memory as I am: holds keeps the records of the last 256 holds given up (TesseraStaging holdReleasedAt:, noteHold:of:), each naming its attempt by its key's digest, as the records of the requests for observations do (TM5's slice 5e5b), from which a run reports how long a place was held, beside the staging deadline and the evaluation that followed (§7.2 L2247), how long an attempt waited for one, and that places were given in the order of positions; discarded counts the replies discarded unread because no staging or probe awaited them (noteDiscarded; §1.2 rule 6, 'The staging deadline'). probes is the leader's record of its probes and of the attempts it shed early (TesseraProbes; §1.2 rule 8; TM5's slice 5d2). publications holds the requests for observations of publication that other homes sent, which take no position of mine (TesseraPublicationRequests; §2.3, 'No queue'; TM5's slice 5e1). requester is the record of the requests for observations of publication this leader sent to other homes, at most one outstanding to each, named by tokens of mine so that they order among the passes of the stagings (TesseraObservationRequester; §2.3, 'One request at a time from a staging home'; TM5's slice 5e2). cache is the leader's optional cache of verified objects and facts, within the configuration's cacheBytes and none at 0, its default (TesseraStagingCache; §1.2 rule 8, 'An optional cache'; TM5's slice 5f): the home sizes it when it starts (useCacheOf:) and it is lost when the leader's term changes (forgetCache). workDue says that a tick of the ledger was proposed while the home's entry was unresolved (TesseraHome wakeWhileEntryWaits:; §1.2, a tick takes no part in the slot), so that the retirements and compactions it may have made due wait for the slot and are taken before its next group (noteWorkDue, takeWorkDue; TesseraHome serveNext; TM5's slice 5e5a). ahead keeps the log positions { index. term } of the home's entries its voter appended that nobody waits for — ticks and inclusion records (noteAhead:) —, so that an entry the leader proposes after them names the revision it will be applied at, every applied entry advancing the revision (aheadAfter:term:; TesseraHome nextRevision; decision T17; TM5's slice 5e5a). ranges is the leader's cache of the range reservation records its lookups' answers named (TesseraRangeCache; §1.2 rule 5, L440; TESSERA v1.6, slice 5m), kept as long as I am, since a record does not become stale; a raised floor drops those whose answer it refuses (TesseraHome raiseFloor:; L452)."
Class {
	#name : #TesseraAttemptQueue,
	#superclass : #IdentityObject,
	#instVars : [ 'positions', 'groups', 'positionBound', 'groupBound', 'tokens', 'holds', 'discarded', 'probes', 'publications', 'requester', 'workDue', 'ahead', 'cache', 'ranges' ],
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
	"Place a delivery in the group aKind of its key: #joined, #formed (a new group, holding the next position, with aRequestDelivery as its head), #groupFull or #queueFull. A member of a query key's group keeps a token of its arrival (nextToken), with which an evaluation serves only the members that arrived before every changeable fact it relied on was requested (TesseraWaitingGroup split:; §6.2, 'What an evaluation of a query serves'; TM5's slice 5h2)."
	| found group arrival |
	found := self groupAt: aKind key: aKeyDigest.
	arrival := aKind == #query ifTrue: [ self nextToken ] ifFalse: [ nil ].
	found ifNotNil: [
		found size >= groupBound ifTrue: [ ^ #groupFull ].
		found add: aDelivery digest: aDigest arrival: arrival.
		^ #joined ].
	positions size >= positionBound ifTrue: [ ^ #queueFull ].
	group := TesseraWaitingGroup kind: aKind key: aKeyDigest head: aRequestDelivery.
	group add: aDelivery digest: aDigest arrival: arrival.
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
	groups := Dictionary new.
	holds := OrderedCollection new.
	discarded := 0.
	probes := TesseraProbes empty.
	publications := TesseraPublicationRequests empty.
	requester := TesseraObservationRequester empty.
	cache := TesseraStagingCache bytes: 0.
	workDue := false.
	ahead := OrderedCollection new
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
	"The staging whose pass is numbered aPass (a token of mine, TesseraStaging takePlace:), or nil where none is: its group has gone, or another pass of its key has begun (groupOfPass:)."
	^ (self groupOfPass: aPass) ifNotNil: [ :group | group staging ]
]

{ #category : #staging }
TesseraAttemptQueue >> holds [
	"The records of the last 256 holds given up, oldest first, read-only: each { pass. queued. taken. ended. released. outcome. members. key. bytes } (TesseraStaging holdReleasedAt:; TM5's slice 5d1), key the digest of its attempt's key (noteHold:of:; TM5's slice 5e5b), bytes what the bound counted of what it staged (TM5's slice 5f)."
	^ holds asArray asReadOnlyCopy
]

{ #category : #staging }
TesseraAttemptQueue >> noteDiscarded [
	"A reply found no staging that awaits it and was discarded unread (§1.2 rule 6, 'The staging deadline'; TM5's slice 5d1)."
	discarded := discarded + 1
]

{ #category : #staging }
TesseraAttemptQueue >> discarded [
	"How many replies were discarded unread since I was made (noteDiscarded; TM5's slice 5d1)."
	^ discarded
]

{ #category : #staging }
TesseraAttemptQueue >> probes [
	"The leader's record of its probes and of the attempts it shed early (TesseraProbes; §1.2 rule 8; TM5's slice 5d2)."
	^ probes
]

{ #category : #serving }
TesseraAttemptQueue >> publications [
	"The requests for observations of publication this leader holds, which take no position (TesseraPublicationRequests; §2.3, 'No queue'; TM5's slice 5e1)."
	^ publications
]

{ #category : #staging }
TesseraAttemptQueue >> requester [
	"My record of the requests for observations of publication sent to other homes (TesseraObservationRequester; §2.3; TM5's slice 5e2)."
	^ requester
]

{ #category : #staging }
TesseraAttemptQueue >> latestAwaiting [
	"The group with the latest position whose attempt awaits publication and holds no staging place (TesseraStaging isParked, isAwaiting), or nil: the one that gives its position to a delivery that finds me full (§6.2, 'A full queue'; TM5's slice 5e3b). An attempt that came back from awaiting and waits for a place again is no longer such an attempt."
	^ positions reversed detect: [ :each | each staging notNil and: [ each staging isParked and: [ each staging isAwaiting and: [ each staging isComplete not ] ] ] ] ifNone: [ nil ]
]

{ #category : #staging }
TesseraAttemptQueue >> convertToLookup: aGroup [
	"aGroup, an attempt whose session closed before it proposed, ends unevaluated (§6.2, 'When a session closes'; TM5's slice 5e3c): its group, with every delivery joined to it, joins the key's group of lookups where there is one, giving up its position, or becomes that group at its position (TesseraWaitingGroup becomeLookup)."
	| lookup |
	groups removeKey: (self slotOf: #attempt key: aGroup keyDigest) ifAbsent: [ nil ].
	lookup := self groupAt: #lookup key: aGroup keyDigest.
	lookup ifNotNil: [
		aGroup members do: [ :each | lookup add: each first digest: each last ].
		^ positions remove: aGroup ifAbsent: [ nil ] ].
	aGroup becomeLookup.
	groups at: (self slotOf: #lookup key: aGroup keyDigest) put: aGroup
]

{ #category : #serving }
TesseraAttemptQueue >> noteWorkDue [
	"A tick was proposed while the home's entry was unresolved (TesseraHome wakeWhileEntryWaits:): what it may have made due — retirements, compactions — takes the slot before its next group (takeWorkDue; TM5's slice 5e5a)."
	workDue := true
]

{ #category : #serving }
TesseraAttemptQueue >> takeWorkDue [
	"Whether a tick proposed while an entry was unresolved may have made work due that takes the slot (noteWorkDue); answered once."
	workDue == true ifFalse: [ ^ false ].
	workDue := false.
	^ true
]

{ #category : #serving }
TesseraAttemptQueue >> aheadAfter: anIndex term: aTerm [
	"How many of the entries noted ahead (noteAhead:after:) are of aTerm, the leader's, and lie past anIndex, the index the home applied through: entries of the home in its log before any entry the leader proposes now, not applied yet (TesseraHome nextRevision). Changes nothing, so that a turn's evaluation may ask inside its transaction."
	^ ahead count: [ :each | each last = aTerm and: [ each first > anIndex ] ]
]

{ #category : #serving }
TesseraAttemptQueue >> noteAhead: aPosition after: anIndex [
	"The voter appended an entry of the home that nobody waits for — a tick, an inclusion record — at aPosition { index. term }, or appended nothing (nil): the entries the leader proposes later are applied after it (aheadAfter:term:). Those through anIndex, the index the home applied through, and those of another term, which a later term's readiness entry follows or a new leader dropped, are forgotten."
	aPosition ifNil: [ ^ self ].
	ahead := (ahead select: [ :each | each last = aPosition last and: [ each first > anIndex ] ]) , { aPosition }
]

{ #category : #staging }
TesseraAttemptQueue >> noteHold: aRecord of: aGroup [
	"Keep the record of a hold given up by aGroup's staging (TesseraStaging holdReleasedAt:, parkAt:, closedAt:, dropAnswersRefusedBy:at:; TM5's slice 5d1), the last 256 of them — as many as the requests' records, so that a run of TM5's slice 5e5b, whose attempts each give up a place twice, keeps all of its own —, naming the attempt by its key's digest, as the requests for observations name it (TM5's slice 5e5b), after its members and before the bytes the bound counted (TM5's slice 5f): { pass. queued. taken. ended. released. outcome. members. key. bytes }."
	holds add: ((aRecord copyFrom: 1 to: 7) , { aGroup keyDigest. aRecord at: 8 }) asReadOnlyCopy.
	holds size > 256 ifTrue: [ holds removeFirst ]
]

{ #category : #staging }
TesseraAttemptQueue >> groupOfPass: aPass [
	"The group whose staging's pass is numbered aPass (a token of mine, TesseraStaging takePlace:), or nil where none is: its group has gone, or another pass of its key has begun."
	^ positions detect: [ :each | each staging notNil and: [ each staging isPass: aPass ] ] ifNone: [ nil ]
]

{ #category : #staging }
TesseraAttemptQueue >> parkedMemory [
	"For each group whose staging gave up its place to await publication and has not taken one since (TesseraStaging isParked), in the order of positions: { its key's digest. the homes its staging keeps a revision for. the OIDs it awaits. the answers it keeps } (TesseraStaging keptWhileParked; TM5's slice 5e6, §7.2 L2285)."
	^ ((self stagingGroups select: [ :each | each staging isParked ]) collect: [ :each | ({ each keyDigest } , each staging keptWhileParked) asReadOnlyCopy ]) asArray asReadOnlyCopy
]

{ #category : #staging }
TesseraAttemptQueue >> cache [
	"The leader's optional cache of verified objects and facts (TesseraStagingCache; §1.2 rule 8, 'An optional cache'; TM5's slice 5f)."
	^ cache
]

{ #category : #staging }
TesseraAttemptQueue >> forgetCache [
	"Lose what the cache keeps, as a leader change may (§1.2 rule 8: 'A leader change may lose everything staged'; TM5's slice 5f)."
	cache forget
]

{ #category : #staging }
TesseraAttemptQueue >> useCacheOf: aByteCount [
	"Keep a cache of verified objects and facts within aByteCount bytes from now on, none at 0 (TesseraHomeConfiguration cacheBytes; TM5's slice 5f)."
	cache := TesseraStagingCache bytes: aByteCount
]

{ #category : #serving }
TesseraAttemptQueue >> hasWorkDue [
	"Whether a tick proposed while an entry was unresolved may have made work due that takes the slot (noteWorkDue), without taking it as takeWorkDue does: other work that waits for the slot, which goes before an observation of publication that would follow another (TesseraHome serveNext; §2.3 L948; TESSERA v1.6, slice 5l)."
	^ workDue == true
]

{ #category : #staging }
TesseraAttemptQueue >> ranges [
	"The leader's cache of the range reservation records its lookups' answers named (TesseraRangeCache; TESSERA v1.6, slice 5m), made when first asked for."
	ranges ifNil: [ ranges := TesseraRangeCache new ].
	^ ranges
]
