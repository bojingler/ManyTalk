"The task that runs when no other can: ten thousand times it releases one of the two devices.
Ported from IdleTask.dlt of Sun's Strongtalk release: (c) 1995-1997 Sun Microsystems, Inc. (BSD; LICENSES.md)."
Class {
	#name : #RichardsIdleTask,
	#superclass : #RichardsTaskControlBlock,
	#category : 'Strongtalk-Richards'
}

{ #category : #scheduling }
RichardsIdleTask >> doTask: work data: data [
	data count: data count - 1.
	^ 0 = data count
		ifTrue: [ TheBench holdSelf ]
		ifFalse: [
			0 = (data control bitAnd: 1)
				ifTrue: [
					data control: data control // 2.
					TheBench release: DeviceA ]
				ifFalse: [
					data control: (data control // 2 bitXor: 53256).
					TheBench release: DeviceB ] ]
]
