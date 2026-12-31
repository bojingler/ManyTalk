"A handler: it passes the numbers of a work packet to its device, one in each packet that came from there.
Ported from HandlerTask.dlt of Sun's Strongtalk release: (c) 1995-1997 Sun Microsystems, Inc. (BSD; LICENSES.md)."
Class {
	#name : #RichardsHandlerTask,
	#superclass : #RichardsTaskControlBlock,
	#category : 'Strongtalk-Richards'
}

{ #category : #scheduling }
RichardsHandlerTask >> doTask: work data: data [
	| workPacket |
	NoWork == work ifFalse: [
		WorkPacketKind == work kind
			ifTrue: [ data workInAdd: work ]
			ifFalse: [ data deviceInAdd: work ] ].
	workPacket := data workIn.
	^ NoWork == workPacket
		ifTrue: [ TheBench wait ]
		ifFalse: [
			| count |
			count := workPacket datum.
			count > 4
				ifTrue: [
					data workIn: workPacket link.
					TheBench queuePacket: workPacket ]
				ifFalse: [
					| devicePacket |
					devicePacket := data deviceIn.
					NoWork == devicePacket
						ifTrue: [ TheBench wait ]
						ifFalse: [
							data deviceIn: devicePacket link.
							devicePacket datum: (workPacket data at: count).
							workPacket datum: count + 1.
							TheBench queuePacket: devicePacket ] ] ]
]
