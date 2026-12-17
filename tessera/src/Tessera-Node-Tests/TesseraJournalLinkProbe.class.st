"I stand in for a node's loop where a test drives a TesseraJournalLink alone (TesseraJournalLinkTest; TM6's slice 6k2): I answer the loop's clock (now, the monotonic clock's milliseconds) and keep each answer the link gives a home ({ home. token. answer }), or refuse them while refusing is set, as a home's full mailbox does."
Class {
	#name : #TesseraJournalLinkProbe,
	#superclass : #IdentityObject,
	#instVars : [ 'answers', 'refusing' ],
	#category : 'Tessera-Node-Tests'
}

{ #category : #'instance creation' }
TesseraJournalLinkProbe class >> new [
	^ super new setAnswers
]

{ #category : #accessing }
TesseraJournalLinkProbe >> answers [
	^ answers asArray
]

{ #category : #loop }
TesseraJournalLinkProbe >> dispatched: aHome token: aToken answer: anAnswer [
	"Keep the answer, or refuse it as a full mailbox does; whether it was taken."
	refusing ifTrue: [ ^ false ].
	answers add: { aHome. aToken. anAnswer } asReadOnlyCopy.
	^ true
]

{ #category : #loop }
TesseraJournalLinkProbe >> now [
	^ SystemClock monotonicMillis
]

{ #category : #accessing }
TesseraJournalLinkProbe >> refusing: aBoolean [
	refusing := aBoolean
]

{ #category : #initialization }
TesseraJournalLinkProbe >> setAnswers [
	answers := OrderedCollection new.
	refusing := false
]
