"I am the map of a level1 copy (ADR-T01 D.11, the decision T54; branch TESSERA): RemoteObject >>
level1Copy walks a resident's graph with me as deepCopy walks with RemoteDeepCopies (D180), and
RemoteStandIn >> level1Copy hands me to its class's route. I hold myself under myself as #level1,
the mark RemoteStandIn >> deepCopyIn: reads to keep a stand-in as itself, with no route asked, and
I defer nothing: a level1 copy copies the objects of the home and keeps every other as a stand-in."
Class {
	#name : #RemoteLevel1Copies,
	#superclass : #RemoteDeepCopies,
	#category : 'Kernel-Objects'
}

{ #category : #'instance creation' }
RemoteLevel1Copies class >> new [
	"A map marked as a level1 copy's: itself under itself as #level1. DeepCopies class >>
	deepCopyOf: makes each attempt's map with new."
	| copies |
	copies := super new.
	copies at: copies put: #level1.
	^ copies
]

{ #category : #hooks }
RemoteLevel1Copies >> defersStandIn: anObject [
	"Nothing: a stand-in the walk meets keeps itself (RemoteStandIn >> deepCopyIn:)."
	^ false
]

{ #category : #hooks }
RemoteLevel1Copies >> waitsForPlace: aCopy [
	"None: what a copy holds is in its place when the walk leaves it, stand-ins among it."
	^ false
]
