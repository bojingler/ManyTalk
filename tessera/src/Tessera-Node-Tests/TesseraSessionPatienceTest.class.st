"A caller of the runs across processes asks for its sessions again while none comes (TesseraNodeCaller sessionsFor:within:): on a busy machine a channel to the identity authority does not always open within its deadline."
Class {
	#name : #TesseraSessionPatienceTest,
	#superclass : #TestCase,
	#category : 'Tessera-Node-Tests'
}

{ #category : #tests }
TesseraSessionPatienceTest >> testASessionIsAskedForAgain [
	| caller |
	caller := TesseraLateSessionsCaller new.
	caller refusals: 2.
	self assert: (caller sessionsFor: #('alice' 'bob') within: 60000).
	self assert: caller asked equals: #('alice' 'alice' 'alice' 'bob') asArray
]

{ #category : #tests }
TesseraSessionPatienceTest >> testThePatienceEnds [
	"Asked once at least, however short the time, and nobody is asked for after one who got none. Under the reference executor a sleep takes no time, so it is asked as often as fits."
	| caller |
	caller := TesseraLateSessionsCaller new.
	caller refusals: SmallInteger maxVal.
	self deny: (caller sessionsFor: #('alice' 'bob') within: 0).
	self assert: caller asked equals: #('alice') asArray.
	self deny: (caller sessionsFor: #('alice') within: 300).
	self assert: caller asked size > 2
]
