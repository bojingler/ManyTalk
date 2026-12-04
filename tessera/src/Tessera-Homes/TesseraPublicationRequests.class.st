"I am a home's leader's record of the requests for observations of publication it holds (TESSERA §2.3, 'Observations of publication'; TM5's slice 5e1), leader memory as the attempt queue that keeps me is: never logged, checkpointed or moved, and losing me loses no information, since a requester resends its request when the home's leadership changes.

A request takes no queue position and is never QueueFull: held keeps only the latest request from each other home, requester -> { request. delivery. slot entries at its receipt. reading at its receipt } (§2.3, 'No queue'; hold:delivery:entries:at:, which answers the delivery of the request it replaced, or nil). The leader's next observation takes them all (takeAll) and answers each from one entry (§2.3, 'Coalesced'). made counts the observations, and observations keeps the last 256 records { revision. requests answered. the most slot entries between a request's receipt and the observation } (noteObservation:of:entries:), from which a run reports that an observation came within two of the home's state-dependent entries (§2.3, 'Within two entries'; §7.2 L2289, L2290); fillers counts the NoOps committed because the home held a request, its last slot entry was an observation and nothing else was ready (finding F-5e-1 of the TESSERA session: §2.3 forbids two observations in a row). report answers { received. made. replaced. fillers }."
Class {
	#name : #TesseraPublicationRequests,
	#superclass : #IdentityObject,
	#instVars : [ 'held', 'received', 'replaced', 'fillers', 'made', 'observations' ],
	#category : 'Tessera-Homes'
}

{ #category : #'instance creation' }
TesseraPublicationRequests class >> empty [
	^ self new setEmpty
]

{ #category : #holding }
TesseraPublicationRequests >> dropAll [
	"The deliveries of every request held, which a replica that no longer leads answers with a redirect; none is held afterwards."
	^ self takeAll collect: [ :each | each at: 2 ]
]

{ #category : #holding }
TesseraPublicationRequests >> hold: aRequest delivery: aDelivery entries: aCount at: aReading [
	"Keep aRequest, the latest of its requester, with the delivery its answer goes back on and the home's count of slot entries at its receipt: answers the delivery of the request it replaced, or nil."
	| earlier |
	received := received + 1.
	earlier := held at: aRequest requester ifAbsent: [ nil ].
	held at: aRequest requester put: { aRequest. aDelivery. aCount. aReading } asReadOnlyCopy.
	earlier ifNil: [ ^ nil ].
	replaced := replaced + 1.
	^ earlier at: 2
]

{ #category : #holding }
TesseraPublicationRequests >> isHolding [
	^ held notEmpty
]

{ #category : #reporting }
TesseraPublicationRequests >> noteFiller [
	fillers := fillers + 1
]

{ #category : #reporting }
TesseraPublicationRequests >> noteObservation: aRevision of: someHeld entries: aCount [
	"An observation at aRevision answered someHeld (takeAll) when the home had applied aCount slot entries, the observation's own among them: the most slot entries that came between a request's receipt and the observation."
	| most |
	made := made + 1.
	most := someHeld inject: 0 into: [ :max :each | max max: aCount - 1 - (each at: 3) ].
	observations add: { aRevision. someHeld size. most } asReadOnlyCopy.
	observations size > 256 ifTrue: [ observations removeFirst ]
]

{ #category : #reporting }
TesseraPublicationRequests >> observationRecords [
	"The records of the last 256 observations, read-only, so that they cross to whoever asks."
	^ observations asArray asReadOnlyCopy
]

{ #category : #reporting }
TesseraPublicationRequests >> report [
	^ { received. made. replaced. fillers } asReadOnlyCopy
]

{ #category : #private }
TesseraPublicationRequests >> setEmpty [
	held := Dictionary new.
	received := 0.
	replaced := 0.
	fillers := 0.
	made := 0.
	observations := OrderedCollection new
]

{ #category : #holding }
TesseraPublicationRequests >> takeAll [
	"Every request held, each { request. delivery. entries. reading }, in the order of their requesters' IDs; none is held afterwards."
	| all |
	all := (held keys asArray sorted: [ :a :b | a <= b ]) collect: [ :each | held at: each ].
	held := Dictionary new.
	^ all
]
