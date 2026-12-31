"A task: its number, its priority, the packets that wait for it and the data it works with. A subclass says what it
does with a packet.
Ported from TaskControlBlock.dlt of Sun's Strongtalk release: (c) 1995-1997 Sun Microsystems, Inc. (BSD;
LICENSES.md)."
Class {
	#name : #RichardsTaskControlBlock,
	#superclass : #RichardsTaskState,
	#instVars : [ #link, #identity, #priority, #input, #handle ],
	#category : 'Strongtalk-Richards'
}

{ #category : #initialization }
RichardsTaskControlBlock >> link: aLink identity: anIdentity priority: aPriority initialWorkQueue: aWorkQueue initialState: aTaskState privateData: aDataRecord [
	link := aLink.
	identity := anIdentity.
	priority := aPriority.
	input := aWorkQueue.
	packetPending := aTaskState isPacketPending.
	taskWaiting := aTaskState isTaskWaiting.
	taskHolding := aTaskState isTaskHolding.
	handle := aDataRecord
]

{ #category : #accessing }
RichardsTaskControlBlock >> identity [
	^ identity
]

{ #category : #accessing }
RichardsTaskControlBlock >> link [
	^ link
]

{ #category : #accessing }
RichardsTaskControlBlock >> priority [
	^ priority
]

{ #category : #scheduling }
RichardsTaskControlBlock >> addInput: packet checkPriority: oldTask [
	"Answer the task to run next: me, if I had nothing to do and am more important than oldTask."
	NoWork == input
		ifTrue: [
			input := packet.
			packetPending := true.
			priority > oldTask priority ifTrue: [ ^ self ] ]
		ifFalse: [ input := self append: packet head: input ].
	^ oldTask
]

{ #category : #scheduling }
RichardsTaskControlBlock >> doTask: work data: data [
	"Handle work, a packet or NoWork. Answer the task to run next."
	^ self subclassResponsibility
]

{ #category : #scheduling }
RichardsTaskControlBlock >> runTask [
	| var message |
	self isWaitingWithPacket
		ifTrue: [
			message := input.
			input := message link.
			NoWork == input
				ifTrue: [ self running ]
				ifFalse: [ self packetPending ] ]
		ifFalse: [ message := NoWork ].
	^ self doTask: message data: handle
]
