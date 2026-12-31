"What the idle task works with: the bits that choose a device, and how often it still runs.
Ported from IdleTaskDataRecord.dlt of Sun's Strongtalk release: (c) 1995-1997 Sun Microsystems, Inc. (BSD;
LICENSES.md)."
Class {
	#name : #RichardsIdleTaskDataRecord,
	#superclass : #RichardsObject,
	#instVars : [ #control, #count ],
	#category : 'Strongtalk-Richards'
}

{ #category : #initialization }
RichardsIdleTaskDataRecord >> initialize [
	control := 1.
	count := 10000
]

{ #category : #accessing }
RichardsIdleTaskDataRecord >> control [
	^ control
]

{ #category : #accessing }
RichardsIdleTaskDataRecord >> control: aNumber [
	control := aNumber
]

{ #category : #accessing }
RichardsIdleTaskDataRecord >> count [
	^ count
]

{ #category : #accessing }
RichardsIdleTaskDataRecord >> count: aCount [
	count := aCount
]
