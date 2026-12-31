"What the worker works with: the handler of its last packet, and its last letter.
Ported from WorkerTaskDataRecord.dlt of Sun's Strongtalk release: (c) 1995-1997 Sun Microsystems, Inc. (BSD;
LICENSES.md)."
Class {
	#name : #RichardsWorkerTaskDataRecord,
	#superclass : #RichardsObject,
	#instVars : [ #destination, #count ],
	#category : 'Strongtalk-Richards'
}

{ #category : #initialization }
RichardsWorkerTaskDataRecord >> initialize [
	destination := HandlerA.
	count := 0
]

{ #category : #accessing }
RichardsWorkerTaskDataRecord >> count [
	^ count
]

{ #category : #accessing }
RichardsWorkerTaskDataRecord >> count: aCount [
	count := aCount
]

{ #category : #accessing }
RichardsWorkerTaskDataRecord >> destination [
	^ destination
]

{ #category : #accessing }
RichardsWorkerTaskDataRecord >> destination: aHandler [
	destination := aHandler
]
