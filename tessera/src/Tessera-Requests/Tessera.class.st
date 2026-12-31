"I am TESSERA's façade for callers (§1.2, §1.4), class side only. atomicOn: aStandIn requestId: aRequestId do: aBlock is §1.2's keyed request: aBlock, a clean block of no argument (hood item H10), runs at the home of aStandIn's object at most once under its key (timeline, home, caller, session, token), its captured values — values, or stand-ins, which become the residents at their home — its inputs (edition 18 R2 kind 9, R6; decision T22); atomicOn:requestId:provided:do: adds preconditions, blocks of no argument the home evaluates first, each of which must answer true (REJ reason 2 otherwise); atomicOn:requestId:send:withArguments: is edition 18's send form, a selector and its arguments. atomicOn:reading:testing:requestId:do: and atomicOn:reading:testing:requestId:send:withArguments: declare dependencies (§1.2 rule 2): objects a turn reads at another home, deeply immutable ones with everything they reach, and objects whose flag alone it tests; a declaration of the turn's own home stages nothing and costs nothing, and the declarations are part of the binding (edition 18 BIND-09). The home's leader stages a declaration of another home before the turn (TM5's slice 5b3), where its log reaches a replica of that home, as on a simulated group; on TM1's one-replica log it is answered NotAdmitted(UnstagedDependency), and until slice 5b4 a turn that reads a staged object is refused so as well. A block that is not clean signals CleanBlockError and a captured value that is no value TesseraEncodingError, before anything is sent. A delivery the home does not admit now is sent again under the same key, a new attempt with the same binding, after a wait that grows, up to attemptBound deliveries in all (TesseraRouter answer:by:repeating:); the answer is the recorded result, a value or a stand-in of its object's class, or the recorded rejection signalled (TesseraRejected), or TesseraRequestIdConflict for another binding under the key, or TesseraRequestRetired once the key's record was retired (§1.5), or TesseraSessionClosed where its session is closed at the home and it never ran there (§1.4 rule 4), or TesseraSessionRetired where its session was compacted there, with the session's disposition (§1.4 rule 1), or TesseraUnavailable (a malformed request among them: a block whose code the home cannot find). The attemptOn: selectors make one raw delivery, for races and retries sent side by side. closeSession:at: is a caller's request to close its session at one home, on the home's record of the session or its statement of issuance (§1.5)."
Class {
	#name : #Tessera,
	#superclass : #IdentityObject,
	#category : 'Tessera-Requests'
}

{ #category : #requests }
Tessera class >> answerOf: aResponse [
	(aResponse isLate and: [ aResponse isRejected not ]) ifTrue: [ self signalLost: aResponse ].
	aResponse isCommitted ifTrue: [ ^ aResponse value ].
	aResponse isRejected ifTrue: [ ^ (TesseraRejected outcome: aResponse outcome) signal: 'the request is recorded as rejected' ].
	aResponse kind == #requestIdConflict ifTrue: [ ^ TesseraRequestIdConflict new signal: 'the request ID completed under another binding (TESSERA §1.4)' ].
	aResponse kind == #retiredRequest ifTrue: [ ^ TesseraRequestRetired new signal: aResponse disposition asString ].
	aResponse kind == #closedSession ifTrue: [ ^ TesseraSessionClosed new signal: 'session ' , aResponse session printString , ' is closed at the home; the request never ran there' ].
	aResponse kind == #sessionRetired ifTrue: [ ^ TesseraSessionRetired new signal: (aResponse disposition ifNil: [ 'NoDisposition' ] ifNotNil: [ :found | found asString ]) ].
	^ (TesseraUnavailable for: aResponse) signal
]

{ #category : #requests }
Tessera class >> atomicOn: aStandIn requestId: aRequestId send: aSelector withArguments: someArguments [
	"The send form (edition 18 R6, operation [1, selector]): aSelector sent to aStandIn's object with someArguments, values or stand-ins, at its home, at most once under the key."
	^ self deliver: (self sendRequestOn: aStandIn send: aSelector withArguments: someArguments) on: aStandIn requestId: aRequestId attempt: 1
]

{ #category : #requests }
Tessera class >> signalLost: aResponse [
	"The request was carried out before the home was restored, and its change is missing there (TesseraChangeLost)."
	(TesseraChangeLost outcome: aResponse outcome late: aResponse late)
		signal: 'the request was carried out in recovery lineage ' , aResponse lineages first printString , ', and the home''s state, restored from a backup, lacks its change'
]

{ #category : #requests }
Tessera class >> attemptBound [
	"How many deliveries of one request this façade makes by itself while its home does not admit it, for a reason that may end without the request."
	^ 3
]

{ #category : #requests }
Tessera class >> attemptOn: aStandIn requestId: aRequestId send: aSelector withArguments: someArguments attempt: anInteger [
	"One raw delivery of the send form, for races and retries sent side by side."
	^ self attemptOn: aStandIn requestId: aRequestId request: (self sendRequestOn: aStandIn send: aSelector withArguments: someArguments) attempt: anInteger
]

{ #category : #effects }
Tessera class >> outbox [
	"The outbox of the turn that runs (TESSERA §1.2: Tessera outbox enqueue: (ShipOrder for: orderId)); see TesseraOutbox."
	^ TesseraOutbox
]

{ #category : #requests }
Tessera class >> sendRequestOn: aStandIn send: aSelector withArguments: someArguments [
	"{ BIND. the references of its stand-ins. no locators } of the send form (edition 18 R6, operation [1, selector]), declaring nothing."
	^ self sendRequestOn: aStandIn send: aSelector withArguments: someArguments declared: #()
]

{ #category : #requests }
Tessera class >> blockRequestOn: aStandIn provided: somePreconditions do: aBlock [
	"{ BIND. the references of the stand-ins the blocks capture. the blocks' locators } of the block form (edition 18 R6, operation [2, block], preconditions; TesseraCode, decision T22), declaring nothing. CleanBlockError for a block that is not clean, TesseraEncodingError for a captured value that is no value."
	^ self blockRequestOn: aStandIn provided: somePreconditions do: aBlock declared: #()
]

{ #category : #requests }
Tessera class >> capturedValuesOf: someRequestBlocks [
	"The captured values of every block TesseraCode requestBlockOf: described, in order."
	| values |
	values := OrderedCollection new.
	someRequestBlocks do: [ :each | values addAll: (each at: 3) ].
	^ values asArray
]

{ #category : #requests }
Tessera class >> attemptOn: aStandIn requestId: aRequestId request: someParts attempt: anInteger [
	"One delivery of a request whose parts sendRequestOn:send:withArguments: or blockRequestOn:provided:do: made: the canonical KEY and BIND (edition 18 R6), the statement of the session's issuance, the attempt ID, and what lets the home make the stand-ins and find the blocks' code."
	| key |
	key := TesseraRecords keyTimeline: aStandIn timeline home: (TesseraOids homeOf: aStandIn oid) caller: aRequestId caller session: aRequestId session token: aRequestId token.
	^ TesseraAttempt key: (TesseraTce encode: key) binding: (TesseraTce encode: someParts first under: TesseraRecords levelsAroundOutcome) statement: aRequestId statement attempt: anInteger references: (someParts at: 2) code: (someParts at: 3)
]

{ #category : #requests }
Tessera class >> deliver: someParts on: aStandIn requestId: aRequestId attempt: anInteger [
	"Deliver the request to the home of aStandIn's object, and again under the same key, a new attempt with the same binding, while the home does not admit it for a reason that may end without it, up to attemptBound deliveries; answer what answerOf: makes of the home's response. Where none came that a later delivery may bring, TesseraUnavailable is signalled under the restart #sendAgain, which delivers the same key and binding once more (TesseraRouter answer:by:repeating:). anInteger is the first delivery's attempt ID, and each further one has the next: no two of this call have the same (TESSERA §1.4). A second call under the same key begins anew. No caller can tell, since each delivery is answered to who made it, and a home neither records nor compares attempt IDs (TesseraAttempt)."
	| var attempt |
	attempt := anInteger - 1.
	^ TesseraRouter
		answer: [
			attempt := attempt + 1.
			(TesseraRouter submit: (self attemptOn: aStandIn requestId: aRequestId request: someParts attempt: attempt) toHomeOf: aStandIn)
				ifNil: [ ^ TesseraUnavailable new signal: 'no route to the home of ' , aStandIn printString ] ]
		by: [ :response | self answerOf: response ]
		repeating: self attemptBound - 1
]

{ #category : #requests }
Tessera class >> atomicOn: aStandIn requestId: aRequestId provided: somePreconditions do: aBlock [
	"The block form with preconditions (edition 18 R6; the port's addition, decision T22): each of somePreconditions, a clean block of no argument, is evaluated in order at the home, inside the turn, before aBlock, and must answer true; otherwise the request is recorded as rejected, reason 2 with the index of the first that did not, from 0 (R7)."
	^ self deliver: (self blockRequestOn: aStandIn provided: somePreconditions do: aBlock) on: aStandIn requestId: aRequestId attempt: 1
]

{ #category : #requests }
Tessera class >> atomicOn: aStandIn requestId: aRequestId do: aBlock [
	"TESSERA §1.2's keyed request: aBlock, a clean block of no argument (hood item H10), runs at the home of aStandIn's object at most once under the key (§1.4); its captured values, each a value or a stand-in, are its inputs (edition 18 R2 kind 9, R6). A block that is not clean signals CleanBlockError, a captured value that is no value TesseraEncodingError, before anything is sent. Answers as atomicOn:requestId:send:withArguments: does."
	^ self atomicOn: aStandIn requestId: aRequestId provided: #() do: aBlock
]

{ #category : #requests }
Tessera class >> attemptOn: aStandIn requestId: aRequestId provided: somePreconditions do: aBlock attempt: anInteger [
	"One raw delivery of the block form, for races and retries sent side by side."
	^ self attemptOn: aStandIn requestId: aRequestId request: (self blockRequestOn: aStandIn provided: somePreconditions do: aBlock) attempt: anInteger
]

{ #category : #sessions }
Tessera class >> closeSession: aSession at: aStandIn [
	"A caller's request to close aSession, a TesseraSession of its own, at the home of aStandIn's object (§1.5 'At a caller's request'), with the session's statement of issuance as its evidence where the home has recorded nothing under it. Answers the home's response: #closed with the revision of the closure there; unauthorized, or NotAdmitted(SessionUnverified), when the evidence does not serve. It closes the session at that home and nowhere else: a caller that has finished with a session closes it at the authority, which certifies the closure to every home."
	^ (TesseraRouter closeSession: aSession closeRequest atHomeOf: aStandIn)
		ifNil: [ TesseraUnavailable new signal: 'no route to the home of ' , aStandIn printString ]
]

{ #category : #requests }
Tessera class >> sendRequestOn: aStandIn send: aSelector withArguments: someArguments declared: someDeclarations [
	"{ BIND. the references of its stand-ins. no locators } of the send form (edition 18 R6, operation [1, selector]), declaring someDeclarations (declaredReading:testing:)."
	^ { TesseraRecords bindingReceiver: aStandIn operation: (TesseraRecords sendOperation: aSelector) arguments: someArguments preconditions: #() declared: someDeclarations.
		TesseraRouter referencesOf: someArguments.
		#() }
]

{ #category : #requests }
Tessera class >> blockRequestOn: aStandIn provided: somePreconditions do: aBlock declared: someDeclarations [
	"{ BIND. the references of the stand-ins the blocks capture. the blocks' locators } of the block form (edition 18 R6, operation [2, block], preconditions; TesseraCode, decision T22), declaring someDeclarations (declaredReading:testing:). CleanBlockError for a block that is not clean, TesseraEncodingError for a captured value that is no value."
	| operation preconditions blocks |
	operation := TesseraCode requestBlockOf: aBlock.
	preconditions := (somePreconditions collect: [ :each | TesseraCode requestBlockOf: each ]) asArray.
	blocks := { operation } , preconditions.
	^ { TesseraRecords bindingReceiver: aStandIn operation: (TesseraRecords blockOperation: operation first) arguments: #() preconditions: (preconditions collect: [ :each | each first ]) asArray declared: someDeclarations.
		TesseraRouter referencesOf: (self capturedValuesOf: blocks).
		(blocks collect: [ :each | each at: 2 ]) asArray }
]

{ #category : #requests }
Tessera class >> declaredReading: someReads testing: someTests [
	"BIND's declared dependencies (§1.2 rule 2; edition 18 R6): each of someReads, stand-ins or qualified references, declared for reading — a deeply immutable one with everything it reaches —, each of someTests for its flag alone, in the canonical order of their references (TesseraRecords declared:). An object named twice is malformed, TesseraEncodingError before anything is sent."
	^ TesseraRecords declared: (someReads asArray collect: [ :each | TesseraRecords read: each ]) , (someTests asArray collect: [ :each | TesseraRecords test: each ])
]

{ #category : #requests }
Tessera class >> atomicOn: aStandIn reading: someReads testing: someTests requestId: aRequestId do: aBlock [
	"TESSERA §1.2's keyed request with declared dependencies (rule 2): as atomicOn:requestId:do:, its binding declaring someReads for reading and someTests for their flags alone (declaredReading:testing:). A turn may read another home's deeply immutable object only where its request declared it; the leader stages what is declared before the turn's evaluation (rule 3; TM5's slice 5b3, where the home's log reaches a replica of the other home). A declaration of an object of the turn's own home stages nothing and costs nothing. A declaration that cannot be staged — on TM1's one-replica log, or of an OID under which nothing is published — is answered NotAdmitted(UnstagedDependency), and so, until slice 5b4, is a turn that reads a staged object; the façade sends a refusal again as any other and then signals TesseraUnavailable."
	^ self deliver: (self blockRequestOn: aStandIn provided: #() do: aBlock declared: (self declaredReading: someReads testing: someTests)) on: aStandIn requestId: aRequestId attempt: 1
]

{ #category : #requests }
Tessera class >> atomicOn: aStandIn reading: someReads testing: someTests requestId: aRequestId send: aSelector withArguments: someArguments [
	"The send form (edition 18 R6) with declared dependencies: as atomicOn:requestId:send:withArguments:, its binding declaring someReads and someTests as atomicOn:reading:testing:requestId:do: does. Two bindings that differ in their declarations alone are different bindings (edition 18 BIND-09): a retry under the key with other declarations is a RequestIdConflict."
	^ self deliver: (self sendRequestOn: aStandIn send: aSelector withArguments: someArguments declared: (self declaredReading: someReads testing: someTests)) on: aStandIn requestId: aRequestId attempt: 1
]

{ #category : #requests }
Tessera class >> attemptOn: aStandIn reading: someReads testing: someTests requestId: aRequestId send: aSelector withArguments: someArguments attempt: anInteger [
	"One raw delivery of the send form with declared dependencies, for races and retries sent side by side."
	^ self attemptOn: aStandIn requestId: aRequestId request: (self sendRequestOn: aStandIn send: aSelector withArguments: someArguments declared: (self declaredReading: someReads testing: someTests)) attempt: anInteger
]
