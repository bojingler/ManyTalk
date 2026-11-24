"I am one delivery of a keyed request to a home (TESSERA §1.4, ""What an attempt is""): the canonical bytes of its KEY and of its BIND (edition 16 R6), the signed statement of its session's issuance or nil (needed only at the session's first use at the home), and the attemptId its sender gave this delivery. A home neither records nor compares attempt IDs: the key decides how often a request runs."
Class {
	#name : #TesseraAttempt,
	#superclass : #ValueObject,
	#kind : #value,
	#fields : [ #key, #binding, #statement, #attemptId ],
	#equalityKey : [ #key, #binding, #statement, #attemptId ],
	#category : 'Tessera-Homes'
}

{ #category : #'instance creation' }
TesseraAttempt class >> key: keyBytes binding: bindingBytes statement: statementBytesOrNil attempt: anInteger [
	^ self basicNew setKey: keyBytes binding: bindingBytes statement: statementBytesOrNil attempt: anInteger; complete
]

{ #category : #accessing }
TesseraAttempt >> attemptId [
	^ attemptId
]

{ #category : #accessing }
TesseraAttempt >> binding [
	^ binding
]

{ #category : #accessing }
TesseraAttempt >> key [
	^ key
]

{ #category : #initialization }
TesseraAttempt >> setKey: keyBytes binding: bindingBytes statement: statementBytesOrNil attempt: anInteger [
	key := keyBytes.
	binding := bindingBytes.
	statement := statementBytesOrNil.
	attemptId := anInteger
]

{ #category : #accessing }
TesseraAttempt >> statement [
	^ statement
]
