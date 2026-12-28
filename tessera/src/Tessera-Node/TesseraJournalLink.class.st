"I carry the calls of a node's homes to one role of the non-production journal's process, the test journal or the test recipient (TesseraJournalLoop; TM6's slice 6k2), over a channel to that role (§6.5.4; TM7's slice 7d); a node's loop holds one of me for each (TesseraNodeLoop journal:port:) and runs me in its passes, never waiting.

A home's call { home. target. operation. arguments. token. attempt } (TesseraHome ask:of:with:ids:attempt:, through its port's wantDispatch:) goes as a frame on my channel (TesseraJournalWire). Where I hold none I make one, once the backoff since the last attempt has passed; a call made while it opens waits for it, and is answered #(#unavailable) where it never opens or nobody took the connection: the call never left, and no journal saw it. Each pass I read the answers that came, at most sixteen, and give each to the home it names ({ token. answer }, as TesseraHome worldDispatched: takes it); an answer to no call of mine ends the channel. When my channel ends, every call outstanding on it is answered #(#lost): it may have taken effect at the journal, whose note says what it answered, and the leader backs off or reports the outcome unknown as it does for a lost answer (§6.4.5). So every call is answered once, and no effect stays busy at its leader. A channel that is behind the credentials of the two machines (TesseraConnections isBehind:; slice 7g) takes no further call and is replaced once the last call on it is answered (isDraining), before the floor ends it. An answer a home's full mailbox refuses is kept and given again in the next pass."
Class {
	#name : #TesseraJournalLink,
	#superclass : #IdentityObject,
	#instVars : [ 'machine', 'port', 'role', 'peerRole', 'connections', 'link', 'retryAt', 'waiting', 'outstanding', 'undelivered', 'sent' ],
	#category : 'Tessera-Node'
}

{ #category : #'instance creation' }
TesseraJournalLink class >> to: aMachineId port: aPort role: aRole peerRole: anotherRole over: someConnections [
	"The link to the machine aMachineId in the role anotherRole, listening at the place aPort (TesseraConnections), this machine speaking in the role aRole over a channel of someConnections (TesseraConnections); no channel yet."
	^ self new setMachine: aMachineId port: aPort role: aRole peerRole: anotherRole connections: someConnections
]

{ #category : #calls }
TesseraJournalLink >> answer: aTriple for: aLoop [
	"{ home. token. answer } to the home's replica as worldDispatched: { token. answer } (TesseraNodeLoop dispatched:token:answer:); kept for the next pass where its mailbox refuses it."
	(aLoop dispatched: aTriple first token: (aTriple at: 2) answer: (aTriple at: 3)) ifFalse: [ undelivered add: aTriple ]
]

{ #category : #calls }
TesseraJournalLink >> answered: aPayload for: aLoop [
	"Give one answer of the journal's process to the home whose call it answers."
	| answer call |
	answer := TesseraJournalWire answerFrom: aPayload.
	call := answer first = #answered
		ifTrue: [ outstanding detect: [ :each | each first = (answer at: 2) and: [ (each at: 2) = (answer at: 3) ] ] ifNone: [ nil ] ]
		ifFalse: [ nil ].
	call isNil ifTrue: [ ^ TesseraFrameError new signal: 'an answer of the journal that answers no call' ].
	outstanding remove: call.
	self answer: { answer at: 2. answer at: 3. answer at: 4 } for: aLoop
]

{ #category : #channel }
TesseraJournalLink >> close [
	"Close my channel, if I hold one."
	link isNil ifFalse: [ link close ].
	link := nil
]

{ #category : #channel }
TesseraJournalLink >> connectFor: aLoop [
	"One attempt to connect, once the backoff since the last has passed; the calls that wait are sent as soon as the channel is open. Where nobody listens the link closes soon; a port that was not granted, and a credential of this machine that no longer stands, leave me without one."
	aLoop now < retryAt ifTrue: [ ^ self ].
	retryAt := aLoop now + TesseraNodeLoop backoffMillis.
	link := [ connections connectTo: machine port: port role: role peerRole: peerRole millis: TesseraNodeLoop connectMillis ]
		on: NetError, TesseraTrustRefused
		do: [ :e | e return: nil ].
	link isNil ifFalse: [ link whenOpen: [ :its | self sendWaiting ] ]
]

{ #category : #channel }
TesseraJournalLink >> dropFor: aLoop [
	"My channel ended: the calls that still waited for it never left and are answered #(#unavailable), those outstanding on it #(#lost); the next channel after the backoff."
	| kept gone |
	self close.
	retryAt := aLoop now + TesseraNodeLoop backoffMillis.
	kept := waiting.
	gone := outstanding.
	waiting := OrderedCollection new.
	outstanding := OrderedCollection new.
	gone do: [ :each | self answer: { each first. each at: 2. #(#lost) } for: aLoop ].
	kept do: [ :each | self answer: { each first. each at: 5. #(#unavailable) } for: aLoop ]
]

{ #category : #resting }
TesseraJournalLink >> isStirred [
	"Whether an answer waits for room in its home's mailbox."
	^ undelivered notEmpty
]

{ #category : #calls }
TesseraJournalLink >> readFor: aLoop [
	"The answers a full mailbox refused before, then those that came, each to the home it names; then the end of my channel, if it ended, or its replacement, once it is drained (isDraining)."
	| kept |
	kept := undelivered.
	undelivered := OrderedCollection new.
	kept do: [ :each | self answer: each for: aLoop ].
	link isNil ifTrue: [ ^ self ].
	connections read: { link } do: [ :its :payload | self answered: payload for: aLoop ].
	link isClosed ifTrue: [ ^ self dropFor: aLoop ].
	(outstanding isEmpty and: [ self isDraining ]) ifTrue: [
		self close.
		retryAt := 0.
		waiting isEmpty ifFalse: [
			self connectFor: aLoop.
			link isNil ifTrue: [ self dropFor: aLoop ] ] ]
]

{ #category : #calls }
TesseraJournalLink >> send: aRequest [
	"Send a home's call on my open channel. One that finds the channel broken is outstanding all the same: nobody knows how much of it left."
	outstanding add: { aRequest first. aRequest at: 5 } asReadOnlyCopy.
	sent := sent + 1.
	connections write: (TesseraJournalWire callRequest: aRequest) to: link
]

{ #category : #calls }
TesseraJournalLink >> sendWaiting [
	"My channel is open: send the calls that waited for it, in their order."
	| kept |
	kept := waiting.
	waiting := OrderedCollection new.
	kept do: [ :each | self send: each ]
]

{ #category : #initialization }
TesseraJournalLink >> setMachine: aMachineId port: aPort role: aRole peerRole: anotherRole connections: someConnections [
	machine := aMachineId.
	port := aPort.
	role := aRole.
	peerRole := anotherRole.
	connections := someConnections.
	link := nil.
	retryAt := 0.
	waiting := OrderedCollection new.
	outstanding := OrderedCollection new.
	undelivered := OrderedCollection new.
	sent := 0
]

{ #category : #accessing }
TesseraJournalLink >> status [
	"{ whether my channel is open. how many calls wait for a channel. how many are outstanding. how many I sent }, read-only."
	^ { link notNil and: [ link isOpen ]. waiting size. outstanding size. sent } asReadOnlyCopy
]

{ #category : #calls }
TesseraJournalLink >> want: aRequest for: aLoop [
	"Take a home's call { home. target. operation. arguments. token. attempt }: sent now where my channel is open, kept while it opens or drains, and answered #(#unavailable) at once where I have none and make none."
	(link notNil and: [ link isClosed ]) ifTrue: [ self dropFor: aLoop ].
	link isNil ifTrue: [ self connectFor: aLoop ].
	link isNil ifTrue: [ ^ self answer: { aRequest first. aRequest at: 5. #(#unavailable) } for: aLoop ].
	(link isOpen and: [ self isDraining not ]) ifTrue: [ ^ self send: aRequest ].
	waiting add: aRequest
]

{ #category : #channel }
TesseraJournalLink >> isDraining [
	"Whether my channel is behind (TesseraConnections isBehind:) and will be opened again as soon as every call outstanding on it is answered: no call is lost for it, and none goes out on it any more."
	^ link notNil and: [ link isOpen and: [ connections isBehind: link ] ]
]
