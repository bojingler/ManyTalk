"The class McpEndpointTest's code tools change (slice WS-MC1a): each test saves, installs and removes methods on me under selectors of its own (mcpProbe, mcpInstalled, mcpJournal, mcpEvaluated, mcpPaired) and removes them again, so that I stay as my file defines me."
Class {
	#name : #McpEndpointFixture,
	#superclass : #IdentityObject,
	#category : 'Mcp-Server'
}

{ #category : #'instance creation' }
McpEndpointFixture class >> new [
	^ self basicNew
]

{ #category : #accessing }
McpEndpointFixture >> fixed [
	"A method of my file, which no test changes."
	^ #fixed
]
