"I am TESSERA's façade for callers (§1.2, §1.4), class side only. atomicOn: aStandIn requestId: aRequestId send: aSelector withArguments: anArray is a keyed request at the home of aStandIn's object: it runs there at most once under its key (timeline, home, caller, session, token); a delivery the home does not admit is sent again under the same key, a new attempt, up to attemptBound times; the answer is the recorded result, a value or a stand-in of its object's class, or the recorded rejection signalled (TesseraRejected), or TesseraRequestIdConflict for another binding under the key, or TesseraUnavailable. The block form of §1.2, atomicOn:requestId:do:, needs a block's code identity and captured inputs (edition 16 R6, kind 9), which the kernel cannot yet give (decision T18): until then a request names a selector, edition 16's send form."
Class {
	#name : #Tessera,
	#superclass : #IdentityObject,
	#category : 'Tessera-Requests'
}

{ #category : #requests }
Tessera class >> answerOf: aResponse [
	aResponse isCommitted ifTrue: [ ^ aResponse value ].
	aResponse isRejected ifTrue: [ ^ (TesseraRejected outcome: aResponse outcome) signal: 'the request is recorded as rejected' ].
	aResponse kind == #requestIdConflict ifTrue: [ ^ TesseraRequestIdConflict new signal: 'the request ID completed under another binding (TESSERA §1.4)' ].
	^ TesseraUnavailable new signal: 'the home answered ' , aResponse printString
]

{ #category : #requests }
Tessera class >> atomicOn: aStandIn requestId: aRequestId send: aSelector withArguments: someArguments [
	^ self atomicOn: aStandIn requestId: aRequestId send: aSelector withArguments: someArguments attempt: 1
]

{ #category : #requests }
Tessera class >> atomicOn: aStandIn requestId: aRequestId send: aSelector withArguments: someArguments attempt: anInteger [
	| home response |
	home := TesseraRouter homeOf: aStandIn.
	home ifNil: [ ^ TesseraUnavailable new signal: 'no route to the home of ' , aStandIn printString ].
	response := (home request: #submit: with: (self attemptOn: aStandIn requestId: aRequestId send: aSelector withArguments: someArguments attempt: anInteger)) observation value.
	response kind == #notAdmitted ifFalse: [ ^ self answerOf: response ].
	anInteger < self attemptBound ifTrue: [ ^ self atomicOn: aStandIn requestId: aRequestId send: aSelector withArguments: someArguments attempt: anInteger + 1 ].
	^ TesseraUnavailable new signal: 'not admitted: ' , response text
]

{ #category : #requests }
Tessera class >> attemptBound [
	"How many deliveries of one request this façade makes while its home does not admit it."
	^ 3
]

{ #category : #requests }
Tessera class >> attemptOn: aStandIn requestId: aRequestId send: aSelector withArguments: someArguments attempt: anInteger [
	"One delivery: the canonical KEY and BIND (edition 16 R6), the statement of the session's issuance, a fresh attempt ID, and the classes of the stand-ins among the arguments."
	| key binding |
	key := TesseraRecords keyTimeline: aStandIn timeline home: (TesseraOids homeOf: aStandIn oid) caller: aRequestId caller session: aRequestId session token: aRequestId token.
	binding := TesseraRecords bindingReceiver: aStandIn operation: (TesseraRecords sendOperation: aSelector) arguments: someArguments preconditions: #() declared: (TesseraRecords declared: #()).
	^ TesseraAttempt key: (TesseraTce encode: key) binding: (TesseraTce encode: binding) statement: aRequestId statement attempt: anInteger references: (TesseraRouter referencesOf: someArguments)
]

{ #category : #effects }
Tessera class >> outbox [
	"The outbox of the turn that runs (TESSERA §1.2: Tessera outbox enqueue: (ShipOrder for: orderId)); see TesseraOutbox."
	^ TesseraOutbox
]
