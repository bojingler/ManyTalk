"I stand in for a home's replica behind a node's server (TesseraNodeServerTest; TM7's slice 7d), an actor that keeps what it is handed (worldServe:) until the test has it answered, first come first served (answerNext:), so that a test sees what the server does while a home takes its time."
Class {
	#name : #TesseraKeepingReplica,
	#superclass : #IdentityObject,
	#instVars : [ 'kept' ],
	#category : 'Tessera-Node-Tests'
}

{ #category : #'instance creation' }
TesseraKeepingReplica class >> spawn [
	"A reference to a new one."
	^ (Actor spawn: self with: (ActorSpec build: [ :spec | spec name: 'keeping replica' ])) reference
]

{ #category : #answering }
TesseraKeepingReplica >> answerNext: aResponse [
	"Answer the oldest delivery I keep, on its reply cell; how many I keep still."
	(SharedQueue on: (kept removeFirst at: 3)) nextPut: aResponse.
	^ kept size
]

{ #category : #restoration }
TesseraKeepingReplica >> trustIs: aPair [
	"A home takes over what its machine trusts by now; I keep nothing of it."
]

{ #category : #restoration }
TesseraKeepingReplica >> worldOrdered: someBytes [
	kept add: someBytes
]

{ #category : #restoration }
TesseraKeepingReplica >> worldFences: someBytes [
	kept add: someBytes
]

{ #category : #accessing }
TesseraKeepingReplica >> lastKept [
	^ kept isEmpty ifTrue: [ nil ] ifFalse: [ kept last ]
]

{ #category : #accessing }
TesseraKeepingReplica >> keptCount [
	^ kept size
]

{ #category : #initialization }
TesseraKeepingReplica >> initialize [
	super initialize.
	kept := OrderedCollection new
]

{ #category : #serving }
TesseraKeepingReplica >> worldServe: someDeliveries [
	"As TesseraHome worldServe: is handed them, { request. operation. a reference to a reply cell } each."
	kept addAll: someDeliveries
]

{ #category : #serving }
TesseraKeepingReplica >> rootReference [
	"No home opened behind me."
	^ nil
]
