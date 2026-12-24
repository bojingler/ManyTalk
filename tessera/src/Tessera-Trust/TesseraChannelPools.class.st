"I count the secure channels that one machine has open, in the two pools of TESSERA §6.5.4 ('Open channels'; Appendix A), which do not draw on each other: channels whose peer acts as a caller, and channels whose peer acts in any other role, so that callers at their bound keep no restarted voter from its group. admit: takes a place for a channel whose peer has just proved its role, or answers false where that pool is full, on which the machine closes the connection before it accepts a message; leave: gives the place back. The role is the one the channel's context names (TesseraChannel isWithCaller)."
Class {
	#name : #TesseraChannelPools,
	#superclass : #IdentityObject,
	#instVars : [ 'callersBound', 'othersBound', 'callers', 'others' ],
	#category : 'Tessera-Trust'
}

{ #category : #'instance creation' }
TesseraChannelPools class >> callers: aCount others: anotherCount [
	"Pools of other bounds, as a gate run may scale them and report it (Appendix A)."
	^ self basicNew setCallers: aCount others: anotherCount
]

{ #category : #'instance creation' }
TesseraChannelPools class >> new [
	"Pools of the profile's bounds."
	^ self callers: TesseraProfile callerChannelsBound others: TesseraProfile otherChannelsBound
]

{ #category : #counting }
TesseraChannelPools >> admit: aChannel [
	"Whether aChannel has a place in its pool, taken with the answer."
	aChannel isWithCaller ifTrue: [
		callers >= callersBound ifTrue: [ ^ false ].
		callers := callers + 1.
		^ true ].
	others >= othersBound ifTrue: [ ^ false ].
	others := others + 1.
	^ true
]

{ #category : #accessing }
TesseraChannelPools >> callers [
	"How many channels with callers are open."
	^ callers
]

{ #category : #counting }
TesseraChannelPools >> leave: aChannel [
	"aChannel, which I admitted, has closed."
	aChannel isWithCaller ifTrue: [ callers := callers - 1 ] ifFalse: [ others := others - 1 ]
]

{ #category : #accessing }
TesseraChannelPools >> others [
	"How many channels with peers in other roles are open."
	^ others
]

{ #category : #initialization }
TesseraChannelPools >> setCallers: aCount others: anotherCount [
	callersBound := aCount.
	othersBound := anotherCount.
	callers := 0.
	others := 0
]
