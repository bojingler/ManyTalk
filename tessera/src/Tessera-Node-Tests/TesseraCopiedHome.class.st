"I am a replica that TesseraFloorFaultsTest has start again from a copy of its home, and that says what it trusts."
Class {
	#name : #TesseraCopiedHome,
	#superclass : #TesseraHome,
	#category : 'Tessera-Node-Tests'
}

{ #category : #requests }
TesseraCopiedHome >> applied [
	^ appliedIndex
]

{ #category : #requests }
TesseraCopiedHome >> beginAgainFrom: someBytes [
	"What I do once my voter's log was compacted beyond me (applyThrough:): I install the copy; how far I am then."
	log := TesseraCopiedPort new copy: someBytes; yourself.
	self applyThrough: 1000000.
	^ appliedIndex
]

{ #category : #requests }
TesseraCopiedHome >> contentBytes [
	^ TesseraTce encode: self checkpointContent
]

{ #category : #requests }
TesseraCopiedHome >> toldOf: someNews [
	"trustIs: over a port on which nobody waits; the floor I hold then."
	| kept |
	kept := log.
	log := TesseraCopiedPort new copy: nil; yourself.
	self trustIs: someNews.
	log := kept.
	^ self trusted
]

{ #category : #requests }
TesseraCopiedHome >> trusted [
	^ { floor sequence. floor epoch } asReadOnlyCopy
]

{ #category : #requests }
TesseraCopiedHome >> verifies: someBytes [
	"Whether I take that statement of a session's issuance."
	^ (self verifiedStatement: someBytes type: 1) notNil
]
