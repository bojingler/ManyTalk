"The worker: it writes the next four letters into a packet, and sends it to the handlers in turn.
Ported from WorkerTask.dlt of Sun's Strongtalk release: (c) 1995-1997 Sun Microsystems, Inc. (BSD; LICENSES.md)."
Class {
	#name : #RichardsWorkerTask,
	#superclass : #RichardsTaskControlBlock,
	#category : 'Strongtalk-Richards'
}

{ #category : #scheduling }
RichardsWorkerTask >> doTask: work data: data [
	^ NoWork == work
		ifTrue: [ TheBench wait ]
		ifFalse: [
			data destination: (HandlerA = data destination ifTrue: [ HandlerB ] ifFalse: [ HandlerA ]).
			work identity: data destination.
			work datum: 1.
			1 to: 4 do: [ :i |
				data count: data count + 1.
				data count > 26 ifTrue: [ data count: 1 ].
				work data at: i put: $A asInteger + data count - 1 ].
			TheBench queuePacket: work ]
]
