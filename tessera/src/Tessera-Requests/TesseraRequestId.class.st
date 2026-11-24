"I am a request ID (TESSERA §1.4: requestId = (sessionId, token)) with what its key and its first use need: the caller's identity, the session's ID, the token (bytes), and the signed statement of the session's issuance, which a home that has not recorded the session verifies. A caller retries an unresolved request under the same ID, never under a fresh one."
Class {
	#name : #TesseraRequestId,
	#superclass : #ValueObject,
	#kind : #value,
	#fields : [ #caller, #session, #token, #statement ],
	#equalityKey : [ #caller, #session, #token, #statement ],
	#category : 'Tessera-Requests'
}

{ #category : #'instance creation' }
TesseraRequestId class >> caller: aCallerIdentity session: aSession token: someBytes statement: statementBytes [
	^ self basicNew setCaller: aCallerIdentity session: aSession token: someBytes statement: statementBytes; complete
]

{ #category : #accessing }
TesseraRequestId >> caller [
	^ caller
]

{ #category : #accessing }
TesseraRequestId >> session [
	^ session
]

{ #category : #initialization }
TesseraRequestId >> setCaller: aCallerIdentity session: aSession token: someBytes statement: statementBytes [
	caller := aCallerIdentity.
	session := aSession.
	token := someBytes.
	statement := statementBytes
]

{ #category : #accessing }
TesseraRequestId >> statement [
	^ statement
]

{ #category : #accessing }
TesseraRequestId >> token [
	^ token
]
