"The class McpEndpointTest's code tools change (slice WS-MC1a): each test saves, installs and removes methods on me under selectors of its own (mcpProbe, mcpInstalled, mcpJournal, mcpEvaluated, mcpPaired, mcpOwnApply, mcpGapProbe; McpJournalTest's mcpReplayProbe, slice WS-RJ1) and removes them again, so that I stay as my file defines me. My printOn: waits at the checkpoint #mcpInspectHeld while I am held (hold, releaseHold): an inspection that never answers, which the inspect tool's limit cancels.

Holding is rebound at run time, so it is declared var (ADR-014 §2) and never sealed; its writers are the class-side initialize (the boot phase), hold and releaseHold, which McpEndpointTest sends; the value is a Boolean, an immediate, so every process — the workspace's evaluator printing me — sees it."
Class {
	#name : #McpEndpointFixture,
	#superclass : #IdentityObject,
	#classVars : [ 'var Holding' ],
	#category : 'Mcp-Server'
}

{ #category : #'class initialization' }
McpEndpointFixture class >> initialize [
	"Boot: not held."
	Holding := false
]

{ #category : #'instance creation' }
McpEndpointFixture class >> new [
	^ self basicNew
]

{ #category : #holding }
McpEndpointFixture class >> hold [
	"From now on my instances' printOn: waits at #mcpInspectHeld."
	Holding := true
]

{ #category : #holding }
McpEndpointFixture class >> releaseHold [
	Holding := false
]

{ #category : #holding }
McpEndpointFixture class >> isHeld [
	^ Holding == true
]

{ #category : #accessing }
McpEndpointFixture >> fixed [
	"A method of my file, which no test changes."
	^ #fixed
]

{ #category : #printing }
McpEndpointFixture >> printOn: aStream [
	"Waits at the checkpoint #mcpInspectHeld while my class is held."
	self class isHeld ifTrue: [ Checkpoint reach: #mcpInspectHeld ].
	aStream nextPutAll: 'an McpEndpointFixture'
]
