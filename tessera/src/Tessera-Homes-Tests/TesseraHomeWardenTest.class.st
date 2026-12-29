"What a home's warden does on what is reported to it (TesseraHomeWarden), the home replaced by an actor that counts (TesseraTurnCounter). What the home does with the turn is TesseraLostTurnTest's to show."
Class {
	#name : #TesseraHomeWardenTest,
	#superclass : #TestCase,
	#category : 'Tessera-Homes-Tests'
}

{ #category : #helpers }
TesseraHomeWardenTest >> counterFailing: anInteger reportingTo: aWarden [
	"The control of a counter that fails in its first anInteger further turns."
	^ Actor spawn: TesseraTurnCounter with: (ActorSpec build: [ :spec | spec name: 'turn counter'; reporter: aWarden; arguments: anInteger ])
]

{ #category : #helpers }
TesseraHomeWardenTest >> turnsOf: aCounter reaching: anInteger [
	"How many further turns aCounter was given, asked until they are anInteger or half a second is over."
	| var turns var left |
	left := 100.
	[ turns := (aCounter request: #turns) observation value.
	left := left - 1.
	turns < anInteger and: [ left > 0 ] ] whileTrue: [ SystemClock sleepMillis: 5 ].
	^ turns
]

{ #category : #tests }
TesseraHomeWardenTest >> testEachTurnThatFailsIsFollowedByAnother [
	"One failed turn, and six of the further ones fail too: a seventh follows, the last three after pauses of 10, 20 and 40 ms."
	| warden counter |
	warden := (Actor spawn: TesseraHomeWarden) reference.
	counter := (self counterFailing: 6 reportingTo: warden) reference.
	warden send: #watch: with: counter.
	counter send: #fail.
	self assert: (self turnsOf: counter reaching: 7) equals: 7
]

{ #category : #tests }
TesseraHomeWardenTest >> testAHomeThatIsGoneIsGivenNoTurn [
	"A message that waits when its actor is closed is discarded and reported. The warden gives no turn for it, here to the actor that it watches in the other's place. A turn for one that has closed itself is no failure of the warden's: it hears the next report."
	| warden watched gone |
	warden := (Actor spawn: TesseraHomeWarden) reference.
	watched := (self counterFailing: 0 reportingTo: warden) reference.
	warden send: #watch: with: watched.
	gone := self counterFailing: 0 reportingTo: warden.
	gone reference send: #nap.
	gone reference send: #fail.
	gone close.
	watched send: #fail.
	self assert: (self turnsOf: watched reaching: 1) equals: 1.
	self assert: (self turnsOf: watched reaching: 2) = 1 description: 'for its own failed turn alone'.
	warden send: #watch: with: gone reference.
	watched send: #fail.
	warden send: #watch: with: watched.
	watched send: #fail.
	self assert: (self turnsOf: watched reaching: 2) >= 2 description: 'the warden goes on'
]
