"I am one TESSERA node's loop (the TESSERA session's TM3 design, slice 3c): I own everything of the node that blocks — its voter (TesseraRaftNode) over its store (a TesseraFileStore over the process's data directory), the listener its peers connect to, its connections to them and its deadlines — and I run in the one process that holds them (a connection is its process's, WS-MV3b), never in an actor, whose waiting turn would block its mailbox. Each pass (pass) answers the questions on my inbox — the home replica's port (TesseraNodeLogPort) and a controller put them there —, takes the connections peers made, reads every whole frame their connections hold (TesseraFrameReader; never waiting for one) and steps the voter on each message, fires the voter's deadlines, performs what the voter asks — a message written as a frame (TesseraPeerWire) on my connection to that peer, the home's waiting proposal answered on its reply cell once the voter committed it ({ index. term }) or left leadership first (#lost), the home told when the voter is elected (led) —, connects to every peer I hold no connection to once its backoff has passed, wakes the home where it asked to be woken (wake:), and tells the home to apply what the voter committed (applyThrough:, §2.2). A message to a peer I hold no connection to is lost, as Raft allows: the voter sends again; so is one beyond the frame bound, such as a checkpoint larger than a frame, which I note (#unsent). The home's ticks and inclusion records (§1.5) are appended by the voter as leader, which takes its commit index and then my monotonic clock's reading in microseconds (proposeTick:into:, proposeInclusion:into:); nobody waits for them. The home's full checkpoints (TM4's slice 4b) go to the voter's store on its question; after an inclusion record the store drops its log's prefix through the cut (#compactThrough, TM4's slice 4b2), committed entries some of which are gone are answered #compacted, and a leader's checkpoint the voter installs in place of entries is noted (#installed). Time is milliseconds since I started; timing is the voter's { electionMin. electionMax. heartbeat. batch } in milliseconds, the batch small enough that an append of entries at the entry bound fits a frame. stop answers the waiting proposal #lost, sets the life cell to 2 — so that the home's port answers its questions itself from then on and never waits on a loop that is gone —, answers what is still on the inbox, detaches the voter from its store and closes every connection. run: runs loops pass after pass, passMillis apart at least, until each is stopped: one in a node's process, three in one process for a test in one image."
Class {
	#name : #TesseraNodeLoop,
	#superclass : #IdentityObject,
	#instVars : [ 'id', 'peers', 'group', 'raft', 'home', 'inbox', 'life', 'listener', 'ports', 'outgoing', 'retryAt', 'readers', 'random', 'origin', 'pending', 'notified', 'stopped', 'events', 'wakes' ],
	#category : 'Tessera-Node'
}

{ #category : #'instance creation' }
TesseraNodeLoop class >> address: anAddress peers: someIds group: aGroup store: aStore home: aHome timing: anArray [
	"The loop of the node anAddress names (its id, inbox and life cell), with its peers' ids, over aStore, telling aHome (an actor's reference, or nil) what commits."
	^ self new setAddress: anAddress peers: someIds group: aGroup store: aStore home: aHome timing: anArray
]

{ #category : #bounds }
TesseraNodeLoop class >> backoffMillis [
	"How long after an attempt to connect to a peer, or a connection that failed, the next attempt waits."
	^ 250
]

{ #category : #bounds }
TesseraNodeLoop class >> connectMillis [
	"The time limit of one attempt to connect to a peer (on Windows the whole of it is one attempt)."
	^ 50
]

{ #category : #bounds }
TesseraNodeLoop class >> defaultTiming [
	"Elections after 400 to 800 ms, heartbeats every 100 ms, at most 8 entries an append: the port's values for nodes on one machine (Appendix A gives none)."
	^ #(400 800 100 8)
]

{ #category : #bounds }
TesseraNodeLoop class >> passMillis [
	"The shortest time between the starts of two passes."
	^ 5
]

{ #category : #running }
TesseraNodeLoop class >> run: someLoops [
	"Start the loops, then run them pass after pass until each is stopped; answer how many passes ran. A pass shorter than passMillis is followed by a sleep for the rest, the clock read once for it: read twice, a pass that ends at its limit could ask for a sleep of no time or less, which SystemClock refuses (the gate's first full check, 2026-12-02, lost two loops so). However the run ends — a failure, a cancellation — every loop is stopped, so that no home's port waits on a loop that is gone."
	| var passes |
	passes := 0.
	[ someLoops do: [ :each | each start ].
	[ someLoops allSatisfy: [ :each | each isStopped ] ] whileFalse: [ | began rest |
		began := SystemClock monotonicMillis.
		someLoops do: [ :each | each isStopped ifFalse: [ each pass ] ].
		passes := passes + 1.
		rest := self passMillis - (SystemClock monotonicMillis - began).
		rest > 0 ifTrue: [ SystemClock sleepMillis: rest ] ] ]
		ensure: [ someLoops do: [ :each | each isStopped ifFalse: [ each stop ] ] ].
	^ passes
]

{ #category : #connections }
TesseraNodeLoop >> acceptPeers [
	"Take the connections peers made since the last pass, at most four a pass."
	4 timesRepeat: [ | socket |
		socket := listener acceptTimeout: 0.
		socket isNil ifTrue: [ ^ self ].
		readers add: (TesseraFrameReader on: socket) ]
]

{ #category : #inbox }
TesseraNodeLoop >> answer: aQuestion into: someActions [
	"One question { selector. arguments. reply cell }: answered on its cell at once, a proposal once the voter resolves it; a tick, an inclusion record, a wake and a compaction have no cell. Committed entries some of which a compacted prefix took are answered #compacted, so that the home goes on from its voter's checkpoint (TM4's slice 4b2), and so are a home's blocks after an index (TesseraRaftNode blocksOf:after:)."
	| selector arguments cell |
	selector := aQuestion first.
	arguments := aQuestion at: 2.
	cell := aQuestion at: 3.
	selector = #stop ifTrue: [ ^ self stop ].
	selector = #propose ifTrue: [ ^ self propose: arguments reply: cell into: someActions ].
	selector = #tick ifTrue: [ ^ self proposeTick: arguments first into: someActions ].
	selector = #inclusion ifTrue: [ ^ self proposeInclusion: arguments first into: someActions ].
	selector = #wake ifTrue: [ ^ self wakeAfter: arguments first token: (arguments at: 2) ].
	selector = #compactThrough ifTrue: [
		^ [ raft store compactThrough: arguments first by: 1 ]
			on: TesseraStoreRefused, TesseraLogFault
			do: [ :e | e return: nil ] ].
	selector = #status ifTrue: [ ^ self reply: self status to: cell ].
	selector = #leaderTerm ifTrue: [ ^ self reply: (self guarded: [ raft isLeader ifTrue: [ raft term ] ifFalse: [ #notLeader ] ] otherwise: #notLeader) to: cell ].
	selector = #leaderHint ifTrue: [ ^ self reply: raft leader to: cell ].
	selector = #committedIndex ifTrue: [ ^ self reply: raft commitIndex to: cell ].
	selector = #entriesFrom ifTrue: [
		^ self reply: ([ (raft committedEntriesFrom: arguments first) asReadOnlyCopy ]
			on: TesseraLogFault
			do: [ :e | e return: ((e isKindOf: TesseraLogCompacted) ifTrue: [ #compacted ] ifFalse: [ #() ]) ]) to: cell ].
	selector = #blocksAfter ifTrue: [
		^ self reply: ([ (raft blocksOf: arguments first after: (arguments at: 2)) asReadOnlyCopy ]
			on: TesseraLogFault
			do: [ :e | e return: ((e isKindOf: TesseraLogCompacted) ifTrue: [ #compacted ] ifFalse: [ #() ]) ]) to: cell ].
	selector = #storeCheckpoint ifTrue: [
		^ self reply: ([ raft store putCheckpoint: (arguments at: 1) home: (arguments at: 2) cut: (arguments at: 3) by: 1 ]
			on: TesseraStoreRefused, TesseraLogFault
			do: [ :e | e return: #refused ]) to: cell ].
	selector = #holders ifTrue: [ ^ self reply: (self guarded: [ raft holders ] otherwise: #()) to: cell ].
	selector = #storedCheckpoint ifTrue: [ ^ self reply: (self guarded: [ raft store checkpointBytes ] otherwise: nil) to: cell ].
	self reply: nil to: cell
]

{ #category : #inbox }
TesseraNodeLoop >> answerGone: aQuestion [
	"A question that reached a stopped loop, answered as the port answers one to a loop that is gone."
	| selector |
	selector := aQuestion first.
	selector = #propose ifTrue: [ ^ self reply: #crashed to: (aQuestion at: 3) ].
	selector = #leaderTerm ifTrue: [ ^ self reply: #notLeader to: (aQuestion at: 3) ].
	selector = #committedIndex ifTrue: [ ^ self reply: 0 to: (aQuestion at: 3) ].
	selector = #entriesFrom ifTrue: [ ^ self reply: #() to: (aQuestion at: 3) ].
	selector = #blocksAfter ifTrue: [ ^ self reply: #() to: (aQuestion at: 3) ].
	selector = #status ifTrue: [ ^ self reply: self status to: (aQuestion at: 3) ].
	self reply: nil to: (aQuestion at: 3)
]

{ #category : #proposing }
TesseraNodeLoop >> answerPendingWith: aValue [
	pending isNil ifTrue: [ ^ self ].
	self reply: aValue to: (pending at: 3).
	pending := nil
]

{ #category : #proposing }
TesseraNodeLoop >> committed: anIndex [
	"The voter committed through anIndex: the waiting proposal is answered, { index. term } when the entry at its index is still its own, #lost otherwise."
	| own |
	pending isNil ifTrue: [ ^ self ].
	anIndex >= pending first ifFalse: [ ^ self ].
	own := [ (raft store entryAt: pending first) term = (pending at: 2) ] on: TesseraLogFault do: [ :e | e return: false ].
	self answerPendingWith: (own ifTrue: [ { pending first. pending at: 2 } asReadOnlyCopy ] ifFalse: [ #lost ])
]

{ #category : #connections }
TesseraNodeLoop >> connect: aPeer [
	"One attempt, at most connectMillis, then my hello; the next attempt after the backoff. A port not granted (T32) is a NetError, kept as an event."
	| socket |
	retryAt at: aPeer put: self now + self class backoffMillis.
	socket := [ NetSocket connectToPort: (ports at: aPeer) timeoutMillis: self class connectMillis ]
		on: NetError
		do: [ :e | e return: (self note: { #refused. aPeer. e messageText }) ].
	(socket isKindOf: NetSocket) ifFalse: [ ^ self ].
	[ TesseraFrames write: (TesseraPeerWire helloBytes: group node: id) on: socket.
	outgoing at: aPeer put: socket ]
		on: NetError
		do: [ :e | e return: socket close ]
]

{ #category : #connections }
TesseraNodeLoop >> connectPeers [
	"Connect to every peer I hold no connection to once its backoff has passed."
	peers do: [ :each |
		((outgoing includesKey: each) not and: [ self now >= (retryAt at: each ifAbsent: [ 0 ]) ]) ifTrue: [ self connect: each ] ]
]

{ #category : #connections }
TesseraNodeLoop >> disconnect: aPeer [
	| socket |
	socket := outgoing removeKey: aPeer ifAbsent: [ nil ].
	socket isNil ifFalse: [ socket close ].
	retryAt at: aPeer put: self now + self class backoffMillis
]

{ #category : #connections }
TesseraNodeLoop >> drop: aReader [
	readers remove: aReader ifAbsent: [ nil ].
	aReader close
]

{ #category : #connections }
TesseraNodeLoop >> greet: aReader with: aPayload [
	"A connection's first frame: a hello of a peer of my group."
	| hello |
	hello := TesseraPeerWire helloOf: aPayload.
	(hello notNil and: [ hello first = group and: [ peers includes: hello last ] ]) ifFalse: [ ^ TesseraFrameError new signal: 'a connection that does not begin with a peer''s hello' ].
	aReader peer: hello last
]

{ #category : #inbox }
TesseraNodeLoop >> guarded: aBlock otherwise: aValue [
	"aBlock's value, or aValue when the voter's store has stopped it (§2.1)."
	^ aBlock on: TesseraLogFault do: [ :e | e return: aValue ]
]

{ #category : #accessing }
TesseraNodeLoop >> id [
	^ id
]

{ #category : #accessing }
TesseraNodeLoop >> isStopped [
	^ stopped
]

{ #category : #connections }
TesseraNodeLoop >> listenOn: aPort [
	"Listen for my peers on the loopback port aPort, 0 for one the system chooses; answer the port."
	listener := NetListener on: aPort.
	^ listener port
]

{ #category : #voter }
TesseraNodeLoop >> note: anEvent [
	"Keep the last 32 events for status."
	events addLast: ({ self now } , anEvent) asReadOnlyCopy.
	events size > 32 ifTrue: [ events removeFirst ]
]

{ #category : #home }
TesseraNodeLoop >> notifyHome [
	"Tell the home replica that the log committed through the voter's commit index, once for each advance (§2.2: every replica applies the committed entries in order); a notice its mailbox refuses goes again in a later pass."
	raft commitIndex > notified ifFalse: [ ^ self ].
	home isNil ifTrue: [ ^ notified := raft commitIndex ].
	[ home send: #applyThrough: withArguments: { raft commitIndex } asReadOnlyCopy.
	notified := raft commitIndex ]
		on: Error
		do: [ :e | e return: nil ]
]

{ #category : #running }
TesseraNodeLoop >> now [
	"Milliseconds since I started."
	^ SystemClock monotonicMillis - origin
]

{ #category : #running }
TesseraNodeLoop >> pass [
	"One round: the inbox, new peers, the peers' frames, the voter's deadlines, what the voter asked for, the connections to peers, the home's wakes, the home's notice."
	| actions |
	actions := OrderedCollection new.
	self serveInboxInto: actions.
	stopped ifTrue: [ ^ self ].
	self acceptPeers.
	self readPeersInto: actions.
	raft timeout: self now random: random into: actions.
	self perform: actions.
	self connectPeers.
	self fireWakes.
	self notifyHome
]

{ #category : #connections }
TesseraNodeLoop >> peerPorts: anArray [
	"The port every node of the group listens on for its peers, by node id."
	ports := anArray asArray
]

{ #category : #voter }
TesseraNodeLoop >> perform: someActions [
	"What the voter asks for: messages to peers; a commit answers the waiting proposal; leaving leadership, or a store that stops the voter, answers it #lost; an election tells the home (led), so that waiting on elapsed time begins at the term's start (§1.5); a leader's checkpoint installed in place of entries is noted (TM4's slice 4b2). Timers need nothing: every pass fires the voter's deadlines."
	someActions do: [ :each |
		each first = #send ifTrue: [ self send: (each at: 3) to: (each at: 2) ].
		each first = #committed ifTrue: [ self committed: (each at: 2) ].
		(each first = #follower or: [ each first = #stopped ]) ifTrue: [ self answerPendingWith: #lost ].
		each first = #leader ifTrue: [ self tellHome: #led arguments: #() ].
		(#(#leader #follower #stopped #installed) includes: each first) ifTrue: [ self note: each ] ]
]

{ #category : #proposing }
TesseraNodeLoop >> propose: someArguments reply: aCellReference into: someActions [
	"The home's proposal { type. home. payload }: appended and sent by the voter as leader, answered once it resolves; #lost at once when the voter does not lead or its store refuses the entry, #exhausted at once when the store has no room left for the entry's storage class (§2.4, TesseraLogExhausted), nothing appended. A home has one unresolved entry (§1.2): one still waiting is answered #lost first."
	| position |
	self answerPendingWith: #lost.
	position := [ raft propose: (someArguments at: 1) home: (someArguments at: 2) payload: (someArguments at: 3) into: someActions ]
		on: TesseraStoreRefused, TesseraLogFault, TesseraLogExhausted
		do: [ :e | e return: ((e isKindOf: TesseraLogExhausted) ifTrue: [ #exhausted ] ifFalse: [ nil ]) ].
	position = #exhausted ifTrue: [ ^ self reply: #exhausted to: aCellReference ].
	position isNil ifTrue: [ ^ self reply: #lost to: aCellReference ].
	pending := { position first. position last. aCellReference }
]

{ #category : #accessing }
TesseraNodeLoop >> raft [
	^ raft
]

{ #category : #connections }
TesseraNodeLoop >> read: aReader into: someActions [
	"At most 16 frames of one connection: its hello first, then its peer's messages, each stepped by the voter at once."
	16 timesRepeat: [ | payload |
		payload := aReader nextPayload.
		payload isNil ifTrue: [ ^ self ].
		aReader peer isNil
			ifTrue: [ self greet: aReader with: payload ]
			ifFalse: [ self receive: payload on: aReader into: someActions ] ]
]

{ #category : #connections }
TesseraNodeLoop >> readPeersInto: someActions [
	"The whole frames every peer's connection holds; a connection that ends or carries a damaged frame (§7.3), or anything but its peer's hello and messages, is closed."
	readers copy do: [ :each |
		[ self read: each into: someActions ]
			on: NetError, TesseraFrameError
			do: [ :e | e return: (self drop: each) ] ]
]

{ #category : #connections }
TesseraNodeLoop >> receive: aPayload on: aReader into: someActions [
	"A message of the connection's peer, stepped by the voter."
	| message |
	message := TesseraPeerWire messageOf: aPayload.
	(message notNil and: [ (message at: 3) = aReader peer ]) ifFalse: [ ^ TesseraFrameError new signal: 'a frame that is no message of its peer' ].
	raft receive: message from: aReader peer at: self now random: random into: someActions
]

{ #category : #inbox }
TesseraNodeLoop >> reply: aValue to: aCellReference [
	aCellReference isNil ifTrue: [ ^ self ].
	(SharedQueue on: aCellReference) nextPut: aValue
]

{ #category : #connections }
TesseraNodeLoop >> send: aMessage to: aPeer [
	"Write the message as one frame on my connection to aPeer; without one it is lost (the voter sends again), and a connection that fails is closed, to be made again after the backoff. A message beyond the frame bound — a checkpoint larger than a frame (TM4's slice 4b2) — is lost too, and noted ({ #unsent. name. peer })."
	| socket |
	socket := outgoing at: aPeer ifAbsent: [ nil ].
	socket isNil ifTrue: [ ^ self ].
	[ TesseraFrames write: (TesseraPeerWire bytesOf: aMessage) on: socket ]
		on: NetError, TesseraFrameError
		do: [ :e | e return: ((e isKindOf: TesseraFrameError)
			ifTrue: [ self note: { #unsent. aMessage first. aPeer } ]
			ifFalse: [ self disconnect: aPeer ]) ]
]

{ #category : #inbox }
TesseraNodeLoop >> serveInboxInto: someActions [
	"Answer the questions waiting on the inbox, at most 64 a pass."
	64 timesRepeat: [
		(stopped or: [ inbox isEmpty ]) ifTrue: [ ^ self ].
		self answer: inbox next into: someActions ]
]

{ #category : #initialization }
TesseraNodeLoop >> setAddress: anAddress peers: someIds group: aGroup store: aStore home: aHome timing: anArray [
	id := anAddress node.
	peers := someIds asArray.
	group := aGroup.
	raft := TesseraRaftNode id: id peers: peers group: aGroup store: aStore incarnation: 1 timing: anArray.
	home := aHome.
	inbox := SharedQueue on: anAddress inbox.
	life := anAddress life.
	listener := nil.
	ports := #().
	outgoing := Dictionary new.
	retryAt := Dictionary new.
	readers := OrderedCollection new.
	random := TesseraSeededRandom seed: id + (SystemClock wallMillis \\ 1000000).
	origin := SystemClock monotonicMillis.
	pending := nil.
	notified := 0.
	stopped := false.
	events := OrderedCollection new.
	wakes := OrderedCollection new
]

{ #category : #running }
TesseraNodeLoop >> start [
	"Begin as a follower with an election deadline; from now on the home's port waits for my answers."
	| actions |
	life at: 1 put: 1.
	actions := OrderedCollection new.
	raft start: self now random: random into: actions.
	self perform: actions
]

{ #category : #accessing }
TesseraNodeLoop >> status [
	"{ id. role. term. commit index. leader. the peers I hold a connection to. the peers connected to me. the last events }, read-only at every level."
	^ { id. raft role. (self guarded: [ raft term ] otherwise: nil). raft commitIndex. raft leader.
		(outgoing keys asArray sorted: [ :a :b | a <= b ]) asReadOnlyCopy.
		((readers collect: [ :each | each peer ]) asArray) asReadOnlyCopy.
		events asArray asReadOnlyCopy } asReadOnlyCopy
]

{ #category : #running }
TesseraNodeLoop >> stop [
	"Stop: the waiting proposal answered #lost, the life cell set to 2 (the home's port answers itself from now on), what is still on the inbox answered as a gone loop answers, the voter detached from its store (which keeps what it acknowledged), every connection and the listener closed."
	stopped := true.
	self answerPendingWith: #lost.
	life at: 1 put: 2.
	[ inbox isEmpty ] whileFalse: [ self answerGone: inbox next ].
	[ raft crash ] on: Error do: [ :e | e return: nil ].
	outgoing do: [ :each | each close ].
	outgoing := Dictionary new.
	readers do: [ :each | each close ].
	readers := OrderedCollection new.
	listener isNil ifFalse: [ listener close ]
]

{ #category : #'elapsed time' }
TesseraNodeLoop >> fireWakes [
	"Wake the home for every wake that is due (TesseraHome wake:); one its mailbox refuses goes again in a later pass."
	| due |
	due := wakes select: [ :each | each first <= self now ].
	due do: [ :each |
		(self tellHome: #wake: arguments: { each last }) ifTrue: [ wakes remove: each ] ]
]

{ #category : #'elapsed time' }
TesseraNodeLoop >> proposeTick: aHome into: someActions [
	"The home's tick (§1.5, TCK): appended by the voter as leader, which takes its commit index and then my clock's reading in microseconds, in that order; nobody waits for it. A voter that does not lead, or whose store refuses the entry or has no room left in the readiness reserve (§2.4), appends nothing; the home's next wake asks again."
	| payload |
	(self guarded: [ raft isLeader ] otherwise: false) ifFalse: [ ^ self ].
	payload := TesseraHomeEntries tickHome: aHome committed: raft commitIndex reading: self now * 1000.
	[ raft propose: #tick home: aHome payload: (TesseraTce encode: payload) into: someActions ]
		on: TesseraStoreRefused, TesseraLogFault, TesseraLogExhausted
		do: [ :e | e return: nil ]
]

{ #category : #home }
TesseraNodeLoop >> tellHome: aSelector arguments: someArguments [
	"Send the home aSelector without waiting; whether it was sent (a node without a home counts as told; a full mailbox does not)."
	home isNil ifTrue: [ ^ true ].
	^ [ home send: aSelector withArguments: someArguments asReadOnlyCopy.
		true ]
		on: Error
		do: [ :e | e return: false ]
]

{ #category : #'elapsed time' }
TesseraNodeLoop >> wakeAfter: someMicros token: aToken [
	"The home asks to be woken after someMicros microseconds (whole milliseconds, rounded up) with aToken."
	wakes add: { self now + ((someMicros + 999) // 1000). aToken } asReadOnlyCopy
]

{ #category : #'elapsed time' }
TesseraNodeLoop >> proposeInclusion: someFields into: someActions [
	"The home's inclusion record (INC, TesseraHomeEntries) for someFields { home. cut. C. holders }: appended by the voter as leader, which takes its commit index and then my clock's reading in microseconds, since the record carries a tick (§1.5); nobody waits for it. A store with no room left in the reclamation reserve (§2.4) takes nothing, and the home asks again."
	| payload |
	(self guarded: [ raft isLeader ] otherwise: false) ifFalse: [ ^ self ].
	payload := TesseraHomeEntries inclusionHome: someFields first cut: (someFields at: 2) sum: (someFields at: 3) holders: (someFields at: 4) committed: raft commitIndex reading: self now * 1000.
	[ raft propose: #checkpointControl home: someFields first payload: (TesseraTce encode: payload) into: someActions ]
		on: TesseraStoreRefused, TesseraLogFault, TesseraLogExhausted
		do: [ :e | e return: nil ]
]
