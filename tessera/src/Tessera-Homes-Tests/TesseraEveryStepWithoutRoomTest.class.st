"The search of TesseraEveryStepTest where the log has no room for what is proposed at the contact: it is refused before anything was written, and the home goes on."
Class {
	#name : #TesseraEveryStepWithoutRoomTest,
	#superclass : #TesseraEveryStepTest,
	#category : 'Tessera-Homes-Tests'
}

{ #category : #accessing }
TesseraEveryStepWithoutRoomTest class >> testSelectors [
	"The cases of TesseraEveryStepTest, and mine."
	^ TesseraEveryStepTest testSelectors , super testSelectors
]

{ #category : #running }
TesseraEveryStepWithoutRoomTest >> kinds [
	^ #(#full)
]

{ #category : #tests }
TesseraEveryStepWithoutRoomTest >> testAProposalWithoutRoomLeavesTheHomeReady [
	"Nothing was written, so the home is ready still: it does not commit a block again, for which there would be no room either."
	| var blocks var hit var at |
	blocks := 0.
	at := 0.
	hit := ''.
	[ hit asString beginsWith: 'propose:' ] whileFalse: [
		at := at + 1.
		hit := self
		run: #full
		at: at
		from: [ self stocked ]
		before: [ #() ]
		turns: [
			blocks := self loggedBlocks size.
			{ self reserve: 't' } ]
		others: [ #() ] ].
	self assert: self loggedBlocks size equals: blocks
]
