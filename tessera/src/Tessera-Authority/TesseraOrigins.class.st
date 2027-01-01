"I am how the logs of a deployment's groups come out of each other over its recovery lineages (TESSERA §6.4.3, §6.4.4, 'Restoring more than once'; TM9's slice 9g8). A group that was restored goes on from a state, an entry of the log of an earlier group; so all the logs are one tree, and two of them are the same up to the entry at which they part. That tells which old voters a new group can go on from, and what of theirs it holds already.

A group is named { its lineage. its number }, a state { lineage. group. index. digest }: the log of that group through that index. The digest names the backup or the recovered state that was used, for whoever needs its file; two states of one group at one index are the same state whatever their digests are. A state of a group lies where its own log begins or after that."
Class {
	#name : #TesseraOrigins,
	#superclass : #IdentityObject,
	#instVars : [ 'origins' ],
	#category : 'Tessera-Authority'
}

{ #category : #'instance creation' }
TesseraOrigins class >> of: someRows [
	"someRows, { lineage. group. the state that its log goes on from, or nil } each."
	^ self new setRows: someRows
]

{ #category : #initialization }
TesseraOrigins >> setRows: someRows [
	origins := Dictionary new.
	someRows do: [ :each | origins at: { each first. each at: 2 } asReadOnlyCopy put: each last ]
]

{ #category : #asking }
TesseraOrigins >> from: aStateOrNil [
	"The states that aStateOrNil goes back to, itself first: each the one that the group of the one before went on from. A group goes on from an earlier lineage's alone, so that this ends."
	| found var at var next |
	found := OrderedCollection new.
	at := aStateOrNil.
	[ at notNil ] whileTrue: [
		found add: at.
		next := origins at: { at first. at at: 2 } asReadOnlyCopy ifAbsent: [ nil ].
		at := (next notNil and: [ next first < at first ]) ifTrue: [ next ] ifFalse: [ nil ] ].
	^ found
]

{ #category : #asking }
TesseraOrigins >> partingOf: aGroup from: aState [
	"The last state that the whole log of aGroup and aState have in common, or nil where they have nothing. Its index is that of aState where the log of aGroup goes on from it (a state at which a group begins is one of the group before it, too)."
	| group others |
	group := { aGroup first. aGroup last } asReadOnlyCopy.
	(origins includesKey: group) ifFalse: [ ^ nil ].
	others := self from: aState.
	others do: [ :each | (self is: each of: group) ifTrue: [ ^ each ] ].
	(self from: (origins at: group)) do: [ :mine |
		others do: [ :each | (self is: each of: mine) ifTrue: [ ^ (each at: 3) <= (mine at: 3) ifTrue: [ each ] ifFalse: [ mine ] ] ] ].
	^ nil
]

{ #category : #asking }
TesseraOrigins >> doesLogOf: aGroup goOnFrom: aState [
	"Whether the log of aGroup goes on from aState, so that what its voters hold after that can be brought back over it."
	| parting |
	parting := self partingOf: aGroup from: aState.
	^ parting notNil and: [ (parting at: 3) = (aState at: 3) ]
]

{ #category : #asking }
TesseraOrigins >> doesState: aState goOnFrom: anotherState [
	"Whether anotherState is an earlier state of the history of aState, or the same."
	^ (self from: aState) anySatisfy: [ :each | (self is: each of: anotherState) and: [ (each at: 3) >= (anotherState at: 3) ] ]
]

{ #category : #private }
TesseraOrigins >> is: aState of: aGroup [
	^ aState first = aGroup first and: [ (aState at: 2) = (aGroup at: 2) ]
]

{ #category : #asking }
TesseraOrigins >> wayFrom: aState to: anotherState [
	"The states through which the history of aState goes back to anotherState: aState first, then each from which a group on the way began, the last of them a state of the group of anotherState at its index or later. nil where anotherState is no earlier state of that history, nor the same (doesState:goOnFrom:)."
	| way |
	way := OrderedCollection new.
	(self from: aState) do: [ :each |
		way add: each.
		(self is: each of: anotherState) ifTrue: [ ^ (each at: 3) >= (anotherState at: 3) ifTrue: [ way asArray ] ifFalse: [ nil ] ] ].
	^ nil
]
