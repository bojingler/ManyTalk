"Fixture of example 61 (spec §33.6 item 61; Example61AnActorNobodyHolds): the behaviour of a clerk, an
actor that enters amounts into a ledger. Its receiver holds the ledger, an Array of a shared region with
the running total as its one element, and nothing else of the program does."
Class {
	#name : #ExampleClerk,
	#superclass : #IdentityObject,
	#instVars : [ 'ledger' ],
	#category : 'Examples-ProgrammingModel'
}

{ #category : #'instance creation' }
ExampleClerk class >> newActorBehaviour: aLedger [
	"The init turn: a clerk with aLedger."
	^ self new setLedger: aLedger
]

{ #category : #initialization }
ExampleClerk >> setLedger: anArray [
	ledger := anArray
]

{ #category : #entering }
ExampleClerk >> enter: anInteger [
	"Add anInteger to the total and answer the new one."
	ledger at: 1 put: (ledger at: 1) + anInteger.
	^ ledger at: 1
]

{ #category : #closing }
ExampleClerk >> goHome [
	"The clerk's last turn: it terminates its actor (§15.7)."
	Actor currentControl close
]
