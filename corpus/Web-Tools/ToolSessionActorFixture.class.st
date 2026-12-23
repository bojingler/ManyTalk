"Fixture of ToolSessionTest (ADR-017 J): an actor behaviour standing in for the listener actor and for an actor whose turn waits. It records into a SharedReference given as its spawn arguments — cell 1 the number of #stop messages received, cell 2 set when a waitOn: turn starts to wait, cell 3 (when the log has one) the pid the last cancelConnection: named, cell 4 (when the log has one) the pid the last cancelEvaluation: named (slice WS-E9.0), cell 5 (when the log has one, an Array to begin with) the kinds of the activities told (slice WS-LIM) —, so a test observes from outside the actor that server.stop sent #stop and what server.cancelConnection and server.cancelEvaluation asked — the activity messages of slice WS-MV2 it takes and ignores —, and its waitOn: turn parks on a Future, so diag.waitChains has a known edge to show."
Class {
	#name : #ToolSessionActorFixture,
	#superclass : #IdentityObject,
	#instVars : [ 'log' ],
	#category : 'Web-Tools'
}

{ #category : #'instance creation' }
ToolSessionActorFixture class >> newActorBehaviour: aLog [
	^ self new setLog: aLog
]

{ #category : #initialization }
ToolSessionActorFixture >> setLog: aLog [
	log := aLog
]

{ #category : #stopping }
ToolSessionActorFixture >> stop [
	"What server.stop sends the listener: counted in the log's first cell."
	log at: 1 put: (log at: 1) + 1
]

{ #category : #stopping }
ToolSessionActorFixture >> cancelConnection: aPid [
	"What server.cancelConnection asks the listener (HttpServer >> cancelConnection:): the pid recorded in the log's third cell, the answer #notFound for 0 and #cancelled for any other pid."
	log size >= 3 ifTrue: [ log at: 3 put: aPid ].
	^ aPid = 0 ifTrue: [ #notFound ] ifFalse: [ #cancelled ]
]

{ #category : #stopping }
ToolSessionActorFixture >> cancelEvaluation: aPid [
	"What server.cancelEvaluation asks the listener for another session's evaluation (HttpServer >> cancelEvaluation:; slice WS-E9.0): the pid recorded in the log's fourth cell, the answer #notFound for 0 and #cancelled for any other pid."
	log size >= 4 ifTrue: [ log at: 4 put: aPid ].
	^ aPid = 0 ifTrue: [ #notFound ] ifFalse: [ #cancelled ]
]

{ #category : #activity }
ToolSessionActorFixture >> noteActivity: aRecord [
	"What a session tells the listener of its evaluations (HttpServer >> noteActivity:; slice WS-MV2): its kind added to those in the log's fifth cell, when the log has one."
	log size >= 5 ifTrue: [ log at: 5 put: ((log at: 5), { aRecord at: 1 }) asReadOnlyCopy ]
]

{ #category : #activity }
ToolSessionActorFixture >> subscribeActivity: aQueueReference [
	"What a session's activity.subscribe sends the listener (HttpServer >> subscribeActivity:; slice WS-MV2): nothing to put on it here."
]

{ #category : #activity }
ToolSessionActorFixture >> unsubscribeActivity: aQueueReference [
	"activity.unsubscribe's message to the listener: nothing to drop here."
]

{ #category : #waiting }
ToolSessionActorFixture >> waitOn: aFuture [
	"A turn that waits on aFuture, keeping the actor's exclusion meanwhile (§13.1); the log's second cell tells it started."
	log size >= 2 ifTrue: [ log at: 2 put: 1 ].
	^ aFuture value
]
