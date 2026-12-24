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
TesseraFewPlaces >> listenOn: aPort admitting: aBlock whenOpen: anotherBlock desk: aDesk [
	"super, with my places; the deadline is the profile's."
	| listener |
	listener := self class listenerAt: aPort.
	listener pendingPlaces: self class places deadlineMillis: TesseraProfile openingDeadlineMicros // 1000.
	doors addLast: { listener. aBlock. anotherBlock. aDesk }.
	^ listener port
]
