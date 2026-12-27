"I am the connections of a machine that has 4 places for connections that have not opened, where the profile has 64 (TESSERA §7.10, Appendix A, 'Channels and pending connections': a gate run may scale the count and reports it). The rule is one for a process (NetListener pendingPlaces:deadlineMillis:), so in a test every machine that listens has me."
Class {
	#name : #TesseraFewPlaces,
	#superclass : #TesseraConnections,
	#category : 'Tessera-Node-Tests'
}

{ #category : #accessing }
TesseraFewPlaces class >> places [
	^ 4
]

{ #category : #'making and accepting' }
TesseraFewPlaces class >> hold: aListener [
	"Hold aListener to my places. The profile's rule may still stand from an earlier test of the process: for a connection that was accepted and never opened, until the pool closes it at its deadline, so I wait for twice as long; and for a listener that nobody closed, for ever. Which of the two it was I cannot tell, and say so."
	| limit |
	limit := SystemClock monotonicMillis + (TesseraProfile openingDeadlineMicros // 1000 * 2).
	[ [ aListener pendingPlaces: self places deadlineMillis: TesseraProfile openingDeadlineMicros // 1000. true ]
		on: NetError
		do: [ :e |
			SystemClock monotonicMillis > limit ifTrue: [ ^ Error signal: 'another rule on pending connections has stood in this process for ' , (TesseraProfile openingDeadlineMicros // 1000 * 2) printString , ' ms, by a listener that an earlier test left open or a connection that is neither opened nor closed: ' , e messageText ].
			e return: false ] ] whileFalse: [ SystemClock sleepMillis: 20 ]
]

{ #category : #'making and accepting' }
TesseraFewPlaces >> listenOn: aPort admitting: aBlock whenOpen: anotherBlock desk: aDesk [
	"super, with my places; the deadline is the profile's."
	| listener |
	listener := self class listenerAt: aPort.
	[ self class hold: listener ] ifCurtailed: [ listener close ].
	doors addLast: { listener. aBlock. anotherBlock. aDesk }.
	^ listener port
]
