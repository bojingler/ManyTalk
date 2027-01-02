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

{ #category : #'instance creation' }
TesseraChannelPools class >> within: aLimitOrNil [
	"Pools for a process that may have aLimitOrNil files and connections open (callersWithin:)."
	^ self callers: (self callersWithin: aLimitOrNil) others: TesseraProfile otherChannelsBound
]

{ #category : #bounds }
TesseraChannelPools class >> callersWithin: aLimitOrNil [
	"How many channels with callers a process takes that may have aLimitOrNil files and connections open, nil where the system sets no limit: what is left of them beside the process's own, and never more than the profile's bound."
	^ aLimitOrNil isNil
		ifTrue: [ TesseraProfile callerChannelsBound ]
		ifFalse: [ (aLimitOrNil - self besideCallers min: TesseraProfile callerChannelsBound) max: 0 ]
]

{ #category : #bounds }
TesseraChannelPools class >> besideCallers [
	"How many files and connections a process keeps for itself: 64 for its files, as many as ManyTalk's own server sets aside (mt_net's RESERVED_DESCRIPTORS), one for each pending connection and one for each channel with another role. Were callers to have them, a node could not open its own log, and would end. ManyTalk's server lets a quarter of the rest wait for their requests, because a browser opens connections that it may never use; here a pending connection has a place of its own, and a caller's channel is what the rest is for."
	^ 64 + TesseraProfile pendingConnectionsBound + TesseraProfile otherChannelsBound
]

{ #category : #bounds }
TesseraChannelPools class >> leastCallers [
	"Fewer callers than this, and a process does not start: it would run, and hardly anybody would be served."
	^ 16
]

{ #category : #bounds }
TesseraChannelPools class >> check: aLimitOrNil callers: aCountOrNil [
	"An error where a process that may have aLimitOrNil files and connections open has no places for aCountOrNil callers beside its own, or for leastCallers where nobody told how many. Asked as a process starts, so that it says what it needs in place of running and serving nobody."
	| needed |
	needed := self besideCallers + (aCountOrNil ifNil: [ self leastCallers ]).
	(aLimitOrNil isNil or: [ aLimitOrNil >= needed ]) ifTrue: [ ^ self ].
	^ self error: 'this process may open ' , aLimitOrNil printString , ' files and connections and needs ' , needed printString , ', of them ' , self besideCallers printString , ' for itself and the others for callers. Allow it more, where the process is started (ulimit -n in a shell; for a service see deploying.md, Callers at a time): with ' , (self besideCallers + TesseraProfile callerChannelsBound) printString , ' it takes ' , TesseraProfile callerChannelsBound printString , ' callers'
]

{ #category : #bounds }
TesseraChannelPools class >> shortageWithin: aLimitOrNil [
	"What an operator has to know where the limit on open files allows fewer callers than the profile, in words, or nil where it does not."
	| callers |
	callers := self callersWithin: aLimitOrNil.
	^ callers = TesseraProfile callerChannelsBound
		ifTrue: [ nil ]
		ifFalse: [ 'takes ' , callers printString , ' callers at a time, for it may open ' , aLimitOrNil printString , ' files and connections. ' , TesseraProfile callerChannelsBound printString , ' callers need ' , (TesseraProfile callerChannelsBound + self besideCallers) printString , ' (ulimit -n)' ]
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
