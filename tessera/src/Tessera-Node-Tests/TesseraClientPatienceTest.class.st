"How long a client tries to open its channel (TesseraWireClient class >> to:port:role:peerRole:over:within:): for the time that it is given, the attempts themselves counted, however long each takes."
Class {
	#name : #TesseraClientPatienceTest,
	#superclass : #TestCase,
	#category : 'Tessera-Node-Tests'
}

{ #category : #helpers }
TesseraClientPatienceTest >> attemptsWithin: someMillis [
	| door client |
	door := TesseraSlowDoorStub new.
	client := TesseraAuthorityClient
		to: 'authority' utf8Encoded
		port: 1
		role: TesseraTrustRecords identityAuthority
		over: door
		within: someMillis.
	self assert: client isNil.
	^ door attempts
]

{ #category : #tests }
TesseraClientPatienceTest >> testTheAttemptsThemselvesTakeOfTheTime [
	"In a second there is room for two attempts of 700 ms, on a machine that is slow for one."
	(TesseraNodeLoopTest new sleepsInRealTime) ifFalse: [ ^ self skip: 'a virtual clock (manytalk test''s reference executor): sleeps take no time there' ].
	self assert: ((self attemptsWithin: 1000) between: 1 and: 2)
]

{ #category : #tests }
TesseraClientPatienceTest >> testOneAttemptIsMadeInNoTime [
	self assert: (self attemptsWithin: 0) equals: 1
]
