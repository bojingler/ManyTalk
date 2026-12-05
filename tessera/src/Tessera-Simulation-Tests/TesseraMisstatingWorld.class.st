"A simulated world in which a supplier can misstate what it answers (TESSERA §7.2 L2309; §1.2 rule 4; TM5's slice 5h3): the fault { #misstate. node. home. aspect } has the replica of home on node state another recovery lineage (#lineage) or another timeline (#timeline) in its answers with objects, which its machine then signs as it signs every answer (TesseraWorld reply:delivery:replica:incarnation:), so that the stager receives an object with a valid checksum and flag under a statement that verifies but names what is not its own; aspect nil ends it. misstating keeps the replicas that misstate, by their key, with the aspect. Every other fault and event is the world's."
Class {
	#name : #TesseraMisstatingWorld,
	#superclass : #TesseraWorld,
	#instVars : [ 'misstating' ],
	#category : 'Tessera-Simulation-Tests'
}

{ #category : #faults }
TesseraMisstatingWorld >> inject: aFault [
	"{ #misstate. node. home. aspect }: from now on the replica of home on node misstates aspect (#lineage, #timeline) in its answers with objects, or no longer where aspect is nil (TESSERA §7.2 L2309). Every other fault as the world injects it."
	| replica |
	aFault first = #misstate ifFalse: [ ^ super inject: aFault ].
	misstating ifNil: [ misstating := Dictionary new ].
	replica := self replicaOf: (aFault at: 2) home: (aFault at: 3).
	(aFault at: 4) isNil ifTrue: [ ^ misstating removeKey: replica ifAbsent: [ nil ] ].
	^ misstating at: replica put: (aFault at: 4)
]

{ #category : #ports }
TesseraMisstatingWorld >> misstated: aBundle as: anAspect [
	"A copy of aBundle, unsigned, that states the next recovery lineage (#lineage) or the next timeline (#timeline) in place of its replica's, with the same objects and revision."
	^ TesseraBundle basicNew
		setKind: aBundle kind
		lineage: (anAspect = #lineage ifTrue: [ aBundle lineage + 1 ] ifFalse: [ aBundle lineage ])
		timeline: (anAspect = #timeline ifTrue: [ aBundle timeline + 1 ] ifFalse: [ aBundle timeline ])
		home: aBundle home
		revision: aBundle revision
		items: aBundle items
		members: aBundle members
		omitted: aBundle omitted
		completed: aBundle isComplete
		statement: nil;
		complete
]

{ #category : #ports }
TesseraMisstatingWorld >> reply: aResponse delivery: anId replica: aReplica incarnation: anIncarnation [
	"A replica's response to a delivery, as the world sends it; an answer with objects of a replica that misstates is first remade to state what it misstates (misstated:as:), and then signed on the way as every answer is."
	| aspect |
	aspect := misstating ifNotNil: [ :each | each at: aReplica ifAbsent: [ nil ] ].
	(aspect notNil and: [ (aResponse isKindOf: TesseraBundle) and: [ aResponse hasObjects ] ])
		ifFalse: [ ^ super reply: aResponse delivery: anId replica: aReplica incarnation: anIncarnation ].
	^ super reply: (self misstated: aResponse as: aspect) delivery: anId replica: aReplica incarnation: anIncarnation
]
