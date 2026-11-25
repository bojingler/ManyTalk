"I am one delivery of a keyed request to a home (TESSERA §1.4, ""What an attempt is""): the canonical bytes of its KEY and of its BIND (edition 16 R6), the signed statement of its session's issuance or nil (needed only at the session's first use at the home), and the attemptId its sender gave this delivery. A home neither records nor compares attempt IDs: the key decides how often a request runs. references names, { oid. className }, the class of each stand-in the arguments and the blocks' captured inputs hold, so that the home makes a stand-in of another home's object of that class; code holds a locator { identity. className. isMeta. selector. blockIndex } for each block of the binding (its operation and its preconditions; TesseraCode, decision T22), so that the home finds the block's code. Neither is part of the binding, and the home trusts neither to name anything: a stand-in's home answers by OID, and a block runs only when the identity the home computes for the code located is the one the binding carries (ADR-T01 D.4, D.9)."
Class {
	#name : #TesseraAttempt,
	#superclass : #ValueObject,
	#kind : #value,
	#fields : [ #key, #binding, #statement, #attemptId, #references, #code ],
	#equalityKey : [ #key, #binding, #statement, #attemptId, #references, #code ],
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
	^ self key: keyBytes binding: bindingBytes statement: statementBytesOrNil attempt: anInteger references: somePairs code: #()
]

{ #category : #accessing }
TesseraAttempt >> references [
	^ references
]

{ #category : #'instance creation' }
TesseraAttempt class >> key: keyBytes binding: bindingBytes statement: statementBytesOrNil attempt: anInteger references: somePairs code: someLocators [
	^ self basicNew
		setKey: keyBytes binding: bindingBytes statement: statementBytesOrNil attempt: anInteger
		references: (somePairs collect: [ :each | each asArray asReadOnlyCopy ]) asArray asReadOnlyCopy
		code: (someLocators collect: [ :each | each asArray asReadOnlyCopy ]) asArray asReadOnlyCopy;
		complete
]

{ #category : #accessing }
TesseraAttempt >> code [
	"The locators of the binding's blocks."
	^ code
]

{ #category : #initialization }
TesseraAttempt >> setKey: keyBytes binding: bindingBytes statement: statementBytesOrNil attempt: anInteger references: somePairs code: someLocators [
	key := keyBytes.
	binding := bindingBytes.
	statement := statementBytesOrNil.
	attemptId := anInteger.
	references := somePairs.
	code := someLocators
]
