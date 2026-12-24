"I am one delivery of a request to close a session at a home (TESSERA §1.5, 'Closing a session' and 'Evidence for closing a session at a home'; TM4's slice 4d): the session's ID; the requester, the authenticated callerIdentity of a caller that asks the home to close its session, or nil where no caller asks — the identity authority's certification relayed to the home by its deployment —; and a signed statement or nil: a statement of the session's issuance (type 1, R9.3), which a caller presents where the home holds no session record, or the authority's certification that the session is closed at the authority (type 3 for a run of sessions that holds it, or type 2 for it alone), which serves whoever presents it. The home commits SessionClose only on that evidence (TesseraHome closeSession:), never on the caller's word."
Class {
	#name : #TesseraSessionClose,
	#superclass : #ValueObject,
	#kind : #value,
	#fields : [ #session, #requester, #statement ],
	#equalityKey : [ #session, #requester, #statement ],
	#category : 'Tessera-Homes'
}

{ #category : #'instance creation' }
TesseraSessionClose class >> session: aSession requester: aCallerIdentityOrNil statement: someBytesOrNil [
	^ self basicNew setSession: aSession requester: aCallerIdentityOrNil statement: someBytesOrNil; complete
]

{ #category : #accessing }
TesseraSessionClose >> coalescingKey [
	"The digest under which identical requests to close wait together in the leader's attempt queue (§6.2): H of the canonical [session, requester, statement], so that requests with other evidence never share an answer."
	^ TesseraSha384 digestOf: (TesseraTce encode: { session. requester ifNil: [ #[] ]. statement ifNil: [ #[] ] })
]

{ #category : #accessing }
TesseraSessionClose >> requester [
	"The requester's callerIdentity, or nil for the authority's certification relayed."
	^ requester
]

{ #category : #accessing }
TesseraSessionClose >> session [
	^ session
]

{ #category : #initialization }
TesseraSessionClose >> setSession: aSession requester: aCallerIdentityOrNil statement: someBytesOrNil [
	session := aSession.
	requester := aCallerIdentityOrNil.
	statement := someBytesOrNil
]

{ #category : #accessing }
TesseraSessionClose >> statement [
	"The signed statement presented, of issuance (type 1) or of closure at the authority (type 3 or 2), or nil."
	^ statement
]
