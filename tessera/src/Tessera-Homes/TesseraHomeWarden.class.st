"I am the behaviour of the actor that a home reports to (TesseraHome class >> spawnWith:log:; ManyTalk's §15.4). I hear when a turn that the home was sent ended in the middle, by an error that nobody took, or because the kernel ended its process, which had run out of memory. No code of the home's ran at that turn's end: nobody told those who waited for it, nor that others wait in the queue. So I give the home a further turn (goOnAfterALostTurn). Such a turn may end so itself, where the next in the queue asks for as much. From the fourth in a row that does I wait before each, 10 ms at first, twice as long each time and 5 s at most: a heap that stays full ends every turn, and the home is not to go round in it. I pass each report on to the reporter that the home would have had, which writes it for the operator."
Class {
	#name : #TesseraHomeWarden,
	#superclass : #IdentityObject,
	#instVars : [ 'home', 'inARow' ],
	#category : 'Tessera-Homes'
}

{ #category : #'instance creation' }
TesseraHomeWarden class >> newActorBehaviour: anObjectOrNil [
	^ self new begin; yourself
]

{ #category : #reporting }
TesseraHomeWarden >> watch: aHomeReference [
	home := aHomeReference
]

{ #category : #reporting }
TesseraHomeWarden >> actorFailure: anActorFailureReport [
	"The turn of a one-way message to the home failed; or one was discarded, since the home is gone: it takes no further turn, and mine would be discarded and reported in the same way, for ever."
	Actor defaultReporter ifNotNil: [ :reporter | reporter send: #actorFailure: with: anActorFailureReport ].
	anActorFailureReport isFailed ifFalse: [ ^ self ].
	inARow := anActorFailureReport selector == #goOnAfterALostTurn ifTrue: [ inARow + 1 ] ifFalse: [ 0 ].
	inARow > 3 ifTrue: [ SystemClock sleepMillis: ((10 bitShift: (inARow - 4 min: 9)) min: 5000) ].
	home isNil ifTrue: [ ^ self ].
	"A home that is gone needs none, and one whose mailbox is full has turns to come."
	[ home send: #goOnAfterALostTurn ] on: Error do: [ :e | e return: nil ]
]

{ #category : #initialization }
TesseraHomeWarden >> begin [
	inARow := 0
]
