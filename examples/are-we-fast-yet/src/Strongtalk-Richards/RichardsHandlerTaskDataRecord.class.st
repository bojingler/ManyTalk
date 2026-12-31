"What a handler works with: the packets from the worker, and those from its device.
Ported from HandlerTaskDataRecord.dlt of Sun's Strongtalk release: (c) 1995-1997 Sun Microsystems, Inc. (BSD;
LICENSES.md)."
Class {
	#name : #RichardsHandlerTaskDataRecord,
	#superclass : #RichardsObject,
	#instVars : [ #workIn, #deviceIn ],
	#category : 'Strongtalk-Richards'
}

{ #category : #initialization }
RichardsHandlerTaskDataRecord >> initialize [
	workIn := deviceIn := NoWork
]

{ #category : #accessing }
RichardsHandlerTaskDataRecord >> deviceIn [
	^ deviceIn
]

{ #category : #accessing }
RichardsHandlerTaskDataRecord >> deviceIn: aPacket [
	deviceIn := aPacket
]

{ #category : #accessing }
RichardsHandlerTaskDataRecord >> deviceInAdd: packet [
	deviceIn := self append: packet head: deviceIn
]

{ #category : #accessing }
RichardsHandlerTaskDataRecord >> workIn [
	^ workIn
]

{ #category : #accessing }
RichardsHandlerTaskDataRecord >> workIn: aWorkQueue [
	workIn := aWorkQueue
]

{ #category : #accessing }
RichardsHandlerTaskDataRecord >> workInAdd: packet [
	workIn := self append: packet head: workIn
]
