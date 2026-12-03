"I am a caller's session (TESSERA §1.4, §1.5): issued by the identity authority to a caller identity, with its signed statement of issuance, which the session's first request at each home carries. requestId: makes the request ID of a token; the caller chooses tokens and keeps each for one logical request."
Class {
	#name : #TesseraSession,
	#superclass : #IdentityObject,
	#instVars : [ 'caller', 'session', 'statement' ],
	#category : 'Tessera-Requests'
}

{ #category : #'instance creation' }
TesseraSession class >> issuedBy: anAuthority to: aCallerIdentity [
	"A new session of aCallerIdentity, issued by the identity authority's actor."
	^ self caller: aCallerIdentity statement: (anAuthority request: #issueSessionTo: with: aCallerIdentity) observation value
]

{ #category : #accessing }
TesseraSession >> caller [
	^ caller
]

{ #category : #requests }
TesseraSession >> requestId: aToken [
	"The request ID of aToken, a String or a ByteArray, under this session."
	^ TesseraRequestId caller: caller session: session token: (aToken isString ifTrue: [ aToken utf8Encoded ] ifFalse: [ aToken ]) statement: statement
]

{ #category : #accessing }
TesseraSession >> session [
	^ session
]

{ #category : #initialization }
TesseraSession >> setCaller: aCallerIdentity session: aSession statement: someBytes [
	caller := aCallerIdentity.
	session := aSession.
	statement := someBytes
]

{ #category : #requests }
TesseraSession >> closeRequest [
	"A request to close this session at a home, by its caller, with its statement of issuance as evidence (§1.5)."
	^ TesseraSessionClose session: session requester: caller statement: statement
]

{ #category : #'instance creation' }
TesseraSession class >> caller: aCallerIdentity statement: someStatementBytes [
	"The session of aCallerIdentity that the identity authority's statement of issuance (type 1) names, however it came: from the authority's actor (issuedBy:to:), or over the wire from the authority's process (TesseraAuthorityClient sessionFor:; TM4's slice 4f4)."
	^ self new setCaller: aCallerIdentity session: (TesseraStatement fromSigned: someStatementBytes) body first statement: someStatementBytes
]
