"What a device works with: the packet it keeps.
Ported from DeviceTaskDataRecord.dlt of Sun's Strongtalk release: (c) 1995-1997 Sun Microsystems, Inc. (BSD;
LICENSES.md)."
Class {
	#name : #RichardsDeviceTaskDataRecord,
	#superclass : #RichardsObject,
	#instVars : [ #pending ],
	#category : 'Strongtalk-Richards'
}

{ #category : #initialization }
RichardsDeviceTaskDataRecord >> initialize [
	pending := NoWork
]

{ #category : #accessing }
RichardsDeviceTaskDataRecord >> pending [
	^ pending
]

{ #category : #accessing }
RichardsDeviceTaskDataRecord >> pending: packet [
	pending := packet
]
