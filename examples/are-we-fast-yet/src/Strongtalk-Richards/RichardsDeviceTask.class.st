"A device: it keeps a packet for a while, and sends it back.
Ported from DeviceTask.dlt of Sun's Strongtalk release: (c) 1995-1997 Sun Microsystems, Inc. (BSD; LICENSES.md)."
Class {
	#name : #RichardsDeviceTask,
	#superclass : #RichardsTaskControlBlock,
	#category : 'Strongtalk-Richards'
}

{ #category : #scheduling }
RichardsDeviceTask >> doTask: work data: data [
	| var functionWork |
	functionWork := work.
	^ NoWork == functionWork
		ifTrue: [
			functionWork := data pending.
			NoWork == functionWork
				ifTrue: [ TheBench wait ]
				ifFalse: [
					data pending: NoWork.
					TheBench queuePacket: functionWork ] ]
		ifFalse: [
			data pending: functionWork.
			TheBench tracing ifTrue: [ TheBench trace: functionWork datum ].
			TheBench holdSelf ]
]
