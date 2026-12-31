"I carry, in a simulated world whose group begins from a backup (TesseraWorld restore:homes:storages:at:quota:; TESSERA §6.4.3; TM9's slice 9d), what each machine does until its lineage is in service: it shows the identity authority every ten seconds that it runs on the storage confirmed for it (TesseraAuthority showStorage:of:in:; the approved formats, 7), and is answered with the authority's statement of the fences, which it hands to every home that it runs (TesseraHome fencesStated:). Once the statement says that the lineage is in service it shows nothing more; a machine that starts again begins afresh, since its homes may still need the word.

The traffic goes as events of its own: { #showStorage. node. incarnation } at the machine, { #storageShown. node. incarnation } at the authority after a network delay, { #fencesWord. node. incarnation. bytes } back at the machine after another, and { #fences. replica. incarnation. bytes } for each home. A refusal, or an authority that is down, is noted (log), and the next showing goes on; the fault { #withholdFences. aBoolean } loses every answer of the authority until it is taken back. The delays are the leases' (TesseraWorldLeases delay)."
Class {
	#name : #TesseraWorldRestoration,
	#superclass : #IdentityObject,
	#instVars : [ 'world', 'leases', 'storages', 'words', 'log', 'withholds' ],
	#category : 'Tessera-Simulation'
}

{ #category : #'instance creation' }
TesseraWorldRestoration class >> world: aWorld leases: someLeases storages: someStorages [
	"For aWorld, whose voters 1 to n run on someStorages, through the authority that someLeases ask."
	^ self new setWorld: aWorld leases: someLeases storages: someStorages
]

{ #category : #accessing }
TesseraWorldRestoration class >> showingTicks [
	"How long a machine waits before it shows its storage again: ten seconds, a sixth of the time for which the authority takes its word (TesseraProfile storageShownForMicros)."
	^ 10000
]

{ #category : #accessing }
TesseraWorldRestoration >> storageOf: aNode [
	^ storages at: aNode
]

{ #category : #accessing }
TesseraWorldRestoration >> log [
	"{ time. #shown. node }, { time. #refused. node. why } and { time. #inService. node }, in order, read-only."
	^ log asArray asReadOnlyCopy
]

{ #category : #running }
TesseraWorldRestoration >> boot: aNode [
	"The voter's machine starts: it holds no word of the authority, and asks for one."
	words removeKey: aNode ifAbsent: [ nil ].
	world schedule: { #showStorage. aNode. world incarnationOf: aNode } asReadOnlyCopy after: 0
]

{ #category : #running }
TesseraWorldRestoration >> spawned: aReplica [
	"A replica begins on its machine, and gets the word that the machine holds, if any."
	(words at: aReplica first ifAbsent: [ nil ]) ifNotNil: [ :word | self hand: word to: aReplica ]
]

{ #category : #running }
TesseraWorldRestoration >> hand: aWord to: aReplica [
	world schedule: { #fences. aReplica. world incarnationOf: aReplica first. aWord } asReadOnlyCopy after: 0
]

{ #category : #events }
TesseraWorldRestoration >> handle: anEvent [
	((world nodeAt: (anEvent at: 2)) notNil and: [ (world incarnationOf: (anEvent at: 2)) = (anEvent at: 3) ]) ifFalse: [ ^ self ].
	anEvent first = #showStorage ifTrue: [ ^ self showFrom: anEvent ].
	anEvent first = #storageShown ifTrue: [ ^ self shownBy: anEvent ].
	self wordArrives: anEvent
]

{ #category : #events }
TesseraWorldRestoration >> showFrom: anEvent [
	(self isInService: (anEvent at: 2)) ifTrue: [ ^ self ].
	world schedule: { #storageShown. anEvent at: 2. anEvent at: 3 } asReadOnlyCopy after: leases delay.
	world schedule: anEvent after: self class showingTicks
]

{ #category : #events }
TesseraWorldRestoration >> shownBy: anEvent [
	| node word |
	node := anEvent at: 2.
	word := [
		leases ask: #advanceTo: with: { leases reading }.
		leases ask: #showStorage:of:in: with: { storages at: node. leases machineOf: node. leases groupNumber } ]
			on: TesseraAuthorityRefused
			do: [ :e |
				log add: { world now. #refused. node. e messageText } asReadOnlyCopy.
				e return: nil ].
	(word isNil or: [ withholds ]) ifTrue: [ ^ self ].
	log add: { world now. #shown. node } asReadOnlyCopy.
	world schedule: { #fencesWord. node. anEvent at: 3. word } asReadOnlyCopy after: leases delay
]

{ #category : #events }
TesseraWorldRestoration >> wordArrives: anEvent [
	| node |
	node := anEvent at: 2.
	(self isInService: node) ifTrue: [ ^ self ].
	words at: node put: (anEvent at: 4).
	(self isInService: node) ifTrue: [ log add: { world now. #inService. node } asReadOnlyCopy ].
	(world replicasOf: node) do: [ :each | self hand: (anEvent at: 4) to: each ]
]

{ #category : #faults }
TesseraWorldRestoration >> withhold: aBoolean [
	withholds := aBoolean
]

{ #category : #testing }
TesseraWorldRestoration >> isInService: aNode [
	"Whether the last word that the machine holds says that its lineage is in service."
	^ (words at: aNode ifAbsent: [ nil ]) notNil and: [ ((TesseraStatement fromSigned: (words at: aNode)) body at: 2) = 1 ]
]

{ #category : #initialization }
TesseraWorldRestoration >> setWorld: aWorld leases: someLeases storages: someStorages [
	world := aWorld.
	leases := someLeases.
	storages := someStorages.
	words := Dictionary new.
	withholds := false.
	log := OrderedCollection new
]
