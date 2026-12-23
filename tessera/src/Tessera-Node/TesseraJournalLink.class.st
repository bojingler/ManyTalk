"I am a node's connection to the non-production journal's process (TesseraJournalLoop; TM6's slice 6k2), which its loop holds (TesseraNodeLoop journalPort:) and runs in its passes, never waiting. A home's call { home. target. operation. arguments. token. attempt } (TesseraHome ask:of:with:ids:attempt:, through its port's wantDispatch:) goes as a frame on my connection (TesseraJournalWire), which I make when I hold none and the backoff since the last attempt has passed; without one it is answered #(#unavailable) at once: it never left, and no journal saw it. Each pass I read the answers that came, at most 16, and give each to the home it names ({ token. answer }, as TesseraHome worldDispatched: takes it). A connection that ends, cannot be written or carries what cannot be read is closed, and every call outstanding on it is answered #(#lost): it may have taken effect at the journal, whose note says what it answered, and the leader backs off or reports the outcome unknown as it does for a lost answer (§6.4.5). So every call is answered once, and no effect stays busy at its leader. An answer a home's full mailbox refuses is kept and given again in the next pass."
Class {
	#name : #TesseraJournalLink,
	#superclass : #IdentityObject,
	#instVars : [ 'port', 'socket', 'reader', 'retryAt', 'outstanding', 'undelivered', 'sent' ],
	#category : 'Tessera-Node'
}

{ #category : #'instance creation' }
TesseraJournalLink class >> port: aPort [
	"The link to the journal's process on the loopback port aPort, not yet connected."
	^ self new setPort: aPort
]

{ #category : #calls }
TesseraJournalLink >> answer: aTriple for: aLoop [
	"{ home. token. answer } to the home's replica as worldDispatched: { token. answer } (TesseraNodeLoop dispatched:token:answer:); kept for the next pass where its mailbox refuses it."
	(aLoop dispatched: aTriple first token: (aTriple at: 2) answer: (aTriple at: 3)) ifFalse: [ undelivered add: aTriple ]
]

{ #category : #connections }
TesseraJournalLink >> close [
	"Close my connection, if I hold one."
	reader isNil ifFalse: [ reader close ].
	socket := nil.
	reader := nil
]

{ #category : #connections }
TesseraJournalLink >> connectFor: aLoop [
	"One attempt to connect, at most the node loop's connectMillis, once the backoff since the last has passed; a port nobody listens on leaves me without a connection."
	| made |
	aLoop now < retryAt ifTrue: [ ^ self ].
	retryAt := aLoop now + TesseraNodeLoop backoffMillis.
	made := [ NetSocket connectToPort: port timeoutMillis: TesseraNodeLoop connectMillis ]
		on: NetError
		do: [ :e | e return: nil ].
	(made isKindOf: NetSocket) ifFalse: [ ^ self ].
	socket := made.
	reader := TesseraFrameReader on: made
]

{ #category : #connections }
TesseraJournalLink >> dropFor: aLoop [
	"Close the connection; every call outstanding on it answered #(#lost); the next connection after the backoff."
	| gone |
	self close.
	retryAt := aLoop now + TesseraNodeLoop backoffMillis.
	gone := outstanding.
	outstanding := OrderedCollection new.
	gone do: [ :each | self answer: { each first. each at: 2. #(#lost) } for: aLoop ]
]

{ #category : #calls }
TesseraJournalLink >> readFor: aLoop [
	"The answers a full mailbox refused before, then those that came, at most 16, each to the home it names; a connection that ends or carries what cannot be read is dropped, its outstanding calls answered #(#lost)."
	| kept |
	kept := undelivered.
	undelivered := OrderedCollection new.
	kept do: [ :each | self answer: each for: aLoop ].
	reader isNil ifTrue: [ ^ self ].
	[ 16 timesRepeat: [ | payload answer |
		payload := reader nextPayload.
		payload isNil ifTrue: [ ^ self ].
		answer := TesseraJournalWire answerFrom: payload.
		answer first = #answered ifFalse: [ ^ TesseraFrameError new signal: 'an answer of the journal that answers no call' ].
		outstanding := outstanding reject: [ :each | each first = (answer at: 2) and: [ (each at: 2) = (answer at: 3) ] ].
		self answer: { answer at: 2. answer at: 3. answer at: 4 } for: aLoop ] ]
		on: NetError, TesseraFrameError
		do: [ :e | e return: (self dropFor: aLoop) ]
]

{ #category : #initialization }
TesseraJournalLink >> setPort: aPort [
	port := aPort.
	socket := nil.
	reader := nil.
	retryAt := 0.
	outstanding := OrderedCollection new.
	undelivered := OrderedCollection new.
	sent := 0
]

{ #category : #accessing }
TesseraJournalLink >> status [
	"{ whether I hold a connection. how many calls are outstanding. how many I sent }, read-only."
	^ { socket notNil. outstanding size. sent } asReadOnlyCopy
]

{ #category : #calls }
TesseraJournalLink >> want: aRequest for: aLoop [
	"Send a home's call { home. target. operation. arguments. token. attempt } on my connection, made first where I hold none; answered #(#unavailable) at once without one, #(#lost) with the others outstanding where it cannot be written."
	socket isNil ifTrue: [ self connectFor: aLoop ].
	socket isNil ifTrue: [ ^ self answer: { aRequest first. aRequest at: 5. #(#unavailable) } for: aLoop ].
	outstanding add: { aRequest first. aRequest at: 5 } asReadOnlyCopy.
	sent := sent + 1.
	[ TesseraFrames write: (TesseraJournalWire callRequest: aRequest) on: socket ]
		on: NetError
		do: [ :e | e return: (self dropFor: aLoop) ]
]
