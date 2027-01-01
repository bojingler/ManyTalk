"The behaviour of a stand-in for the listener actor that serves browser tabs, for the tests of the browser page's approvals (ADR-035 K.4 item 6 as amended; the administrator's decision D142; slice WS-MV3b): ToolSessionTest's sessions and McpEndpointTest's endpoints are given my reference as their listener. I answer the requests they make of a listener — session numbers, the MCP workspaces and their cancels, the activity (taken and dropped) — and keep the approvals — since slice WS-MV7 the grants too (D145) — in an ApprovalBoard as HttpServer does; answerApproval:decision:presenting: takes an answer only from the one tab I know, the session id liveTabId of session number 7, so that a test answers as a browser tab and sees any other presenter refused, as the listener's check of its live sessions refuses one. Actor-owned state: the board and a session counter."
Class {
	#name : #ToolSessionListenerFixture,
	#superclass : #IdentityObject,
	#instVars : [ 'board', 'lastSession' ],
	#category : 'Web-Tools'
}

{ #category : #constants }
ToolSessionListenerFixture class >> liveTabId [
	"The session id of the one live tab I know."
	^ 'fixturetab00000000000000000000aa'
]

{ #category : #constants }
ToolSessionListenerFixture class >> liveTabNumber [
	^ 7
]

{ #category : #'instance creation' }
ToolSessionListenerFixture class >> newActorBehaviour: anArgumentOrNil [
	^ self basicNew setUp
]

{ #category : #initialization }
ToolSessionListenerFixture >> setUp [
	board := ApprovalBoard new.
	lastSession := 100
]

{ #category : #sessions }
ToolSessionListenerFixture >> reserveSessionNumber [
	lastSession := lastSession + 1.
	^ lastSession
]

{ #category : #'mcp workspaces' }
ToolSessionListenerFixture >> adoptMcpCancels: aQueueReferenceOrNil [
	^ true
]

{ #category : #'mcp workspaces' }
ToolSessionListenerFixture >> addMcpWorkspace: aNumber control: aControl [
	^ true
]

{ #category : #'mcp workspaces' }
ToolSessionListenerFixture >> workspaceNumbers [
	^ { { 'w00000000000000ab'. 5 } asReadOnlyCopy } asReadOnlyCopy
]

{ #category : #'mcp workspaces' }
ToolSessionListenerFixture >> removeMcpWorkspace: aNumber [
	^ self
]

{ #category : #activity }
ToolSessionListenerFixture >> subscribeActivity: aQueueReference [
	^ self
]

{ #category : #activity }
ToolSessionListenerFixture >> unsubscribeActivity: aQueueReference [
	^ self
]

{ #category : #activity }
ToolSessionListenerFixture >> noteActivity: aRecord [
	board noteActivity: aRecord
]

{ #category : #accessing }
ToolSessionListenerFixture >> port [
	"I serve nothing."
	^ nil
]

{ #category : #approvals }
ToolSessionListenerFixture >> showsApprovals [
	^ board isShown
]

{ #category : #approvals }
ToolSessionListenerFixture >> tabEvaluations [
	^ board tabEvaluations
]

{ #category : #approvals }
ToolSessionListenerFixture >> adoptMcpApprovals: aQueueReferenceOrNil [
	board adoptAnswers: aQueueReferenceOrNil.
	^ true
]

{ #category : #approvals }
ToolSessionListenerFixture >> approvalAsked: aRecord [
	board asked: aRecord
]

{ #category : #approvals }
ToolSessionListenerFixture >> approvalSettled: aNumber how: aSymbol [
	board settled: aNumber how: aSymbol
]

{ #category : #approvals }
ToolSessionListenerFixture >> pendingApprovals [
	^ board pending
]

{ #category : #approvals }
ToolSessionListenerFixture >> subscribeApprovals: aQueueReference [
	board subscribe: aQueueReference
]

{ #category : #approvals }
ToolSessionListenerFixture >> unsubscribeApprovals: aQueueReference [
	board unsubscribe: aQueueReference
]

{ #category : #approvals }
ToolSessionListenerFixture >> grantGiven: aRecord [
	board granted: aRecord
]

{ #category : #approvals }
ToolSessionListenerFixture >> grantEnded: aNumber how: aSymbol [
	board grantEnded: aNumber how: aSymbol
]

{ #category : #approvals }
ToolSessionListenerFixture >> standingGrants [
	^ board grants
]

{ #category : #approvals }
ToolSessionListenerFixture >> revokeGrant: aNumber presenting: aSessionIdOrNil [
	"As HttpServer's (slice WS-MV7): the revocation taken from the one live tab I know, #refused from anyone else."
	aSessionIdOrNil = self class liveTabId ifFalse: [ ^ #refused ].
	^ board revoke: aNumber by: self class liveTabNumber
]

{ #category : #approvals }
ToolSessionListenerFixture >> answerApproval: aNumber decision: aDecision presenting: aSessionIdOrNil [
	"As HttpServer's: the answer taken from the one live tab I know, #refused from anyone else."
	aSessionIdOrNil = self class liveTabId ifFalse: [ ^ #refused ].
	^ board answer: aNumber decision: aDecision by: self class liveTabNumber
]
