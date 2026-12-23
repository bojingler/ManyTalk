"I am one TESSERA node's loop (the TESSERA session's TM3 design, slice 3c): I own everything of the node that blocks — its voter (TesseraRaftNode) over its store (a TesseraFileStore over the process's data directory), the listener its peers connect to, its connections to them and its deadlines — and I run in the one process that holds them (a connection is its process's, WS-MV3b), never in an actor, whose waiting turn would block its mailbox. Each pass (pass) answers the questions on my inbox — the home replica's port (TesseraNodeLogPort) and a controller put them there —, takes the connections peers made, reads every whole frame their connections hold (TesseraFrameReader; never waiting for one) and steps the voter on each message, fires the voter's deadlines, performs what the voter asks — a message written as a frame (TesseraPeerWire) on my connection to that peer, the home's waiting proposal answered on its reply cell once the voter committed it ({ index. term }) or left leadership first (#lost), the home told when the voter is elected (led) —, connects to every peer I hold no connection to once its backoff has passed, wakes the home where it asked to be woken (wake:) — a wake of the ledger's schedule that falls due while the home's proposal waits going on that proposal's reply cell, where the waiting turn takes it, since a tick may be proposed while an entry of the home is unresolved (wakeWaitingProposal:; §1.2; TM5's slice 5e5a) —, and tells the home to apply what the voter committed (applyThrough:, §2.2). A message to a peer I hold no connection to is lost, as Raft allows: the voter sends again; so is one beyond the frame bound, such as a checkpoint larger than a frame, which I note (#unsent). The home's ticks and inclusion records (§1.5) are appended by the voter as leader, which takes its commit index and then my monotonic clock's reading in microseconds (proposeTick:into:, proposeInclusion:into:); nobody waits for their commit, and the home is answered the position each was appended at, or nil, so that the entry it proposes next names the revision it will be applied at (TesseraHome nextRevision; TM5's slice 5e5a). The home's full checkpoints (TM4's slice 4b) go to the voter's store on its question; after an inclusion record the store drops its log's prefix through the cut (#compactThrough, TM4's slice 4b2), committed entries some of which are gone are answered #compacted, and a leader's checkpoint the voter installs in place of entries is noted (#installed). Time is milliseconds since I started; timing is the voter's { electionMin. electionMax. heartbeat. batch } in milliseconds, the batch small enough that an append of entries at the entry bound fits a frame. stop answers the waiting proposal #lost, sets the life cell to 2 — so that the home's port answers its questions itself from then on and never waits on a loop that is gone —, answers what is still on the inbox, detaches the voter from its store and closes every connection. run: runs loops pass after pass, passMillis apart at least, until each is stopped: one in a node's process, three in one process for a test in one image.

Under fencing mechanism 3 (§6.4.3; TM4's slice 4f4) my owner gives me, before I start, my voter's lease holder and the identity authority's port (lease:authorityPort:): the holder becomes my voter's fence and reads the clock that counts through sleep afresh whenever it is asked (TesseraLeaseHolder timer:, hood item H13; L2708). Each pass, after my peers' frames and before the voter's deadlines, I read what the authority sent on my connection to it (readAuthority): a grant the holder takes (take:) makes the voter validate what it holds durably (revalidate), so that a voter whose lease had lapsed reports again at once; a further range of the home's reservations goes to the home (rangeGranted:; TM4's slice 4f5), the answer to a request the home put on my inbox (#wantRange) that I sent on the same connection (askRange:), or lost with it; the runs closed at the authority go to the home as a simulated world gives them (worldCertified:, which ends the home's leadership where a closure's commit finds it lost; TM6's slices 6c and 6k2); a refusal is noted. After the voter's actions I take the holder's validations, which no oracle reads in a process (counted for status), and, once its due time has come, send the request the holder has due (serviceLease) — a new one, or a repeat under the same ID on Appendix A's backoff — on my connection to the authority, which I make after a backoff when I hold none; a request is asked of the holder only while I hold a connection, and one lost with its connection is repeated on the holder's backoff. Without a holder I am TM3's plain loop. status's ninth element is { live. milliseconds remaining. validations } under a holder, nil without one.

Several homes of my group (TM5's slice 5i1): homes holds { home ID. replica } for each home whose replica runs on my node, in the order the homes opened (address:peers:group:store:homes:timing:); a node of one home holds { nil. replica }, which takes every question as its one home's (address:peers:group:store:home:timing:). Each home has at most one waiting proposal (pending, by the home its proposal names; §1.2, one unresolved entry per home), so that a proposal of one home leaves another's waiting: a commit answers each whose entry it reached, leaving leadership answers them all #lost. applyThrough: and led go to every replica; a wake to the replica whose port asked for it (TesseraNodeLogPort home), or onto that home's waiting proposal alone; a further range to the home the authority's answer names (replicaOf:). The store is told the homes (TesseraFileStore homes:), so that a compaction keeps what each of them still needs.

Staging across the homes of my node (TM5's slice 5i2, T52): my replicas take their turns as a simulated group's do (TesseraHome worldServe:, worldFetched:token:, worldObserved:token:, worldLookedUp:token:, worldWake:), a home whose queue still holds ready groups asking for its next turn through its port (#serve; TesseraNodeLogPort yieldServing:), and I never wait on a replica. A stager's fetch (#fetch) goes to my replica of the fetched object's home as a delivery ({ fetch. #fetch:. { #stager. replica. token. credential. group } }), whose answer the supplier's port signs with supplier — the signed machine credential of my node as a replica of my group, and the group's number, which my owner gives me from the deployment's facts (supplierCredential:group:; TesseraNodeMain machineCredentialFrom:node:) — and sends to the stager; a request for observations of publication (#observe) goes to my replica of the observed home as a delivery, its answer carrying the same credential. A lookup (#lookUp) waits in lookups, { home. token. oids } each, until the authority answers it on my connection to it, and goes again on each new connection; its answer goes to the home it names as a TesseraLookupAnswer. #groupOf answers my group's number for a home I run a replica of, nil for any other. #rangeOf answers the record { home. low. high } of the first reservation of OIDs of a home of my deployment that holds an OID, from the records my owner gives me before I start (ranges, firstRanges:; TESSERA v1.6, slice 5m), nil for any other OID: what a replica routes a declared OID by before it looks it up at the authority (§1.2 rule 5, L445). Without supplier, fetches and observations are dropped, and a stager's deadline ends the staging.

The non-production journal's process (TM6's slice 6k2; TESSERA §6.4.5 L1778): where my owner gives me its port before I start (journalPort:), a home's call to the test journal or the test recipient (#wantDispatch, its port's wantDispatch:) goes on my connection to that process (TesseraJournalLink), whose answers I give each pass, after the authority's, to the home they name as a simulated world gives them (worldDispatched:). Without a journal's port, or while its process cannot be reached, every call is answered #(#unavailable) at once, and a call outstanding on a connection that ends is answered #(#lost), so that no effect stays busy at its leader."
Class {
	#name : #TesseraNodeLoop,
	#superclass : #IdentityObject,
	#instVars : [ 'id', 'peers', 'group', 'raft', 'homes', 'inbox', 'life', 'listener', 'ports', 'outgoing', 'retryAt', 'readers', 'random', 'origin', 'pending', 'notified', 'stopped', 'events', 'wakes', 'holder', 'authorityPort', 'authority', 'authorityReader', 'authorityRetryAt', 'leaseDueAt', 'validations', 'supplier', 'lookups', 'ranges', 'journalLink' ],
	#category : 'Tessera-Node'
}

{ #category : #'instance creation' }
TesseraNodeLoop class >> address: anAddress peers: someIds group: aGroup store: aStore home: aHome timing: anArray [
	"The loop of the node anAddress names (its id, inbox and life cell), with its peers' ids, over aStore, telling aHome (an actor's reference, or nil) what commits: a node of one home (address:peers:group:store:homes:timing:)."
	^ self address: anAddress peers: someIds group: aGroup store: aStore homes: (aHome isNil ifTrue: [ #() ] ifFalse: [ { { nil. aHome } } ]) timing: anArray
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
	"Elections after 2 to 4 s, heartbeats every 100 ms, at most 8 entries an append: the port's values for nodes on one machine (Appendix A gives none). Raft wants a round with its durable writes well inside the election timeout; under leases every durable write is followed by a validation whose record is synced too (§6.4.3, L1686), and a group whose three nodes start again at once spends passes of more than a second catching up on a debug build (TM4's slice 4f4, measured 2026-12-03), where 400 to 800 ms let one election follow another for a minute."
	^ #(2000 4000 100 8)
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
	"One question { selector. arguments. reply cell }: answered on its cell at once, a proposal once the voter resolves it, a tick and an inclusion record with the position the voter appended them at, or nil (TM5's slice 5e5a: the home counts its entries appended ahead of the slot); a wake, a compaction, a request for a further range and one for certification (TM6's slice 6c) have no cell. Committed entries some of which a compacted prefix took are answered #compacted, so that the home goes on from its voter's checkpoint (TM4's slice 4b2), and so are a home's blocks after an index (TesseraRaftNode blocksOf:after:). A stored checkpoint is asked for by home (TM5's slice 5a1); a wake names its home where the node runs several (TM5's slice 5i1). A home's request for its next turn (#serve), a stager's fetch, request for observations and lookup (#fetch, #observe, #lookUp) have no cell either, and #groupOf is answered at once (TM5's slice 5i2), as #rangeOf is (TESSERA v1.6, slice 5m). A home's reservation within its group's outbox quota, its report of its applied backlog and the release of its reservation (#reserveOutbox, #reportOutbox, #releaseOutbox; TM6's slice 6i) are answered at once by the voter's account. A home's call to the non-production journal's process (#wantDispatch; TM6's slice 6k2) has no cell: its answer comes to the home as worldDispatched: (wantDispatch:)."
	| selector arguments cell |
	selector := aQuestion first.
	arguments := aQuestion at: 2.
	cell := aQuestion at: 3.
	selector = #stop ifTrue: [ ^ self stop ].
	selector = #propose ifTrue: [ ^ self propose: arguments reply: cell into: someActions ].
	selector = #tick ifTrue: [ ^ self reply: (self proposeTick: arguments first into: someActions) to: cell ].
	selector = #inclusion ifTrue: [ ^ self reply: (self proposeInclusion: arguments first into: someActions) to: cell ].
	selector = #wake ifTrue: [ ^ self wakeAfter: arguments first token: (arguments at: 2) home: (arguments size > 2 ifTrue: [ arguments at: 3 ] ifFalse: [ nil ]) ].
	selector = #wantRange ifTrue: [ ^ self askRange: arguments first ].
	selector = #wantCertification ifTrue: [ ^ self askCertification: arguments first ].
	selector = #wantDispatch ifTrue: [ ^ self wantDispatch: arguments first ].
	selector = #serve ifTrue: [ ^ self tellHome: arguments first selector: #worldServe: arguments: { #() } ].
	selector = #fetch ifTrue: [ ^ self fetch: arguments ].
	selector = #observe ifTrue: [ ^ self observe: arguments ].
	selector = #lookUp ifTrue: [ ^ self lookUp: arguments ].
	selector = #groupOf ifTrue: [ ^ self reply: (self groupOf: arguments first) to: cell ].
	selector = #rangeOf ifTrue: [ ^ self reply: (self rangeOf: arguments first) to: cell ].
	selector = #reserveOutbox ifTrue: [ ^ self reply: (self guarded: [ raft reserveOutbox: arguments first home: (arguments at: 2) quota: (arguments at: 3) ] otherwise: #notLeader) to: cell ].
	selector = #reportOutbox ifTrue: [
		raft reportOutbox: arguments first home: (arguments at: 2).
		^ self reply: true to: cell ].
	selector = #releaseOutbox ifTrue: [
		raft releaseOutbox: arguments first.
		^ self reply: true to: cell ].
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
	selector = #storedCheckpoint ifTrue: [ ^ self reply: (self guarded: [ raft store checkpointBytesOf: arguments first ] otherwise: nil) to: cell ].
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
	"Answer every home's waiting proposal aValue."
	pending keys asArray do: [ :each | self answerPendingOf: each with: aValue ]
]

{ #category : #proposing }
TesseraNodeLoop >> committed: anIndex [
	"The voter committed through anIndex: each waiting proposal whose index it reached is answered, { index. term } when the entry at its index is still its own, #lost otherwise."
	pending keys asArray do: [ :each | | waiting |
		waiting := pending at: each.
		anIndex >= waiting first ifTrue: [ | own |
			own := [ (raft store entryAt: waiting first) term = (waiting at: 2) ] on: TesseraLogFault do: [ :e | e return: false ].
			self answerPendingOf: each with: (own ifTrue: [ { waiting first. waiting at: 2 } asReadOnlyCopy ] ifFalse: [ #lost ]) ] ]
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
	"Tell every home replica that the log committed through the voter's commit index, once for each advance (§2.2: every replica applies the committed entries in order); where a replica's mailbox refuses the notice, the replicas are told again in a later pass (applying through an index a replica applied already changes nothing)."
	| told |
	raft commitIndex > notified ifFalse: [ ^ self ].
	told := homes allSatisfy: [ :each | self tell: each last selector: #applyThrough: arguments: { raft commitIndex } ].
	told ifTrue: [ notified := raft commitIndex ]
]

{ #category : #running }
TesseraNodeLoop >> now [
	"Milliseconds since I started."
	^ SystemClock monotonicMillis - origin
]

{ #category : #running }
TesseraNodeLoop >> pass [
	"One round: the inbox, new peers, the peers' frames, the authority's grants, the journal's answers, the voter's deadlines, what the voter asked for, the lease's request, the connections to peers, the home's wakes, the home's notice."
	| actions |
	actions := OrderedCollection new.
	self serveInboxInto: actions.
	stopped ifTrue: [ ^ self ].
	self acceptPeers.
	self readPeersInto: actions.
	self readAuthority.
	self readJournal.
	raft timeout: self now random: random into: actions.
	self perform: actions.
	self serviceLease.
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
	"The home's proposal { type. home. payload }: appended and sent by the voter as leader, answered once it resolves; #lost at once when the voter does not lead or its store refuses the entry, #exhausted at once when the store has no room left for the entry's storage class (§2.4, TesseraLogExhausted), nothing appended. A home has one unresolved entry (§1.2): one of the same home still waiting is answered #lost first; another home's waits on (TM5's slice 5i1)."
	| owner position |
	owner := someArguments at: 2.
	self answerPendingOf: owner with: #lost.
	position := [ raft propose: (someArguments at: 1) home: owner payload: (someArguments at: 3) into: someActions ]
		on: TesseraStoreRefused, TesseraLogFault, TesseraLogExhausted
		do: [ :e | e return: ((e isKindOf: TesseraLogExhausted) ifTrue: [ #exhausted ] ifFalse: [ nil ]) ].
	position = #exhausted ifTrue: [ ^ self reply: #exhausted to: aCellReference ].
	position isNil ifTrue: [ ^ self reply: #lost to: aCellReference ].
	pending at: owner put: { position first. position last. aCellReference } asReadOnlyCopy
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
	self setAddress: anAddress peers: someIds group: aGroup store: aStore homes: (aHome isNil ifTrue: [ #() ] ifFalse: [ { { nil. aHome } } ]) timing: anArray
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
	"{ id. role. term. commit index. leader. the peers I hold a connection to. the peers connected to me. the last events. the lease: { live. milliseconds remaining. validations } or nil without a holder }, read-only at every level."
	^ { id. raft role. (self guarded: [ raft term ] otherwise: nil). raft commitIndex. raft leader.
		(outgoing keys asArray sorted: [ :a :b | a <= b ]) asReadOnlyCopy.
		((readers collect: [ :each | each peer ]) asArray) asReadOnlyCopy.
		events asArray asReadOnlyCopy.
		holder isNil ifTrue: [ nil ] ifFalse: [ { holder isLive. holder remaining // 1000. validations } asReadOnlyCopy ] } asReadOnlyCopy
]

{ #category : #running }
TesseraNodeLoop >> stop [
	"Stop: the waiting proposal answered #lost, the life cell set to 2 (the home's port answers itself from now on), what is still on the inbox answered as a gone loop answers, the voter detached from its store (which keeps what it acknowledged), every connection — the authority's and the journal's too — and the listener closed."
	stopped := true.
	self answerPendingWith: #lost.
	life at: 1 put: 2.
	[ inbox isEmpty ] whileFalse: [ self answerGone: inbox next ].
	[ raft crash ] on: Error do: [ :e | e return: nil ].
	outgoing do: [ :each | each close ].
	outgoing := Dictionary new.
	readers do: [ :each | each close ].
	readers := OrderedCollection new.
	self disconnectAuthority.
	journalLink isNil ifFalse: [ journalLink close ].
	listener isNil ifFalse: [ listener close ]
]

{ #category : #'elapsed time' }
TesseraNodeLoop >> fireWakes [
	"Wake each replica for every wake of it that is due (TesseraHome worldWake:, which serves the answers a staging's or a probe's deadline leaves in the queue, asking through its port for its next turn; TM5's slice 5i2); one its mailbox refuses goes again in a later pass. A wake of the ledger's schedule that falls due while its home's proposal waits goes to the waiting turn instead (wakeWaitingProposal:home:; TM5's slice 5e5a)."
	| due |
	due := wakes select: [ :each | each first <= self now ].
	due do: [ :each |
		((self wakeWaitingProposal: (each at: 2) home: (each at: 3)) or: [ self tellHome: (each at: 3) selector: #worldWake: arguments: { each at: 2 } ]) ifTrue: [ wakes remove: each ] ]
]

{ #category : #'elapsed time' }
TesseraNodeLoop >> proposeTick: aHome into: someActions [
	"The home's tick (§1.5, TCK): appended by the voter as leader, which takes its commit index and then my clock's reading in microseconds, in that order; answers its position { index. term }, read-only so that it crosses to the home, or nil where nothing was appended. Nobody waits for its commit. A voter that does not lead, or whose store refuses the entry or has no room left in the readiness reserve (§2.4), appends nothing; the home's next wake asks again."
	| payload position |
	(self guarded: [ raft isLeader ] otherwise: false) ifFalse: [ ^ nil ].
	payload := TesseraHomeEntries tickHome: aHome committed: raft commitIndex reading: self now * 1000.
	position := [ raft propose: #tick home: aHome payload: (TesseraTce encode: payload) into: someActions ]
		on: TesseraStoreRefused, TesseraLogFault, TesseraLogExhausted
		do: [ :e | e return: nil ].
	^ position ifNotNil: [ :found | found asReadOnlyCopy ]
]

{ #category : #home }
TesseraNodeLoop >> tellHome: aSelector arguments: someArguments [
	"Send every home replica aSelector without waiting (led); whether each was sent (a node without a home counts as told; a full mailbox does not)."
	^ homes inject: true into: [ :all :each | | sent |
		sent := self tell: each last selector: aSelector arguments: someArguments.
		sent and: [ all ] ]
]

{ #category : #'elapsed time' }
TesseraNodeLoop >> wakeAfter: someMicros token: aToken [
	"wakeAfter:token:home: for a node of one home."
	self wakeAfter: someMicros token: aToken home: nil
]

{ #category : #'elapsed time' }
TesseraNodeLoop >> proposeInclusion: someFields into: someActions [
	"The home's inclusion record (INC, TesseraHomeEntries) for someFields { home. cut. C. holders }: appended by the voter as leader, which takes its commit index and then my clock's reading in microseconds, since the record carries a tick (§1.5); answers its position { index. term }, read-only, or nil where nothing was appended. Nobody waits for its commit. A store with no room left in the reclamation reserve (§2.4) takes nothing, and the home asks again."
	| payload position |
	(self guarded: [ raft isLeader ] otherwise: false) ifFalse: [ ^ nil ].
	payload := TesseraHomeEntries inclusionHome: someFields first cut: (someFields at: 2) sum: (someFields at: 3) holders: (someFields at: 4) committed: raft commitIndex reading: self now * 1000.
	position := [ raft propose: #checkpointControl home: someFields first payload: (TesseraTce encode: payload) into: someActions ]
		on: TesseraStoreRefused, TesseraLogFault, TesseraLogExhausted
		do: [ :e | e return: nil ].
	^ position ifNotNil: [ :found | found asReadOnlyCopy ]
]

{ #category : #lease }
TesseraNodeLoop >> lease: aHolder authorityPort: aPort [
	"Before I start (TM4's slice 4f4): aHolder, my voter's lease holder, becomes its fence, reading the clock that counts through sleep afresh whenever it is asked (H13, L2708); its requests go to the identity authority listening on the loopback port aPort."
	holder := aHolder.
	authorityPort := aPort.
	holder timer: [ SystemClock continuousMicros ].
	raft fence: holder.
	leaseDueAt := 0.
	authorityRetryAt := 0
]

{ #category : #lease }
TesseraNodeLoop >> readAuthority [
	"What the authority sent on my connection to it, at most 16 answers a pass, never waiting: a grant the holder takes makes the voter validate what it holds durably (revalidate) and my next request is asked for at once; a grant it does not take (an old one, or one that fails verification) is ignored; a further range of a home's reservations goes to the replica of the home the answer names (rangeGranted:; TM4's slice 4f5; TM5's slice 5i1); the runs closed at the authority go to the replica of the home the answer names, with the token of its request, as a simulated world gives them (worldCertified:, which ends the home's leadership where the commit of a closure finds it lost; TM6's slices 6c and 6k2); a lookup's answer goes to the home it names (lookedUp:; TM5's slice 5i2); a refusal is noted. A grant the holder takes shows the authority answering again, so the lookups it refused while it could not are sent again (sendLookups). A connection that ends or carries what cannot be read is closed, to be made again after the backoff."
	authorityReader isNil ifTrue: [ ^ self ].
	[ 16 timesRepeat: [ | payload answer |
		payload := authorityReader nextPayload.
		payload isNil ifTrue: [ ^ self ].
		answer := TesseraAuthorityWire answerFrom: payload.
		answer first = #grant ifTrue: [
			(holder take: (answer at: 3)) ifTrue: [
				self guarded: [ raft revalidate ] otherwise: false.
				leaseDueAt := 0.
				self note: { #leased. holder remaining // 1000 }.
				self sendLookups ] ].
		answer first = #range ifTrue: [
			self
				tellHome: (answer size > 4 ifTrue: [ answer at: 5 ] ifFalse: [ nil ])
				selector: #rangeGranted:
				arguments: { { answer at: 2. answer at: 3. answer at: 4 } asReadOnlyCopy } ].
		(answer first = #runs and: [ answer size = 5 ]) ifTrue: [
			self
				tellHome: (answer at: 4)
				selector: #worldCertified:
				arguments: { { answer at: 5. answer at: 2. answer at: 3 } asReadOnlyCopy } ].
		answer first = #lookedUp ifTrue: [ self lookedUp: answer ].
		answer first = #refused ifTrue: [ self note: { #authorityRefused. answer at: 3 } ] ] ]
		on: NetError, TesseraFrameError
		do: [ :e | e return: self disconnectAuthority ]
]

{ #category : #lease }
TesseraNodeLoop >> serviceLease [
	"After the voter's actions: the holder's validations taken (counted; no oracle reads them in a process), then, once its due time has come, the request it has due sent to the authority — asked of it only while I hold a connection, which I make after the backoff when I hold none — and its next due time noted (nextDueReading)."
	| request |
	holder isNil ifTrue: [ ^ self ].
	holder hasValidations ifTrue: [ validations := validations + holder takeValidations size ].
	authority isNil ifTrue: [ ^ self connectAuthority ].
	holder readTimer < leaseDueAt ifTrue: [ ^ self ].
	request := holder requestDue.
	request isNil ifFalse: [
		[ TesseraFrames write: (TesseraAuthorityWire leaseRequest: request) on: authority ]
			on: NetError
			do: [ :e | e return: self disconnectAuthority ] ].
	leaseDueAt := holder nextDueReading
]

{ #category : #lease }
TesseraNodeLoop >> connectAuthority [
	"One attempt to connect to the authority, at most connectMillis, once the backoff since the last has passed; my next request is asked for at once on the new connection, and every lookup not yet answered is sent on it (sendLookups; TM5's slice 5i2). A port nobody listens on, or one not granted (T32), is noted."
	| socket |
	self now < authorityRetryAt ifTrue: [ ^ self ].
	authorityRetryAt := self now + self class backoffMillis.
	socket := [ NetSocket connectToPort: authorityPort timeoutMillis: self class connectMillis ]
		on: NetError
		do: [ :e | e return: (self note: { #refused. #authority. e messageText }) ].
	(socket isKindOf: NetSocket) ifFalse: [ ^ self ].
	authority := socket.
	authorityReader := TesseraFrameReader on: socket.
	leaseDueAt := 0.
	self sendLookups
]

{ #category : #lease }
TesseraNodeLoop >> disconnectAuthority [
	"Close my connection to the authority, if I hold one; the next attempt after the backoff."
	authorityReader isNil ifFalse: [ authorityReader close ].
	authority := nil.
	authorityReader := nil.
	authorityRetryAt := self now + self class backoffMillis
]

{ #category : #lease }
TesseraNodeLoop >> holder [
	"My voter's lease holder, or nil without one."
	^ holder
]

{ #category : #lease }
TesseraNodeLoop >> askRange: aRequest [
	"The home's request for a further range of its reservations, { home. kind. number } (TesseraHome askForFurtherRanges; TM4's slice 4f5), sent to the identity authority on my connection to it for the home's first incarnation; its answer comes back on that connection (readAuthority). Without a connection, or with one that fails, the request is lost, and the home asks again before its next turn."
	authority isNil ifTrue: [ ^ self ].
	[ TesseraFrames write: (TesseraAuthorityWire rangeRequest: { aRequest first. 1. aRequest at: 2. aRequest at: 3 }) on: authority ]
		on: NetError
		do: [ :e | e return: self disconnectAuthority ]
]

{ #category : #'elapsed time' }
TesseraNodeLoop >> wakeWaitingProposal: aToken [
	"wakeWaitingProposal:home: for a node of one home."
	^ self wakeWaitingProposal: aToken home: nil
]

{ #category : #'instance creation' }
TesseraNodeLoop class >> address: anAddress peers: someIds group: aGroup store: aStore homes: someHomes timing: anArray [
	"The loop of the node anAddress names, with its peers' ids, over aStore, telling the replicas of someHomes, { home ID. replica } each in the order the homes opened, what commits (TM5's slice 5i1)."
	^ self new setAddress: anAddress peers: someIds group: aGroup store: aStore homes: someHomes timing: anArray
]

{ #category : #proposing }
TesseraNodeLoop >> answerPendingOf: aHome with: aValue [
	"Answer aHome's waiting proposal aValue, if one waits."
	| waiting |
	waiting := pending at: aHome ifAbsent: [ ^ self ].
	pending removeKey: aHome.
	self reply: aValue to: (waiting at: 3)
]

{ #category : #proposing }
TesseraNodeLoop >> pendingOf: aHomeOrNil [
	"The waiting proposal { index. term. cell } of aHomeOrNil, or nil; for nil, on a node of one home, the one that waits."
	aHomeOrNil isNil ifTrue: [ ^ pending size = 1 ifTrue: [ pending values first ] ifFalse: [ nil ] ].
	^ pending at: aHomeOrNil ifAbsent: [ nil ]
]

{ #category : #home }
TesseraNodeLoop >> replicaOf: aHomeOrNil [
	"The replica of the home aHomeOrNil on my node: of the first home for nil, and of my one home on a node of one home, whose ID I was not given; nil for a home I run no replica of."
	| found |
	homes isEmpty ifTrue: [ ^ nil ].
	(aHomeOrNil isNil or: [ homes first first isNil ]) ifTrue: [ ^ homes first last ].
	found := homes detect: [ :each | each first = aHomeOrNil ] ifNone: [ nil ].
	found isNil ifTrue: [ ^ nil ].
	^ found last
]

{ #category : #initialization }
TesseraNodeLoop >> setAddress: anAddress peers: someIds group: aGroup store: aStore homes: someHomes timing: anArray [
	id := anAddress node.
	peers := someIds asArray.
	group := aGroup.
	homes := (someHomes collect: [ :each | each asArray asReadOnlyCopy ]) asArray asReadOnlyCopy.
	(homes notEmpty and: [ homes allSatisfy: [ :each | each first notNil ] ]) ifTrue: [
		aStore homes: ((homes collect: [ :each | each first ]) asArray sorted: [ :a :b | a <= b ]) ].
	raft := TesseraRaftNode id: id peers: peers group: aGroup store: aStore incarnation: 1 timing: anArray.
	inbox := SharedQueue on: anAddress inbox.
	life := anAddress life.
	listener := nil.
	ports := #().
	outgoing := Dictionary new.
	retryAt := Dictionary new.
	readers := OrderedCollection new.
	random := self class newRandom.
	origin := SystemClock monotonicMillis.
	pending := Dictionary new.
	notified := 0.
	stopped := false.
	events := OrderedCollection new.
	wakes := OrderedCollection new.
	holder := nil.
	authorityPort := nil.
	authority := nil.
	authorityReader := nil.
	authorityRetryAt := 0.
	leaseDueAt := 0.
	validations := 0.
	journalLink := nil
]

{ #category : #home }
TesseraNodeLoop >> tell: aReplica selector: aSelector arguments: someArguments [
	"Send aReplica aSelector without waiting; whether it was sent (a full mailbox refuses it)."
	^ [ aReplica send: aSelector withArguments: someArguments asReadOnlyCopy.
		true ]
		on: Error
		do: [ :e | e return: false ]
]

{ #category : #home }
TesseraNodeLoop >> tellHome: aHomeOrNil selector: aSelector arguments: someArguments [
	"Send the replica of aHomeOrNil (replicaOf:) aSelector without waiting; whether it was sent (a home I run no replica of counts as told; a full mailbox does not)."
	| replica |
	replica := self replicaOf: aHomeOrNil.
	replica isNil ifTrue: [ ^ true ].
	^ self tell: replica selector: aSelector arguments: someArguments
]

{ #category : #'elapsed time' }
TesseraNodeLoop >> wakeAfter: someMicros token: aToken home: aHomeOrNil [
	"The replica of aHomeOrNil asks to be woken after someMicros microseconds (whole milliseconds, rounded up) with aToken. With the token { #room }, a home's request for room in the voter's store (TesseraHome askForRoom; §2.4; TM6's slice 6i2), every home whose checkpoint would give some is woken (TesseraStorageAccount homesBehindAt:after:)."
	| delay behind |
	delay := (someMicros + 999) // 1000.
	aToken first = #room ifFalse: [
		wakes add: { self now + delay. aToken. aHomeOrNil } asReadOnlyCopy.
		^ self ].
	behind := self guarded: [ raft storageAccount homesBehindAt: self now after: delay ] otherwise: #().
	behind do: [ :each | wakes add: { self now + delay. aToken. each } asReadOnlyCopy ]
]

{ #category : #'elapsed time' }
TesseraNodeLoop >> wakeWaitingProposal: aToken home: aHomeOrNil [
	"Put aToken, a wake of the ledger's schedule, { epoch. offset }, on the reply cell of aHomeOrNil's waiting proposal (pendingOf:), where its waiting turn takes it, since a tick may be proposed while an entry of the home is unresolved (§1.2, §1.5; TesseraNodeLogPort propose:home:payload:whileWaiting:; TM5's slice 5e5a). Whether it went: only a schedule's wake, only while that home's proposal waits and its cell is empty, so that the answer finds room; any other goes to the replica's mailbox (fireWakes)."
	| waiting cell |
	(aToken first isKindOf: Symbol) ifTrue: [ ^ false ].
	waiting := self pendingOf: aHomeOrNil.
	waiting isNil ifTrue: [ ^ false ].
	cell := SharedQueue on: (waiting at: 3).
	cell isEmpty ifFalse: [ ^ false ].
	cell nextPut: { #wake. aToken } asReadOnlyCopy.
	^ true
]

{ #category : #staging }
TesseraNodeLoop >> fetch: someArguments [
	"A stager's fetch { fetch. home. token. stager's home } (TesseraNodeLogPort fetch:home:token:supplier:; §1.2 rule 5; TM5's slice 5i2): delivered to my replica of the fetched object's home, which answers it at once from its applied prefix (TesseraHome answerFetch:), and whose port signs the answer with my node's machine credential and sends it to the stager's replica (TesseraNodeLogPort reply:delivery:). Dropped, and noted, where I run no replica of either home or hold no credential to sign with: the stager's deadline ends its staging."
	| supplierReplica stager |
	supplierReplica := self replicaOf: (someArguments at: 2).
	stager := self replicaOf: (someArguments at: 4).
	(supplier isNil or: [ supplierReplica isNil or: [ stager isNil ] ]) ifTrue: [ ^ self note: { #unstaged. #fetch. someArguments at: 2 } ].
	self
		tell: supplierReplica
		selector: #worldServe:
		arguments: { { { someArguments first. #fetch:. { #stager. stager. someArguments at: 3. supplier first. supplier last } asReadOnlyCopy } asReadOnlyCopy } asReadOnlyCopy }
]

{ #category : #staging }
TesseraNodeLoop >> observe: someArguments [
	"A staging leader's request for observations of publication { request. home. token. stager's home } (TesseraNodeLogPort observe:home:token:; §2.3; TM5's slice 5i2): delivered to my replica of the observed home as a strict delivery (#observePublication:), which it serves in its queue where it leads (TesseraHome holdPublicationRequest:), its answer carrying my node's machine credential to the stager's replica (TesseraNodeLogPort reply:delivery:). Dropped, and noted, where I run no replica of either home or hold no credential."
	| supplierReplica stager |
	supplierReplica := self replicaOf: (someArguments at: 2).
	stager := self replicaOf: (someArguments at: 4).
	(supplier isNil or: [ supplierReplica isNil or: [ stager isNil ] ]) ifTrue: [ ^ self note: { #unstaged. #observe. someArguments at: 2 } ].
	self
		tell: supplierReplica
		selector: #worldServe:
		arguments: { { { someArguments first. #observePublication:. { #observer. stager. someArguments at: 3. supplier first } asReadOnlyCopy } asReadOnlyCopy } asReadOnlyCopy }
]

{ #category : #staging }
TesseraNodeLoop >> lookUp: someArguments [
	"A staging leader's lookup { oids. token. stager's home } (TesseraNodeLogPort lookUp:token:; §1.2 rule 5, 'The lookup'; TM5's slice 5i2): kept until the authority answers it, and sent on my connection to the authority now where I hold one, else on the next (sendLookup:)."
	| lookup |
	lookup := { someArguments at: 3. someArguments at: 2. someArguments first } asReadOnlyCopy.
	self lookups add: lookup.
	self sendLookup: lookup
]

{ #category : #staging }
TesseraNodeLoop >> sendLookup: aLookup [
	"Send aLookup { home. token. oids } to the authority on my connection to it, if I hold one (TesseraAuthorityWire lookUpRequest:); a connection that fails is closed, the lookup kept for the next."
	authority isNil ifTrue: [ ^ self ].
	[ TesseraFrames write: (TesseraAuthorityWire lookUpRequest: aLookup) on: authority ]
		on: NetError
		do: [ :e | e return: self disconnectAuthority ]
]

{ #category : #staging }
TesseraNodeLoop >> lookedUp: anAnswer [
	"The authority's answer to a lookup, { #lookedUp. home. token. pairs. credential } (TesseraAuthorityWire answerFrom:; TM5's slice 5i2): the lookup it answers leaves lookups, and the answer goes to the replica of the home it names as a TesseraLookupAnswer, which that home verifies (TesseraHome isLookupAnswer:). An answer that matches no lookup I keep — one asked again on a new connection and answered twice — goes to the home all the same, which discards what it no longer awaits."
	| kept |
	kept := self lookups detect: [ :each | each first = (anAnswer at: 2) and: [ (each at: 2) = (anAnswer at: 3) ] ] ifNone: [ nil ].
	kept ifNotNil: [ :each | self lookups remove: each ].
	self
		tellHome: (anAnswer at: 2)
		selector: #worldLookedUp:token:
		arguments: { TesseraLookupAnswer answers: (anAnswer at: 4) credential: (anAnswer at: 5). anAnswer at: 3 }
]

{ #category : #staging }
TesseraNodeLoop >> lookups [
	"The lookups sent to the authority and not yet answered, { home. token. oids } each (lookUp:)."
	lookups ifNil: [ lookups := OrderedCollection new ].
	^ lookups
]

{ #category : #staging }
TesseraNodeLoop >> groupOf: aHome [
	"The number of my group for a home I run a replica of — every home of a node's deployment is in its one group in Phase 0's run (T52) —, nil for any other home, and nil while I hold no credential to supply under (supplierCredential:group:; TM5's slice 5i2)."
	supplier isNil ifTrue: [ ^ nil ].
	^ (homes anySatisfy: [ :each | each first notNil and: [ each first = aHome ] ])
		ifTrue: [ supplier last ]
		ifFalse: [ nil ]
]

{ #category : #staging }
TesseraNodeLoop >> supplierCredential: someCredentialBytes group: aGroupNumber [
	"Before I start (TM5's slice 5i2): the signed machine credential of my node as a replica of group aGroupNumber, under which my replicas' answers to fetches and requests for observations are signed (TesseraNodeMain machineCredentialFrom:node:), and the group's number."
	supplier := { someCredentialBytes. aGroupNumber } asReadOnlyCopy
]

{ #category : #staging }
TesseraNodeLoop >> sendLookups [
	"Send every lookup not yet answered on my connection to the authority (sendLookup:): on a new connection, and once the authority grants again after refusing (TM5's slice 5i2)."
	self lookups asArray do: [ :each | self sendLookup: each ]
]

{ #category : #staging }
TesseraNodeLoop >> firstRanges: someRecords [
	"Before I start (TESSERA v1.6, slice 5m): the records { home. low. high } of the first reservations of OIDs of my deployment's homes, the serials low to high of each home's OIDs, from the deployment's facts (TesseraNodeMain), which rangeOf: answers from."
	ranges := (someRecords collect: [ :each | each asArray asReadOnlyCopy ]) asArray asReadOnlyCopy
]

{ #category : #staging }
TesseraNodeLoop >> rangeOf: anOid [
	"The record { home. low. high } of the first reservation my owner gave me (firstRanges:) that holds anOid, or nil: what a replica routes a declared OID by before it looks it up (§1.1.2; §1.2 rule 5, L445; TESSERA v1.6, slice 5m). The port reserves a home's OIDs under its key (ADR-T01 B.4)."
	| home serial |
	ranges isNil ifTrue: [ ^ nil ].
	home := TesseraOids homeOf: anOid.
	serial := TesseraOids serialOf: anOid.
	^ ranges detect: [ :each | each first = home and: [ serial between: (each at: 2) and: (each at: 3) ] ] ifNone: [ nil ]
]

{ #category : #lease }
TesseraNodeLoop >> askCertification: aRequest [
	"A home's request for the runs of sessions closed at the identity authority, { home. low. limit. token } (TesseraHome askForCertificationIfDue; TM6's slice 6c), sent on my connection to the authority as record 4 with the home and token, which its answer names again (readAuthority sends it to that home's replica as certified:). Without a connection the request is lost: the home asks again at its next interval, as for a range (askRange:)."
	authority isNil ifTrue: [ ^ self ].
	[ TesseraFrames write: (TesseraAuthorityWire runsRequest: (aRequest at: 2) limit: (aRequest at: 3) home: aRequest first token: (aRequest at: 4)) on: authority ]
		on: NetError
		do: [ :e | e return: self disconnectAuthority ]
]

{ #category : #dispatch }
TesseraNodeLoop >> journalPort: aPort [
	"Before I start (TM6's slice 6k2): the non-production journal's process listens on the loopback port aPort, which my homes' calls to the test journal and the test recipient go to (TesseraJournalLink)."
	journalLink := TesseraJournalLink port: aPort
]

{ #category : #dispatch }
TesseraNodeLoop >> wantDispatch: aRequest [
	"A home's call { home. target. operation. arguments. token. attempt } to the non-production journal's process (TesseraJournalLink want:for:); answered #(#unavailable) at once where I was given no journal's port."
	journalLink isNil ifTrue: [ ^ self dispatched: aRequest first token: (aRequest at: 5) answer: #(#unavailable) ].
	journalLink want: aRequest for: self
]

{ #category : #dispatch }
TesseraNodeLoop >> dispatched: aHome token: aToken answer: anAnswer [
	"Give my replica of aHome the answer to its call under aToken, as a simulated world gives it (TesseraHome worldDispatched:, which ends the home's leadership where the report it commits finds it lost); whether it was sent (a full mailbox refuses it)."
	^ self tellHome: aHome selector: #worldDispatched: arguments: { { aToken. anAnswer } asReadOnlyCopy }
]

{ #category : #dispatch }
TesseraNodeLoop >> readJournal [
	"The answers the journal's process sent since the last pass, each to the home it names (TesseraJournalLink readFor:)."
	journalLink isNil ifFalse: [ journalLink readFor: self ]
]

{ #category : #'instance creation' }
TesseraNodeLoop class >> newRandom [
	"The generator one loop draws its election timeouts from, seeded with 64 bits of the operating system's entropy (Random new). The voters of a group must draw apart: two that draw the same timeouts campaign at the same instants, each votes for itself, and once their leader is gone neither is ever elected. Until 2026-12-22 the seed was the node's id plus the wall clock's milliseconds, which is one number for two nodes whose starts lie as far apart as their ids."
	| source |
	source := Random new.
	^ TesseraSeededRandom seed: (source nextWord bitShift: 32) + source nextWord
]
