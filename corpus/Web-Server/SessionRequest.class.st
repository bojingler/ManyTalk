"What the listener actor hands a durable tool session through the session's request queue (the owner's decision D42, slice WS-E9.0; ADR-008 as amended): #attach with a socket handle — a newer connection that presented the session's id and whose WebSocket upgrade its connection task completed, so that a reload reattaches to the session and a second tab takes it over (HttpServer >> attach:handle:queue:token:) — or #cancelEvaluation with a pid — another tab's Processes view cancels the evaluation that runs in that process (server.cancelEvaluation, through HttpServer >> cancelEvaluation:). The session's front process is the queue's one consumer, the listener's turns its one producer (SharedQueue).

I am a value (spec §1; ADR-021 F.7): action (a Symbol) and argument (a SmallInteger or nil), both values, so I cross into the session's SharedQueue as data.
 attach: and cancelEvaluation: build me over basicNew, setAction:argument: and complete; I define no =, hash or new of my own. Since slice WS-MV3b an #attach carries the key that hands the socket over (key; NetSocket class >> handOver:): the session claims the handle with it before it serves it. Since slice WS-LIM the #cancelEvaluation of an MCP workspace carries the id of the last request its endpoint sent (through): a call of several requests is cancelled whole, those the session has not read yet too. Since D243 it may carry the id of the call's first request (from) as well: an evaluation that waits at its error, and was told of before that request, is no part of the call and stays."
Class {
	#name : #SessionRequest,
	#superclass : #ValueObject,
	#kind : #value,
	#fields : [ #action, #argument, #key, #through, #from ],
	#category : 'Web-Server'
}

{ #category : #'instance creation' }
SessionRequest class >> attach: aHandle [
	"A newer connection for the session: the SmallInteger socket handle mt-net handed out, its WebSocket upgrade complete."
	^ self action: #attach argument: aHandle
]

{ #category : #'instance creation' }
SessionRequest class >> attach: aHandle key: aKeyOrNil [
	"attach: with the key that hands the socket over to the session (slice WS-MV3b), or nil."
	^ self basicNew setAction: #attach argument: aHandle; setKey: aKeyOrNil; complete
]

{ #category : #'instance creation' }
SessionRequest class >> cancelEvaluation: aPid [
	"A cancel of the session's evaluation that runs in the process aPid, asked from another tab."
	^ self action: #cancelEvaluation argument: aPid
]

{ #category : #'instance creation' }
SessionRequest class >> cancelEvaluation: aPidOrNil through: aRequestId [
	"An MCP workspace's cancel (slice WS-LIM): of every request its endpoint has sent, aRequestId being the last one's id — while the evaluator's turn runs in the process aPidOrNil, or whatever it runs for nil."
	^ self cancelEvaluation: aPidOrNil from: nil through: aRequestId
]

{ #category : #'instance creation' }
SessionRequest class >> cancelEvaluation: aPidOrNil from: aFirstIdOrNil through: aRequestId [
	"cancelEvaluation:through: of one call, whose first request has the id aFirstIdOrNil (D243): it leaves alone an evaluation that waits at its error since before that request. Nil: whatever there is."
	^ self basicNew setAction: #cancelEvaluation argument: aPidOrNil; setFrom: aFirstIdOrNil through: aRequestId; complete
]

{ #category : #'instance creation' }
SessionRequest class >> action: aSymbol argument: anInteger [
	^ self basicNew setAction: aSymbol argument: anInteger; complete
]

{ #category : #initialization }
SessionRequest >> setAction: aSymbol argument: anInteger [
	action := aSymbol.
	argument := anInteger
]

{ #category : #initialization }
SessionRequest >> setKey: aKeyOrNil [
	key := aKeyOrNil
]

{ #category : #initialization }
SessionRequest >> setFrom: aFirstIdOrNil through: anIntegerOrNil [
	from := aFirstIdOrNil.
	through := anIntegerOrNil
]

{ #category : #accessing }
SessionRequest >> through [
	"The id of the last request a workspace's cancel is for, or nil for a tab's cancel."
	^ through
]

{ #category : #accessing }
SessionRequest >> from [
	"The id of the first request of the call that a workspace's cancel is for, or nil when it is for whatever there is (D243)."
	^ from
]

{ #category : #accessing }
SessionRequest >> key [
	"The key that hands an #attach's socket over (NetSocket class >> claim:key:), or nil."
	^ key
]

{ #category : #accessing }
SessionRequest >> action [
	"#attach or #cancelEvaluation."
	^ action
]

{ #category : #accessing }
SessionRequest >> argument [
	"The socket handle of an #attach, the pid of a #cancelEvaluation (nil: whatever runs)."
	^ argument
]

{ #category : #testing }
SessionRequest >> isAttach [
	^ action == #attach
]

{ #category : #testing }
SessionRequest >> isCancelEvaluation [
	^ action == #cancelEvaluation
]

{ #category : #printing }
SessionRequest >> printOn: aStream [
	aStream nextPutAll: 'a SessionRequest('; print: action; space; print: argument; nextPut: $)
]
