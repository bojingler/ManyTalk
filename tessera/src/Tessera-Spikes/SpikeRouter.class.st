"Spike (b) of TM0: the routing of an image, class side only. Homes is a sealed constant holding the SharedReference of a SharedDictionary that maps a home's key to its actor's reference; every process builds its own facade over it (SharedDictionary on:), the pattern Kernel-Shared prescribes for sharing. route:arguments:to: is where a reference's forwarded message goes: outside any turn it becomes a request to the receiver's home, answered with what the home answered. LoadStepLog is an actor spawned by the class-side initialize, to learn whether an actor made in the project's load step survives the build."
Class {
	#name : #SpikeRouter,
	#superclass : #IdentityObject,
	#classVars : [ 'Homes', 'LoadStepLog' ],
	#category : 'Tessera-Spikes'
}

{ #category : #registry }
SpikeRouter class >> homeAt: aKey [
	^ (SharedDictionary on: Homes) at: aKey
]

{ #category : #'class initialization' }
SpikeRouter class >> initialize [
	Homes := SharedDictionary new reference.
	LoadStepLog := (Actor spawn: SpikeLog) reference
]

{ #category : #accessing }
SpikeRouter class >> loadStepLog [
	^ LoadStepLog
]

{ #category : #registry }
SpikeRouter class >> register: aHomeReference key: aKey [
	(SharedDictionary on: Homes) at: aKey put: aHomeReference
]

{ #category : #routing }
SpikeRouter class >> route: aSelector arguments: anArray to: aReference [
	^ ((self homeAt: aReference homeKey)
		request: #query:arguments:oid:
		withArguments: { aSelector. anArray asReadOnlyCopy. aReference oid }) observation value
]
