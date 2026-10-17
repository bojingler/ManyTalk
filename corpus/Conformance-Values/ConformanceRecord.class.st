"Fixture: a value with a key field and a non-key field (note), and alternative accessor,
factory and printer methods that tests install in place of the ordinary ones with
addSelector:withMethod: to show that replacing them leaves the semantic key alone
(F-34.3-050), and a bogus equality method whose installation as = must be rejected
(F-34.3-051)."
Class {
	#name : #ConformanceRecord,
	#superclass : #ValueObject,
	#kind : #value,
	#fields : [ #key, #note ],
	#equalityKey : [ #key ],
	#category : 'Conformance-Values'
}

{ #category : #'instance creation' }
ConformanceRecord class >> key: aKey note: aNote [
	^ self basicNew setKey: aKey note: aNote; complete
]

{ #category : #'instance creation' }
ConformanceRecord class >> alternativeKey: aKey note: aNote [
	"A factory that stores a different note; used as the replacement for key:note:."
	^ self basicNew setKey: aKey note: aNote , ' (alternative)'; complete
]

{ #category : #initialization }
ConformanceRecord >> setKey: aKey note: aNote [
	key := aKey.
	note := aNote
]

{ #category : #accessing }
ConformanceRecord >> key [
	^ key
]

{ #category : #accessing }
ConformanceRecord >> note [
	^ note
]

{ #category : #accessing }
ConformanceRecord >> misreportedKey [
	"An accessor that lies about the key; installed as #key by the replacement test."
	^ key + 1000
]

{ #category : #printing }
ConformanceRecord >> printOn: aStream [
	aStream nextPutAll: 'Record('; print: key; nextPut: $)
]

{ #category : #printing }
ConformanceRecord >> alternativePrintOn: aStream [
	aStream nextPutAll: 'REC<'; print: key; nextPut: $>
]

{ #category : #comparing }
ConformanceRecord >> bogusEquals: anObject [
	"Always true; the test tries to install this as = and expects rejection."
	^ true
]

{ #category : #comparing }
ConformanceRecord >> bogusHash [
	^ 42
]
