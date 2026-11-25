"I am what a home's replica is started with (TESSERA §1.1.2, §6.4.1): its home ID and timeline, the identity of its group's log, the name of its root object's class and the names of the classes its objects may have (a class is no value, so it is named, ADR-T01 B), the block of serials the identity authority reserved for it and the block of its effect IDs (§6.4.1: ""Effect IDs come from durable non-reusing reservations""; none when not given, so that effect-producing work is not admitted, AllocationExhausted), the code manifest identity its receipts name (§1.1.6), and the identity authority's credential and floor, as signed bytes, under which it verifies a statement of a session's issuance (§1.4, §6.5.5)."
Class {
	#name : #TesseraHomeConfiguration,
	#superclass : #ValueObject,
	#kind : #value,
	#fields : [ #home, #timeline, #group, #rootClass, #classNames, #lowSerial, #highSerial, #lowEffect, #highEffect, #manifest, #credential, #floor ],
	#equalityKey : [ #home, #timeline, #group, #rootClass, #classNames, #lowSerial, #highSerial, #lowEffect, #highEffect, #manifest, #credential, #floor ],
	#category : 'Tessera-Homes'
}

{ #category : #'instance creation' }
TesseraHomeConfiguration class >> home: aHome timeline: aTimeline group: aGroup root: aClassName classes: someClassNames serials: aRange manifest: someBytes credential: credentialBytes floor: floorBytes [
	"A home without effect IDs: effect-producing work is not admitted (AllocationExhausted, §6.4.1)."
	^ self home: aHome timeline: aTimeline group: aGroup root: aClassName classes: someClassNames serials: aRange effects: #(1 0) manifest: someBytes credential: credentialBytes floor: floorBytes
]

{ #category : #accessing }
TesseraHomeConfiguration >> classNames [
	^ classNames
]

{ #category : #accessing }
TesseraHomeConfiguration >> credential [
	^ credential
]

{ #category : #accessing }
TesseraHomeConfiguration >> floor [
	^ floor
]

{ #category : #accessing }
TesseraHomeConfiguration >> group [
	^ group
]

{ #category : #accessing }
TesseraHomeConfiguration >> highSerial [
	^ highSerial
]

{ #category : #accessing }
TesseraHomeConfiguration >> home [
	^ home
]

{ #category : #accessing }
TesseraHomeConfiguration >> lowSerial [
	^ lowSerial
]

{ #category : #accessing }
TesseraHomeConfiguration >> manifest [
	^ manifest
]

{ #category : #accessing }
TesseraHomeConfiguration >> rootClass [
	^ rootClass
]

{ #category : #accessing }
TesseraHomeConfiguration >> timeline [
	^ timeline
]

{ #category : #'instance creation' }
TesseraHomeConfiguration class >> home: aHome timeline: aTimeline group: aGroup root: aClassName classes: someClassNames serials: aRange effects: anEffectRange manifest: someBytes credential: credentialBytes floor: floorBytes [
	"aRange and anEffectRange are { low. high }, as the authority's reservations answer them."
	^ self basicNew
		setHome: aHome timeline: aTimeline group: aGroup root: aClassName classes: someClassNames asArray asReadOnlyCopy serials: aRange effects: anEffectRange manifest: someBytes credential: credentialBytes floor: floorBytes;
		complete
]

{ #category : #accessing }
TesseraHomeConfiguration >> highEffect [
	^ highEffect
]

{ #category : #accessing }
TesseraHomeConfiguration >> lowEffect [
	^ lowEffect
]

{ #category : #initialization }
TesseraHomeConfiguration >> setHome: aHome timeline: aTimeline group: aGroup root: aClassName classes: someClassNames serials: aRange effects: anEffectRange manifest: someBytes credential: credentialBytes floor: floorBytes [
	home := aHome.
	timeline := aTimeline.
	group := aGroup.
	rootClass := aClassName.
	classNames := someClassNames.
	lowSerial := aRange first.
	highSerial := aRange last.
	lowEffect := anEffectRange first.
	highEffect := anEffectRange last.
	manifest := someBytes.
	credential := credentialBytes.
	floor := floorBytes
]
