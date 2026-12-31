"A packet: the task it goes to or came from, its kind, a number and four more, and the next packet of its queue.
Ported from Packet.dlt of Sun's Strongtalk release: (c) 1995-1997 Sun Microsystems, Inc. (BSD; LICENSES.md)."
Class {
	#name : #RichardsPacket,
	#superclass : #RichardsObject,
	#instVars : [ #link, #identity, #kind, #datum, #data ],
	#category : 'Strongtalk-Richards'
}

{ #category : #initialization }
RichardsPacket >> link: aLink identity: anIdentity kind: aKind [
	link := aLink.
	identity := anIdentity.
	kind := aKind.
	datum := 1.
	data := Array new: 4 withAll: 0
]

{ #category : #accessing }
RichardsPacket >> data [
	^ data
]

{ #category : #accessing }
RichardsPacket >> datum [
	^ datum
]

{ #category : #accessing }
RichardsPacket >> datum: someData [
	datum := someData
]

{ #category : #accessing }
RichardsPacket >> identity [
	^ identity
]

{ #category : #accessing }
RichardsPacket >> identity: anIdentity [
	identity := anIdentity
]

{ #category : #accessing }
RichardsPacket >> kind [
	^ kind
]

{ #category : #accessing }
RichardsPacket >> link [
	^ link
]

{ #category : #accessing }
RichardsPacket >> link: aWorkQueue [
	link := aWorkQueue
]
