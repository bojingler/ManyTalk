"The examples of tessera/docs/answers.md, 'Through Tessera', run from a class as an application writes one (TesseraSellerFixture), on the example's stock of five (TesseraExampleDeployment), whose home loses the first answers to each request (TesseraForgetfulHome)."
Class {
	#name : #TesseraSellerExamplesTest,
	#superclass : #TestCase,
	#instVars : [ 'deployment', 'alice', 'seller' ],
	#category : 'Tessera-Requests-Tests'
}

{ #category : #running }
TesseraSellerExamplesTest >> setUp [
	deployment := TesseraExampleDeployment withStock: 5.
	alice := deployment sessionFor: 'alice'.
	seller := TesseraSellerFixture of: deployment stock
]

{ #category : #running }
TesseraSellerExamplesTest >> tearDown [
	deployment close
]

{ #category : #helpers }
TesseraSellerExamplesTest >> loseAnswers: anInteger [
	TesseraRouter
		register: (TesseraForgetfulHome before: deployment home losing: anInteger)
		timeline: deployment stock timeline
		home: (TesseraOids homeOf: deployment stock oid)
]

{ #category : #helpers }
TesseraSellerExamplesTest >> nowhere [
	"A stand-in of a stock to whose home no route leads."
	^ RemoteStandIn for: TesseraStock oid: #[9 9 9 9 9 9 9 9 9 9 9 9 9 9 9 9] timeline: deployment stock timeline
]

{ #category : #tests }
TesseraSellerExamplesTest >> testOneSaleIsSentAgainUpToFourTimes [
	"The fifth answer is heard; where that is lost too, the signal goes on, and the sale was made once all the same."
	self loseAnswers: 4.
	self assert: (seller sell: 'order-1' for: alice) equals: 4.
	self loseAnswers: 5.
	self should: [ seller sell: 'order-2' for: alice ] raise: TesseraUnavailable.
	self assert: deployment outboxItems size equals: 2
]

{ #category : #tests }
TesseraSellerExamplesTest >> testManySalesAtOnceAreEachMadeOnce [
	self loseAnswers: 1.
	self assert: ((seller sellAll: #('a' 'b' 'c') for: alice) asArray sorted: [ :x :y | x <= y ]) asArray equals: { 2. 3. 4 }.
	self assert: deployment outboxItems size equals: 3
]

{ #category : #tests }
TesseraSellerExamplesTest >> testASaleWithoutAnAnswerIsFollowedByALookAtAnotherStock [
	"What is asked after the handler fails for itself; and one seller's bound of five holds in the handler of another request too."
	| other var handled |
	self assert: (seller sell: 'order-1' orLookAt: self nowhere for: alice) equals: 4.
	other := TesseraSellerFixture of: self nowhere.
	self assert: (other sell: 'order-2' orLookAt: deployment stock for: alice) equals: 4.
	self should: [ other sell: 'order-3' orLookAt: self nowhere for: alice ] raise: TesseraUnavailable.
	self loseAnswers: 1000.
	handled := 0.
	[ deployment sell: 'order-4' for: alice ] on: TesseraUnavailable do: [ :e |
		handled := handled + 1.
		handled > 3 ifTrue: [ e return: #forEver ].
		[ other sell: 'order-5' for: alice ] on: TesseraUnavailable do: [ :last | last return: #gaveUp ] ].
	self assert: handled equals: 1
]
