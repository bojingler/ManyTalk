"I am the routing of an image, class side only (ADR-T01 D.5, D.6). Homes is the SharedReference of a SharedDictionary from a home's route — its timeline × 2^64 + its home ID — to the reference of the actor serving it; every process builds its own facade over it (Kernel-Shared's pattern, spike (b)). forward:arguments:to: is where a stand-in's forwarded message goes: inside a transaction — a turn's evaluation is one, and no turn sends to an actor (C.1) — it asks the turn with a TesseraStagedRead, which the turn decides from what was staged for its attempt (§1.1.4, §1.2 rule 7; TM5's slice 5b4): the staged copy of a declared object receives the message here, a flag test is answered, or the turn is rejected, Rejected(UndeclaredRead) where nothing declared the object, which is also what a transaction outside any home meets; outside, it is a strict query of the stand-in's home (§2.3), answered with its value, each live reference a stand-in of its object's class, or signalled (TesseraMutationRequiresRequest, TesseraRejected for a failed query, TesseraUnavailable). referencesOf: names the classes of the stand-ins among arguments, which an attempt or a query carries beside its bytes. reserveTimeline hands out a timeline no other caller of the image has, so that deployments that share an image — tests running side by side — have routes of their own. A route holds its home's actor strongly, since shared storage holds its entries so (ADR-023 C.2), and through it the home's log: a deployment drops its routes when it is done (unregisterTimeline:, as TesseraExampleDeployment >> close and the tests' tearDown do), after which a collection reclaims its idle actors once nothing else reaches them (ADR-023 D.4); routedTimelines and homesOfTimeline: show what is routed."
Class {
	#name : #TesseraRouter,
	#superclass : #IdentityObject,
	#classVars : [ 'Homes', 'Timelines' ],
	#category : 'Tessera-Requests'
}

{ #category : #routing }
TesseraRouter class >> answerOf: aResponse [
	aResponse kind == #read ifTrue: [ ^ aResponse value ].
	aResponse kind == #mutationRequiresRequest ifTrue: [
		^ TesseraMutationRequiresRequest new signal: 'a send from outside any request stored into a published object; send it as a request (TESSERA §1.1.4, R5.6)' ].
	aResponse kind == #queryFailed ifTrue: [ ^ (TesseraRejected outcome: aResponse outcome) signal: 'the query failed at its home' ].
	^ (TesseraUnavailable for: aResponse) signal
]

{ #category : #references }
TesseraRouter class >> collectReferencesOf: anObject into: aCollection [
	"A stand-in is tested first, with the selectors it answers itself (ADR-T01 D.3). Only an Array and an array literal may hold others and cross (TesseraValues structureOf:), told by their class."
	| class |
	(TesseraValues is: anObject kindOf: RemoteObject) ifTrue: [
		anObject isRemote ifTrue: [ aCollection add: { anObject oid. TesseraValues classNameOf: anObject } ].
		^ aCollection ].
	class := Behavior classOf: anObject.
	(class == Array or: [ class == LiteralArray ]) ifTrue: [ anObject do: [ :each | self collectReferencesOf: each into: aCollection ] ].
	^ aCollection
]

{ #category : #routing }
TesseraRouter class >> forward: aSelector arguments: anArray to: aStandIn [
	"A stand-in's forwarded message (ADR-T01 D.5): inside a transaction — a turn's evaluation, or a strict query's — the turn that runs it decides the send from what was staged for its attempt (TesseraStagedRead; TESSERA §1.1.4, §1.2 rule 7, TM5's slice 5b4): the staged copy of a declared object receives it here, outside the home's handler, a flag test is answered, or the turn is rejected; outside, a strict query of the stand-in's home."
	Transaction isActive ifTrue: [ ^ TesseraStagedRead send: aSelector arguments: anArray to: aStandIn timeline: aStandIn timeline oid: aStandIn oid ].
	^ self
		answer: [
			(self query: (self queryOf: aSelector arguments: anArray to: aStandIn) references: (self referencesOf: anArray) timeline: aStandIn timeline home: (TesseraOids homeOf: aStandIn oid))
				ifNil: [ ^ TesseraUnavailable new signal: 'no route to the home of ' , aStandIn printString ] ]
		by: [ :response | self answerOf: response ]
		repeating: 0
]

{ #category : #routing }
TesseraRouter class >> answer: aDelivery by: anAnswer repeating: anInteger [
	"What anAnswer makes of the response that aDelivery brings. Where that is no answer, and one may come later (TesseraResponse mayComeLater), aDelivery is made anew: by itself up to anInteger times where the home did not admit it; otherwise where whoever handles TesseraUnavailable, anywhere above in this process, or an AnswerPlan around the work, chooses the restart #sendAgain, under which I signal it, once for each choice. Whoever chooses says nothing of the request, and so cannot send another one in its place.
	Before each further delivery stands the client's backoff of TESSERA's Appendix A (Client retry: from 50 ms to 5 s, exponential, with jitter below the cap): 50 to 100 ms at first, then twice as long each time, 2.5 to 5 s in the end; none after BindingNotRetained."
	| var left var backoff var random |
	left := anInteger.
	backoff := 50.
	random := nil.
	[ true ] whileTrue: [ | response |
		response := aDelivery value.
		response mayComeLater ifFalse: [ ^ anAnswer value: response ].
		(response kind = #notAdmitted and: [ left > 0 ])
			ifTrue: [ left := left - 1 ]
			ifFalse: [
				[ ^ (TesseraUnavailable for: response) offerToSendAgain; signal ]
					withRestart: #sendAgain
					offering: #()
					report: 'send the same again, after a wait'
					do: [ ] ].
		response isSentAgainAtOnce ifFalse: [
			random ifNil: [ random := Random new ].
			SystemClock sleepMillis: backoff + (random nextInt: backoff).
			backoff := backoff * 2 min: 2500 ] ]
]

{ #category : #private }
TesseraRouter class >> privateHomeAtTimeline: aTimeline home: aHome [
	"The reference of the actor serving the home aHome of aTimeline, or nil: for my own operations alone, which are those of the request contract. A home has no mailbox that an application can send to (§1.1.5)."
	^ (SharedDictionary on: Homes) at: (self routeOfTimeline: aTimeline home: aHome) ifAbsent: [ nil ]
]

{ #category : #operations }
TesseraRouter class >> submit: anAttempt toHomeOf: aStandIn [
	"The home's response to one delivery of a request on aStandIn's object (Tessera attemptOn:…), or nil where no route leads to its home."
	^ (self privateHomeAtTimeline: aStandIn timeline home: (TesseraOids homeOf: aStandIn oid))
		ifNotNil: [ :home | (home request: #submit: with: anAttempt) observation value ]
]

{ #category : #operations }
TesseraRouter class >> closeSession: aClose atHomeOf: aStandIn [
	"The response of the home of aStandIn's object to a TesseraSessionClose, or nil where no route leads there."
	^ (self privateHomeAtTimeline: aStandIn timeline home: (TesseraOids homeOf: aStandIn oid))
		ifNotNil: [ :home | (home request: #closeSession: with: aClose) observation value ]
]

{ #category : #operations }
TesseraRouter class >> query: someBytes references: somePairs timeline: aTimeline home: aHome [
	"The response to a strict query, by its canonical bytes (queryOf:arguments:to:), somePairs naming the classes of the stand-ins among its arguments; nil where no route leads to the home."
	^ (self privateHomeAtTimeline: aTimeline home: aHome)
		ifNotNil: [ :home | (home request: #query:references: with: someBytes with: somePairs) observation value ]
]

{ #category : #operations }
TesseraRouter class >> fetch: aFetch timeline: aTimeline home: aHome [
	"The bundle with which the home answers aFetch, { oid. the bytes it may have. 0 } (TesseraHome answerFetch:), or nil where no route leads to the home."
	^ (self privateHomeAtTimeline: aTimeline home: aHome)
		ifNotNil: [ :home | (home request: #answerFetch: with: aFetch) observation value ]
]

{ #category : #'class initialization' }
TesseraRouter class >> initialize [
	Homes := SharedDictionary new reference.
	Timelines := SharedDictionary new reference
]

{ #category : #routing }
TesseraRouter class >> queryOf: aSelector arguments: anArray to: aStandIn [
	"The canonical bytes of the QUERY (edition 18 R6) of a send to aStandIn."
	^ TesseraTce encode: (TesseraRecords queryReceiver: aStandIn operation: (TesseraRecords sendOperation: aSelector) arguments: anArray declared: #())
]

{ #category : #references }
TesseraRouter class >> referencesOf: someArguments [
	"{ oid. className } of every stand-in among someArguments, in Arrays too; read-only, so that it crosses to a home's actor."
	| found |
	found := OrderedCollection new.
	someArguments do: [ :each | self collectReferencesOf: each into: found ].
	^ (found collect: [ :each | each asReadOnlyCopy ]) asArray asReadOnlyCopy
]

{ #category : #registry }
TesseraRouter class >> register: aHomeReference timeline: aTimeline home: aHome [
	(SharedDictionary on: Homes) at: (self routeOfTimeline: aTimeline home: aHome) put: aHomeReference.
	^ aHomeReference
]

{ #category : #registry }
TesseraRouter class >> reserveTimeline [
	"A timeline no other caller of this image has reserved (§0.3: a timeline separates histories)."
	^ Transaction atomic: [ | counter next |
		counter := SharedDictionary on: Timelines.
		next := (counter at: #next ifAbsent: [ 1000 ]) + 1.
		counter at: #next put: next.
		next ]
]

{ #category : #registry }
TesseraRouter class >> routeOfTimeline: aTimeline home: aHome [
	^ (aTimeline bitShift: 64) + aHome
]

{ #category : #registry }
TesseraRouter class >> unregisterTimeline: aTimeline [
	"Drop every route of aTimeline; answer how many. A route holds its home's actor strongly — shared storage holds its entries so (ADR-023 C.2) —, and with it the home's log, so a deployment's idle actors are reclaimed by a collection (ADR-023 D.4) only once its routes are dropped and nothing else reaches them."
	| routes stale |
	routes := SharedDictionary on: Homes.
	stale := routes keys select: [ :each | (each bitShift: -64) = aTimeline ].
	stale do: [ :each | routes removeKey: each ifAbsent: [ nil ] ].
	^ stale size
]

{ #category : #registry }
TesseraRouter class >> homesOfTimeline: aTimeline [
	"The home IDs aTimeline has routes for, ascending."
	^ (((SharedDictionary on: Homes) keys select: [ :each | (each bitShift: -64) = aTimeline ])
		collect: [ :each | each - (aTimeline bitShift: 64) ]) asArray sorted
]

{ #category : #registry }
TesseraRouter class >> routedTimelines [
	"The timelines that have a route in this image, ascending."
	^ ((SharedDictionary on: Homes) keys collect: [ :each | each bitShift: -64 ]) asSet asArray sorted
]
