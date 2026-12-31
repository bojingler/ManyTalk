"What the objects of Richards have in common: the numbers of the tasks and of the kinds of packets, and queues of
packets. NoWork and NoTask are nil. TheBench is the scheduler that runs, one for each process.
Ported from RBObject.dlt of Sun's Strongtalk release: (c) 1995-1997 Sun Microsystems, Inc. (BSD; LICENSES.md)."
Class {
	#name : #RichardsObject,
	#superclass : #IdentityObject,
	#classVars : [ 'DeviceA', 'DeviceB', 'DevicePacketKind', 'HandlerA', 'HandlerB', 'Idler', 'NoTask', 'NoWork', 'Worker', 'WorkPacketKind', 'local TheBench' ],
	#category : 'Strongtalk-Richards'
}

{ #category : #'class initialization' }
RichardsObject class >> initialize [
	DeviceA := 5.
	DeviceB := 6.
	DevicePacketKind := 1.
	HandlerA := 3.
	HandlerB := 4.
	Idler := 1.
	NoWork := nil.
	NoTask := nil.
	Worker := 2.
	WorkPacketKind := 2
]

{ #category : #'class initialization' }
RichardsObject class >> bench: aScheduler [
	TheBench := aScheduler
]

{ #category : #queueing }
RichardsObject >> append: packet head: queueHead [
	"Answer the queue that begins with queueHead, packet at its end."
	| var mouse var link |
	packet link: NoWork.
	NoWork == queueHead ifTrue: [ ^ packet ].
	mouse := queueHead.
	link := mouse link.
	[ NoWork == link ] whileFalse: [
		mouse := link.
		link := mouse link ].
	mouse link: packet.
	^ queueHead
]
