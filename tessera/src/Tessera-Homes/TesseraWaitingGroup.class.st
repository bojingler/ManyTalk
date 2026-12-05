"I am one waiting group of a leader's attempt queue (TESSERA §6.2; TesseraAttemptQueue): kind #attempt (a request key's attempt in progress and the mutating deliveries joined to it), #lookup (a request key's status lookups, and the mutating deliveries of a key the applied state records) or #query (a query key's deliveries). head is the delivery whose request the leader keeps in full — { request. operation. delivery } — the attempt in progress, the group's first lookup, or the query; of every member, the head included, the leader keeps only { delivery. digest of its binding } (§6.2, 'What a member keeps'), in the order they were received, and arrivals, the queue's token at each one's arrival (nil where it is not kept), with which an evaluation of a query key serves only the members that arrived before every changeable fact it relied on was requested (split:; §6.2, 'What an evaluation of a query serves'; TM5's slice 5h2). staging is nil for a group that stages nothing — it is ready at once —, and for an attempt in progress — of a request key or of a query key (TM5's slice 5h1) — that declares objects of other homes the staging of its head's declared dependencies (TesseraStaging; §1.2 rules 3 to 8, TM5's slice 5b3): the group waits at its position for a staging place, then stages, and is ready once its staging is complete (isReady, needsPlace, holdsPlace). An attempt that gives up its place at its deadline to await publication needs none while it awaits (needsPlace; TM5's slice 5e3a); one whose session closes before it proposes becomes the key's group of lookups at its position, with every delivery joined to it, staging nothing (becomeLookup; §6.2, 'When a session closes'; TM5's slice 5e3c)."
Class {
	#name : #TesseraWaitingGroup,
	#superclass : #IdentityObject,
	#instVars : [ 'kind', 'keyDigest', 'head', 'members', 'staging', 'arrivals' ],
	#category : 'Tessera-Homes'
}

{ #category : #'instance creation' }
TesseraWaitingGroup class >> kind: aKind key: aDigest head: aDelivery [
	^ self new setKind: aKind key: aDigest head: aDelivery
]

{ #category : #accessing }
TesseraWaitingGroup >> add: aDelivery digest: aDigest [
	"A member whose arrival is not kept (add:digest:arrival:)."
	self add: aDelivery digest: aDigest arrival: nil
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
	members := OrderedCollection new.
	arrivals := OrderedCollection new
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
	"Whether the group waits for a staging place (§1.2 rule 8): an attempt shed early, its staging ended before it took one, waits for none (TM5's slice 5d2), nor does one that gave up its place at its deadline while it still awaits an answer of an observation of publication; once every answer has come, it waits for a place again at its position (rule 5, 'Not a fetch, and not bounded by the deadline'; rule 8, 'The wait for a place'; TM5's slice 5e3a)."
	^ staging notNil and: [ staging hasPlace not and: [ staging isComplete not and: [ staging isAwaiting not ] ] ]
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

{ #category : #staging }
TesseraWaitingGroup >> becomeLookup [
	"My attempt ended unevaluated when its session closed: I am now the key's group of lookups, at my position, with every delivery joined to me, staging nothing (§6.2, 'When a session closes'; TM5's slice 5e3c; TesseraAttemptQueue convertToLookup:)."
	kind := #lookup.
	staging := nil
]

{ #category : #accessing }
TesseraWaitingGroup >> add: aDelivery digest: aDigest arrival: aToken [
	"A member, { delivery. digest of its binding }, that arrived when the queue's token was aToken (TesseraAttemptQueue nextToken), or nil."
	members add: { aDelivery. aDigest }.
	arrivals add: aToken
]

{ #category : #serving }
TesseraWaitingGroup >> split: someTokens [
	"{ the members an evaluation serves. the others }, each { delivery. digest } in the order received: a member is served only where every token of someTokens — of the requests for the facts the evaluation relied on that could have changed since — was issued after it arrived (§6.2, 'What an evaluation of a query serves'; TM5's slice 5h2). A member whose arrival is not kept is served."
	| served others |
	served := OrderedCollection new.
	others := OrderedCollection new.
	1 to: members size do: [ :i | | arrived |
		arrived := arrivals at: i.
		(arrived isNil or: [ (someTokens anySatisfy: [ :token | token < arrived ]) not ])
			ifTrue: [ served add: (members at: i) ]
			ifFalse: [ others add: (members at: i) ] ].
	^ { served asArray. others asArray }
]
