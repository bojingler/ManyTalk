"The approvals an MCP endpoint asks on this image, as the listener actor serving its browser tabs keeps them (ADR-035 K.4 item 6 as amended; the administrator's decision D142; slice WS-MV3b): part of the listener's behaviour (HttpServer >> approvals), so that only its turns read or change me. The endpoint publishes each approval it asks as a read-only record (asked:) and withdraws it once it is settled, consumed, expired or closed (settled:how:); a tab's session reads the pending ones (pending) and subscribes a counting queue (subscribe:) on which every change is put as a read-only Array — { #asked. record }, { #answered. number. decision. session }, { #settled. number. how } — and answers one (answer:decision:by:): the answer goes on the queue the endpoint gave the listener (adoptAnswers:), its one producer the listener's turns, its one consumer the endpoint, as { number. decision. session number }, and the record is marked answered, so that a second tab's answer to it is refused. The listener checks first that the answer comes from a live tab (HttpServer >> answerApproval:decision:presenting:): I take the session number it found.

A record (McpApproval >> boardRecord) is a read-only Array of values: number, kind (#write or #accept), the asking workspace's handle and session number, the tool, the dialog's text, the page's choices { yes word. no word. what yes does. what no does } — since slice WS-MV7 followed, for an overwrite asked for a Claude Code session, by the grant's word and what it does (D145) —, when it was asked and when it expires (wall-clock milliseconds), and how it stands — #pending, or #answered with the decision and the answering session. Nothing in it is a credential: the number names the approval, the request state that answers it on the protocol stays the endpoint's.

The grants (the administrator's decision D145; slice WS-MV7). A user's yes with the grant's choice lets that Claude Code session replace other writers' versions without asking; the endpoint publishes each grant it records (granted:, McpEndpoint >> boardRecordOfGrant: — number, the session's id, the granting workspace's session number, who gave it, when, the approval it came with, since slice WS-MV8 the writer it is, a Claude Code session or the one writer name of all of one's sessions, D146) and withdraws it when it ends (grantEnded:how:: #revoked, #ended with the session's last workspace, #closed at the endpoint's stop); every change is put on the subscribers' queues — { #granted. record }, { #grantEnded. number. how } —, grants lists them, and a live tab's revoke: puts { number. #revoke. session number } on the endpoint's queue, the one way the page's word reaches it."
Class {
	#name : #ApprovalBoard,
	#superclass : #IdentityObject,
	#instVars : [ 'records', 'answers', 'subscribers', 'grants', 'evaluations' ],
	#category : 'Web-Server'
}

{ #category : #'instance creation' }
ApprovalBoard class >> new [
	^ self basicNew initialize
]

{ #category : #constants }
ApprovalBoard class >> recordLimit [
	"The most approvals the board keeps; the endpoint asks one per write that needs it, and they expire in ten minutes."
	^ 64
]

{ #category : #initialization }
ApprovalBoard >> initialize [
	records := Dictionary new.
	grants := Dictionary new.
	subscribers := ServiceSubscribers sending: #approvals:.
	evaluations := { 0. nil. nil }
]

{ #category : #accessing }
ApprovalBoard >> isShown [
	"Whether a page is open that shows an approval as it is asked: it subscribes when it connects, and its session withdraws it when the connection ends."
	^ subscribers isEmpty not
]

{ #category : #accessing }
ApprovalBoard >> tabEvaluations [
	"What the question of rewind_image says of the tabs (ADR-035 J.7): how many evaluations and test runs they have begun in this image, and the wall clock's milliseconds of the first and of the last, nil where there was none."
	^ evaluations asReadOnlyCopy
]

{ #category : #accessing }
ApprovalBoard >> noteActivity: aRecord [
	"A session's { kind. session number. role. name } (HttpServer >> noteActivity:): an evaluation or a test run that a tab begins is counted, for no record of a change tells of what it makes in memory."
	| now |
	((aRecord at: 1) == #evaluationStarted and: [ (aRecord at: 3) == #tab ]) ifFalse: [ ^ self ].
	now := SystemClock wallMillis.
	evaluations := { (evaluations at: 1) + 1. (evaluations at: 2) ifNil: [ now ]. now }
]

{ #category : #accessing }
ApprovalBoard >> pending [
	"The records the board holds, by number: read-only, values alone, so that they cross into a tab's session."
	^ ((records keys asArray sorted) collect: [ :each | records at: each ]) asReadOnlyCopy
]

{ #category : #accessing }
ApprovalBoard >> recordAt: aNumber [
	^ records at: aNumber ifAbsent: [ nil ]
]

{ #category : #accessing }
ApprovalBoard >> hasAnswers [
	"Whether an endpoint gave me its queue for the answers."
	^ answers notNil
]

{ #category : #configuring }
ApprovalBoard >> adoptAnswers: aQueueReferenceOrNil [
	"The SharedReference of the endpoint's queue of answers, or nil (the endpoint stopped): with nil every record goes."
	answers := aQueueReferenceOrNil.
	aQueueReferenceOrNil isNil ifTrue: [ self clear ]
]

{ #category : #publishing }
ApprovalBoard >> asked: aRecord [
	"An approval the endpoint asks: kept, its number the key, and told to every subscriber. Something that is no record is ignored; past recordLimit the oldest goes. Since slice WS-MV6 a record is a read-only Array of plain values, told by class without a message to it (isPlainRecord:): every tab's session reads it."
	(self isPlainRecord: aRecord size: 11) ifFalse: [ ^ self ].
	records size >= self class recordLimit ifTrue: [ | oldest |
		oldest := records keys asArray sorted first.
		self settled: oldest how: #dropped ].
	records at: (aRecord at: 1) put: aRecord.
	self publish: { #asked. aRecord }
]

{ #category : #publishing }
ApprovalBoard >> settled: aNumber how: aSymbol [
	"The endpoint is done with approval aNumber — #applied, #declined, #expired, #withdrawn, #closed —: it goes, told to every subscriber."
	(records includesKey: aNumber) ifFalse: [ ^ self ].
	records removeKey: aNumber.
	self publish: { #settled. aNumber. aSymbol }
]

{ #category : #answering }
ApprovalBoard >> answer: aNumber decision: aDecision by: aSessionNumber [
	"A live tab's answer, #yes or #no — since slice WS-MV7 #grant for an approval that offers it (D145) —, to approval aNumber, the listener having checked the tab: put on the endpoint's queue and the record marked answered — #taken —, or #notFound for no such pending approval, #answered for one a tab answered already, #unavailable when no endpoint gave its queue, #busy when that queue is full."
	| record queue |
	(aDecision == #yes or: [ aDecision == #no or: [ aDecision == #grant ] ]) ifFalse: [ ^ #notFound ].
	record := records at: aNumber ifAbsent: [ nil ].
	record isNil ifTrue: [ ^ #notFound ].
	(aDecision == #grant and: [ (record at: 7) size < 6 ]) ifTrue: [ ^ #notFound ].
	(record at: 10) == #pending ifFalse: [ ^ #answered ].
	answers isNil ifTrue: [ ^ #unavailable ].
	queue := SharedQueue on: answers.
	queue isFull ifTrue: [ ^ #busy ].
	queue nextPut: { aNumber. aDecision. aSessionNumber } asReadOnlyCopy.
	records at: aNumber put: ((record copyFrom: 1 to: 9), { #answered. { aDecision. aSessionNumber } asReadOnlyCopy }) asReadOnlyCopy.
	self publish: { #answered. aNumber. aDecision. aSessionNumber }.
	^ #taken
]

{ #category : #'plain data' }
ApprovalBoard >> isPlainRecord: anObject size: anInteger [
	"Whether anObject is an Array of at least anInteger plain values — nil, Booleans, Integers, Symbols, Strings, Arrays of such —, its first an Integer, each told by its class without a message to it (SystemChange class >> isPlainData:; slice WS-MV6)."
	| first |
	(SystemChange isArray: anObject) ifFalse: [ ^ false ].
	(SystemChange isPlainData: anObject) ifFalse: [ ^ false ].
	anObject size >= anInteger ifFalse: [ ^ false ].
	first := SystemChange classOf: (anObject at: 1).
	^ first == SmallInteger or: [ first == LargeInteger ]
]

{ #category : #grants }
ApprovalBoard >> grants [
	"The grants in force, by number: read-only records (the class comment; slice WS-MV7)."
	^ ((grants keys asArray sorted) collect: [ :each | grants at: each ]) asReadOnlyCopy
]

{ #category : #grants }
ApprovalBoard >> granted: aRecord [
	"A grant the endpoint recorded (D145): kept, its number the key, and told to every subscriber; something that is no record is ignored (isPlainRecord:, since slice WS-MV6)."
	(self isPlainRecord: aRecord size: 6) ifFalse: [ ^ self ].
	grants size >= self class recordLimit ifTrue: [ ^ self ].
	grants at: (aRecord at: 1) put: aRecord.
	self publish: { #granted. aRecord }
]

{ #category : #grants }
ApprovalBoard >> grantEnded: aNumber how: aSymbol [
	"The endpoint ended grant aNumber — #revoked, #ended, #closed —: it goes, told to every subscriber."
	(grants includesKey: aNumber) ifFalse: [ ^ self ].
	grants removeKey: aNumber.
	self publish: { #grantEnded. aNumber. aSymbol }
]

{ #category : #grants }
ApprovalBoard >> revoke: aNumber by: aSessionNumber [
	"A live tab's revocation of grant aNumber (D145; slice WS-MV7), the listener having checked the tab: { number. #revoke. session number } put on the endpoint's queue — #taken —, or #notFound for no such grant, #unavailable when no endpoint gave its queue, #busy when that queue is full. The endpoint ends the grant and tells me (grantEnded:how:)."
	| queue |
	(grants includesKey: aNumber) ifFalse: [ ^ #notFound ].
	answers isNil ifTrue: [ ^ #unavailable ].
	queue := SharedQueue on: answers.
	queue isFull ifTrue: [ ^ #busy ].
	queue nextPut: { aNumber. #revoke. aSessionNumber } asReadOnlyCopy.
	^ #taken
]

{ #category : #subscribing }
ApprovalBoard >> subscribe: aQueueReference [
	"A tab's counting queue for the board's changes; something that is no queue's reference is ignored."
	(ServiceSubscribers isSubscriber: aQueueReference) ifFalse: [ ^ self ].
	(SystemChange classOf: aQueueReference) == ActorReference ifTrue: [ ^ self ].
	subscribers addCounting: aQueueReference
]

{ #category : #subscribing }
ApprovalBoard >> unsubscribe: aQueueReference [
	subscribers remove: aQueueReference
]

{ #category : #publishing }
ApprovalBoard >> clear [
	"Every record goes (the endpoint stopped), each told — the grants too (slice WS-MV7)."
	records keys asArray sorted do: [ :each | self settled: each how: #closed ].
	grants keys asArray sorted do: [ :each | self grantEnded: each how: #closed ]
]

{ #category : #publishing }
ApprovalBoard >> publish: anArray [
	subscribers isEmpty ifTrue: [ ^ self ].
	subscribers publish: anArray asReadOnlyCopy
]
