"I am one delivery of a keyed request to a home (TESSERA §1.4, ""What an attempt is""): the canonical bytes of its KEY and of its BIND (edition 16 R6), the signed statement of its session's issuance or nil (needed only at the session's first use at the home), and the attemptId its sender gave this delivery. A home neither records nor compares attempt IDs: the key decides how often a request runs. references names, { oid. className }, the class of each stand-in the arguments hold, so that the home makes a stand-in of another home's object of that class; it is no part of the binding, and no route trusts it (ADR-T01 D.4)."
Class {
	#name : #TesseraAttempt,
	#superclass : #ValueObject,
	#kind : #value,
	#fields : [ #key, #binding, #statement, #attemptId, #references ],
	#equalityKey : [ #key, #binding, #statement, #attemptId, #references ],
	#category : 'Tessera-Homes'
}

{ #category : #'instance creation' }
TesseraAttempt class >> key: keyBytes binding: bindingBytes statement: statementBytesOrNil attempt: anInteger [
	^ self key: keyBytes binding: bindingBytes statement: statementBytesOrNil attempt: anInteger references: #()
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

{ #category : #accessing }
TesseraAttempt >> statement [
	^ statement
]

{ #category : #'instance creation' }
TesseraAttempt class >> key: keyBytes binding: bindingBytes statement: statementBytesOrNil attempt: anInteger references: somePairs [
	^ self basicNew
		setKey: keyBytes binding: bindingBytes statement: statementBytesOrNil attempt: anInteger
		references: (somePairs collect: [ :each | each asArray asReadOnlyCopy ]) asArray asReadOnlyCopy;
		complete
]

{ #category : #accessing }
TesseraAttempt >> references [
	^ references
]

{ #category : #initialization }
TesseraAttempt >> setKey: keyBytes binding: bindingBytes statement: statementBytesOrNil attempt: anInteger references: somePairs [
	key := keyBytes.
	binding := bindingBytes.
	statement := statementBytesOrNil.
	attemptId := anInteger.
	references := somePairs
]
