"Fixture of ActorCreationTest (spec §15.12): an actor behaviour whose initializer —
newActorBehaviour:, the method of the class that Actor spawn:with: has the actor's first turn run —
logs what it finds: its Process, the actor whose turn it is, twice, by Actor current and through the
control only a turn may ask for, and the process-local value and the dynamic binding of a fresh
process. It relabels its process, so that a script holds this turn's end and no other's, arrives at
#initializerRunning, where a script may hold it, and builds actor-owned storage that a later turn
reads (kept). spawnNamed:log: spawns one from any process; withSpawnersState: gives the spawner a
process-local value and a binding of its own, of which the initializer must see nothing."
Class {
	#name : #ConformanceCreationProbe,
	#superclass : #ConformanceActorProbe,
	#instVars : [ 'kept' ],
	#category : 'Conformance-Actors'
}

{ #category : #'instance creation' }
ConformanceCreationProbe class >> newActorBehaviour: aLog [
	"The initializer (§15.12.1, by construction)."
	^ self new initializeWith: aLog
]

{ #category : #spawning }
ConformanceCreationProbe class >> spawnNamed: aString log: aLog [
	"The reference of a new actor named aString, whose initializer logs into aLog."
	^ (Actor spawn: self with: (ActorSpec build: [ :spec | spec name: aString; arguments: aLog ])) reference
]

{ #category : #spawning }
ConformanceCreationProbe class >> withSpawnersState: aBlock [
	"Evaluate aBlock while the running process has a process-local value and a dynamic binding."
	Local value: #setBySpawner.
	^ [ Binding value: #boundBySpawner during: aBlock ] ensure: [ Local value: #default ]
]

{ #category : #initialization }
ConformanceCreationProbe >> initializeWith: aLog [
	self setLog: aLog.
	self note: #initializing.
	self note: Processor activeProcess.
	self note: Actor current.
	self note: Actor currentControl reference.
	self note: Local value.
	self note: Binding value.
	kept := OrderedCollection with: #builtByTheInitializer.
	Processor activeProcess name: Processor activeProcess name , ' initializing'.
	Checkpoint reach: #initializerRunning.
	self note: #initialized
]

{ #category : #observing }
ConformanceCreationProbe >> addToKept: aSymbol [
	"Change what the initializer built, and answer its size."
	kept add: aSymbol.
	^ kept size
]
