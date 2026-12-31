"What a task is doing: a packet waits for it, it waits for a packet, it is held.
Ported from TaskState.dlt of Sun's Strongtalk release: (c) 1995-1997 Sun Microsystems, Inc. (BSD; LICENSES.md)."
Class {
	#name : #RichardsTaskState,
	#superclass : #RichardsObject,
	#instVars : [ #packetPending, #taskWaiting, #taskHolding ],
	#category : 'Strongtalk-Richards'
}

{ #category : #'instance creation' }
RichardsTaskState class >> packetPending [
	^ self new packetPending
]

{ #category : #'instance creation' }
RichardsTaskState class >> running [
	^ self new running
]

{ #category : #'instance creation' }
RichardsTaskState class >> waiting [
	^ self new waiting
]

{ #category : #'instance creation' }
RichardsTaskState class >> waitingWithPacket [
	^ self new waitingWithPacket
]

{ #category : #initialization }
RichardsTaskState >> packetPending [
	packetPending := true.
	taskWaiting := false.
	taskHolding := false
]

{ #category : #initialization }
RichardsTaskState >> running [
	packetPending := taskWaiting := taskHolding := false
]

{ #category : #initialization }
RichardsTaskState >> waiting [
	packetPending := taskHolding := false.
	taskWaiting := true
]

{ #category : #initialization }
RichardsTaskState >> waitingWithPacket [
	taskHolding := false.
	taskWaiting := packetPending := true
]

{ #category : #accessing }
RichardsTaskState >> isPacketPending [
	^ packetPending
]

{ #category : #accessing }
RichardsTaskState >> isTaskHolding [
	^ taskHolding
]

{ #category : #accessing }
RichardsTaskState >> isTaskWaiting [
	^ taskWaiting
]

{ #category : #accessing }
RichardsTaskState >> taskHolding: aBoolean [
	taskHolding := aBoolean
]

{ #category : #accessing }
RichardsTaskState >> taskWaiting: aBoolean [
	taskWaiting := aBoolean
]

{ #category : #testing }
RichardsTaskState >> isTaskHoldingOrWaiting [
	^ taskHolding or: [ packetPending not and: [ taskWaiting ] ]
]

{ #category : #testing }
RichardsTaskState >> isWaitingWithPacket [
	^ packetPending and: [ taskWaiting and: [ taskHolding not ] ]
]
