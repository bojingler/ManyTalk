"The restart #sendAgain, under which a caller hears that no answer came (TesseraRouter answer:by:; TESSERA §1.4): whoever chooses it has the same request delivered again under its key, which runs once however often it is chosen, and cannot send another. The ground is TesseraRequestsTest's, with a home that runs what it is given and loses the first answers (TesseraForgetfulHome)."
Class {
	#name : #TesseraSendAgainTest,
	#superclass : #TesseraRequestsTest,
	#category : 'Tessera-Requests-Tests'
}

{ #category : #accessing }
TesseraSendAgainTest class >> testSelectors [
	"Mine alone: what I inherit runs in its own class."
	^ #(#testARequestIsSentAgainAndRunsOnce #testAPlanSendsAgainWhatManyAskAtOnce #testAQueryIsAskedAgain #testNothingIsOfferedWhereItCannotHelp)
]

{ #category : #helpers }
TesseraSendAgainTest >> loseAnswers: anInteger [
	"From now on the shop's home loses the first anInteger answers to each request; who stands before it."
	| home |
	home := TesseraRouter privateHomeAtTimeline: timeline home: (TesseraOids homeOf: root oid).
	^ TesseraRouter
		register: (TesseraForgetfulHome before: home losing: anInteger)
		timeline: timeline
		home: (TesseraOids homeOf: root oid)
]

{ #category : #tests }
TesseraSendAgainTest >> testARequestIsSentAgainAndRunsOnce [
	"Two answers are lost, each after the home ran or found the request. A handler that knows no key chooses the restart, and the third delivery brings the recorded result."
	| before var heard answer |
	self on: root request: 'r0' stock: 'widget' count: 5.
	before := self loseAnswers: 2.
	heard := 0.
	answer := [ self on: root request: 'r1' stock: 'widget' count: 3 ] on: TesseraUnavailable do: [ :e |
		heard := heard + 1.
		self assert: e canSendAgain.
		e invokeRestart: #sendAgain ].
	self assert: answer equals: 8.
	self assert: heard equals: 2.
	self assert: (before request: #attempts) observation value equals: #(1 2 3) asArray.
	self assert: ([ root countOf: 'widget' ] on: TesseraUnavailable do: [ :e | e invokeRestart: #sendAgain ]) = 8 description: 'three deliveries, one run'
]

{ #category : #tests }
TesseraSendAgainTest >> testAPlanSendsAgainWhatManyAskAtOnce [
	"Eight requests side by side, and of each the first answer is lost. Without a plan the first that hears nothing ends the others; with one each is sent again, and each runs once."
	| shop ids more answers |
	shop := root.
	ids := ((1 to: 8) collect: [ :i | session requestId: 'sale ' , i printString ]) asArray.
	more := ((1 to: 8) collect: [ :i | session requestId: 'more ' , i printString ]) asArray.
	self on: root request: 'r0' stock: 'widget' count: 100.
	self loseAnswers: 1.
	answers := ids
		parallelCollect: [ :id | Tessera atomicOn: shop requestId: id send: #reserve:of: withArguments: { 1. 'widget' } ]
		answering: (AnswerPlan on: TesseraUnavailable choose: #sendAgain with: #() times: 9).
	self assert: (answers asArray sorted: [ :a :b | a <= b ]) asArray equals: (92 to: 99) asArray.
	self
		should: [ more parallelCollect: [ :id | Tessera atomicOn: shop requestId: id send: #reserve:of: withArguments: { 1. 'widget' } ] ]
		raise: Error
]

{ #category : #tests }
TesseraSendAgainTest >> testAQueryIsAskedAgain [
	| var heard |
	self on: root request: 'r0' stock: 'widget' count: 5.
	self loseAnswers: 2.
	heard := 0.
	self assert: ([ root countOf: 'widget' ] on: TesseraUnavailable do: [ :e | heard := heard + 1. e invokeRestart: #sendAgain ]) equals: 5.
	self assert: heard equals: 2
]

{ #category : #tests }
TesseraSendAgainTest >> testNothingIsOfferedWhereItCannotHelp [
	"A request past a bound, a malformed one, and a home without a route: the same delivery would never be answered otherwise."
	| shop parts offers |
	shop := root.
	parts := Tessera blockRequestOn: shop provided: #() do: [ shop stock: 'widget' count: 3 ].
	offers := [ :work | [ work value. #none ] on: TesseraUnavailable do: [ :e | e return: e canSendAgain ] ].
	self assert: (offers value: [ Tessera atomicOn: shop requestId: (session requestId: 'p1') provided: { [ shop spin > 0 ] } do: [ shop sold ] ]) equals: false.
	self assert: (offers value: [ Tessera deliver: { parts first. parts at: 2. #() } on: shop requestId: (session requestId: 'b1') attempt: 1 ]) equals: false.
	TesseraRouter unregisterTimeline: timeline.
	self assert: (offers value: [ shop sold ]) equals: false.
	self assert: (offers value: [ self on: shop request: 'r1' send: #sold with: #() ]) equals: false
]
