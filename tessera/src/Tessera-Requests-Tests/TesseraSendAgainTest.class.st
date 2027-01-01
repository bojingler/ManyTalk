"The restart #sendAgain, under which a caller hears that no answer came (TesseraRouter answer:by:repeating:; TESSERA §1.4), and the deliveries that the façade makes by itself before (Appendix A, Client retry): whoever chooses the restart has the same request delivered once more under its key, which runs once however often it is chosen, and cannot send another. The ground is TesseraRequestsTest's, with a home that runs what it is given and loses the first answers (TesseraForgetfulHome), or one before which another answers first (TesseraRefusingHome). TesseraSellerExamplesTest has the examples of the page."
Class {
	#name : #TesseraSendAgainTest,
	#superclass : #TesseraRequestsTest,
	#category : 'Tessera-Requests-Tests'
}

{ #category : #accessing }
TesseraSendAgainTest class >> testSelectors [
	"Mine alone: what I inherit runs in its own class."
	^ (Behavior selectorsOf: self) select: [ :each | each startsWith: 'test' ]
]

{ #category : #helpers }
TesseraSendAgainTest >> homeOfTheShop [
	^ TesseraRouter privateHomeAtTimeline: timeline home: (TesseraOids homeOf: root oid)
]

{ #category : #helpers }
TesseraSendAgainTest >> routeTo: aReference [
	"From now on the shop's requests and queries go to aReference; answers it."
	^ TesseraRouter register: aReference timeline: timeline home: (TesseraOids homeOf: root oid)
]

{ #category : #helpers }
TesseraSendAgainTest >> loseAnswers: anInteger [
	"From now on the shop's home loses the first anInteger answers to each request; who stands before it."
	^ self routeTo: (TesseraForgetfulHome before: self homeOfTheShop losing: anInteger)
]

{ #category : #helpers }
TesseraSendAgainTest >> answer: aResponse times: anInteger [
	"From now on aResponse comes in place of the first anInteger answers of the shop's home; who stands before it."
	^ self routeTo: (TesseraRefusingHome before: self homeOfTheShop answering: aResponse times: anInteger)
]

{ #category : #helpers }
TesseraSendAgainTest >> attemptsAt: aReference [
	"The attempt numbers of the requests that a TesseraRefusingHome was given."
	^ ((aReference request: #given) observation value collect: [ :each | each first ]) asArray
]

{ #category : #helpers }
TesseraSendAgainTest >> nowhere [
	"A stand-in to whose home no route leads."
	^ RemoteStandIn for: TesseraShopFixture oid: #[9 9 9 9 9 9 9 9 9 9 9 9 9 9 9 9] timeline: timeline
]

{ #category : #helpers }
TesseraSendAgainTest >> offerOf: aBlock [
	"{ the text. canSendAgain } of the TesseraUnavailable that aBlock signals, or #none."
	^ [ aBlock value. #none ] on: TesseraUnavailable do: [ :e | e return: { e messageText. e canSendAgain } ]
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
	"A request past a bound, a malformed one, and a home without a route: the same delivery would not be answered otherwise."
	| shop parts offers |
	shop := root.
	parts := Tessera blockRequestOn: shop provided: #() do: [ shop stock: 'widget' count: 3 ].
	offers := [ :work | (self offerOf: work) last ].
	self assert: (offers value: [ Tessera atomicOn: shop requestId: (session requestId: 'p1') provided: { [ shop spin > 0 ] } do: [ shop sold ] ]) equals: false.
	self assert: (offers value: [ Tessera deliver: { parts first. parts at: 2. #() } on: shop requestId: (session requestId: 'b1') attempt: 1 ]) equals: false.
	TesseraRouter unregisterTimeline: timeline.
	self assert: (offers value: [ shop sold ]) equals: false.
	self assert: (offers value: [ self on: shop request: 'r1' send: #sold with: #() ]) equals: false
]

{ #category : #tests }
TesseraSendAgainTest >> testWhatFailsInAHandlerHasNoOfferOfTheRequestThatItHandles [
	"The handler of a request that got no answer asks another object, to whose home no route leads. It runs on top of the first signal, whose restart it sees; the second was not signalled for that request, and says so. So the handler goes on, and the first request is sent once."
	| before var offered answer |
	before := self answer: TesseraResponse outcomeUnknown times: 1.
	offered := nil.
	answer := [ self on: root request: 'r1' stock: 'widget' count: 3 ] on: TesseraUnavailable do: [ :e |
		self assert: e canSendAgain.
		e return: ([ self nowhere sold ] on: TesseraUnavailable do: [ :other |
			offered := other canSendAgain.
			offered ifTrue: [ other invokeRestart: #sendAgain ].
			other return: #noRoute ]) ].
	self assert: { offered. answer } equals: { false. #noRoute }.
	self assert: (self attemptsAt: before) equals: { 1 }
]

{ #category : #tests }
TesseraSendAgainTest >> testARawResponseIsOfferedNothingInAHandlerEither [
	"Tessera answerOf: signals what a caller's own delivery brought, and there is nothing to send again."
	| var offered |
	self answer: TesseraResponse outcomeUnknown times: 1.
	offered := nil.
	[ self on: root request: 'r1' stock: 'widget' count: 3 ] on: TesseraUnavailable do: [ :e |
		offered := self offerOf: [ Tessera answerOf: (TesseraResponse notAdmitted: #QueueFull) ].
		e return: nil ].
	self assert: offered equals: { 'not admitted: QueueFull'. false }
]

{ #category : #tests }
TesseraSendAgainTest >> testAPlanKnowsTheRestartByItsNameAlone [
	"What answers.md says of a callback that asks another object in a handler of its own: that fails, nobody handles it, and the plan finds the restart of the first request, which is sent until it is answered. Asked after the handler, the other object's failure is heard."
	| shop nowhere ids before plan answers failed |
	shop := root.
	nowhere := self nowhere.
	plan := AnswerPlan on: TesseraUnavailable choose: #sendAgain with: #() times: 9.
	before := self answer: TesseraResponse outcomeUnknown times: 2.
	ids := { session requestId: 'r1' }.
	answers := ids
		parallelCollect: [ :id |
			[ Tessera atomicOn: shop requestId: id send: #stock:count: withArguments: { 'widget'. 6 } ] on: TesseraUnavailable do: [ :e | e return: nowhere sold ] ]
		answering: plan.
	self assert: answers asArray equals: { 6 }.
	self assert: (self attemptsAt: before) equals: { 1. 2. 3 }.
	self answer: TesseraResponse outcomeUnknown times: 1.
	failed := [ ids
		parallelCollect: [ :id |
			([ Tessera atomicOn: shop requestId: id send: #sold withArguments: #() ] on: TesseraUnavailable do: [ :e | e return: nil ]) ifNil: [ nowhere sold ] ]
		answering: plan.
		#none ] on: Error do: [ :e | e return: #heard ].
	self assert: failed equals: #heard
]

{ #category : #tests }
TesseraSendAgainTest >> testOneChoiceMakesOneDelivery [
	"A home whose queue is full for a while: the façade sends the request three times by itself, and once for each choice, each delivery a new attempt (§1.4)."
	| before var heard |
	before := self answer: (TesseraResponse notAdmitted: #QueueFull) times: 6.
	heard := 0.
	self assert: ([ self on: root request: 'r1' stock: 'widget' count: 3 ] on: TesseraUnavailable do: [ :e |
		heard := heard + 1.
		self assert: (self attemptsAt: before) size equals: Tessera attemptBound + heard - 1.
		e invokeRestart: #sendAgain ]) equals: 3.
	self assert: heard equals: 4.
	self assert: (self attemptsAt: before) equals: (1 to: 7) asArray
]

{ #category : #tests }
TesseraSendAgainTest >> testWhatStaysIsSentOnce [
	"A request that does not fit the profile is refused at every attempt (§2.5): the façade does not send it again."
	| before |
	before := self answer: (TesseraResponse notAdmitted: #'LimitExceeded(resultBytes)') times: 9.
	self assert: (self offerOf: [ self on: root request: 'r1' stock: 'widget' count: 3 ]) equals: { 'not admitted: LimitExceeded(resultBytes)'. false }.
	self assert: (self attemptsAt: before) equals: { 1 }
]

{ #category : #helpers }
TesseraSendAgainTest >> waitsWhere: aReason answersFirst: anInteger [
	"The milliseconds between one delivery of a request and the next, where a home refuses the first anInteger for aReason and the caller always sends again."
	| before given |
	before := self answer: (TesseraResponse notAdmitted: aReason) times: anInteger.
	[ self on: root request: 'waits ' , aReason stock: 'widget' count: 3 ] on: TesseraUnavailable do: [ :e | e invokeRestart: #sendAgain ].
	given := (before request: #given) observation value.
	^ ((2 to: given size) collect: [ :i | (given at: i) last - (given at: i - 1) last ]) asArray
]

{ #category : #tests }
TesseraSendAgainTest >> testEachDeliveryWaitsLongerThanTheOneBefore [
	"Appendix A, Client retry: exponential backoff from 50 ms, also before the deliveries that the façade makes by itself; and none after BindingNotRetained, which says nothing of the home's load. That a wait is no longer than it should be is not asserted, since a busy machine makes every one longer."
	| began var waits |
	began := SystemClock monotonicMillis.
	SystemClock sleepMillis: 50.
	SystemClock monotonicMillis - began >= 40 ifFalse: [ ^ self skip: 'a virtual clock (manytalk test''s reference executor): sleeps take no time there' ].
	waits := self waitsWhere: #QueueFull answersFirst: 4.
	self assert: waits size equals: 4.
	waits with: #(50 100 200 400) do: [ :each :least | self assert: each >= least description: waits printString ].
	waits := self waitsWhere: #BindingNotRetained answersFirst: 12.
	self assert: waits size equals: 12.
	self assert: (waits inject: 0 into: [ :sum :each | sum + each ]) < 5000 description: 'twelve waits of a backoff take more than 15 s: ' , waits printString
]

{ #category : #helpers }
TesseraSendAgainTest >> openHomeOf: aHomeClass sessions: anInteger [
	"{ a new home of aHomeClass, that may hold anInteger recorded sessions open. the stand-in of its shop }, its route registered."
	| homeId configuration log home shop |
	homeId := (authority request: #createHome) observation value.
	configuration := (TesseraHomeConfiguration
		home: homeId
		timeline: timeline
		group: 'group-1' utf8Encoded
		root: #TesseraShopFixture
		classes: #(#TesseraShopFixture #TesseraItemFixture)
		serials: (authority request: #reserveOidsFor:incarnation: with: homeId with: 1) observation value
		manifest: (TesseraSha384 digestOf: 'tessera-requests-test' utf8Encoded)
		credential: (authority request: #credentialBytes) observation value
		floor: (authority request: #floorBytes) observation value) withOpenSessions: anInteger.
	log := (Actor spawn: TesseraLocalLog with: (ActorSpec build: [ :spec | spec name: 'tessera log'; arguments: 'group-1' utf8Encoded ])) reference.
	home := aHomeClass spawnWith: configuration log: log.
	shop := RemoteStandIn for: TesseraShopFixture oid: (home request: #open) observation value oid timeline: timeline.
	TesseraRouter register: home timeline: timeline home: homeId.
	^ { home. shop }
]

{ #category : #tests }
TesseraSendAgainTest >> testARequestPastTheOpenSessionsIsAdmittedOnceOneCloses [
	"LimitExceeded(openSessions) (§1.4, 'Open sessions'): the signal offers to send again, and the handler, which closes a session, does so."
	| shop other answer |
	shop := (self openHomeOf: TesseraHome sessions: 1) last.
	self on: shop request: 'first' stock: 'widget' count: 1.
	other := TesseraSession issuedBy: authority to: 'caller-B' utf8Encoded.
	answer := [ Tessera atomicOn: shop requestId: (other requestId: 'r') send: #stock:count: withArguments: { 'widget'. 2 } ] on: TesseraUnavailable do: [ :e |
		self assert: e messageText equals: 'not admitted: LimitExceeded(openSessions)'.
		self assert: e canSendAgain.
		Tessera closeSession: session at: shop.
		e invokeRestart: #sendAgain ].
	self assert: answer equals: 3
]

{ #category : #tests }
TesseraSendAgainTest >> testARequestIsAdmittedOnceTheHomeMeetsTheCredentialOfItsSession [
	"SessionUnverified (§1.4, 'The refusal'): the home has not met the credential that signed the session's statement. The signal offers to send again; the home meets the credential, and the same request, with the same statement, is admitted."
	| opened home stranger answer |
	opened := self openHomeOf: TesseraToldHomeFixture sessions: 9.
	home := opened first.
	stranger := (((Actor spawn: TesseraAuthority with: (ActorSpec build: [ :spec | spec name: 'another authority'; arguments: 'another-deployment' utf8Encoded ])) reference) request: #credentialBytes) observation value.
	(home request: #meet: with: stranger) observation value.
	answer := [ self on: opened last request: 'r1' stock: 'widget' count: 3 ] on: TesseraUnavailable do: [ :e |
		self assert: e messageText equals: 'not admitted: SessionUnverified'.
		self assert: e canSendAgain.
		(home request: #meet: with: (authority request: #credentialBytes) observation value) observation value.
		e invokeRestart: #sendAgain ].
	self assert: answer equals: 3
]

{ #category : #tests }
TesseraSendAgainTest >> testOnceItsHandlerHasEndedNothingCanBeSentAgain [
	| kept |
	self answer: TesseraResponse outcomeUnknown times: 1.
	kept := [ self on: root request: 'r1' stock: 'widget' count: 3 ] on: TesseraUnavailable do: [ :e | e return: e ].
	self assert: kept class equals: TesseraUnavailable.
	self deny: kept canSendAgain
]

{ #category : #tests }
TesseraSendAgainTest >> testInAnotherProcessNothingIsOfferedAndAPlanReachesIt [
	"Who waits for a future hears of the lost answer when the process that asked has ended; an answer plan decides there."
	| shop id |
	shop := root.
	id := session requestId: 'r1'.
	self answer: TesseraResponse outcomeUnknown times: 3.
	self assert: (self offerOf: [ [ Tessera atomicOn: shop requestId: id send: #stock:count: withArguments: { 'widget'. 6 } ] future value ]) last equals: false.
	self assert: ([ Tessera atomicOn: shop requestId: id send: #stock:count: withArguments: { 'widget'. 6 } ] futureAnswering: (AnswerPlan on: TesseraUnavailable choose: #sendAgain with: #() times: 2)) value equals: 6
]

{ #category : #tests }
TesseraSendAgainTest >> testAnEnsureBlockRunsOnceAndAHandlerMayReturn [
	"The restart stands around the signal alone: nothing between the handler and the request is left when it is chosen."
	| trace answer |
	self answer: TesseraResponse outcomeUnknown times: 2.
	trace := OrderedCollection new.
	answer := [ [ self on: root request: 'r1' stock: 'widget' count: 3 ] ensure: [ trace add: #ensured ] ] on: TesseraUnavailable do: [ :e |
		trace add: #heard.
		e invokeRestart: #sendAgain ].
	self assert: answer equals: 3.
	self assert: trace asArray equals: { #heard. #heard. #ensured }.
	self answer: TesseraResponse outcomeUnknown times: 1.
	self assert: ([ self on: root request: 'r2' stock: 'widget' count: 3 ] on: TesseraUnavailable do: [ :e | #given ]) equals: #given
]

{ #category : #tests }
TesseraSendAgainTest >> testInsideATransactionTheRefusalNamesTheMessageToTheHome [
	"A keyed request is an effect, refused before it is sent (Foundation §16.6): the text speaks of the request, not of the random numbers of a wait that never comes."
	| shop id text |
	shop := root.
	id := session requestId: 'r1'.
	text := Transaction atomic: [
		[ Tessera atomicOn: shop requestId: id send: #stock:count: withArguments: { 'widget'. 6 }. 'sent' ] on: TransactionEffectError do: [ :e | e return: e messageText ] ].
	self deny: (text includesSubstring: 'entropy') description: text.
	self assert: (text beginsWith: '#request:with: inside a transaction: ') description: text
]
