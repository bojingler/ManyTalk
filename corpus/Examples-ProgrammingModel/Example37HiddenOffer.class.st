"Example 37 of spec §33.6: an offerable restart hidden from an offer by an inner local restart with the
same name, and offered again once the inner extent has ended (§19.12.3).

	[ | entry |
	entry := [ aText isEmpty ifTrue: [ Error signal: 'nothing to read' ]. aText asNumber ]
		withRestart: #useValue
		do: [ :given | given * scale ].
	entry < 0 ifTrue: [ Error signal: 'a negative amount' ].
	entry ]
		withRestart: #useValue
		offering: { #amount -> #scalar }
		report: 'Use another amount'
		do: [ :amount | amount ]

The transaction that reads an amount has two restarts named #useValue. The outer one declares its
parameter, so the failure of the transaction may offer it to the outside. The inner one is an affair of
the reading: it scales what it is given. A handler in the transaction that names #useValue while the text
is read reaches the inner one, so the outside is not offered the name: it would mean the outer restart
and get neither. Once the reading is done, the name is the outer restart's again. A program that wants
its restart on offer all the time gives it a name of its own. See
docs/understand/programming-model/37-hidden-offer.md."
Class {
	#name : #Example37HiddenOffer,
	#superclass : #TestCase,
	#category : 'Examples-ProgrammingModel'
}

{ #category : #examples }
Example37HiddenOffer >> read: aText scale: scale [
	"The amount that aText says."
	^ Transaction atomic: [
		[ | entry |
		entry := [ aText isEmpty ifTrue: [ Error signal: 'nothing to read' ]. aText asNumber ]
			withRestart: #useValue
			do: [ :given | given * scale ].
		entry < 0 ifTrue: [ Error signal: 'a negative amount' ].
		entry ]
			withRestart: #useValue
			offering: { #amount -> #scalar }
			report: 'Use another amount'
			do: [ :amount | amount ] ]
]

{ #category : #examples }
Example37HiddenOffer >> failureFor: aText [
	^ [ self read: aText scale: 100 ] on: Error do: [ :failure | failure return: failure ]
]

{ #category : #examples }
Example37HiddenOffer >> testTheInnerRestartHidesTheName [
	<conforms: 'E-33.6-37'>
	| var failure offered |
	self assert: 5 equals: (self read: '5' scale: 100).
	failure := self failureFor: ''.
	self assert: 'nothing to read' equals: failure messageText.
	self assert: failure lapsedOffer isNil.
	failure := self failureFor: '-5'.
	self assert: 'a negative amount' equals: failure messageText.
	offered := failure lapsedOffer restarts at: 1.
	self assert: #useValue equals: offered name.
	self assert: 'Use another amount' equals: offered reportText.
	self assert: #(#(amount scalar)) equals: offered parameters
]
